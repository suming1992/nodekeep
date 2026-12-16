# NodeKeep

<p align="center">
  <img src="./public/pwa-512x512.png" alt="NodeKeep Logo" width="112" height="112">
</p>

<p align="center"><strong>多内核代理面板 · Mihomo / sing-box</strong></p>

NodeKeep 是一个面向 **Mihomo** 与 **sing-box** 的现代代理面板（Web UI），提供代理组、规则、连接、日志与设置管理等常用能力，支持自托管静态部署。它是 zashboard 的重命名延续分支，源自 Zephyruso 的 zashboard（MIT）；产品名称统一为 NodeKeep，原有中文及其他语言界面翻译、存储键、导入导出与旧版兼容路径均保留。

- **Mihomo**：通过 Clash API 接入。
- **sing-box**：支持 sing-box 的 **Clash API** 与 **原生 gRPC-Web API**（sing-box 1.14+，`daemon.StartedService`）。
- 界面还提供 `dae` 后端类型；本项目只发布 GitHub Releases 静态包，**不提供在线托管站点、GitHub Pages 或容器镜像**。

## 界面预览

<p align="center">
  <img src="./readme/pc.png" alt="NodeKeep 桌面端界面预览" width="780">
  <img src="./readme/mobile.png" alt="NodeKeep 移动端界面预览" width="220">
</p>

> 以上截图沿用仓库既有素材 `readme/pc.png`、`readme/mobile.png`（未新增截图文件）；界面细节与图标以当前稳定版实际显示为准。

## 下载与校验（稳定版）

