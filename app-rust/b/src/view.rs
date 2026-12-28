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
                <div id="backend-menu">
                    <div><span class="phase-dot"></span><span id="current-backend"></span></div>
                    <a href="#/setup"><i inner_html=icons::COG6_TOOTH></i><span id="manage-label"></span></a>
                </div>
                <button id="sidebar-toggle" data-action="sidebar" aria-controls="primary-nav">
                    <i inner_html=icons::ARROW_RIGHT_CIRCLE></i><i inner_html=icons::ARROW_LEFT_CIRCLE></i>
                </button>
            </div>
        </aside>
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
    }
}

pub fn page(route: Route, prefs: &Preferences, logo: String, vue_path: String) -> impl IntoView + use<> {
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
        Route::Settings => {
            let theme = prefs.theme.value();
            view! {
                <div class="settings">
                    <label>{lang.text("Language", "语言")}
                        <select id="language" prop:value=lang.code()>
                            <option value="en-US" selected=lang.code()=="en-US">"English"</option>
                            <option value="zh-CN" selected=lang.code()=="zh-CN">"简体中文"</option>
                        </select>
                    </label>
                    <label>{lang.text("Theme", "主题")}
                        <select id="theme" prop:value=theme>
                            <option value="system" selected=theme=="system">{lang.text("System", "跟随系统")}</option>
                            <option value="light" selected=theme=="light">{lang.text("Light", "浅色")}</option>
                            <option value="dark" selected=theme=="dark">{lang.text("Dark", "深色")}</option>
                        </select>
                    </label>
                    <button type="button" data-action="import">{lang.text("Import Vue settings", "导入 Vue 设置")}</button>
                    <button data-action="export-settings">{lang.text("Export settings","导出设置")}</button>
                    <label>{lang.text("Import file","导入文件")}<input type="file" id="settings-file" accept=".json,application/json"/></label>
                    <label>{lang.text("Settings URL","设置网址")}<input id="import-settings-url"/></label>
                    <button data-action="import-url">{lang.text("Import URL","网址导入")}</button>
                    <label><input id="auto-import-settings" type="checkbox"/>{lang.text("Automatic import","自动导入")}</label>
                    <label><input id="skip-confirm" type="checkbox"/>{lang.text("Skip ordinary confirmations","普通变更不再询问")}</label>
                    <label><input id="css-enabled" type="checkbox"/>{lang.text("Enable saved CSS manually (external requests possible)","手动启用已保存 CSS（可能请求外链）")}</label>
                    <button data-action="save-import">{lang.text("Save options","保存选项")}</button>
                    <button data-action="reset-settings">{lang.text("Reset settings","重置设置")}</button>
                    <button id="split-overview" data-action="split">{lang.text("Separate overview page", "拆分概览页")}</button>
                    <a id="overview-link" href="#/overview">{Route::Overview.title(lang)}</a>
                    <button type="button" id="session-action" data-action="session"></button>
                    <a id="setup-link" href="#/setup">{lang.text("Connection settings", "连接设置")}</a>
                    <a id="vue-nav" href=vue_path>{lang.text("Return to Vue", "返回 Vue 版")}</a>
                </div>
            }.into_any()
        }
        Route::Setup => {
            view! {
                <form id="backend-form" autocomplete="off">
                    <label>{lang.text("Backend", "后端")}
                        <select id="backend-selector"></select>
                    </label>
                    <label>{lang.text("sing-box URL", "sing-box 地址")}
                        <input id="endpoint" type="url" required placeholder="http://127.0.0.1:9090" />
                    </label>
                    <label>{lang.text("Token", "令牌")}
                        <input id="token" type="password" autocomplete="new-password" />
                    </label>
                    <button type="submit">{lang.text("Save and connect", "保存并连接")}</button>
                    <button id="clear-password" type="button" data-action="clear-password" hidden>{lang.text("Clear saved token", "清空已保存的令牌")}</button>
                    <button id="delete-backend" type="button" data-action="delete-backend" hidden>{lang.text("Delete backend", "删除后端")}</button>
                </form>
                <button type="button" data-action="import">{lang.text("Import Vue settings", "导入 Vue 设置")}</button>
            }.into_any()
        }
    };
    let brand = matches!(route, Route::Setup | Route::Settings).then(|| view! {
        <img class="brand-icon" src=logo alt="" width="40" height="40" />
    });
    view! { <h1>{brand}{route.title(lang)}</h1>{body} }
}
