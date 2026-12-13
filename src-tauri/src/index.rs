use crate::error::AppError;
use crate::models::{IndexStatusDto, SearchHitDto, SearchResultDto};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 只对这些扩展名读取正文；其余文件仅索引元数据，可按文件名搜到。
const TEXT_EXTS: [&str; 6] = ["md", "markdown", "txt", "json", "csv", "srt"];
/// 单文件正文上限，避免超大文件拖慢索引。
const MAX_CONTENT_BYTES: u64 = 1024 * 1024;
/// 搜索默认上限；结果过多时提示用户细化关键词。
const DEFAULT_LIMIT: u32 = 200;
/// 片段截取时关键词两侧保留的字符数。
const SNIPPET_PAD: usize = 40;

struct ScannedFile {
    path: String,
    workspace: String,
    project: Option<String>,
    category: Option<String>,
    rel_path: String,
    file_name: String,
    ext: String,
    size: i64,
    modified: i64,
}

fn open(db_path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| AppError::new("INDEX_ERROR", format!("创建索引目录失败：{err}")))?;
    }

    let conn = Connection::open(db_path)
        .map_err(|err| AppError::new("INDEX_ERROR", format!("打开索引库失败：{err}")))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS files (
             path TEXT PRIMARY KEY,
             library_root TEXT NOT NULL,
             workspace TEXT NOT NULL,
             project TEXT,
             category TEXT,
             rel_path TEXT NOT NULL,
             file_name TEXT NOT NULL,
             ext TEXT NOT NULL,
             size INTEGER NOT NULL,
             modified INTEGER NOT NULL,
             content TEXT NOT NULL DEFAULT ''
         );
         CREATE INDEX IF NOT EXISTS idx_files_library_root ON files(library_root);
         CREATE TABLE IF NOT EXISTS meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )
    .map_err(|err| AppError::new("INDEX_ERROR", format!("初始化索引库失败：{err}")))?;

    Ok(conn)
}

/// 全量增量同步：按 mtime + size 判断变化，只重读变化的文件；磁盘已不存在记录会被清理。
pub fn sync(db_path: &Path, library_root: &Path) -> Result<IndexStatusDto, AppError> {
    if !library_root.is_dir() {
        return Err(AppError::new("LIBRARY_MISSING", "库根目录不存在"));
    }

    let mut scanned = Vec::new();
    walk(library_root, library_root, &mut scanned);

    let mut conn = open(db_path)?;
    let tx = conn
        .transaction()
        .map_err(|err| AppError::new("INDEX_ERROR", format!("开启索引事务失败：{err}")))?;

    let root_text = library_root.to_string_lossy().to_string();
    let mut existing: HashMap<String, (i64, i64, bool)> = HashMap::new();
    {
        let mut stmt = tx
            .prepare(
                "SELECT path, size, modified, (content <> '') FROM files WHERE library_root = ?1",
            )
            .map_err(|err| AppError::new("INDEX_ERROR", format!("读取索引失败：{err}")))?;
        let rows = stmt
            .query_map(params![root_text], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)? != 0,
                ))
            })
            .map_err(|err| AppError::new("INDEX_ERROR", format!("读取索引失败：{err}")))?;
        for row in rows {
            let (path, size, modified, has_content) =
                row.map_err(|err| AppError::new("INDEX_ERROR", format!("读取索引失败：{err}")))?;
            existing.insert(path, (size, modified, has_content));
        }
    }

    let mut keep: HashSet<&str> = HashSet::with_capacity(scanned.len());
    {
        let mut upsert = tx
            .prepare(
                "INSERT INTO files (path, library_root, workspace, project, category, rel_path,
                                    file_name, ext, size, modified, content)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET
                     library_root = excluded.library_root,
                     workspace = excluded.workspace,
                     project = excluded.project,
                     category = excluded.category,
                     rel_path = excluded.rel_path,
                     file_name = excluded.file_name,
                     ext = excluded.ext,
                     size = excluded.size,
                     modified = excluded.modified,
                     content = excluded.content",
            )
            .map_err(|err| AppError::new("INDEX_ERROR", format!("准备索引写入失败：{err}")))?;

        for file in &scanned {
            keep.insert(file.path.as_str());
            let needs_content = TEXT_EXTS.contains(&file.ext.as_str());
            let up_to_date = existing
                .get(&file.path)
                .is_some_and(|(size, modified, has_content)| {
                    *size == file.size
                        && *modified == file.modified
                        && (!needs_content || *has_content)
                });
            if up_to_date {
                continue;
            }

            let content = if needs_content {
                read_text(Path::new(&file.path))
            } else {
                String::new()
            };

            upsert
                .execute(params![
                    file.path,
                    root_text,
                    file.workspace,
                    file.project,
                    file.category,
                    file.rel_path,
                    file.file_name,
                    file.ext,
                    file.size,
                    file.modified,
                    content
                ])
                .map_err(|err| AppError::new("INDEX_ERROR", format!("写入索引失败：{err}")))?;
        }
    }

    {
        let mut remove = tx
            .prepare("DELETE FROM files WHERE path = ?1")
            .map_err(|err| AppError::new("INDEX_ERROR", format!("准备清理索引失败：{err}")))?;
        for path in existing.keys() {
            if !keep.contains(path.as_str()) {
                remove
                    .execute(params![path])
                    .map_err(|err| AppError::new("INDEX_ERROR", format!("清理索引失败：{err}")))?;
            }
        }
    }

    tx.execute(
        "DELETE FROM files WHERE library_root <> ?1",
        params![root_text],
    )
    .map_err(|err| AppError::new("INDEX_ERROR", format!("清理旧库索引失败：{err}")))?;

    let indexed_at = now_ms();
    tx.execute(
        "INSERT INTO meta (key, value) VALUES ('indexed_at', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![indexed_at.to_string()],
    )
    .map_err(|err| AppError::new("INDEX_ERROR", format!("写入索引状态失败：{err}")))?;

    tx.commit()
        .map_err(|err| AppError::new("INDEX_ERROR", format!("提交索引失败：{err}")))?;

    Ok(IndexStatusDto {
        indexed_files: scanned.len() as u64,
        indexed_at,
    })
}

