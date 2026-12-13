use crate::error::AppError;
use crate::models::SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub schema_version: u32,
    pub library_root: Option<String>,
    pub last_workspace_name: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            library_root: None,
            last_workspace_name: None,
        }
    }
}

pub fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("config.json"))
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("无法定位配置目录：{err}")))
}

pub fn load_from(path: &Path) -> Result<Option<AppConfig>, AppError> {
    if !path.is_file() {
        return Ok(None);
    }

    let raw = fs::read_to_string(path)
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("读取配置失败：{err}")))?;
    let config: AppConfig = serde_json::from_str(&raw)
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("解析配置失败：{err}")))?;

    if config.schema_version != SCHEMA_VERSION {
        return Err(AppError::new(
            "CONFIG_ERROR",
            format!(
                "配置版本不兼容（当前 v{}，期望 v{SCHEMA_VERSION}），请重新建库",
                config.schema_version
            ),
        ));
    }

    Ok(Some(config))
}

pub fn save_to(path: &Path, config: &AppConfig) -> Result<(), AppError> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::new("CONFIG_ERROR", "配置路径无效"))?;
    fs::create_dir_all(parent)
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("创建配置目录失败：{err}")))?;

    let content = serde_json::to_vec_pretty(config)
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("序列化配置失败：{err}")))?;
    let temp_path = path.with_file_name("config.json.tmp");
    fs::write(&temp_path, content)
        .map_err(|err| AppError::new("CONFIG_ERROR", format!("写入临时配置失败：{err}")))?;

    if let Err(err) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::new(
            "CONFIG_ERROR",
            format!("替换配置文件失败：{err}"),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-config-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn sample_config(root: &str) -> AppConfig {
        AppConfig {
            schema_version: SCHEMA_VERSION,
            library_root: Some(root.to_string()),
            last_workspace_name: Some("工作区A".to_string()),
        }
    }

    #[test]
    fn missing_config_returns_none() {
        let dir = temp_root("missing");
        let path = dir.join("config.json");
        assert!(load_from(&path).expect("load").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_roundtrip_and_overwrite() {
        let dir = temp_root("roundtrip");
        let path = dir.join("nested").join("config.json");
        let config = sample_config("D:\\ControlRadar");

        save_to(&path, &config).expect("save");
        let loaded = load_from(&path).expect("load").expect("config");
        assert_eq!(loaded.library_root.as_deref(), Some("D:\\ControlRadar"));
        assert_eq!(loaded.last_workspace_name.as_deref(), Some("工作区A"));

        let updated = sample_config("E:\\Library");
        save_to(&path, &updated).expect("overwrite");
        let loaded = load_from(&path).expect("load").expect("config");
        assert_eq!(loaded.library_root.as_deref(), Some("E:\\Library"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_config_returns_error() {
        let dir = temp_root("invalid");
        let path = dir.join("config.json");
        fs::write(&path, "{not json").expect("write");
        let error = load_from(&path).expect_err("invalid config");
        assert_eq!(error.code, "CONFIG_ERROR");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_schema_returns_error() {
        let dir = temp_root("old-schema");
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"schemaVersion":1,"libraryRoot":"D:\\ControlRadar","lastZoneId":"drama"}"#,
        )
        .expect("write");
        let error = load_from(&path).expect_err("old schema");
        assert_eq!(error.code, "CONFIG_ERROR");
        let _ = fs::remove_dir_all(&dir);
    }
}
