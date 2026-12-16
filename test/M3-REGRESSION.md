# M3 本地模拟回归（中文）

## 入口命令

```bash
pnpm type-check
pnpm build                                # 更新 dist 后再执行生产构建测试
node test/m3-regression.mjs                 # Vite 源码和 1440×980 临时浏览器
node test/m3-regression.mjs --mobile        # 390×844 移动视口
node test/m3-regression.mjs --mock-only     # 只自检本地模拟协议（Node，无浏览器）
node test/m3-regression.mjs --dist          # 01 构建 dist 后对构建产物运行
node test/m3-regression.mjs --dist --mobile # dist 移动视口
node test/m3-regression.mjs --native-failures                 # 单独运行原生异常场景
node test/m3-regression.mjs --native-failures --mobile
node test/m3-regression.mjs --native-failures --dist
node test/m3-regression.mjs --native-failures --dist --mobile
```

- 需要 Node 22+ 与 Chromium 浏览器（Chrome / Edge / Chromium，可用 `CHROME_BIN` 指定）。
- 每次启动一次性临时 profile 的 headless 浏览器，不读写用户浏览器配置，不安装任何依赖。
- 仅使用仓库公开代码、历史快照与本地合成数据；只连接 `127.0.0.1` 的一次性模拟服务与临时目录 Vite 缓存。
- 页面脚本层与 Chrome DNS 层双重拦截外网；页面脚本额外拦截 `127.0.0.1:9090` 默认端口探测。
- 脚本仅访问合成数据。它不会自动构建 dist，也不会提交或推送代码。

## 本地模拟服务

### `test/lib/singbox-mock.mjs`（在 M2 基础上扩展，保持 M2 兼容）

按恢复的 v3.22.0 快照 `vendor/sing-box/daemon/started_service.proto` 与
`src/gen/daemon/started_service_pb.ts` 编码，支持 gRPC-Web over HTTP 与 grpc-websockets：

- 新增 unary：`URLTest(URLTestRequest{outboundTag})` 记录正确 tag，生成严格大于历史值的新时间戳与延迟，
  更新 Groups/Outbounds 并推送；未知 tag 返回 `NOT_FOUND(5)`。支持 `URLTest` 失败/未确认模式。
- 新增 unary：`CloseConnection(CloseConnectionRequest{id})` 与 `CloseAllConnections`；关闭成功移除目标、
  记录 closed 并向 `SubscribeConnections` 推送 `CLOSED` 事件；支持失败模式与未知 id 错误。
- 新增流：`SubscribeStatus`（初始状态与后续增量帧）、`SubscribeConnections`（初始 `NEW` 快照、
  无快照 `UPDATE` 增量 delta、`reset` 标记、`NEW/CLOSED` 推送）、`SubscribeLog`（批量消息与 `reset` 标记）。
- 状态跟踪：URLTest/Close 请求记录、五路订阅活跃与累计打开数、初始快照/推送计数、连接 active/closed 表。
- 强制断线辅助：`dropSubscriptions(method?)` 关闭所有/指定订阅连接，用于断线重连去重测试。
- 全部导出编码/解码辅助，`--mock-only` 会逐项自检字段、增量、reset、事件与错误码。

### `test/lib/clash-m3-mock.mjs`（M3 新增）

本地 Clash API 模拟，支持 Mihomo 与 sing-box Clash API 两条路径：

- HTTP：`/version`、`/configs`、`/proxies`（GET/PUT/group 延迟）、
  `/proxies/{name}/delay` 与 `/group/{group}/delay`（记录 url/timeout 查询并更新历史）、
  `/rules`（可配置 200 / 404 / 405 / 501，规则含 `uuid`/`extra` 以验证只读与可编辑差异）、
  `/providers/*`（含可配置规则提供者以验证更新入口）、`/connections`（DELETE 单连接/全部并广播快照）。
- WebSocket：`/connections`（连接时初始快照 + 后续快照）、`/traffic`、`/memory`、`/logs`
  （记录路径、查询参数、打开/关闭状态与推送次数；`dropWs` 可模拟断线）。
