// Static HTML for the page shell and route pages. Except for placeholder comments,
// the structure and attribute order match the DOM previously built by Leptos's CSR renderer.
use crate::icons;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Chinese,
}

impl Language {
    pub fn text(self, english: &'static str, chinese: &'static str) -> &'static str {
        match self { Self::English => english, Self::Chinese => chinese }
    }

    pub fn code(self) -> &'static str { self.text("en-US", "zh-CN") }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route { Proxies, Overview, Connections, Logs, Settings, Setup }

impl Route {
    pub const ALL: [Self; 6] = [Self::Proxies, Self::Overview, Self::Connections, Self::Logs, Self::Settings, Self::Setup];

    pub fn path(self) -> &'static str {
        match self {
            Self::Proxies => "/proxies", Self::Overview => "/overview", Self::Connections => "/connections",
            Self::Logs => "/logs", Self::Settings => "/settings", Self::Setup => "/setup",
        }
    }

    pub fn title(self, language: Language) -> &'static str {
        match self {
            Self::Proxies => language.text("Proxies", "代理"),
            Self::Overview => language.text("Overview", "概览"),
            Self::Connections => language.text("Connections", "连接"),
            Self::Logs => language.text("Logs", "日志"),
            Self::Settings => language.text("Settings", "设置"),
            Self::Setup => language.text("Connect", "连接设置"),
        }
    }
}

pub const NAV: [(Route, &str); 5] = [
    (Route::Overview, icons::SQUARES2_X2),
    (Route::Proxies, icons::GLOBE_ALT),
    (Route::Connections, icons::ARROWS_RIGHT_LEFT),
    (Route::Logs, icons::DOCUMENT_TEXT),
    (Route::Settings, icons::COG6_TOOTH),
];

fn icon(svg: &str) -> String {
    svg.replace("/>", "></path>")
}

fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn shell() -> String {
    let mut nav = String::new();
    for (route, svg) in NAV {
        nav.push_str(&format!(
            r##"<a href="#{}"><i>{}</i><span>{}</span></a>"##,
            route.path(), icon(svg), route.title(Language::English)
        ));
    }
    format!(
        r#"<aside id="rail" data-control-host=""><nav id="primary-nav" aria-label="NodeKeep"><div id="nav-slider" aria-hidden="true"></div>{nav}</nav><div id="ov-side"></div><div id="rail-actions"><div id="ov-stats"></div><div id="ov-foot"></div><button id="backend-toggle"><i>{}</i><span class="phase-dot"></span><span id="backend-name"></span><i>{}</i></button><button id="sidebar-toggle" data-action="sidebar" aria-controls="primary-nav"><i>{}</i><i>{}</i></button></div></aside><dialog class="ui-dialog be-card" id="be-manager"></dialog><dialog class="ui-dialog be-card" id="be-failure" tabindex="-1" closedby="none"></dialog><div id="workspace"><div id="notices"><div id="connection-status" role="status"></div><div id="storage-warning" hidden="" role="alert"><span id="storage-text"></span><button type="button" data-action="recover-storage" id="storage-recover"></button></div><div id="skip-notice" hidden="" role="status"><span><span id="skip-text"></span> <span id="skip-count"></span></span><button type="button" data-action="dismiss-skip" id="skip-dismiss"></button></div><p id="feedback" role="status"></p><div id="log-warning" hidden=""><span role="alert" id="log-error"></span><button type="button" data-action="retry-logs" id="retry-logs"></button></div></div><main id="page"></main></div><div id="backend-menu"></div>"#,
        icon(icons::SERVER), icon(icons::CHEVRON_UP_DOWN),
        icon(icons::ARROW_RIGHT_CIRCLE), icon(icons::ARROW_LEFT_CIRCLE)
    )
}

