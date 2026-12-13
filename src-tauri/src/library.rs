use crate::error::AppError;
use crate::models::{
    self, AssetDocumentDto, AssetDto, AssetLibraryDto, ImportImagesDto, ProjectDto,
    StoryboardCardDto, StoryboardDto, StoryboardSceneDto, WorkspaceContentDto, WorkspaceDto,
};
use crate::scan;
use crate::templates;
use crate::validate::validate_folder_name;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// v0.5 ~ v0.9 的旧布局会在工作区下自动建这三类目录；迁移时只处理这三个名字。
pub const LEGACY_TYPES: [&str; 3] = ["小说", "漫剧", "微信公众号"];

/// 漫剧项目内的分镜根目录；场景为二级目录，卡片为三级目录。
pub const STORYBOARD_DIR: &str = "分镜";
/// 每张分镜卡片的提示词文件，应用只读写这个文件。
pub const PROMPT_FILE: &str = "提示词.md";
/// 卡片封面只认这些图片扩展名（不区分大小写）。
pub(crate) const IMAGE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
/// 工作区下的共享资产目录名；该名字保留，不作为项目展示。
pub const ASSET_ROOT_DIR: &str = "资产";
/// 资产分类 → 目录名；每类首个为当前约定，其余为旧项目兼容名。
pub const ASSET_CATEGORIES: [(&str, &[&str]); 4] = [
    ("角色", &["角色"]),
    ("场景", &["场景"]),
    ("音乐", &["音乐"]),
    ("人声", &["人声", "配音"]),
];
/// 可在资产页直接试听的音频扩展名（不区分大小写）。
pub(crate) const AUDIO_EXTS: [&str; 6] = ["mp3", "wav", "flac", "aac", "ogg", "m4a"];
/// 分类目录下统一存放图片的子目录；文稿通过相对路径引用这些图片。
pub const ASSET_IMAGE_DIR: &str = "image";
/// 作为资产文稿的 Markdown 扩展名（不区分大小写）。
const DOCUMENT_EXTS: [&str; 2] = ["md", "markdown"];
/// 文稿卡片摘要的最大字符数。
const EXCERPT_CHARS: usize = 90;

pub fn normalize_root(input: &str) -> Result<PathBuf, AppError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::new("INVALID_PATH", "库根目录不能为空"));
    }

    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppError::new(
            "INVALID_PATH",
            "请选择绝对路径作为库根目录",
        ));
    }

    Ok(path)
}

pub fn ensure_library(root: &Path) -> Result<(), AppError> {
    fs::create_dir_all(root)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建库根目录失败：{err}")))
}

pub fn list_workspaces(root: &Path) -> Result<Vec<WorkspaceDto>, AppError> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let mut workspaces: Vec<WorkspaceDto> = list_subdirs(root)
        .into_iter()
        .map(|path| {
            let name = file_name(&path);
            let stat = scan::scan_tree(&path).unwrap_or_default();
            let mut workspace = models::workspace_dto(root, &name);
            workspace.file_count = stat.files;
            workspace.size_bytes = stat.bytes;
            workspace
        })
        .collect();

    workspaces.sort_by_key(|workspace| workspace.name.to_lowercase());
    Ok(workspaces)
}

pub fn workspace_exists(root: &Path, raw_name: &str) -> Result<bool, AppError> {
    let name = validate_folder_name(raw_name)?;
    Ok(root.join(name).is_dir())
}

pub fn ensure_workspace(root: &Path, raw_name: &str) -> Result<WorkspaceDto, AppError> {
    let name = validate_folder_name(raw_name)?;
    let workspace_path = root.join(&name);

    if workspace_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "工作区已存在"));
    }

    fs::create_dir_all(&workspace_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建工作区失败：{err}")))?;

    Ok(models::workspace_dto(root, &name))
}

pub fn rename_workspace(
    root: &Path,
    raw_old: &str,
    raw_new: &str,
) -> Result<WorkspaceDto, AppError> {
    let old_name = validate_folder_name(raw_old)?;
    let new_name = validate_folder_name(raw_new)?;
    let source = root.join(&old_name);

    if !source.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }
    if old_name == new_name {
        return Ok(models::workspace_dto(root, &new_name));
    }

    let target = root.join(&new_name);
    if target.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "同名工作区已存在"));
    }

    fs::rename(&source, &target)
        .map_err(|err| AppError::new("IO_ERROR", format!("重命名工作区失败：{err}")))?;

    Ok(models::workspace_dto(root, &new_name))
}

pub fn workspace_content(
    root: &Path,
    raw_workspace: &str,
) -> Result<WorkspaceContentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let mut projects = Vec::new();
    let mut legacy_count = 0;

    for project_path in list_subdirs(&workspace_path) {
        let name = file_name(&project_path);
        if name == ASSET_ROOT_DIR {
            continue;
        }
        if LEGACY_TYPES.contains(&name.as_str()) {
            legacy_count += 1;
        }

        let stat = scan::scan_tree(&project_path).unwrap_or_default();
        projects.push(ProjectDto {
            name,
            path: project_path.to_string_lossy().to_string(),
            modified_at: modified_ms(&project_path),
            file_count: stat.files,
            size_bytes: stat.bytes,
        });
    }

    projects.sort_by(|left, right| {
        right
            .modified_at
            .cmp(&left.modified_at)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(WorkspaceContentDto {
        workspace: models::workspace_dto(root, &workspace_name),
        projects,
        has_legacy_layout: legacy_count >= 2,
    })
}

pub fn create_project(
    root: &Path,
    raw_workspace: &str,
    raw_project: &str,
    template_id: &str,
) -> Result<ProjectDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let project_name = validate_folder_name(raw_project)?;
    if project_name == ASSET_ROOT_DIR {
        return Err(AppError::new(
            "INVALID_NAME",
            "「资产」是资产库保留目录名，请换一个项目名称",
        ));
    }
    let template = templates::find(template_id)
        .ok_or_else(|| AppError::new("TEMPLATE_NOT_FOUND", "项目模板不存在"))?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let project_path = workspace_path.join(&project_name);
    if project_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "项目已存在"));
    }

    fs::create_dir_all(&project_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建项目失败：{err}")))?;
    templates::apply(template, &project_path)?;

    let stat = scan::scan_tree(&project_path).unwrap_or_default();

    Ok(ProjectDto {
        name: project_name,
        path: project_path.to_string_lossy().to_string(),
        modified_at: modified_ms(&project_path),
        file_count: stat.files,
        size_bytes: stat.bytes,
    })
}