- 最新稳定版：**[GitHub Releases / Latest](https://github.com/suming1992/nodekeep/releases/latest)**
- 当前稳定版 **v3.32.0**：[Release 页面](https://github.com/suming1992/nodekeep/releases/tag/v3.32.0)
- 资产直链：[dist.zip](https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip) · [dist.zip.sha256](https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip.sha256) · [dist-build-info.txt](https://github.com/suming1992/nodekeep/releases/latest/download/dist-build-info.txt)

**当前稳定版 v3.32.0 校验值**（后续新版以对应 Release 的 `dist.zip.sha256` 与 `dist-build-info.txt` 为准）：

| 文件 | 大小 | SHA-256 |
| --- | ---: | --- |
| `dist.zip` | 9,847,417 字节 | `c7dd8df232f39b6eed30b17a44e8271bc2b2ecf81c5fa790c22ab5a919551e85` |
| `dist.zip.sha256` | 75 字节 | `3cb595a8957342b7da32a76092edd787699be2b273099dd0f9263d2fb3874575` |
| `dist-build-info.txt` | 673 字节 | `3bc5411d41da8dd6e0a51b81541ebfd41ee92c89985710dd411da7bdd6da4677` |

校验步骤：

```powershell
# PowerShell
Get-FileHash .\dist.zip -Algorithm SHA256
Get-Content .\dist.zip.sha256
Get-Content .\dist-build-info.txt
```

```bash
# Linux / macOS
sha256sum dist.zip
cat dist.zip.sha256
cat dist-build-info.txt
```

- `dist.zip.sha256` 应为唯一一行 `<64 位小写 SHA-256>  dist.zip`，并与 `dist.zip` 实际哈希一致。
- `dist-build-info.txt` 与该版本包绑定：核对 `package_name=nodekeep`、`version`、`checkout_head`/`short_sha`、`dist_file_count`、`license_sha256`、`third_party_notices_sha256`、`dist_manifest_sha256`、`dist_zip_sha256`、`distributable=true` 等字段；当前 v3.32.0 为 324 文件、`checkout_head=1f1c7057bbbfd67cf32c668e0ccba66d0c6f0cf8`、`distributable=true`。
- 解压后运行/部署 `dist/` 目录，并核对包内 `dist/LICENSE` 与 `dist/THIRD_PARTY_NOTICES.md`。

## 部署与打开

1. 下载并校验 `dist.zip` 后解压，得到 `dist/` 目录。
2. 使用任意静态 HTTP 服务器托管 `dist/`（支持根路径或子路径，页面使用相对资源路径；请勿直接以 `file://` 打开）。
3. 浏览器打开托管地址，进入 **设置 → 后端** 添加你的内核 API 地址。
4. API 密钥只在设置页的密码/密钥字段填写，保存在本机浏览器存储中；**不要把真实密钥放进 URL、书签或共享配置**。

> 本项目不发布在线托管站点、GitHub Pages 或容器镜像；`nodekeep.net` 暂未上线。需要在线访问时请自行在可信网络中部署静态服务（例如本机回环或你自己的反向代理/HTTPS 服务）。

### English Quick Start

1. Download the latest stable release from [GitHub Releases](https://github.com/suming1992/nodekeep/releases/latest): `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt`.
2. Verify `dist.zip` with `sha256sum dist.zip` (Linux/macOS) or `Get-FileHash .\dist.zip -Algorithm SHA256` (PowerShell), then compare with the single-line `dist.zip.sha256` and the fields in `dist-build-info.txt`.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP (root or subpath). Open the served URL in a supported browser (Chrome 111+, Firefox 128+, Safari 16.4+).
4. Open **Settings → Backends** and add your backend. Choose **`Clash API`** for Mihomo or sing-box Clash API, or **`sing-box gRPC`** for the native sing-box gRPC-Web API (sing-box 1.14+). Enter the non-empty API secret in the password field; never place real secrets in URLs or bookmarks.
5. Updates are manual: download and verify the new `dist.zip` from GitHub Releases, then replace/re-serve `dist/`. The official 3.32.0 build enables a query-only own-Releases update indicator; NodeKeep never auto-upgrades, never triggers kernel UI upgrades (`/upgrade/ui`), and never falls back to upstream releases.

## 连接后端（按当前界面选项）

在 **设置 → 后端** 添加后端时，界面的 **后端类型** 提供 `Clash API`、`sing-box gRPC`、`dae` 三个选项；字段包括协议（HTTP/HTTPS）、主机、端口、二级路径（可选）、标签与密码。三种内核接入路径如下：

| 接入路径 | 后端类型选项 | 界面提示 | 回环示例（主机:端口） | 密码字段 |
| --- | --- | --- | --- | --- |
| Mihomo（Clash API） | `Clash API` | 适用于 Mihomo 与 sing-box 的 Clash API | `127.0.0.1:9090`（HTTP） | `<your-api-secret>` |
| sing-box（Clash API） | `Clash API` | 适用于 Mihomo 与 sing-box 的 Clash API | `127.0.0.1:9090`（HTTP，以实际 `external_controller` 为准） | `<your-api-secret>` |
| sing-box（原生 gRPC-Web API） | `sing-box gRPC` | 适用于 sing-box 原生 gRPC-Web 接口（支持可选路径与密钥） | `127.0.0.1:18080`（HTTP，以实际 `api` 服务监听为准） | `<your-api-secret>` |

- 以上均为回环地址示例；请按你的核心配置调整主机、端口、协议与密钥。密码字段请使用**非空密钥**（示例占位符 `<your-api-secret>`），不要使用空密钥或默认密钥暴露在不可信网络。
- `二级路径` 仅在核心/反向代理实际使用路径前缀时填写。
- `dae` 后端类型保留独立认证方式，不在本文展开。

### Mihomo（Clash API）

配置 Mihomo 的 Clash API（示例仅绑定回环并使用非空占位密钥）：

```yaml
external-controller: 127.0.0.1:9090
secret: "<your-api-secret>"
external-ui: ui
external-ui-url: https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip
```

在 NodeKeep **设置 → 后端** 选择 **`Clash API`**，协议 `HTTP`，主机 `127.0.0.1`，端口 `9090`，密码填写你的非空密钥（占位 `<your-api-secret>`）。若你的 Mihomo 不能直接通过 `external-ui-url` 安装该 Release 资产，请将解压后的 `dist/` 放到核心 UI 目录或由静态服务器提供，并把核心 UI 路径指向它。不要把真实 `secret` 写入共享配置。

### sing-box（Clash API）

在 sing-box 配置中启用 Clash API（回环监听与非空占位密钥）：

```json
{
  "experimental": {
    "clash_api": {
      "external_controller": "127.0.0.1:9090",
      "secret": "<your-api-secret>"
    }
  }
}
```

在 NodeKeep **设置 → 后端** 选择 **`Clash API`**（这是 Clash API 兼容入口，**不是** `sing-box gRPC`），协议 `HTTP`，主机 `127.0.0.1`，端口填 `external_controller` 的端口（示例 `9090`），密码填 `<your-api-secret>`。界面顶部应识别为 sing-box；该路径使用 Clash API 兼容接口。

### sing-box 原生 gRPC-Web API（sing-box 1.14+）

在 sing-box 1.14+ 配置中启用 `api` 服务（示例仅绑定回环、非空密钥占位并限制面板来源）：

```json
{
  "services": [
    {
      "type": "api",
      "tag": "api",
      "listen": "127.0.0.1",
      "listen_port": 18080,
      "secret": "<your-api-secret>",
      "access_control_allow_origin": ["http://127.0.0.1:<dashboard-port>"]
    }
  ]
}
```

在 NodeKeep **设置 → 后端** 选择 **`sing-box gRPC`**，协议 `HTTP`，主机 `127.0.0.1`，端口 `18080`（以实际 `listen_port` 为准），密码填 `<your-api-secret>`；仅当核心实际配置路径前缀时填写二级路径。成功连接后界面会显示 `API v4` 或对应原生 API 版本标识。

保持 `listen` 为回环地址、使用非空随机密钥，并把 `access_control_allow_origin` 限制为面板实际来源；不要将 API 暴露到不可信网络。若面板通过 HTTPS 访问而核心仅提供 HTTP 回环地址，请按浏览器混合内容/私有网络策略自行配置 TLS 或本地 HTTP 访问。

## 手动更新与版本提示

- 官方 3.32.0 发布构建启用**仅查自有 Releases** 的只读版本提示：仅查询 `https://api.github.com/repos/suming1992/nodekeep/releases/latest`，只有在确认存在较新的稳定版本且提供 `dist.zip` 资产时显示提示；不自动升级、不触发内核 UI 升级（不调用 `/upgrade/ui`）、不回退上游 zashboard。
- 源码/未设置 `VITE_NODEKEEP_UPDATE=nodekeep` 的构建默认禁用面板更新检查，不发起版本查询；不可达、非 2xx、响应非法、tag 不可解析、缺资产或不比本地新时均不提示。
- 更新方法：从本仓库 Releases 下载新版 `dist.zip`，按上文完成 `dist.zip.sha256` 与 `dist-build-info.txt` 校验，解压并替换/重新伺服 `dist/`（或将核心的 `external-ui-url` 指向已验证的 Release 资产）。程序不会自动替换文件或触发内核升级。
- 详情：[docs/migration-plan.md](docs/migration-plan.md)（更新源与兼容说明）、[docs/release-notes.md](docs/release-notes.md)（当前版本发布说明）、[docs/release-process.md](docs/release-process.md)（发布与制品校验流程）。

## 从 zashboard 迁移

NodeKeep 3.32.0 是 zashboard 的重命名延续分支，仓库由 `suming1992/zashboard` 原地更名为 `suming1992/nodekeep`（仓库 ID 与历史保留，旧链接通常重定向到新仓库，旧版标签与 Release 保留作审计）。

- 已保存的后端、设置、存储键、导入/导出格式与旧路径保持兼容；沿用旧站点源的升级用户请刷新并确认 Service Worker/PWA 预缓存已切换到 NodeKeep 版本；如旧品牌或图标残留，可清除站点数据/旧 Service Worker 后重新加载。
- 原 `external-ui-url` 或书签中的旧仓库链接请改为 NodeKeep 的 Release 页面/已验证资产地址。
- 保留上一版已验证的 `dist/` 或 `dist.zip` 用于回滚；回滚时用旧版自身清单与摘要核对（文件数与哈希随版本变化），不要重打或移动旧标签，也不要复用 3.32.0 的摘要。
- 完整旧链接映射、兼容边界与回滚步骤见 [docs/migration-plan.md](docs/migration-plan.md)。

## 常用参数（旧版 URL 查询参数兼容）

> 不要分享或收藏包含真实后端密钥的 URL；请尽量在设置页输入密钥。以下 URL 参数仅用于旧版复用/集成兼容。

无密钥示例（回环地址）：`http://127.0.0.1:9090/#/setup?hostname=127.0.0.1&port=9090`

| 参数 | 说明 |
| --- | --- |
| `protocol` | `http` 或 `https`；默认继承当前页面协议；旧版 `http`/`https` 标志仍兼容，`protocol` 优先。 |
| `hostname` | 后端主机（IP 或域名）；示例回环 `127.0.0.1`。 |
| `port` | 后端端口；示例 `9090`（Clash API）或 `18080`（sing-box 原生 API）。 |
| `secondaryPath` | 可选二级路径前缀，默认空。 |
| `secret` | 旧版密码参数；正式使用建议在设置页填写非空密钥，不建议通过 URL 传递真实密钥。 |
| `type` | 后端类型：`clash`（默认，Clash API，适用于 Mihomo 与 sing-box Clash API）、`singbox` 或 `singbox-grpc`（原生 sing-box gRPC-Web API）、`dae`。 |
| `label` | 可选后端显示标签。 |
| `disableUpgradeCore` | 设为 `1`（或旧值 `core`）隐藏内核升级入口。 |
| `disableTunMode` | 设为 `1`（或旧值 `tun`）隐藏 TUN 开关。 |
| `username` | 仅 `dae` 密码认证模式使用。 |

### 自动连接同源后端

当没有已保存后端且 URL 未提供 `hostname` 时，NodeKeep 会尝试连接当前页面 origin 对应的 Clash API（同协议、主机与端口）；URL 的 `protocol` 与 `port` 不改变该地址，其他参数（`secondaryPath`、`label`、`type`、`disableUpgradeCore`、`disableTunMode`）仍适用并随探测结果保存。

同源探测不可用时，回环 `http://127.0.0.1:9090`（无密钥）仅作为旧版兼容兜底探测；正式配置请使用非空密钥并在设置页填写，避免把无密钥 API 暴露给其他来源。探测进行中修改/提交表单会取消自动连接；已保存后端或显式 URL 参数不会被自动探测覆盖。

## 浏览器与部署要求

- 支持的浏览器：Chrome 111+、Firefox 128+、Safari 16.4+；不支持 iOS 16.4 越狱版本。
- 支持根路径与子路径静态部署，以及 PWA「添加到主屏幕」；界面设置随浏览器本地存储保存。
- 不发布容器镜像；仓库自带 `Dockerfile` 仅用于本地构建：

```bash
docker build -t nodekeep .
docker run -d -p 80:80 nodekeep
```

## 小贴士

- 连接表支持左键拖动，右键可复制单元格内容。
- 右键节点/节点组卡片可执行测速。
- 代理组排序跟随 GLOBAL 组（配置文件顺序）；如需自定义，请调整 GLOBAL 组顺序。

## 许可证与上游归属

- NodeKeep 以 **MIT License** 分发；上游版权声明与完整 MIT 许可原文（`Copyright 2024 Zephyruso`）原样保留在 [LICENSE](LICENSE)，并随发布包包含为 `dist/LICENSE`。
- 第三方声明保留在 [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md)，并随发布包包含为 `dist/THIRD_PARTY_NOTICES.md`。
- 上游项目：[Zephyruso/zashboard](https://github.com/Zephyruso/zashboard)；NodeKeep 是其重命名延续分支，保留原 MIT 全文与第三方声明。
- 迁移预案：[docs/migration-plan.md](docs/migration-plan.md) · 发布说明：[docs/release-notes.md](docs/release-notes.md) · 发布流程：[docs/release-process.md](docs/release-process.md)