pub fn page(route: Route, language: Language, logo: &str) -> String {
    let logo = escape_attr(logo);
    let body = match route {
        Route::Proxies => r#"<div id="proxies" data-control-host=""></div>"#.to_owned(),
        Route::Overview => r#"<div id="overview" data-control-host=""></div>"#.to_owned(),
        Route::Connections => r#"<section id="connections"></section>"#.to_owned(),
        Route::Logs => r#"<section id="logs"></section>"#.to_owned(),
        Route::Settings => r#"<div id="settings" data-control-host=""></div>"#.to_owned(),
        Route::Setup => format!(
            r#"<div class="be-card" id="be-start" data-control-host=""><header><img src="{logo}" alt="" width="40" height="40"><div>NodeKeep<small>sing-box Dashboard</small></div><button id="setup-config" data-open-dialog="st-config">{}</button></header><div id="be-setup"></div></div><div id="settings" data-setup="" data-control-host=""></div>"#,
            language.text("Dashboard settings", "面板配置")
        ),
    };
    let brand = if route == Route::Setup {
        format!(r#"<img class="brand-icon" src="{logo}" alt="" width="40" height="40">"#)
    } else {
        String::new()
    };
    format!("<h1>{brand}{}</h1>{body}", escape_text(route.title(language)))
}


#[cfg(test)]
mod tests {
    use super::*;

    const LOGO: &str = "./assets/ca984b1ea38f78b4e121/icons/icon.svg";

    const EXPECTED_SHELL: &str = r###"<aside id="rail" data-control-host=""><nav id="primary-nav" aria-label="NodeKeep"><div id="nav-slider" aria-hidden="true"></div><a href="#/overview"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M3.75 6A2.25 2.25 0 0 1 6 3.75h2.25A2.25 2.25 0 0 1 10.5 6v2.25a2.25 2.25 0 0 1-2.25 2.25H6a2.25 2.25 0 0 1-2.25-2.25V6ZM3.75 15.75A2.25 2.25 0 0 1 6 13.5h2.25a2.25 2.25 0 0 1 2.25 2.25V18a2.25 2.25 0 0 1-2.25 2.25H6A2.25 2.25 0 0 1 3.75 18v-2.25ZM13.5 6a2.25 2.25 0 0 1 2.25-2.25H18A2.25 2.25 0 0 1 20.25 6v2.25A2.25 2.25 0 0 1 18 10.5h-2.25a2.25 2.25 0 0 1-2.25-2.25V6ZM13.5 15.75a2.25 2.25 0 0 1 2.25-2.25H18a2.25 2.25 0 0 1 2.25 2.25V18A2.25 2.25 0 0 1 18 20.25h-2.25A2.25 2.25 0 0 1 13.5 18v-2.25Z"></path></svg></i><span>Overview</span></a><a href="#/proxies"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M12 21a9.004 9.004 0 0 0 8.716-6.747M12 21a9.004 9.004 0 0 1-8.716-6.747M12 21c2.485 0 4.5-4.03 4.5-9S14.485 3 12 3m0 18c-2.485 0-4.5-4.03-4.5-9S9.515 3 12 3m0 0a8.997 8.997 0 0 1 7.843 4.582M12 3a8.997 8.997 0 0 0-7.843 4.582m15.686 0A11.953 11.953 0 0 1 12 10.5c-2.998 0-5.74-1.1-7.843-2.918m15.686 0A8.959 8.959 0 0 1 21 12c0 .778-.099 1.533-.284 2.253m0 0A17.919 17.919 0 0 1 12 16.5c-3.162 0-6.133-.815-8.716-2.247m0 0A9.015 9.015 0 0 1 3 12c0-1.605.42-3.113 1.157-4.418"></path></svg></i><span>Proxies</span></a><a href="#/connections"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 21 3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5"></path></svg></i><span>Connections</span></a><a href="#/logs"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M19.5 14.25v-2.625a3.375 3.375 0 0 0-3.375-3.375h-1.5A1.125 1.125 0 0 1 13.5 7.125v-1.5a3.375 3.375 0 0 0-3.375-3.375H8.25m0 12.75h7.5m-7.5 3H12M10.5 2.25H5.625c-.621 0-1.125.504-1.125 1.125v17.25c0 .621.504 1.125 1.125 1.125h12.75c.621 0 1.125-.504 1.125-1.125V11.25a9 9 0 0 0-9-9Z"></path></svg></i><span>Logs</span></a><a href="#/settings"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M9.594 3.94c.09-.542.56-.94 1.11-.94h2.593c.55 0 1.02.398 1.11.94l.213 1.281c.063.374.313.686.645.87.074.04.147.083.22.127.325.196.72.257 1.075.124l1.217-.456a1.125 1.125 0 0 1 1.37.49l1.296 2.247a1.125 1.125 0 0 1-.26 1.431l-1.003.827c-.293.241-.438.613-.43.992a7.723 7.723 0 0 1 0 .255c-.008.378.137.75.43.991l1.004.827c.424.35.534.955.26 1.43l-1.298 2.247a1.125 1.125 0 0 1-1.369.491l-1.217-.456c-.355-.133-.75-.072-1.076.124a6.47 6.47 0 0 1-.22.128c-.331.183-.581.495-.644.869l-.213 1.281c-.09.543-.56.94-1.11.94h-2.594c-.55 0-1.019-.398-1.11-.94l-.213-1.281c-.062-.374-.312-.686-.644-.87a6.52 6.52 0 0 1-.22-.127c-.325-.196-.72-.257-1.076-.124l-1.217.456a1.125 1.125 0 0 1-1.369-.49l-1.297-2.247a1.125 1.125 0 0 1 .26-1.431l1.004-.827c.292-.24.437-.613.43-.991a6.932 6.932 0 0 1 0-.255c.007-.38-.138-.751-.43-.992l-1.004-.827a1.125 1.125 0 0 1-.26-1.43l1.297-2.247a1.125 1.125 0 0 1 1.37-.491l1.216.456c.356.133.751.072 1.076-.124.072-.044.146-.086.22-.128.332-.183.582-.495.644-.869l.214-1.28Z"></path><path d="M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z"></path></svg></i><span>Settings</span></a></nav><div id="ov-side"></div><div id="rail-actions"><div id="ov-stats"></div><div id="ov-foot"></div><button id="backend-toggle"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M21.75 17.25v-.228a4.5 4.5 0 0 0-.12-1.03l-2.268-9.64a3.375 3.375 0 0 0-3.285-2.602H7.923a3.375 3.375 0 0 0-3.285 2.602l-2.268 9.64a4.5 4.5 0 0 0-.12 1.03v.228m19.5 0a3 3 0 0 1-3 3H5.25a3 3 0 0 1-3-3m19.5 0a3 3 0 0 0-3-3H5.25a3 3 0 0 0-3 3m16.5 0h.008v.008h-.008v-.008Zm-3 0h.008v.008h-.008v-.008Z"></path></svg></i><span class="phase-dot"></span><span id="backend-name"></span><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M8.25 15 12 18.75 15.75 15m-7.5-6L12 5.25 15.75 9"></path></svg></i></button><button id="sidebar-toggle" data-action="sidebar" aria-controls="primary-nav"><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="m12.75 15 3-3m0 0-3-3m3 3h-7.5M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z"></path></svg></i><i><svg aria-hidden="true" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="m11.25 9-3 3m0 0 3 3m-3-3h7.5M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z"></path></svg></i></button></div></aside><dialog class="ui-dialog be-card" id="be-manager"></dialog><dialog class="ui-dialog be-card" id="be-failure" tabindex="-1" closedby="none"></dialog><div id="workspace"><div id="notices"><div id="connection-status" role="status"></div><div id="storage-warning" hidden="" role="alert"><span id="storage-text"></span><button type="button" data-action="recover-storage" id="storage-recover"></button></div><div id="skip-notice" hidden="" role="status"><span><span id="skip-text"></span> <span id="skip-count"></span></span><button type="button" data-action="dismiss-skip" id="skip-dismiss"></button></div><p id="feedback" role="status"></p><div id="log-warning" hidden=""><span role="alert" id="log-error"></span><button type="button" data-action="retry-logs" id="retry-logs"></button></div></div><main id="page"></main></div><div id="backend-menu"></div>"###;
    const EXPECTED_PROXIES_EN: &str = r###"<h1>Proxies</h1><div id="proxies" data-control-host=""></div>"###;
    const EXPECTED_OVERVIEW_EN: &str = r###"<h1>Overview</h1><div id="overview" data-control-host=""></div>"###;
    const EXPECTED_CONNECTIONS_EN: &str = r###"<h1>Connections</h1><section id="connections"></section>"###;
    const EXPECTED_LOGS_EN: &str = r###"<h1>Logs</h1><section id="logs"></section>"###;
    const EXPECTED_SETTINGS_EN: &str = r###"<h1>Settings</h1><div id="settings" data-control-host=""></div>"###;
    const EXPECTED_SETUP_EN: &str = r###"<h1><img class="brand-icon" src="./assets/ca984b1ea38f78b4e121/icons/icon.svg" alt="" width="40" height="40">Connect</h1><div class="be-card" id="be-start" data-control-host=""><header><img src="./assets/ca984b1ea38f78b4e121/icons/icon.svg" alt="" width="40" height="40"><div>NodeKeep<small>sing-box Dashboard</small></div><button id="setup-config" data-open-dialog="st-config">Dashboard settings</button></header><div id="be-setup"></div></div><div id="settings" data-setup="" data-control-host=""></div>"###;
    const EXPECTED_SETUP_ZH: &str = r###"<h1><img class="brand-icon" src="./assets/ca984b1ea38f78b4e121/icons/icon.svg" alt="" width="40" height="40">连接设置</h1><div class="be-card" id="be-start" data-control-host=""><header><img src="./assets/ca984b1ea38f78b4e121/icons/icon.svg" alt="" width="40" height="40"><div>NodeKeep<small>sing-box Dashboard</small></div><button id="setup-config" data-open-dialog="st-config">面板配置</button></header><div id="be-setup"></div></div><div id="settings" data-setup="" data-control-host=""></div>"###;

    #[test]
    fn shell_matches_baseline_structure_except_placeholder_comments() {
        assert_eq!(shell(), EXPECTED_SHELL);
    }

    #[test]
    fn pages_match_baseline_structure_except_placeholder_comments() {
        assert_eq!(page(Route::Proxies, Language::English, LOGO), EXPECTED_PROXIES_EN);
        assert_eq!(page(Route::Overview, Language::English, LOGO), EXPECTED_OVERVIEW_EN);
        assert_eq!(page(Route::Connections, Language::English, LOGO), EXPECTED_CONNECTIONS_EN);
        assert_eq!(page(Route::Logs, Language::English, LOGO), EXPECTED_LOGS_EN);
        assert_eq!(page(Route::Settings, Language::English, LOGO), EXPECTED_SETTINGS_EN);
        assert_eq!(page(Route::Setup, Language::English, LOGO), EXPECTED_SETUP_EN);
        assert_eq!(page(Route::Setup, Language::Chinese, LOGO), EXPECTED_SETUP_ZH);
    }

    #[test]
    fn chinese_route_titles_are_unchanged() {
        let titles = [
            (Route::Proxies, "代理"),
            (Route::Overview, "概览"),
            (Route::Connections, "连接"),
            (Route::Logs, "日志"),
            (Route::Settings, "设置"),
            (Route::Setup, "连接设置"),
        ];
        for (route, title) in titles {
            assert_eq!(route.title(Language::Chinese), title);
        }
    }

    #[test]
    fn route_order_and_language_codes_are_unchanged() {
        assert_eq!(Route::ALL.map(Route::path), ["/proxies", "/overview", "/connections", "/logs", "/settings", "/setup"]);
        assert_eq!(Language::English.code(), "en-US");
        assert_eq!(Language::Chinese.code(), "zh-CN");
    }

    #[test]
    fn logo_attribute_is_escaped() {
        let html = page(Route::Setup, Language::English, "a\"b&c");
        assert!(html.contains("src=\"a&quot;b&amp;c\""));
        assert!(!html.contains("src=\"a\"b&c\""));
    }
}
