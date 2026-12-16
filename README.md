# zashboard

<p align="center">
  <img src="./readme/pc.png" height="300">
  <img src="./readme/mobile.png" height="300">
</p>

## **Requirement**

Browser support

- Chrome 111 (released March 2023)
- Firefox 128 (released July 2024)
- Safari 16.4 (released March 2023)
- Not supported on iOS 16.4 jailbroken version.

## **Online**

No hosted instance is published for this fork (`suming1992/zashboard`). Download the release asset and serve it locally or behind your own static web server (see below).

## **Download**

Release assets for this fork are published on [GitHub Releases](https://github.com/suming1992/zashboard/releases/latest):

- [dist.zip](https://github.com/suming1992/zashboard/releases/latest/download/dist.zip) – Full static build with all bundled fonts. Extract it and serve the `dist/` directory as a static site (relative asset paths support subpath hosting). The archive also includes the repository `LICENSE` (`dist/LICENSE`) and `THIRD_PARTY_NOTICES.md`.

> [!NOTE]
> This fork keeps **both** Mihomo (Clash API) and **sing-box** support: sing-box Clash API backends plus the native gRPC-Web API service (`daemon.StartedService`, sing-box 1.14+). The upstream notice that sing-box support was removed does not apply to this fork.

**Update source and manual update:** the in-app panel update check still queries the upstream `Zephyruso/zashboard` releases API (`https://api.github.com/repos/Zephyruso/zashboard/releases/latest`); this fork's release is installed manually. To update, download `dist.zip` from this fork's Releases and replace/serve the extracted `dist/`, or point your core's UI download URL (`external-ui-url`) to this fork's `dist.zip`. This fork does not publish a hosted site, container image, or automatic GitHub release on push.

**Manual use with a native sing-box backend (sing-box 1.14+):**

1. Download and extract `dist.zip`, then serve the extracted `dist/` directory (or point your core's UI path to it).
2. Start sing-box 1.14+ with an `api` service bound to loopback, for example in its config: `"services": [{ "type": "api", "tag": "api", "listen": "127.0.0.1", "listen_port": 18080, "secret": "<random-secret>" }]` (set `access_control_allow_origin` when the browser page is served from another origin).
3. Open the dashboard, add a backend of type **sing-box** with host `http://127.0.0.1:18080` and password set to the API `secret`.

**Manual use with Mihomo (Clash API):** configure the Clash API (`external-controller` / `secret`), serve `dist/` or set `external-ui-url` to the release zip, then open the dashboard and add the Clash API backend (`http://<host>:<port>` + secret), or use URL parameters such as `/#/setup?hostname=127.0.0.1&port=9090&secret=...`.

## **Docker Setup**

No container image is published automatically for this fork's release. To build and run locally from the included `Dockerfile`:

```
docker build -t zashboard-m3 .
docker run -d -p 80:80 zashboard-m3
```

## Tips

1. The connection table can be dragged with the left mouse button, and right-clicking can copy cell content.
2. Right-clicking on a node / node group card will perform a speedtest for the node / node group.
3. The proxy group sorting is based on the node order in the GLOBAL group, which follows the configuration file order. If you need custom ordering, you can specify the order by overriding the GLOBAL group.
4. The dashboard supports PWA (Progressive Web App), which can provide a native app-like experience on mobile devices through "Add to Home Screen".
5. The dashboard's upgrade button and auto-upgrade functionality require proper configuration of the core's UI download path ([mihomo](https://wiki.metacubex.one/config/general/#_9)), otherwise clicking update may result in updating to the core's default panel.

## 提示

1. 连接表格可被鼠标左键拖动，右键可复制单元格内容。
2. 右键点击节点/节点组卡片可对节点/节点组进行测速。
3. 面板的节点组排序是根据GLOBAL组中的节点顺序排序的，即按配置文件的顺序，如果你需要自定义顺序，可通过覆盖GLOBAL组指定顺序
4. 面板支持PWA（Progressive Web App），可以在移动设备上通过"添加到主屏幕"获得类原生app的体验
5. 面板的更新按钮和自动更新功能需要正确的配置核心的ui下载路径 ([mihomo](https://wiki.metacubex.one/config/general/#_9)), 否则可能会在点击更新后更新为核心默认面板

## URL params format

> Avoid sharing or committing URLs that contain a real backend secret; enter the secret in the settings UI where possible.

#### basic example

http://host:port/#/setup?hostname=ipordomain&port=9090&secret=123456

1. **`protocol`**
   - Determines the protocol, `http` or `https`.
   - Default: current page protocol
   - The legacy `http` / `https` flag params (e.g. `?http=1`) are still supported for backward compatibility, but `protocol` takes precedence when both are present.

2. **`hostname`**
   - The Clash API's IP or domain.

3. **`port`**
   - The Clash API port.

4. **`secondaryPath`**
   - Optional path appended to the base URL.
   - Default: An empty string.

5. **`secret`**
   - Password for authentication.

6. **`disableUpgradeCore`**
   - Set '1' to hide upgrade core button

7. **`disableTunMode`**
   - Set '1' to hide tun switch

#### Automatic backend connection

When no backends have been saved and `hostname` is not specified in the URL query, zashboard tries to connect to the Clash API at the page's origin (the same protocol, hostname, and port). This applies to pages served over HTTP or HTTPS. The `protocol` and `port` URL parameters do not change this address. URL parameters such as `secret`, `label`, `type`, `disableUpgradeCore`, and `disableTunMode` also apply to the detected backend.

For example, with this mihomo configuration on remote server `192.168.1.1`:

```yaml
external-ui: ui
external-ui-url: https://github.com/suming1992/zashboard/releases/latest/download/dist.zip
external-controller: 0.0.0.0:9090
secret: ''
```

Opening `http://192.168.1.1:9090/ui` automatically connects to `http://192.168.1.1:9090` and saves the backend if the API probe succeeds. If mihomo requires authentication, pass its secret using `http://192.168.1.1:9090/ui?secret=your-secret`.

`http://127.0.0.1:9090` with an empty secret is probed at the same time as a fallback, and the same-origin backend takes priority. If a candidate rejects the secret, the form keeps that address so you only need to enter the secret. If no candidate responds, the form shows `http://127.0.0.1:9090` for manual configuration. Editing or submitting the form during detection cancels automatic connection.

Saved backends and explicit URL backend parameters retain their existing behavior. Automatic same-origin detection does not override them.

### I code just for fun, not for money. If you really want to donate, please consider donating to [UNICEF](https://www.unicef.org/) to help hungry children.
