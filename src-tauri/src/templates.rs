use crate::error::AppError;
use crate::models::ProjectTemplateDto;
use std::fs;
use std::path::Path;

pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    dirs: &'static [&'static str],
    files: &'static [(&'static str, &'static str)],
}

pub const TEMPLATES: [Template; 4] = [
    Template {
        id: "blank",
        name: "空白",
        description: "只建一个空项目文件夹",
        dirs: &[],
        files: &[],
    },
    Template {
        id: "novel",
        name: "小说模板",
        description: "大纲.md + 正文 / 设定 / 封面",
        dirs: &["正文", "设定", "封面"],
        files: &[("大纲.md", "# 大纲\n")],
    },
    Template {
        id: "comic",
        name: "漫剧模板",
        description: "剧本.md + 分镜 / 角色 / 场景 / 音乐 / 人声 / 字幕 / 成片",
        dirs: &["分镜", "角色", "场景", "音乐", "人声", "字幕", "成片"],
        files: &[("剧本.md", "# 剧本\n")],
    },
    Template {
        id: "wechat",
        name: "微信公众号模板",
        description: "选题.md、发布记录.md + 稿件 / 配图",
        dirs: &["稿件", "配图"],
        files: &[("选题.md", "# 选题\n"), ("发布记录.md", "# 发布记录\n")],
    },
];

pub fn all() -> Vec<ProjectTemplateDto> {
    TEMPLATES
        .iter()
        .map(|template| ProjectTemplateDto {
            id: template.id.to_string(),
            name: template.name.to_string(),
            description: template.description.to_string(),
        })
        .collect()
}

pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}

pub fn apply(template: &Template, project_path: &Path) -> Result<(), AppError> {
    for dir in template.dirs {
        let path = project_path.join(dir);
        fs::create_dir_all(&path)
            .map_err(|err| AppError::new("IO_ERROR", format!("创建模板目录失败：{err}")))?;
    }

    for (name, content) in template.files {
        let path = project_path.join(name);
        fs::write(&path, content)
            .map_err(|err| AppError::new("IO_ERROR", format!("写入模板文件失败：{err}")))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-template-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn catalog_has_four_templates() {
        assert_eq!(all().len(), 4);
        assert!(find("novel").is_some());
        assert!(find("unknown").is_none());
    }

    #[test]
    fn novel_template_creates_dirs_and_outline() {
        let dir = temp_dir("novel");
        let template = find("novel").expect("novel");
        apply(template, &dir).expect("apply");

        for name in ["正文", "设定", "封面"] {
            assert!(dir.join(name).is_dir(), "{name} missing");
        }
        let outline = fs::read_to_string(dir.join("大纲.md")).expect("outline");
        assert!(outline.starts_with("# 大纲"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn comic_template_creates_asset_directories() {
        let dir = temp_dir("comic");
        let template = find("comic").expect("comic");
        apply(template, &dir).expect("apply");

        for name in ["分镜", "角色", "场景", "音乐", "人声", "字幕", "成片"] {
            assert!(dir.join(name).is_dir(), "{name} missing");
        }
        assert!(!dir.join("配音").exists(), "漫剧模板应使用人声目录");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blank_template_creates_nothing() {
        let dir = temp_dir("blank");
        let template = find("blank").expect("blank");
        apply(template, &dir).expect("apply");

        assert_eq!(fs::read_dir(&dir).expect("read dir").count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