pub fn project_storyboard(
    root: &Path,
    raw_workspace: &str,
    raw_project: &str,
) -> Result<StoryboardDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let project_name = validate_folder_name(raw_project)?;
    let project_path = root.join(&workspace_name).join(&project_name);

    if !project_path.is_dir() {
        return Err(AppError::new("PROJECT_NOT_FOUND", "项目不存在"));
    }

    let storyboard_path = project_path.join(STORYBOARD_DIR);
    let has_storyboard = storyboard_path.is_dir();
    let mut scenes = Vec::new();

    if has_storyboard {
        for scene_path in list_subdirs(&storyboard_path) {
            let mut cards: Vec<StoryboardCardDto> = list_subdirs(&scene_path)
                .into_iter()
                .map(|card_path| {
                    let stat = scan::scan_tree(&card_path).unwrap_or_default();
                    StoryboardCardDto {
                        name: file_name(&card_path),
                        path: card_path.to_string_lossy().to_string(),
                        prompt: fs::read_to_string(card_path.join(PROMPT_FILE))
                            .unwrap_or_default(),
                        cover_path: find_cover(&card_path)
                            .map(|path| path.to_string_lossy().to_string()),
                        file_count: stat.files,
                        modified_at: modified_ms(&card_path),
                    }
                })
                .collect();

            cards.sort_by(|left, right| left.name.cmp(&right.name));
            scenes.push(StoryboardSceneDto {
                name: file_name(&scene_path),
                path: scene_path.to_string_lossy().to_string(),
                cards,
            });
        }

        scenes.sort_by(|left, right| left.name.cmp(&right.name));
    }

    Ok(StoryboardDto {
        project_name,
        project_path: project_path.to_string_lossy().to_string(),
        has_storyboard,
        scenes,
    })
}

pub fn list_assets(root: &Path, raw_workspace: &str) -> Result<AssetLibraryDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let shared_path = workspace_path.join(ASSET_ROOT_DIR);
    let has_shared = shared_path.is_dir();
    let mut assets = Vec::new();

    if has_shared {
        collect_category_assets(&shared_path, "shared", None, &mut assets);
    }

    let mut scanned_projects = 0;
    for project_path in list_subdirs(&workspace_path) {
        let project_name = file_name(&project_path);
        if project_name == ASSET_ROOT_DIR {
            continue;
        }
        scanned_projects += 1;
        collect_category_assets(&project_path, "project", Some(&project_name), &mut assets);
    }

    Ok(AssetLibraryDto {
        workspace_name,
        workspace_path: workspace_path.to_string_lossy().to_string(),
        shared_path: shared_path.to_string_lossy().to_string(),
        has_shared,
        assets,
        scanned_projects,
    })
}

/// 只建当前约定的四个分类目录；旧名（配音）不主动创建。
pub fn init_asset_dirs(root: &Path, raw_workspace: &str) -> Result<(), AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    for (_, dir_names) in ASSET_CATEGORIES {
        let category_dir = workspace_path.join(ASSET_ROOT_DIR).join(dir_names[0]);
        fs::create_dir_all(&category_dir)
            .map_err(|err| AppError::new("IO_ERROR", format!("创建资产目录失败：{err}")))?;
        fs::create_dir_all(category_dir.join(ASSET_IMAGE_DIR))
            .map_err(|err| AppError::new("IO_ERROR", format!("创建资产图片目录失败：{err}")))?;
    }

    Ok(())
}

pub fn read_asset_document(
    root: &Path,
    raw_workspace: &str,
    document_path: &str,
) -> Result<AssetDocumentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let path = resolve_in_workspace(&workspace_path, document_path)?;
    if !is_document_file(&path) {
        return Err(AppError::new("INVALID_PATH", "只能打开 Markdown 文稿"));
    }

    let content = fs::read_to_string(&path)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取文稿失败：{err}")))?;
    let (category, source, project_name) = describe_asset_path(&workspace_path, &path);
    let base_dir = path
        .parent()
        .map(display_path)
        .unwrap_or_default();

    Ok(AssetDocumentDto {
        name: document_stem(&path),
        path: display_path(&path),
        category,
        source,
        project_name,
        base_dir,
        content,
        modified_at: modified_ms(&path),
    })
}

/// 把选中的图片复制到文稿所在分类的 image 目录，按 `<文稿名>-NN.ext` 重新命名。
/// 只复制、不移动原文件，也不会改动已有图片。
pub fn import_asset_images(
    root: &Path,
    raw_workspace: &str,
    document_path: &str,
    sources: &[String],
) -> Result<ImportImagesDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let document = resolve_in_workspace(&workspace_path, document_path)?;
    if !is_document_file(&document) {
        return Err(AppError::new(
            "INVALID_PATH",
            "只能给 Markdown 文稿导入图片",
        ));
    }

    let category_dir = document
        .parent()
        .ok_or_else(|| AppError::new("INVALID_PATH", "文稿路径无效"))?;
    let stem = document_stem(&document);
    let image_dir = category_dir.join(ASSET_IMAGE_DIR);
    fs::create_dir_all(&image_dir)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建图片目录失败：{err}")))?;

    let mut next = next_image_index(&image_dir, &stem);
    let mut copied = Vec::new();
    let mut markdown_lines = Vec::new();

    for source in sources {
        let source_path = PathBuf::from(source);
        if !source_path.is_file() {
            continue;
        }
        let Some(ext) = image_ext(&source_path) else {
            continue;
        };

        let mut target = image_dir.join(format!("{stem}-{next:02}.{ext}"));
        while target.exists() {
            next += 1;
            target = image_dir.join(format!("{stem}-{next:02}.{ext}"));
        }

        fs::copy(&source_path, &target)
            .map_err(|err| AppError::new("IO_ERROR", format!("复制图片失败：{err}")))?;
        markdown_lines.push(format!(
            "![]({ASSET_IMAGE_DIR}/{})",
            file_name(&target)
        ));
        copied.push(display_path(&target));
        next += 1;
    }

    if copied.is_empty() {
        return Err(AppError::new(
            "NO_IMAGES",
            "没有可导入的图片；支持 png / jpg / jpeg / webp / gif / bmp",
        ));
    }

    Ok(ImportImagesDto {
        copied,
        image_dir: display_path(&image_dir),
        markdown: markdown_lines.join("\n"),
    })
}

