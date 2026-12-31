// Shared failure notice for connection, proxy and overview settings saves.
pub const ID: &str = "settings-save";

pub fn message(chinese: bool) -> &'static str {
    if chinese { "设置保存失败" } else { "Settings could not be saved" }
}

// Run a write and call the shared failure notice only when it returns Err.
pub fn save_or_notify(write: impl FnOnce() -> Result<(), ()>, notify: impl FnOnce()) -> bool {
    let failed = write().is_err();
    if failed { notify(); }
    failed
}

// Automatic disconnection keeps failed writes in memory for retry; return the
// pending value and notify on the same failure condition.
pub fn automatic_after_save(
    enabled: bool,
    write: impl FnOnce() -> Result<(), ()>,
    notify: impl FnOnce(),
) -> Option<bool> {
    let failed = write().is_err();
    if failed { notify(); }
    failed.then_some(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wording_matches_existing_save_notice() {
        assert_eq!(ID, "settings-save");
        assert_eq!(message(true), "设置保存失败");
        assert_eq!(message(false), "Settings could not be saved");
        let page = include_str!("log_page.rs");
        assert!(page.contains(message(true)) && page.contains(message(false)));
    }

    #[test]
    fn failed_save_reaches_notice_and_success_does_not() {
        let mut calls = 0;
        assert!(save_or_notify(|| Err(()), || calls += 1));
        assert_eq!(calls, 1);
        assert!(!save_or_notify(|| Ok(()), || calls += 1));
        assert_eq!(calls, 1);
    }

    #[test]
    fn automatic_save_failure_notifies_and_keeps_retry_value() {
        let mut calls = 0;
        assert_eq!(automatic_after_save(false, || Err(()), || calls += 1), Some(false));
        assert_eq!(calls, 1);
        assert_eq!(automatic_after_save(true, || Ok(()), || calls += 1), None);
        assert_eq!(calls, 1);
        assert_eq!(automatic_after_save(true, || Err(()), || calls += 1), Some(true));
        assert_eq!(calls, 2);
    }

    #[test]
    fn settings_pages_use_the_shared_notice_path() {
        for source in [
            include_str!("connection_page.rs"),
            include_str!("proxy_page.rs"),
            include_str!("overview.rs"),
            include_str!("proxies.rs"),
        ] {
            assert!(source.contains("save_or_notify") || source.contains("automatic_after_save"));
            assert!(source.contains("save_failed"));
        }
    }
}