- 全部为合成数据，只监听 `127.0.0.1`。

### 浏览器拦截与概览测试范围说明

- 外网请求由页面脚本拦截并记录；Mihomo 首次 Dashboard 版本检查会命中被本地拦截并伪造响应的
  `https://api.github.com/repos/Zephyruso/zashboard/releases/latest`，M3 断言只允许这一精确 mock 命中
  且数量不超过 1；其余场景要求外部请求为 0。核心更新检查通过 `config/check-upgrade-core=false` 关闭。
- 概览卡片顺序通过公开设置 `config/overview-card-order` 预置为仅显示 `ChartsCard`，避免与 M3 无关的
  地球卡片在后台发起 IP 定位与地图数据库外部请求（该 Worker 外呼也不在本测试范围）；外网拦截器仍保留兜底。
- M2 已由 01 添加的 `--mobile`、重试、错误与外部请求断言保持原样；本次只扩展共享模拟服务并新增 M3 文件，
  M2 源码 1440 / 390 回归仍全部通过。

## M3 九项用例表

| 编号 | 用例 | 模拟与操作 | 关键断言（源码 / dist） |
|---|---|---|---|
| 1 | 三路测速 | 两条 Clash 路径点击 Node-B。原生先模拟 URLTest 失败，再点击重试 | Clash 请求带 URL 和超时，回读 123。原生失败提示可见，旧时间戳不变。重试命中 Node-B，新时间戳严格前进，延迟为 321 |
| 2 | 三路流量 | 在两个视口向概览卡片推送速率。原生再切换流量可用性 | 两条 Clash 路径显示上行 1.11、下行 2.22 kB/s。原生显示 2.2、4.4 kB/s。流量不可用时两张卡隐藏旧值，恢复后显示 97、998 B/s。源码另验证累计值与内存 |
| 3 | 三路关闭单连接 | 对同一连接先模拟关闭失败，再重试 | 失败时显示提示且目标连接仍在。重试成功仅移除目标。Clash 请求 `DELETE /connections/clash-conn-1`。原生调用 `CloseConnection` 后推送 CLOSED，保留 conn-2 |
| 4 | 三路日志 | 两条 Clash 路径强制断开日志流并重放末帧。原生推送多级别批次和 reset | Clash 携带 `level=info`，仅重连一次，重复首帧不重复显示，新日志可见。原生正确映射级别，reset 后只保留新消息 |
| 5 | 原生连接增量与 reset | `SubscribeConnections` 推无快照 `UPDATE`（上行 500/下行 700），再推 `reset:true` 空事件，随后推 `conn-3`；连接页与 `/rules` 路由 | UPDATE 累加总量 10500/20700 并计算速率 500/700；reset 清空旧活跃连接，仅显示 reset 后的 `after-reset.example`；连接命中规则可见，`/rules` 被重定向到代理页且源码规则数 0 |
| 6 | 断线重连去重 | 原生五路订阅（Groups/Outbounds/Status/Connections/Log）由 mock 强制断开 | 每路自动重连一次（累计 2、活跃 1），等待后无额外连接；Groups 快照替换无重复组，Connections 初始快照替换为 2 条无重复行且 `proxyMap` 键唯一；Status 重连后继续更新；重连后首条日志触发 reset，旧日志不残留 |
| 7 | 切换隔离 | 原生 A → B → A：两个模拟后端五路流、连接、日志、状态各不同；B 上关闭连接；切回 A 后继续观察 | 切 B 后 A 五路订阅活跃全 0、B 各 1 且无重复，UI/状态仅 B 连接/日志/状态；B 上关闭连接只写 B；切回 A 后 B 五路关闭、A 重新各 1 且累计各 2，连接/日志恢复 A，无旧 B 或旧 A 会话残留 |
| 8 | rules 可见性与只读 | Mihomo、sing-box Clash API（`/rules` 200 / 404 / 405 / 501）分别打开规则页 | Mihomo 规则可见，开关 2 个、提供者更新入口 1 个，点击开关写回 `PUT /rules/rule-1`；sing-box Clash 200 可进入规则页且内容可见，开关/更新入口均为 0，无写请求；404/405/501 导航隐藏且直达 `/rules` 重定向 `/proxies`，源码能力为 `clashRulesAvailable=false` |
| 9 | 视口、拦截与入口兼容 | 1440×980 与 390×844 分别运行源码与 `--dist`；另跑 `--mock-only`；保留 M1/M2 回归 | 每个场景断言视口宽度、无横向溢出、无未捕获异常/ResizeObserver 循环、外部请求严格为 0（Mihomo 仅允许精确模拟更新查询 ≤1）；`--mock-only` 6/6；M2 源码 1440/390 仍 53/53，M1 源码 43/43 |