fn collect_category_assets(
    base: &Path,
    source: &str,
    project_name: Option<&str>,
    out: &mut Vec<AssetDto>,
) {
    for (category, dir_names) in ASSET_CATEGORIES {
        for dir_name in dir_names {
            let dir = base.join(dir_name);
            collect_assets(&dir, category, source, project_name, dir_name, out);
        }
    }
}

fn collect_assets(
    dir: &Path,
    category: &str,
    source: &str,
    project_name: Option<&str>,
    dir_name: &str,
    out: &mut Vec<AssetDto>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let image_dir = dir.join(ASSET_IMAGE_DIR);
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();

    for path in paths {
        let name = file_name(&path);
        if name.is_empty() {
            continue;
        }
        // 分类下的 image 目录只承载文稿配图，不单独成卡片。
        if name == ASSET_IMAGE_DIR && path.is_dir() {
            continue;
        }
        let Ok(metadata) = path.metadata() else {
            continue;
        };

        if metadata.is_file() && is_document_file(&path) {
            let stem = document_stem(&path);
            let content = read_document_text(&path);
            let cover = document_cover(&path, &content, &image_dir, &stem);
            out.push(AssetDto {
                name: stem.clone(),
                path: path.to_string_lossy().to_string(),
                category: category.to_string(),
                source: source.to_string(),
                project_name: project_name.map(str::to_string),
                dir_name: dir_name.to_string(),
                kind: "document".to_string(),
                file_count: 1,
                size_bytes: metadata.len(),
                modified_at: modified_ms(&path),
                cover_path: cover.map(|cover| cover.to_string_lossy().to_string()),
                is_audio: false,
                excerpt: document_excerpt(&content),
                image_count: count_document_images(&image_dir, &stem),
            });
            continue;
        }

        let is_dir = metadata.is_dir();
        let stat = if is_dir {
            scan::scan_tree(&path).unwrap_or_default()
        } else {
            scan::ScanStat {
                files: 1,
                bytes: metadata.len(),
            }
        };
        let cover = if is_dir {
            find_cover(&path)
        } else if is_image_file(&path) {
            Some(path.clone())
        } else {
            None
        };

        out.push(AssetDto {
            name,
            path: path.to_string_lossy().to_string(),
            category: category.to_string(),
            source: source.to_string(),
            project_name: project_name.map(str::to_string),
            dir_name: dir_name.to_string(),
            kind: if is_dir { "folder" } else { "file" }.to_string(),
            file_count: stat.files,
            size_bytes: stat.bytes,
            modified_at: modified_ms(&path),
            cover_path: cover.map(|cover| cover.to_string_lossy().to_string()),
            is_audio: !is_dir && is_audio_file(&path),
            excerpt: String::new(),
            image_count: 0,
        });
    }
}

fn is_document_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| DOCUMENT_EXTS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false)
}

fn document_stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name(path))
}

fn image_ext(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_lowercase())
        .filter(|ext| IMAGE_EXTS.contains(&ext.as_str()))
}

fn read_document_text(path: &Path) -> String {
    const MAX_BYTES: u64 = 512 * 1024;
    if path.metadata().map(|meta| meta.len()).unwrap_or(0) > MAX_BYTES {
        return String::new();
    }
    fs::read_to_string(path).unwrap_or_default()
}

/// 封面优先取文稿内引用的第一张本地图片，其次取 image 目录下按命名归属该文稿的首图。
fn document_cover(
    document: &Path,
    content: &str,
    image_dir: &Path,
    stem: &str,
) -> Option<PathBuf> {
    if let Some(raw) = first_markdown_image(content)
        && let Some(image) = resolve_image_path(document, &raw)
    {
        return Some(image);
    }

    let mut names: Vec<PathBuf> = fs::read_dir(image_dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_image_file(path) && file_name(path).starts_with(&format!("{stem}-")))
        .collect();
    names.sort();
    names.into_iter().next()
}

fn resolve_image_path(document: &Path, raw: &str) -> Option<PathBuf> {
    let base = document.parent()?;
    let normalized = raw.replace('\\', "/");
    let relative = normalized.trim_start_matches("./");

    let direct = base.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
    if direct.is_file() {
        return Some(direct);
    }

    // 文稿只写文件名时，回退到分类 image 目录里找。
    let in_image_dir = base
        .join(ASSET_IMAGE_DIR)
        .join(relative.rsplit('/').next().unwrap_or(relative));
    if in_image_dir.is_file() {
        return Some(in_image_dir);
    }

    None
}

fn first_markdown_image(content: &str) -> Option<String> {
    let mut rest = content;
    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        let Some(mid) = after.find("](") else {
            rest = after;
            continue;
        };
        let target = &after[mid + 2..];
        let Some(end) = target.find(')') else {
            rest = target;
            continue;
        };

        let raw = target[..end].trim();
        let path = raw
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(|ch| ch == '<' || ch == '>');
        if !path.is_empty() && !is_remote_url(path) {
            return Some(path.to_string());
        }
        rest = &target[end..];
    }
    None
}

fn is_remote_url(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    ["http://", "https://", "data:", "file:"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// image 目录下按 `<文稿名>-NN.ext` 归属该文稿的图片数量。
fn count_document_images(image_dir: &Path, stem: &str) -> u64 {
    let prefix = format!("{stem}-");
    fs::read_dir(image_dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| is_image_file(path) && file_name(path).starts_with(&prefix))
                .count() as u64
        })
        .unwrap_or(0)
}

/// 下一个可用序号：取 image 目录里已有 `<文稿名>-NN` 的最大值 +1。
fn next_image_index(image_dir: &Path, stem: &str) -> u32 {
    let prefix = format!("{stem}-");
    let mut max = 0;
    if let Ok(entries) = fs::read_dir(image_dir) {
        for entry in entries.filter_map(Result::ok) {
            let name = file_name(&entry.path());
            let Some(rest) = name.strip_prefix(&prefix) else {
                continue;
            };
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if let Ok(value) = digits.parse::<u32>() {
                max = max.max(value);
            }
        }
    }
    max + 1
}

