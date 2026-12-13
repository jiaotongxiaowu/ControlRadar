use crate::error::AppError;

const ILLEGAL_CHARS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn validate_folder_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();

    if name.is_empty() {
        return Err(AppError::new("INVALID_NAME", "名称不能为空"));
    }
    if name.chars().count() > 60 {
        return Err(AppError::new("INVALID_NAME", "名称不能超过 60 个字符"));
    }
    if name == "." || name == ".." {
        return Err(AppError::new("INVALID_NAME", "名称无效"));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(AppError::new("INVALID_NAME", "名称不能以点或空格结尾"));
    }
    if name
        .chars()
        .any(|ch| ILLEGAL_CHARS.contains(&ch) || ch.is_control())
    {
        return Err(AppError::new(
            "INVALID_NAME",
            "名称不能包含 \\ / : * ? \" < > | 或控制字符",
        ));
    }

    let upper = name.to_ascii_uppercase();
    if RESERVED_NAMES.contains(&upper.as_str()) {
        return Err(AppError::new("INVALID_NAME", "名称是 Windows 保留名"));
    }

    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_chinese_name() {
        assert_eq!(
            validate_folder_name("  我的工作区  ").expect("valid"),
            "我的工作区"
        );
    }

    #[test]
    fn rejects_empty_name() {
        assert_eq!(
            validate_folder_name("   ").expect_err("empty").code,
            "INVALID_NAME"
        );
    }

    #[test]
    fn rejects_illegal_characters() {
        for name in ["a/b", "a\\b", "a:b", "a*b", "a?b", "a|b"] {
            assert_eq!(
                validate_folder_name(name).expect_err(name).code,
                "INVALID_NAME"
            );
        }
    }

    #[test]
    fn rejects_reserved_names() {
        for name in ["CON", "con", "NUL", "COM1", "LPT9"] {
            assert_eq!(
                validate_folder_name(name).expect_err(name).code,
                "INVALID_NAME"
            );
        }
    }

    #[test]
    fn trims_trailing_space_and_rejects_trailing_dot() {
        assert_eq!(
            validate_folder_name("项目 ").expect("trim trailing space"),
            "项目"
        );
        assert_eq!(
            validate_folder_name("项目.").expect_err("dot").code,
            "INVALID_NAME"
        );
    }

    #[test]
    fn rejects_too_long_name() {
        let name = "项".repeat(61);
        assert_eq!(
            validate_folder_name(&name).expect_err("long").code,
            "INVALID_NAME"
        );
    }
}
