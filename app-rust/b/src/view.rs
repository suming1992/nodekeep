use crate::settings::Preferences;
pub use crate::markup::{NAV, Route};

pub fn shell() -> String {
    crate::markup::shell()
}

pub fn page(route: Route, prefs: &Preferences, logo: String) -> String {
    crate::markup::page(route, prefs.language, &logo)
}
