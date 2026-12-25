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

#[component]
pub fn Shell(vue_path: String) -> impl IntoView {
    view! {
        <header>
            <strong>"NodeKeep"</strong>
            <span id="connection-status" role="status"></span>
            <button type="button" id="session-action" data-action="session"></button>
        </header>
        <nav aria-label="NodeKeep">
            {Route::ALL.into_iter().map(|route| view! {
                <a href=format!("#{}", route.path())>{route.title(Language::English)}</a>
            }).collect_view()}
            <a id="vue-nav" href=vue_path>"Vue"</a>
        </nav>
        <p id="feedback" role="status"></p>
        <div id="log-warning" hidden>
            <span role="alert" id="log-error"></span>
            <button type="button" data-action="retry-logs" id="retry-logs"></button>
        </div>
        <main id="page"></main>
    }
}

pub fn page(route: Route, prefs: &Preferences, logo: String) -> impl IntoView + use<> {
    let lang = prefs.language;
    let body = match route {
        Route::Proxies => view! { <ul id="groups"></ul> }.into_any(),
        Route::Overview => view! {
            <div class="chart-legend"><span>{lang.text("↑ Upload", "↑ 上传")}</span>
                <span>{lang.text("↓ Download", "↓ 下载")}</span></div>
            <canvas aria-label=lang.text("Upload and download over the latest samples", "最近的上传与下载流量")></canvas>
            <output id="traffic-reading"></output>
        }.into_any(),
        Route::Connections => view! {
            <p id="connection-count"></p>
            <div class="scroll"><table>
                <thead><tr><th scope="col">{lang.text("Destination", "目标")}</th>
                    <th scope="col">{lang.text("Uploaded (B)", "已上传（B）")}</th>
                    <th scope="col">{lang.text("Downloaded (B)", "已下载（B）")}</th></tr></thead>
                <tbody id="connections"></tbody>
            </table></div>
        }.into_any(),
        Route::Logs => view! { <p id="log-count"></p><ol id="log-rows"></ol> }.into_any(),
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
                    <a href="#/setup">{lang.text("Edit sing-box connection", "编辑 sing-box 连接")}</a>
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
