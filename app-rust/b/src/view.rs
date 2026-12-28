use crate::settings::{Language, Preferences};
use leptos::prelude::*;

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

use crate::icons;

pub const NAV: [(Route, &str); 5] = [
    (Route::Overview, icons::SQUARES2_X2),
    (Route::Proxies, icons::GLOBE_ALT),
    (Route::Connections, icons::ARROWS_RIGHT_LEFT),
    (Route::Logs, icons::DOCUMENT_TEXT),
    (Route::Settings, icons::COG6_TOOTH),
];

pub fn shell() -> impl IntoView {
    view! {
        <aside id="rail">
            <nav id="primary-nav" aria-label="NodeKeep">
                <div id="nav-slider" aria-hidden="true"></div>
                {NAV.into_iter().map(|(route, icon)| view! {
                    <a href=format!("#{}", route.path())>
                        <i inner_html=icon></i><span>{route.title(Language::English)}</span>
                    </a>
                }).collect_view()}
            </nav>
            <div id="rail-actions">
                <button id="backend-toggle">
                    <i inner_html=icons::SERVER></i><span class="phase-dot"></span>
                    <span id="backend-name"></span><i inner_html=icons::CHEVRON_UP_DOWN></i>
                </button>
                <button id="sidebar-toggle" data-action="sidebar" aria-controls="primary-nav">
                    <i inner_html=icons::ARROW_RIGHT_CIRCLE></i><i inner_html=icons::ARROW_LEFT_CIRCLE></i>
                </button>
            </div>
        </aside>
        <dialog id="be-manager" class="ui-dialog be-card"></dialog>
        <dialog id="be-failure" closedby="none" class="ui-dialog be-card"></dialog>
        <div id="workspace">
            <div id="notices">
                <div id="connection-status" role="status"></div>
                <div id="storage-warning" hidden>"设置存储异常，自动断开已禁用。请先备份、允许存储或释放空间，快照损坏时从旧设置恢复，可能带回已删后端或旧密码，无旧值则用默认值。 Storage error. Restoring older settings may bring back deleted backends or old passwords. Missing values use defaults."
                    <button data-action="recover-storage">"恢复并保存 / Restore"</button></div>
                <div id="skip-notice" hidden role="status"><span id="skip-count"></span><button data-action="dismiss-skip">"关闭 / Close"</button></div>
                <p id="feedback" role="status"></p>
                <div id="log-warning" hidden>
                    <span role="alert" id="log-error"></span>
                    <button type="button" data-action="retry-logs" id="retry-logs"></button>
                </div>
            </div>
            <main id="page"></main>
        </div>
        <div id="backend-menu"></div>
    }
}

pub fn page(route: Route, prefs: &Preferences, logo: String) -> impl IntoView + use<> {
    let lang = prefs.language;
    let body = match route {
        Route::Proxies => view! { <div id="proxies" data-control-host=""></div> }.into_any(),
        Route::Overview => view! {
            <div class="chart-legend"><span>{lang.text("Upload", "上传")}</span>
                <span>{lang.text("Download", "下载")}</span></div>
            <canvas aria-label=lang.text("Upload and download over the latest samples", "最近的上传与下载流量")></canvas>
            <output id="traffic-reading"></output>
        }.into_any(),
        Route::Connections => view! { <section id="connections"></section> }.into_any(),
        Route::Logs => view! { <section id="logs"></section> }.into_any(),
        Route::Settings => view! { <div id="settings" data-control-host=""></div> }.into_any(),
        Route::Setup => {
            view! {
                <div class="be-card" id="be-start" data-control-host="">
                    <header><img src=logo.clone() alt="" width="40" height="40"/><div>"NodeKeep"<small>"sing-box Dashboard"</small></div><button id="setup-config" data-open-dialog="st-config">{lang.text("Dashboard settings","面板配置")}</button></header>
                    <div id="be-setup"></div>
                    <button data-action="import" hidden>{lang.text("Import Vue settings", "导入 Vue 设置")}</button>
                </div>
                <div id="settings" data-setup="" data-control-host=""></div>
            }.into_any()
        }
    };
    let brand = matches!(route, Route::Setup).then(|| view! {
        <img class="brand-icon" src=logo alt="" width="40" height="40" />
    });
    view! { <h1>{brand}{route.title(lang)}</h1>{body} }
}