fn document_excerpt(content: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || trimmed.is_empty() || trimmed == "---" {
            continue;
        }

        let cleaned = strip_markdown_line(trimmed);
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(cleaned);
        if out.chars().count() >= EXCERPT_CHARS {
            break;
        }
    }

    out.chars().take(EXCERPT_CHARS).collect()
}

fn strip_markdown_line(line: &str) -> String {
    let trimmed = line.trim_start_matches(['#', '>', '-', '*', '+', ' ', '\t']);
    let without_images = remove_markdown_images(trimmed);
    let without_links = replace_markdown_links(&without_images);
    without_links
        .replace("**", "")
        .replace("__", "")
        .replace(['`', '*'], "")
}

fn remove_markdown_images(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;

    while let Some(start) = rest.find("![") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(mid) = after.find("](") else {
            return out;
        };
        let target = &after[mid + 2..];
        let Some(end) = target.find(')') else {
            return out;
        };
        rest = &target[end + 1..];
    }

    out.push_str(rest);
    out
}

fn replace_markdown_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;

    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(mid) = after.find("](") else {
            out.push('[');
            out.push_str(after);
            return out;
        };
        let target = &after[mid + 2..];
        let Some(end) = target.find(')') else {
            out.push('[');
            out.push_str(after);
            return out;
        };
        out.push_str(&after[..mid]);
        rest = &target[end + 1..];
    }

    out.push_str(rest);
    out
}

fn resolve_in_workspace(workspace: &Path, raw: &str) -> Result<PathBuf, AppError> {
    let canonical_workspace = fs::canonicalize(workspace)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取工作区失败：{err}")))?;
    let candidate = PathBuf::from(raw.trim());
    if !candidate.is_absolute() {
        return Err(AppError::new("INVALID_PATH", "请传入文件的绝对路径"));
    }
    let canonical = fs::canonicalize(&candidate)
        .map_err(|_| AppError::new("INVALID_PATH", "文件不存在或已被移动"))?;

    if !canonical.starts_with(&canonical_workspace) {
        return Err(AppError::new("INVALID_PATH", "路径不在当前工作区内"));
    }
    if !canonical.is_file() {
        return Err(AppError::new("INVALID_PATH", "目标不是文件"));
    }

    Ok(canonical)
}

/// canonicalize 在 Windows 上会带 `\\?\` 前缀，前端拼 asset 协议地址前必须去掉。
pub(crate) fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(stripped) => stripped.to_string(),
        None => text,
    }
}

/// 由工作区内的相对路径推断分类、来源与所属项目。
fn describe_asset_path(
    workspace: &Path,
    path: &Path,
) -> (String, String, Option<String>) {
    // path 已规范化，工作区也要规范化后才能正确取相对路径。
    let canonical_workspace =
        fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf());
    let rel = path
        .strip_prefix(&canonical_workspace)
        .or_else(|_| path.strip_prefix(workspace))
        .unwrap_or(path);
    let segments: Vec<String> = rel
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect();

    let mut category = String::new();
    for (name, dir_names) in ASSET_CATEGORIES {
        if segments
            .iter()
            .any(|segment| dir_names.contains(&segment.as_str()))
        {
            category = name.to_string();
            break;
        }
    }

    match segments.first() {
        Some(first) if first == ASSET_ROOT_DIR => (category, "shared".to_string(), None),
        Some(first) => (category, "project".to_string(), Some(first.clone())),
        None => (category, "shared".to_string(), None),
    }
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| AUDIO_EXTS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn save_card_prompt(
    root: &Path,
    raw_workspace: &str,
    raw_project: &str,
    raw_scene: &str,
    raw_card: &str,
    prompt: &str,
) -> Result<(), AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let project_name = validate_folder_name(raw_project)?;
    let scene_name = validate_folder_name(raw_scene)?;
    let card_name = validate_folder_name(raw_card)?;
    let card_path = root
        .join(&workspace_name)
        .join(&project_name)
        .join(STORYBOARD_DIR)
        .join(&scene_name)
        .join(&card_name);

    if !card_path.is_dir() {
        return Err(AppError::new("CARD_NOT_FOUND", "分镜卡片不存在"));
    }

    let prompt_path = card_path.join(PROMPT_FILE);
    let temp_path = card_path.join(format!("{PROMPT_FILE}.tmp"));
    fs::write(&temp_path, prompt)
        .map_err(|err| AppError::new("IO_ERROR", format!("保存提示词失败：{err}")))?;

    if let Err(err) = fs::rename(&temp_path, &prompt_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::new(
            "IO_ERROR",
            format!("保存提示词失败：{err}"),
        ));
    }

    Ok(())
}

pub fn rename_project(
    root: &Path,
    raw_workspace: &str,
    raw_old: &str,
    raw_new: &str,
) -> Result<ProjectDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let old_name = validate_folder_name(raw_old)?;
    let new_name = validate_folder_name(raw_new)?;
    if new_name == ASSET_ROOT_DIR {
        return Err(AppError::new(
            "INVALID_NAME",
            "「资产」是资产库保留目录名，请换一个项目名称",
        ));
    }
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let source = workspace_path.join(&old_name);
    if !source.is_dir() {
        return Err(AppError::new("PROJECT_NOT_FOUND", "项目不存在"));
    }

    let target = workspace_path.join(&new_name);
    if old_name != new_name {
        if target.exists() {
            return Err(AppError::new("ALREADY_EXISTS", "同名项目已存在"));
        }

        fs::rename(&source, &target)
            .map_err(|err| AppError::new("IO_ERROR", format!("重命名项目失败：{err}")))?;
    }

    let stat = scan::scan_tree(&target).unwrap_or_default();

    Ok(ProjectDto {
        name: new_name,
        path: target.to_string_lossy().to_string(),
        modified_at: modified_ms(&target),
        file_count: stat.files,
        size_bytes: stat.bytes,
    })
}