pub fn search(
    db_path: &Path,
    library_root: &Path,
    query: &str,
    limit: Option<u32>,
) -> Result<SearchResultDto, AppError> {
    let trimmed = query.trim();
    let root_text = library_root.to_string_lossy().to_string();
    let conn = open(db_path)?;

    let indexed_files = conn
        .query_row(
            "SELECT COUNT(*) FROM files WHERE library_root = ?1",
            params![root_text],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as u64;
    let indexed_at = conn
        .query_row("SELECT value FROM meta WHERE key = 'indexed_at'", [], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .unwrap_or(None)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);

    if trimmed.is_empty() {
        return Ok(SearchResultDto {
            query: String::new(),
            hits: Vec::new(),
            total: 0,
            indexed_files,
            indexed_at,
        });
    }

    let pattern = format!("%{}%", escape_like(trimmed));
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, DEFAULT_LIMIT);

    let total = conn
        .query_row(
            "SELECT COUNT(*) FROM files
             WHERE library_root = ?1
               AND (file_name LIKE ?2 ESCAPE '\\' OR content LIKE ?2 ESCAPE '\\')",
            params![root_text, pattern],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as u64;

    let mut stmt = conn
        .prepare(
            "SELECT path, workspace, project, category, rel_path, file_name, ext, size, modified,
                    content,
                    (CASE WHEN file_name LIKE ?2 ESCAPE '\\' THEN 1 ELSE 0 END)
             FROM files
             WHERE library_root = ?1
               AND (file_name LIKE ?2 ESCAPE '\\' OR content LIKE ?2 ESCAPE '\\')
             ORDER BY 11 DESC, modified DESC
             LIMIT ?3",
        )
        .map_err(|err| AppError::new("INDEX_ERROR", format!("准备搜索失败：{err}")))?;

    let rows = stmt
        .query_map(params![root_text, pattern, limit], |row| {
            let file_name: String = row.get(5)?;
            let content: String = row.get(9)?;
            let name_hit: i64 = row.get(10)?;
            let content_hit = contains_ignore_case(&content, trimmed);
            let matched_in = match (name_hit != 0, content_hit) {
                (true, true) => "both",
                (true, false) => "name",
                (false, true) => "content",
                (false, false) => "content",
            };

            Ok(SearchHitDto {
                path: row.get(0)?,
                workspace: row.get(1)?,
                project_name: row.get(2)?,
                category: row.get(3)?,
                rel_path: row.get(4)?,
                file_name,
                ext: row.get(6)?,
                size_bytes: row.get::<_, i64>(7)? as u64,
                modified_at: row.get::<_, i64>(8)? as u64,
                snippet: make_snippet(&content, trimmed),
                matched_in: matched_in.to_string(),
            })
        })
        .map_err(|err| AppError::new("INDEX_ERROR", format!("执行搜索失败：{err}")))?;

    let mut hits = Vec::new();
    for row in rows {
        let hit =
            row.map_err(|err| AppError::new("INDEX_ERROR", format!("读取搜索结果失败：{err}")))?;
        hits.push(hit);
    }

    Ok(SearchResultDto {
        query: trimmed.to_string(),
        hits,
        total,
        indexed_files,
        indexed_at,
    })
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<ScannedFile>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();

    for path in paths {
        let Ok(metadata) = path.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            walk(root, &path, out);
            continue;
        }
        if !metadata.is_file() {
            continue;
        }

        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let segments: Vec<String> = rel
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_string())
            .collect();
        if segments.len() < 2 {
            continue;
        }

        let file_name = segments.last().cloned().unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_lowercase())
            .unwrap_or_default();

        out.push(ScannedFile {
            path: path.to_string_lossy().to_string(),
            workspace: segments[0].clone(),
            project: asset_project(&segments),
            category: asset_category(&segments),
            rel_path: segments.join("/"),
            file_name,
            ext,
            size: metadata.len() as i64,
            modified: modified_ms(&path) as i64,
        });
    }
}

