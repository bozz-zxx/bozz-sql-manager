pub const SUCCESS: &str = "success";
pub const FAILED: &str = "failed";
pub const NOT_EXECUTED: &str = "not_executed";
pub const CONTENT_CHANGED: &str = "content_changed";
pub const NO_CONNECTION: &str = "no_connection";
pub const PACKED: &str = "packed";
pub const NOT_PACKED: &str = "not_packed";

pub fn derive_execution_status(
    has_connection: bool,
    current_hash: &str,
    last_status: Option<&str>,
    last_hash: Option<&str>,
) -> String {
    if !has_connection {
        return NO_CONNECTION.to_string();
    }
    match (last_status, last_hash) {
        (Some(SUCCESS), Some(hash)) if hash == current_hash => SUCCESS.to_string(),
        (Some(FAILED), Some(hash)) if hash == current_hash => FAILED.to_string(),
        (Some(_), Some(_)) => CONTENT_CHANGED.to_string(),
        _ => NOT_EXECUTED.to_string(),
    }
}

pub fn derive_package_status(package_count: i64) -> String {
    if package_count > 0 {
        PACKED.to_string()
    } else {
        NOT_PACKED.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execution_status_follows_latest_matching_hash() {
        assert_eq!(
            derive_execution_status(true, "a", None, None),
            NOT_EXECUTED
        );
        assert_eq!(
            derive_execution_status(true, "a", Some(SUCCESS), Some("a")),
            SUCCESS
        );
        assert_eq!(
            derive_execution_status(true, "b", Some(SUCCESS), Some("a")),
            CONTENT_CHANGED
        );
        assert_eq!(
            derive_execution_status(true, "b", Some(FAILED), Some("b")),
            FAILED
        );
        assert_eq!(
            derive_execution_status(false, "a", Some(SUCCESS), Some("a")),
            NO_CONNECTION
        );
    }
}