pub fn migrate_legacy_layout(
    root: &Path,
    raw_workspace: &str,
) -> Result<WorkspaceContentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    for type_name in LEGACY_TYPES {
        let type_path = workspace_path.join(type_name);
        if !type_path.is_dir() {
            continue;
        }

        for project_path in list_subdirs(&type_path) {
            let target = unique_target(&workspace_path, &file_name(&project_path));
            fs::rename(&project_path, &target).map_err(|err| {
                AppError::new(
                    "IO_ERROR",
                    format!(
                        "迁移「{}」失败：{err}",
                        project_path.to_string_lossy()
                    ),
                )
            })?;
        }

        // 只剩空目录时移除；里面还有普通文件则保留，等待用户自行处理。
        let _ = fs::remove_dir(&type_path);
    }

    workspace_content(root, &workspace_name)
}

/// 封面取卡片目录内第一张图片：先按名称找当前目录，再递归子目录。
fn find_cover(dir: &Path) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();

    if let Some(image) = entries.iter().find(|path| is_image_file(path)) {
        return Some(image.clone());
    }

    entries
        .iter()
        .filter(|path| path.is_dir())
        .find_map(|path| find_cover(path))
}

fn is_image_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| IMAGE_EXTS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false)
}

fn unique_target(parent: &Path, name: &str) -> PathBuf {    let mut candidate = parent.join(name);
    let mut index = 2;

    while candidate.exists() {
        candidate = parent.join(format!("{name} - {index}"));
        index += 1;
    }

    candidate
}

