// Shared failure notice for connection, proxy and overview settings saves.
pub const ID: &str = "settings-save";

pub fn message(chinese: bool) -> &'static str {
    if chinese { "设置保存失败" } else { "Settings could not be saved" }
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
}