/// 资产分类目录名（含旧名）集合，用于给索引打分类标签。
const ASSET_DIR_NAMES: [&str; 5] = ["角色", "场景", "音乐", "人声", "配音"];

/// 资产路径有两种形态：`工作区/资产/分类/...` 与 `工作区/项目/分类/...`。
fn asset_category(segments: &[String]) -> Option<String> {
    let index = segments
        .iter()
        .position(|segment| ASSET_DIR_NAMES.contains(&segment.as_str()))?;
    let name = segments.get(index)?;
    Some(if name == "配音" {
        "人声".to_string()
    } else {
        name.clone()
    })
}

fn asset_project(segments: &[String]) -> Option<String> {
    if segments.len() < 2 {
        return None;
    }
    let second = &segments[1];
    if second == crate::library::ASSET_ROOT_DIR || ASSET_DIR_NAMES.contains(&second.as_str()) {
        return None;
    }
    Some(second.clone())
}

fn read_text(path: &Path) -> String {
    let Ok(metadata) = path.metadata() else {
        return String::new();
    };
    if metadata.len() > MAX_CONTENT_BYTES {
        return String::new();
    }
    fs::read_to_string(path).unwrap_or_default()
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    !haystack.is_empty() && haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn make_snippet(content: &str, query: &str) -> String {
    if content.is_empty() {
        return String::new();
    }

    let flat = content.replace(['\r', '\n'], " ");
    let lower = flat.to_lowercase();
    let needle = query.to_lowercase();
    let Some(byte_index) = lower.find(&needle) else {
        return clamp_chars(&flat, 0, SNIPPET_PAD * 2);
    };

    // 按字符边界向前后扩展，避免截断 UTF-8。
    let start_chars = flat[..byte_index].chars().count().saturating_sub(SNIPPET_PAD);
    clamp_chars(&flat, start_chars, SNIPPET_PAD * 2 + needle.chars().count())
}

fn clamp_chars(text: &str, start: usize, len: usize) -> String {
    text.chars().skip(start).take(len).collect()
}

fn modified_ms(path: &Path) -> u64 {
    path.metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-index-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, content).expect("write");
    }

    #[test]
    fn sync_indexes_content_and_file_names() {
        let dir = temp_dir("sync");
        let library = dir.join("库");
        let category = library.join("工作区A").join("资产").join("角色");
        write(&category.join("人物.md"), "# 人物\n\n少年，灰袍。");
        write(&category.join("image").join("人物-01.png"), "binary");

        let db = dir.join("index.db");
        let status = sync(&db, &library).expect("sync");
        assert_eq!(status.indexed_files, 2);
        assert!(status.indexed_at > 0);

        let by_content = search(&db, &library, "灰袍", None).expect("search");
        assert_eq!(by_content.total, 1);
        assert_eq!(by_content.hits[0].file_name, "人物.md");
        assert_eq!(by_content.hits[0].matched_in, "content");
        assert_eq!(by_content.hits[0].category.as_deref(), Some("角色"));
        assert!(by_content.hits[0].project_name.is_none());
        assert!(by_content.hits[0].snippet.contains("灰袍"));

        let by_name = search(&db, &library, "人物", None).expect("search");
        assert_eq!(by_name.total, 2, "文稿与图片都应命中文件名");
        assert!(by_name
            .hits
            .iter()
            .any(|hit| hit.file_name == "人物-01.png" && hit.matched_in == "name"));
        assert!(by_name
            .hits
            .iter()
            .any(|hit| hit.file_name == "人物.md" && hit.matched_in == "both"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_updates_changed_files_and_drops_deleted() {
        let dir = temp_dir("incremental");
        let library = dir.join("库");
        let doc = library
            .join("工作区A")
            .join("项目A")
            .join("场景")
            .join("屋顶.md");
        write(&doc, "旧内容");
        let db = dir.join("index.db");

        sync(&db, &library).expect("sync");
        assert_eq!(search(&db, &library, "旧内容", None).expect("search").total, 1);

        write(&doc, "新内容：深夜的硝烟与火光");
        sync(&db, &library).expect("resync");
        let result = search(&db, &library, "硝烟", None).expect("search");
        assert_eq!(result.total, 1);
        assert_eq!(result.hits[0].project_name.as_deref(), Some("项目A"));
        assert_eq!(search(&db, &library, "旧内容", None).expect("search").total, 0);

        fs::remove_file(&doc).expect("remove");
        sync(&db, &library).expect("resync");
        assert_eq!(search(&db, &library, "硝烟", None).expect("search").total, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_treats_wildcards_literally() {
        let dir = temp_dir("wildcards");
        let library = dir.join("库");
        write(&library.join("工作区A").join("说明.md"), "进度 100% 完成");
        write(&library.join("工作区A").join("其他.md"), "没有百分号");

        let db = dir.join("index.db");
        sync(&db, &library).expect("sync");

        let result = search(&db, &library, "%", None).expect("search");
        assert_eq!(result.total, 1);
        assert_eq!(result.hits[0].file_name, "说明.md");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_query_returns_index_status_only() {
        let dir = temp_dir("empty-query");
        let library = dir.join("库");
        write(&library.join("工作区A").join("a.md"), "内容");
        let db = dir.join("index.db");
        sync(&db, &library).expect("sync");

        let result = search(&db, &library, "   ", None).expect("search");
        assert!(result.hits.is_empty());
        assert_eq!(result.indexed_files, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_voice_directory_maps_to_voice_category() {
        let dir = temp_dir("legacy-voice");
        let library = dir.join("库");
        write(
            &library
                .join("工作区A")
                .join("项目A")
                .join("配音")
                .join("台词.txt"),
            "第一句台词",
        );

        let db = dir.join("index.db");
        sync(&db, &library).expect("sync");
        let result = search(&db, &library, "第一句台词", None).expect("search");
        assert_eq!(result.hits[0].category.as_deref(), Some("人声"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_requires_existing_library() {
        let dir = temp_dir("missing-library");
        let db = dir.join("index.db");
        let error = sync(&db, &dir.join("不存在")).expect_err("missing");
        assert_eq!(error.code, "LIBRARY_MISSING");
        let _ = fs::remove_dir_all(&dir);
    }
}