fn list_subdirs(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|entry_path| entry_path.is_dir())
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn modified_ms(path: &Path) -> u64 {
    path.metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-library-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn ensure_library_creates_root_only() {
        let dir = temp_root("root-only");
        ensure_library(&dir).expect("ensure library");
        assert!(dir.is_dir());
        assert!(list_workspaces(&dir).expect("workspaces").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_workspace_creates_empty_directory() {
        let dir = temp_root("workspace");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let workspace_path = dir.join("工作区A");
        assert!(workspace_path.is_dir());
        assert_eq!(
            fs::read_dir(&workspace_path).expect("read dir").count(),
            0,
            "工作区下不应自动创建类型目录"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspace_list_includes_file_stats() {
        let dir = temp_root("workspace-stats");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        ensure_workspace(&dir, "空工作区").expect("workspace");
        let stat_dir = dir.join("工作区A").join("项目A");
        fs::create_dir_all(&stat_dir).expect("project");
        fs::write(stat_dir.join("a.txt"), b"12345").expect("file a");
        fs::write(stat_dir.join("b.txt"), b"123").expect("file b");

        let workspaces = list_workspaces(&dir).expect("workspaces");
        let filled = workspaces
            .iter()
            .find(|workspace| workspace.name == "工作区A")
            .expect("workspace listed");
        assert_eq!(filled.file_count, 2);
        assert_eq!(filled.size_bytes, 8);

        let empty = workspaces
            .iter()
            .find(|workspace| workspace.name == "空工作区")
            .expect("workspace listed");
        assert_eq!(empty.file_count, 0);
        assert_eq!(empty.size_bytes, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_is_listed_directly_under_workspace() {
        let dir = temp_root("project");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert_eq!(content.projects.len(), 1);
        assert_eq!(content.projects[0].name, "项目A");
        assert!(!content.has_legacy_layout);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_with_template_creates_preset_content() {
        let dir = temp_root("template");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let project_path = dir.join("工作区A").join("项目B");

        let project = create_project(&dir, "工作区A", "项目B", "novel").expect("project");
        assert!(project_path.join("正文").is_dir());
        assert!(project_path.join("大纲.md").is_file());
        assert_eq!(project.file_count, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_template_is_rejected() {
        let dir = temp_root("unknown-template");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error = create_project(&dir, "工作区A", "项目C", "unknown").expect_err("bad template");
        assert_eq!(error.code, "TEMPLATE_NOT_FOUND");
        assert!(!dir.join("工作区A").join("项目C").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_stats_count_files_and_bytes() {
        let dir = temp_root("stats");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");
        let project_path = dir.join("工作区A").join("项目A");
        fs::create_dir_all(project_path.join("素材")).expect("sub dir");
        fs::write(project_path.join("a.txt"), b"12345").expect("file a");
        fs::write(project_path.join("素材").join("b.txt"), b"123").expect("file b");

        let content = workspace_content(&dir, "工作区A").expect("content");
        let project = content
            .projects
            .iter()
            .find(|project| project.name == "项目A")
            .expect("project listed");
        assert_eq!(project.file_count, 2);
        assert_eq!(project.size_bytes, 8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storyboard_lists_scenes_and_cards() {
        let dir = temp_root("storyboard");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "comic").expect("project");
        let card_path = dir
            .join("工作区A")
            .join("项目A")
            .join(STORYBOARD_DIR)
            .join("01-场景")
            .join("S01-01-镜头");
        fs::create_dir_all(&card_path).expect("card");
        fs::write(card_path.join(PROMPT_FILE), "雨夜屋顶，远景").expect("prompt");
        fs::write(card_path.join("画面.png"), b"x").expect("image");

        let board = project_storyboard(&dir, "工作区A", "项目A").expect("board");
        assert!(board.has_storyboard);
        assert_eq!(board.project_name, "项目A");
        assert_eq!(board.scenes.len(), 1);
        assert_eq!(board.scenes[0].name, "01-场景");
        assert_eq!(board.scenes[0].cards.len(), 1);
        let card = &board.scenes[0].cards[0];
        assert_eq!(card.name, "S01-01-镜头");
        assert_eq!(card.prompt, "雨夜屋顶，远景");
        assert_eq!(card.file_count, 2);
        assert!(
            card.cover_path
                .as_deref()
                .is_some_and(|path| path.ends_with("画面.png")),
            "封面应取卡片内第一张图片"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storyboard_card_without_image_has_no_cover() {
        let dir = temp_root("storyboard-no-cover");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "comic").expect("project");
        let card_path = dir
            .join("工作区A")
            .join("项目A")
            .join(STORYBOARD_DIR)
            .join("01-场景")
            .join("S01-01-镜头");
        fs::create_dir_all(&card_path).expect("card");
        fs::write(card_path.join(PROMPT_FILE), "只有提示词").expect("prompt");

        let board = project_storyboard(&dir, "工作区A", "项目A").expect("board");
        let card = &board.scenes[0].cards[0];
        assert!(card.cover_path.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn storyboard_without_directory_is_empty() {
        let dir = temp_root("storyboard-empty");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");

        let board = project_storyboard(&dir, "工作区A", "项目A").expect("board");
        assert!(!board.has_storyboard);
        assert!(board.scenes.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn assets_scan_shared_and_project_directories() {
        let dir = temp_root("assets-scan");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "漫剧A", "comic").expect("project");
        let workspace_path = dir.join("工作区A");

        let shared_character = workspace_path
            .join(ASSET_ROOT_DIR)
            .join("角色")
            .join("小满");
        fs::create_dir_all(&shared_character).expect("shared character");
        fs::write(shared_character.join("立绘.png"), b"img").expect("image");
        let shared_music = workspace_path.join(ASSET_ROOT_DIR).join("音乐");
        fs::create_dir_all(&shared_music).expect("shared music");
        fs::write(shared_music.join("主题曲.mp3"), b"aa").expect("theme song");

        let project_path = workspace_path.join("漫剧A");
        fs::write(project_path.join("场景").join("屋顶.png"), b"img").expect("scene");
        fs::write(project_path.join("音乐").join("bgm.mp3"), b"aaa").expect("bgm");
        fs::write(project_path.join("人声").join("旁白.mp3"), b"aaaa").expect("voice");

        let library = list_assets(&dir, "工作区A").expect("assets");
        assert!(library.has_shared);
        assert_eq!(library.scanned_projects, 1);
        assert_eq!(library.assets.len(), 5);

        let character = library
            .assets
            .iter()
            .find(|asset| asset.name == "小满")
            .expect("shared character listed");
        assert_eq!(character.category, "角色");
        assert_eq!(character.source, "shared");
        assert!(character.project_name.is_none());
        assert_eq!(character.kind, "folder");
        assert_eq!(character.file_count, 1);
        assert!(character
            .cover_path
            .as_deref()
            .is_some_and(|path| path.ends_with("立绘.png")));

        let scene = library
            .assets
            .iter()
            .find(|asset| asset.name == "屋顶.png")
            .expect("project scene listed");
        assert_eq!(scene.category, "场景");
        assert_eq!(scene.source, "project");
        assert_eq!(scene.project_name.as_deref(), Some("漫剧A"));
        assert_eq!(scene.kind, "file");
        assert_eq!(scene.cover_path.as_deref(), Some(scene.path.as_str()));
        assert!(!scene.is_audio);

        let voice = library
            .assets
            .iter()
            .find(|asset| asset.name == "旁白.mp3")
            .expect("voice listed");
        assert_eq!(voice.category, "人声");
        assert_eq!(voice.dir_name, "人声");
        assert!(voice.is_audio);
        assert!(voice.cover_path.is_none());

        let music = library
            .assets
            .iter()
            .find(|asset| asset.name == "主题曲.mp3")
            .expect("shared music listed");
        assert_eq!(music.category, "音乐");
        assert_eq!(music.source, "shared");
        assert!(music.is_audio);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_voice_directory_is_mapped_to_voice_category() {
        let dir = temp_root("assets-legacy-voice");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "旧漫剧", "blank").expect("project");
        let voice_dir = dir.join("工作区A").join("旧漫剧").join("配音");
        fs::create_dir_all(&voice_dir).expect("legacy voice");
        fs::write(voice_dir.join("台词.mp3"), b"x").expect("line");

        let library = list_assets(&dir, "工作区A").expect("assets");
        let asset = library
            .assets
            .iter()
            .find(|asset| asset.name == "台词.mp3")
            .expect("legacy voice listed");
        assert_eq!(asset.category, "人声");
        assert_eq!(asset.dir_name, "配音");
        assert_eq!(asset.project_name.as_deref(), Some("旧漫剧"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn init_asset_dirs_creates_categories_and_is_hidden_from_projects() {
        let dir = temp_root("assets-init");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        init_asset_dirs(&dir, "工作区A").expect("init");
        let shared = dir.join("工作区A").join(ASSET_ROOT_DIR);
        for name in ["角色", "场景", "音乐", "人声"] {
            assert!(shared.join(name).is_dir(), "{name} missing");
        }
        assert!(!shared.join("配音").exists(), "不应创建旧的配音目录");

        init_asset_dirs(&dir, "工作区A").expect("idempotent");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(content.projects.is_empty(), "资产目录不应作为项目展示");
        let library = list_assets(&dir, "工作区A").expect("assets");
        assert!(library.has_shared);
        assert!(library.assets.is_empty());
        assert_eq!(library.scanned_projects, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn asset_root_name_is_reserved_for_projects() {
        let dir = temp_root("assets-reserved");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error = create_project(&dir, "工作区A", ASSET_ROOT_DIR, "blank")
            .expect_err("reserved name");
        assert_eq!(error.code, "INVALID_NAME");

        create_project(&dir, "工作区A", "项目A", "blank").expect("project");
        let error = rename_project(&dir, "工作区A", "项目A", ASSET_ROOT_DIR)
            .expect_err("reserved name");
        assert_eq!(error.code, "INVALID_NAME");
        assert!(dir.join("工作区A").join("项目A").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn assets_reject_missing_workspace() {
        let dir = temp_root("assets-missing");
        let error = list_assets(&dir, "不存在").expect_err("missing workspace");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let error = init_asset_dirs(&dir, "不存在").expect_err("missing workspace");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_card_prompt_writes_file() {
        let dir = temp_root("save-prompt");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "comic").expect("project");
        let card_path = dir
            .join("工作区A")
            .join("项目A")
            .join(STORYBOARD_DIR)
            .join("01-场景")
            .join("S01-01-镜头");
        fs::create_dir_all(&card_path).expect("card");

        save_card_prompt(&dir, "工作区A", "项目A", "01-场景", "S01-01-镜头", "第一版提示词")
            .expect("save");
        assert_eq!(
            fs::read_to_string(card_path.join(PROMPT_FILE)).expect("prompt"),
            "第一版提示词"
        );

        save_card_prompt(&dir, "工作区A", "项目A", "01-场景", "S01-01-镜头", "")
            .expect("overwrite");
        assert_eq!(
            fs::read_to_string(card_path.join(PROMPT_FILE)).expect("prompt"),
            ""
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_card_prompt_rejects_missing_card() {
        let dir = temp_root("save-prompt-missing");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "comic").expect("project");

        let error = save_card_prompt(&dir, "工作区A", "项目A", "01-场景", "不存在", "x")
            .expect_err("missing card");
        assert_eq!(error.code, "CARD_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_card_prompt_rejects_invalid_name() {
        let dir = temp_root("save-prompt-invalid");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "comic").expect("project");

        let error = save_card_prompt(&dir, "工作区A", "项目A", "../逃逸", "镜头", "x")
            .expect_err("invalid name");
        assert_eq!(error.code, "INVALID_NAME");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_layout_is_detected() {
        let dir = temp_root("legacy");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        for type_name in LEGACY_TYPES {
            fs::create_dir_all(dir.join("工作区A").join(type_name)).expect("type dir");
        }

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(content.has_legacy_layout);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_type_named_project_is_not_legacy() {
        let dir = temp_root("not-legacy");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "小说", "blank").expect("project");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(!content.has_legacy_layout, "单个同名项目不应判定为旧布局");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_lifts_projects_and_removes_empty_types() {
        let dir = temp_root("migrate");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let legacy_project = dir.join("工作区A").join("小说").join("旧项目");
        fs::create_dir_all(&legacy_project).expect("legacy project");
        fs::create_dir_all(dir.join("工作区A").join("漫剧")).expect("empty type");
        fs::create_dir_all(dir.join("工作区A").join("微信公众号")).expect("empty type");

        let content = migrate_legacy_layout(&dir, "工作区A").expect("migrate");
        assert!(dir.join("工作区A").join("旧项目").is_dir());
        assert!(!dir.join("工作区A").join("小说").exists());
        assert!(!dir.join("工作区A").join("漫剧").exists());
        assert!(!content.has_legacy_layout);
        assert_eq!(content.projects.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_keeps_non_empty_type_directory() {
        let dir = temp_root("migrate-keep");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let type_path = dir.join("工作区A").join("小说");
        fs::create_dir_all(type_path.join("项目X")).expect("project");
        fs::write(type_path.join("散落文件.txt"), b"x").expect("loose file");

        let content = migrate_legacy_layout(&dir, "工作区A").expect("migrate");
        assert!(dir.join("工作区A").join("项目X").is_dir());
        assert!(type_path.join("散落文件.txt").is_file());
        assert!(type_path.is_dir(), "含散落文件的类型目录应保留");
        assert!(
            content.projects.iter().any(|project| project.name == "小说"),
            "残留的类型目录会作为项目展示"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_moves_directory() {
        let dir = temp_root("rename");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        fs::create_dir_all(dir.join("工作区A").join("项目A")).expect("project");

        let renamed = rename_workspace(&dir, "工作区A", "工作区B").expect("rename");
        assert_eq!(renamed.name, "工作区B");
        assert!(dir.join("工作区B").join("项目A").is_dir());
        assert!(!dir.join("工作区A").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_rejects_duplicate() {
        let dir = temp_root("rename-dup");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        ensure_workspace(&dir, "工作区B").expect("workspace");

        let error = rename_workspace(&dir, "工作区A", "工作区B").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_moves_directory() {
        let dir = temp_root("rename-project");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "novel").expect("project");
        let workspace_path = dir.join("工作区A");

        let renamed = rename_project(&dir, "工作区A", "项目A", "项目B").expect("rename");
        assert_eq!(renamed.name, "项目B");
        assert!(workspace_path.join("项目B").join("大纲.md").is_file());
        assert!(!workspace_path.join("项目A").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_rejects_duplicate() {
        let dir = temp_root("rename-project-dup");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");
        create_project(&dir, "工作区A", "项目B", "blank").expect("project");

        let error =
            rename_project(&dir, "工作区A", "项目A", "项目B").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        assert!(dir.join("工作区A").join("项目A").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_rejects_missing() {
        let dir = temp_root("rename-project-missing");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error =
            rename_project(&dir, "工作区A", "不存在", "新名字").expect_err("missing");
        assert_eq!(error.code, "PROJECT_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_rejects_missing() {
        let dir = temp_root("rename-missing");
        let error = rename_workspace(&dir, "不存在", "新名字").expect_err("missing");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_workspace_is_rejected() {
        let dir = temp_root("duplicate");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let error = ensure_workspace(&dir, "工作区A").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_workspace_returns_error() {
        let dir = temp_root("missing-workspace");
        let error = workspace_content(&dir, "不存在").expect_err("missing");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_name_is_rejected() {
        let dir = temp_root("invalid-name");
        let error = ensure_workspace(&dir, "a/b").expect_err("invalid");
        assert_eq!(error.code, "INVALID_NAME");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_root_rejects_empty() {
        let error = normalize_root("   ").expect_err("empty root");
        assert_eq!(error.code, "INVALID_PATH");
    }

    #[test]
    fn normalize_root_rejects_relative_path() {
        let error = normalize_root("relative/path").expect_err("relative root");
        assert_eq!(error.code, "INVALID_PATH");
    }

    #[test]
    fn normalize_root_accepts_absolute_path() {
        let dir = temp_root("absolute");
        let root = normalize_root(&dir.to_string_lossy()).expect("absolute root");
        assert!(root.is_absolute());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_documents_become_asset_cards() {
        let dir = temp_root("asset-documents");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let category = dir.join("工作区A").join(ASSET_ROOT_DIR).join("角色");
        let image_dir = category.join(ASSET_IMAGE_DIR);
        fs::create_dir_all(&image_dir).expect("image dir");
        fs::write(
            category.join("人物.md"),
            "# 人物\n\n![立绘](image/人物-01.png)\n\n少年，灰袍，寡言。",
        )
        .expect("doc");
        fs::write(image_dir.join("人物-01.png"), b"img").expect("cover");
        fs::write(image_dir.join("人物-02.png"), b"img").expect("extra");

        let library = list_assets(&dir, "工作区A").expect("assets");
        assert_eq!(library.assets.len(), 1, "image 目录不应单独成卡片");

        let asset = &library.assets[0];
        assert_eq!(asset.name, "人物");
        assert_eq!(asset.kind, "document");
        assert_eq!(asset.category, "角色");
        assert_eq!(asset.source, "shared");
        assert!(asset.project_name.is_none());
        assert_eq!(asset.image_count, 2);
        assert_eq!(asset.file_count, 1);
        assert!(
            asset
                .cover_path
                .as_deref()
                .is_some_and(|path| path.ends_with("人物-01.png")),
            "封面应取文稿内引用的图片"
        );
        assert!(asset.excerpt.contains("少年"));
        assert!(!asset.excerpt.contains('#'), "摘要应去掉 Markdown 标记");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn document_cover_falls_back_to_named_images() {
        let dir = temp_root("asset-cover-fallback");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let category = dir.join("工作区A").join("项目A").join("场景");
        let image_dir = category.join(ASSET_IMAGE_DIR);
        fs::create_dir_all(&image_dir).expect("image dir");
        fs::write(category.join("屋顶.md"), "# 屋顶\n\n雨夜。").expect("doc");
        fs::write(image_dir.join("屋顶-02.png"), b"img").expect("second");
        fs::write(image_dir.join("屋顶-01.png"), b"img").expect("first");
        fs::write(image_dir.join("别处-01.png"), b"img").expect("other");

        let library = list_assets(&dir, "工作区A").expect("assets");
        let asset = &library.assets[0];
        assert_eq!(asset.kind, "document");
        assert_eq!(asset.project_name.as_deref(), Some("项目A"));
        assert!(
            asset
                .cover_path
                .as_deref()
                .is_some_and(|path| path.ends_with("屋顶-01.png")),
            "没有内嵌图片时按命名取首图"
        );
        assert_eq!(asset.image_count, 2, "只统计归属该文稿的图片");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_images_copies_and_renames_with_document_prefix() {
        let dir = temp_root("asset-import-images");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let category = dir.join("工作区A").join(ASSET_ROOT_DIR).join("角色");
        fs::create_dir_all(&category).expect("category");
        let document = category.join("人物.md");
        fs::write(&document, "# 人物\n").expect("doc");

        let source_dir = dir.join("素材");
        fs::create_dir_all(&source_dir).expect("sources");
        let first = source_dir.join("a.png");
        let second = source_dir.join("b.JPG");
        let ignored = source_dir.join("c.txt");
        fs::write(&first, b"one").expect("a");
        fs::write(&second, b"two").expect("b");
        fs::write(&ignored, b"text").expect("c");

        let result = import_asset_images(
            &dir,
            "工作区A",
            &document.to_string_lossy(),
            &[
                first.to_string_lossy().to_string(),
                second.to_string_lossy().to_string(),
                ignored.to_string_lossy().to_string(),
            ],
        )
        .expect("import");

        let image_dir = category.join(ASSET_IMAGE_DIR);
        assert_eq!(result.copied.len(), 2, "非图片文件应被忽略");
        assert!(image_dir.join("人物-01.png").is_file());
        assert!(image_dir.join("人物-02.jpg").is_file());
        assert_eq!(
            result.markdown,
            "![](image/人物-01.png)\n![](image/人物-02.jpg)"
        );
        assert!(first.is_file(), "导入是复制，原文件保留");

        let third = source_dir.join("d.png");
        fs::write(&third, b"three").expect("d");
        let again = import_asset_images(
            &dir,
            "工作区A",
            &document.to_string_lossy(),
            &[third.to_string_lossy().to_string()],
        )
        .expect("import again");
        assert!(again.copied[0].ends_with("人物-03.png"), "续号不应覆盖已有图片");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_images_rejects_folder_target() {
        let dir = temp_root("asset-import-folder");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let category = dir.join("工作区A").join(ASSET_ROOT_DIR).join("角色");
        fs::create_dir_all(category.join("小满")).expect("folder asset");
        let image = dir.join("a.png");
        fs::write(&image, b"one").expect("image");

        let error = import_asset_images(
            &dir,
            "工作区A",
            &category.join("小满").to_string_lossy(),
            &[image.to_string_lossy().to_string()],
        )
        .expect_err("folder rejected");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_document_returns_content_and_rejects_outside_paths() {
        let dir = temp_root("asset-read-document");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let category = dir.join("工作区A").join(ASSET_ROOT_DIR).join("角色");
        fs::create_dir_all(&category).expect("category");
        let document = category.join("人物.md");
        fs::write(&document, "# 人物\n\n少年。").expect("doc");

        let read = read_asset_document(&dir, "工作区A", &document.to_string_lossy())
            .expect("read document");
        assert_eq!(read.name, "人物");
        assert_eq!(read.category, "角色");
        assert_eq!(read.source, "shared");
        assert!(read.base_dir.ends_with("角色"));
        assert!(read.content.contains("少年。"));

        let outside = dir.join("别处.md");
        fs::write(&outside, "x").expect("outside");
        let error = read_asset_document(&dir, "工作区A", &outside.to_string_lossy())
            .expect_err("outside rejected");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn document_helpers_strip_markup() {
        let content =
            "```\n代码块\n```\n# 标题\n\n- **重点**：看 [参考](https://example.com)\n![图](image/a.png)\n正文";
        let excerpt = document_excerpt(content);
        assert!(excerpt.starts_with("标题"));
        assert!(excerpt.contains("重点"));
        assert!(excerpt.contains("参考"));
        assert!(!excerpt.contains("代码块"));
        assert!(!excerpt.contains("!["));

        assert_eq!(
            first_markdown_image("![立绘](image/人物-01.png)").as_deref(),
            Some("image/人物-01.png")
        );
        assert!(first_markdown_image("![远程](https://example.com/a.png)").is_none());
        assert!(first_markdown_image("没有图片").is_none());
    }

    #[test]
    fn display_path_strips_windows_verbatim_prefix() {
        assert_eq!(
            display_path(Path::new(r"\\?\D:\workplace\漫剧\资产\角色")),
            r"D:\workplace\漫剧\资产\角色"
        );
        assert_eq!(
            display_path(Path::new(r"D:\workplace")),
            r"D:\workplace"
        );
    }
}