## 本地验收记录

基线为 `a35833e`，包含未提交的 M1–M3 工作区变更。01 使用 Windows、Node.js 26 和 Edge 无头浏览器复跑。
以下数量为各命令独立运行的断言数，源码和生产构建使用了部分相同场景。

| 命令 | 结果 |
|---|---|
| `node test/m3-regression.mjs --mock-only` | 6/6 通过 |
| `node test/m3-regression.mjs`（源码 1440×980） | 92/92 通过 |
| `node test/m3-regression.mjs --mobile`（源码 390×844） | 91/91 通过 |
| `node test/m3-regression.mjs --dist`（生产构建 1440×980） | 89/89 通过 |
| `node test/m3-regression.mjs --dist --mobile`（生产构建 390×844） | 88/88 通过 |
| `node test/m2-regression.mjs` / `--mobile` | 53/53、53/53 通过（保留 01 断言） |
| `node test/m1-regression.mjs` | 43/43 通过 |
| `node test/m1-regression.mjs --dist` | 45/45 通过 |
| `node test/m2-regression.mjs --dist` 和追加 `--mobile` | 两个视口各 49/49 通过 |
| `node test/setup.mjs` 和 `node test/verify.mjs` | 接入 29 项和节点交互 14 项通过 |

切换到后端 B 后，脚本核对状态推送计数恰好增加一次。两个视口均直接读取概览卡片的上行 222 和下行 333 B/s。
桌面端另查侧栏下载总量 43 kB，所以多一项断言。源码模式还检查内部状态和累计值。

两个视口都打开原始连接详情，核对连接 ID 和超出 JavaScript 安全整数范围的 64 位计数
`9007199254740993`。日志测试验证 info 级别排除 debug 消息，搜索只保留命中消息，清空后恢复。
两条 Clash 路径使用相同的 `smartBlock=normal` 模拟值，确认 Mihomo 保留阻断入口，sing-box 只显示关闭操作。

集成检查通过了类型检查、Vite 生产构建和 94 个改动文件的 ESLint 检查。
英语、简体中文、繁体中文和俄语各有 621 个唯一翻译键，键集一致。构建仍提示部分压缩后的分块大于 500 kB。

## 原生异常回归与隔离内核实测（2026-12-16）

`--native-failures` 与默认九项回归独立运行，需要浏览器。每次约 70 秒，保持真实计时。
本轮使用 Node 26.13.0、Edge 159.0.4402.55 无头浏览器和上述工作区基线。
新建临时生产构建，323 个文件与现有 dist 的相对路径和 SHA-256 全部一致。

| 测试 | 源码 1440×980 | 源码 390×844 | dist 1440×980 | dist 390×844 |
|---|---|---|---|---|
| 原生异常 | 25/25 | 25/25 | 25/25 | 25/25 |
| 原 M3 | 92/92 | 91/91 | 89/89 | 88/88 |
| M2 | 53/53 | 53/53 | 49/49 | 49/49 |
| M1 | 43/43 | 未测 | 45/45 | 未测 |

