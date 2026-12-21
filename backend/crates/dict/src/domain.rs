//! nbs-dict 领域层：字典编码、状态与字段合法性纯校验规则（不访问数据库）。

pub const STATUS_ACTIVE: &str = "ACTIVE";
pub const STATUS_DISABLED: &str = "DISABLED";

const ALLOWED_TAG_COLORS: &[&str] = &[
    "default",
    "success",
    "processing",
    "error",
    "warning",
    "blue",
    "cyan",
    "gold",
    "green",
    "orange",
    "purple",
    "red",
];

/// 校验字典编码格式：以小写字母开头，仅允许小写字母、数字和下划线，长度 2~64。
pub fn validate_dict_code(raw: &str) -> Result<String, String> {
    let code = raw.trim();
    if code.len() < 2 || code.len() > 64 {
        return Err("字典编码长度需在 2~64 个字符之间".to_owned());
    }
    let mut chars = code.chars();
    let Some(first) = chars.next() else {
        return Err("字典编码不能为空".to_owned());
    };
    if !first.is_ascii_lowercase() {
        return Err("字典编码须以小写英文字母开头（例如 yes_no）".to_owned());
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err("字典编码仅允许小写字母、数字和下划线".to_owned());
    }
    Ok(code.to_owned())
}

/// 校验状态值，仅允许 `ACTIVE` 或 `DISABLED`。
pub fn validate_status(raw: Option<&str>) -> Result<&'static str, String> {
    match raw
        .unwrap_or(STATUS_ACTIVE)
        .trim()
        .to_ascii_uppercase()
        .as_str()
    {
        STATUS_ACTIVE => Ok(STATUS_ACTIVE),
        STATUS_DISABLED => Ok(STATUS_DISABLED),
        _ => Err("状态仅允许 ACTIVE 或 DISABLED".to_owned()),
    }
}

/// 校验标签色（可选），防止写入非法样式值。
pub fn validate_tag_color(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let lower = trimmed.to_ascii_lowercase();
    if !ALLOWED_TAG_COLORS.contains(&lower.as_str()) {
        return Err(format!("不支持的标签颜色 '{trimmed}'"));
    }
    Ok(Some(lower))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_dict_code_rules() {
        assert_eq!(validate_dict_code("yes_no").unwrap(), "yes_no");
        assert_eq!(validate_dict_code(" status_v2 ").unwrap(), "status_v2");
        assert!(validate_dict_code("").is_err());
        assert!(validate_dict_code("a").is_err());
        assert!(validate_dict_code("YES_NO").is_err());
        assert!(validate_dict_code("1_bad").is_err());
        assert!(validate_dict_code("bad-code").is_err());
    }

    #[test]
    fn validates_status_and_tag_color() {
        assert_eq!(validate_status(None).unwrap(), "ACTIVE");
        assert_eq!(validate_status(Some("disabled")).unwrap(), "DISABLED");
        assert!(validate_status(Some("DELETED")).is_err());

        assert_eq!(validate_tag_color(None).unwrap(), None);
        assert_eq!(validate_tag_color(Some("  ")).unwrap(), None);
        assert_eq!(
            validate_tag_color(Some("Success")).unwrap(),
            Some("success".to_owned())
        );
        assert!(validate_tag_color(Some("red;color:blue")).is_err());
    }
}