另跑 M3 `--mock-only` 6/6、接入 29 项和节点交互 14 项，均通过。两个改动脚本通过 ESLint 和 Prettier 检查。

- **URLTest 未确认**。点击 Node-B，模拟服务收到一次请求并成功应答，`unconfirmed` 保持旧数据。
  重发 Groups 和 Outbounds 旧快照。四次在 8005–8007 ms 出现一次“Node-B 测速超时”，加载结束。
  持续观察 DOM 未见成功提示或其他延迟值，仍为 142，无自动补发。手动重试后累计两次请求，
  时间戳前进，界面显示 321。源码模式额外核对 `proxyMap` 的历史时间及延迟。
- **SubscribeLog**。7、12、16 分别使用独立页面和服务。每次先断开无 trailer 的连接，
  确认只重连一次，页面显示新日志并清掉旧日志。再仅发送对应 `grpc-status` trailer，
  浏览器主动关闭日志流。等待 16 秒（最大退避 15 秒）后，握手及订阅请求累计均为 2，活跃 0。
  再推日志未显示，最后一条有效日志仍可见，Status 流保持活跃。其他四路未逐一注入致命状态。

以下为独立的本机实测，常规脚本不会启动真实内核。使用一次性工作目录、合成配置和随机回环控制端口，
未配置代理入站或 TUN。在 dist 的两个视口预置临时后端，核对代理组、规则页、HTTP 只读请求和 WS 帧。
两条 Clash 路径均收到 connections、traffic、memory 帧，logs 握手成功但观察期无日志消息。

| 路径 | 版本 | 结果或阻塞 |
|---|---|---|
| 原生 gRPC-Web | 本机 sing-box 1.12.14，daemon 版本未知 | CLI 帮助未提供 daemon 入口，未找到独立 StartedService。对临时 Clash 端口发 GetVersion 返回 HTTP 404，无法验证真实原生链路 |
| sing-box Clash API | sing-box 1.12.14 | 代理组及选中节点可见。配置一条域名规则时规则页正常显示。无路由规则时 `GET /rules` 返回 HTTP 200 和 `{"rules":null}`，面板提示 `Invalid Clash API rules response`，直达规则页回到代理页 |
| Mihomo | Meta v1.19.18 | 代理组及两条规则可见。与 M3 相同，本地模拟 Dashboard 更新查询后正常。另行在页面内拒绝该查询时，两视口各出现一次未处理的 Promise 拒绝，代理和规则仍显示。未发出外网请求 |

## 未验证项与风险

- 未连接真实 sing-box daemon。真实内核仅测试上述 dist 只读路径，未测源码接入、TLS/`wss`、
  鉴权失败流、真实 URLTest 执行与超时、非零业务流量、真实日志内容或关闭连接等写操作。
- 已验证原生五路流和两条 Clash 路径的日志流各断线重连一次。Clash 日志没有游标，去重限于重连首帧与前一末帧完全相同时，无法区分这一边界上的真实重复消息。长断网、多轮退避、系统休眠和后台节流仍需验证。
- 浏览器脚本未覆盖规则提供者更新失败和真实连接过滤。Clash 模拟服务未校验 WebSocket token 或压缩帧。
- 生产构建模式验证页面交互、请求和模拟服务状态。内部 `proxyMap` 和能力判断等仅在源码模式直接读取。改动源码后需重新构建再运行 `--dist`。
- 概览页地球卡片通过设置隐藏（避免与 M3 无关的 IP/地图数据库外呼），其渲染与 Worker 行为不在 M3 范围；
  页面脚本级拦截不覆盖 Web Worker 内部 fetch，依赖 Chrome DNS 拦截作为兜底。
- 测试选择器（`[data-group-name]`、`[data-index]`、`[data-stat-key]`、`[data-nav-key]`、规则开关/更新图标、
  连接行/卡片按钮、设置页后端切换）依赖当前 DOM 结构；UI 重构后需同步更新。
- 移动端为 Chromium 模拟视口，未用实体手机。未执行发布操作。
