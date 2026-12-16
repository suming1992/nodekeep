# M2 本地模拟回归（中文）

## 入口命令

```bash
# 默认：Vite 直接加载真实源码，启动临时浏览器与本地模拟服务
node test/m2-regression.mjs

# 只自检模拟服务协议（Node，无浏览器、无构建）
node test/m2-regression.mjs --mock-only

# 01 统一构建 dist 后，对构建产物运行黑盒回归
pnpm build
node test/m2-regression.mjs --dist
node test/m2-regression.mjs --dist --mobile
```

- 需要 Node 22+ 与任意 Chromium 浏览器（Chrome / Edge / Chromium；可用 `CHROME_BIN` 指定）。
- 浏览器每次使用临时 profile，不读写用户浏览器配置。
- 只连接 `127.0.0.1` 上的一次性模拟服务与系统临时目录中的 Vite 缓存；页面脚本层与 Chrome DNS 层双重拦截外网，
  页面脚本还额外拦截默认 `127.0.0.1:9090` 的探测，避免触及本机真实服务。
- 仅使用仓库公开代码、历史快照与本地合成数据，不访问真实内核、凭据、订阅、日志或更新源。

## 本地模拟服务

实现位于 `test/lib/singbox-mock.mjs`，按恢复的 v3.22.0 快照
`vendor/sing-box/daemon/started_service.proto` 与 `src/gen/daemon/started_service_pb.ts` 的字段号/消息结构编码：

- **gRPC-Web over HTTP**：`POST /daemon.StartedService/<Method>`，`application/grpc-web+proto` 二进制帧，
  响应为数据帧 + `0x80` trailer 帧；鉴权失败返回 `grpc-status: 16`；支持延迟响应与客户端中止记录。
- **grpc-websockets**：WebSocket `/daemon.StartedService/<Method>`，子协议 `grpc-websockets`；
  兼容客户端首个头帧为文本或二进制（历史 `GrpcWebSocketStream` 用 `TextEncoder` 发送二进制头帧），
  解析 6 字节封装的请求帧与 `[1]` finish 帧，下行使用 gRPC-Web 二进制帧并可在选择后推送更新。
- 支持方法：`GetVersion`、`SubscribeGroups`、`SubscribeOutbounds`、`SelectOutbound` 及必要的空实现 unary RPC；
  非测试目标流返回未支持/保持空流，不访问任何真实资源。
- 可控状态：`authToken`、`delayMs`、`selectMode`（`confirm` / `failure` / `unconfirmed`）、
  订阅活跃数/累计打开数、初始快照发送计数、订阅推送计数、请求与选择记录（测试输出只打印摘要，不打印凭据）。
- 默认合成数据：可写组 `Proxy`（选中 `Node-A`，含 `Node-A`/`Node-B`）、只读组 `Auto`（`selectable=false`）、
  出站列表（`Node-A` 延迟 55、`Node-B` 延迟 142、`DIRECT`）。

## 覆盖项

| 编号 | 场景 | 关键断言 |
|---|---|---|
| 1 | 协议自检（`--mock-only` 也执行） | 原始 gRPC-Web `GetVersion` 成功/错误凭据 16/超时中止；grpc-websockets 订阅分组与出站快照、`SelectOutbound` 推送回读、错误凭据 16 |
| 2 | GetVersion 认证错误与超时 | 源码模式调用真实 `probeBackend`：错误凭据 `unauthorized`、正确凭据成功、慢响应 `timeout` 且服务端记录中止；dist 模式通过设置页 URL 测错误认证不入库与超时；错误认证 URL 登录不写入 `setup/api-list`/`active-uuid` 并停留 `#/setup` |
| 3 | `SubscribeGroups` + `SubscribeOutbounds` | 各建立 1 条带 `Bearer` 的 `grpc-websockets` 订阅；初始快照发送；源码模式校验出站延迟 55 与 `DIRECT` 写入 `proxyMap` |
| 4 | `SelectOutbound` 成功回读 | 点击组内 `Node-B` 后模拟服务返回成功并推送 Groups；RPC 确认、mock selected 变更、UI 显示 `Node-B`、推送计数增加 |
| 5 | 只读组 | 点击 `Auto` 组节点不发送 `SelectOutbound`、UI 与 mock 保持 `Node-A`；源码模式直调 `driver.proxies.select` 被拒绝且无 RPC |
| 6 | 失败/未确认不保留假状态 | `selectMode=failure` 返回 gRPC 错误；`selectMode=unconfirmed` 返回成功但无 Groups 推送，等待确认超时后仍保持 `Node-B`，UI 无 `aria-busy` 悬挂态，mock selected 不变 |
| 7 | 切换后端无残留/重复订阅 | 两个原生模拟后端 A/B：A→B 后 A 的 Groups/Outbounds 订阅关闭且无新订阅，B 各 1 条且 UI 无 A 组；B 上选择只写 B；A→B→A 后 A 各 1 条活跃、累计打开为 2（会话各一次，不重复），B 订阅关闭，UI 只显示 A 组 |
| 8 | 两条 Clash 路径 PUT/GET 回读 | Mihomo Clash API 与 sing-box Clash API 各自：点击节点产生 `PUT /proxies/{group}` 且 body `{name:'Node-B'}`，随后 `GET /proxies` 回读；服务端改回 `Node-A` 后刷新页面通过 GET 回读 `Node-A` |
| 9 | M1 脚本兼容 | `test/m1-regression.mjs` 中旧原生记录陷阱改为原生模拟服务，断言从“总请求为 0”限定为“无 Clash `GET /version`”，允许并断言活跃原生记录走 `gRPC-Web GetVersion`；保留 01 加入的 A→B→A Clash 请求隔离回归 |

## 当前验证与未验证项

- 已运行（当前源码工作区）：
  - `node test/m2-regression.mjs --mock-only`：7/7 通过；
  - `node test/m2-regression.mjs`：53/53 通过；
  - `node test/m1-regression.mjs`：43/43 通过（确认 M1 断言兼容且 01 的 A→B→A 回归仍通过）。
- 01 已完成类型检查和 Vite 生产构建。M1 构建产物通过 45/45。M2 在 1440 × 980 和 390 × 844 各通过 49/49。
- 手机场景使用节点页快捷切换和双列浮层，桌面场景使用设置页。两者都检查未确认后重试、版本与 API 版本显示、规则页重定向、页面宽度、未捕获异常和 ResizeObserver 循环。
- 刷新前和刷新后分别检查外部请求记录。Mihomo 首次查询面板版本由浏览器拦截并在本地响应，sing-box 不应发起该查询。
- 所有原生行为来自本地模拟与恢复的 proto/gen 快照，未连接真实 sing-box daemon；
  真实 daemon 的 gRPC-Web/WS 帧细节、错误码、CORS、认证与超时表现、长期断线重连仍需隔离真实内核实测。
- 当前模拟服务只覆盖测试所需 RPC 子集；未覆盖的连接/日志/状态流、URLTest、批量操作等不在本轮断言范围。
- 未确认超时等待：源码模式读取 `SELECT_CONFIRM_TIMEOUT` 常量后额外等待；`--dist` 模式使用 5500ms 固定等待，
  若驱动确认超时常量改变需要同步调整脚本。
- 原生代理节点卡片的延迟标签当前受 `can('latencyTest')` 控制，在 sing-box 后端下不一定渲染；
  因此 `SubscribeOutbounds` 数据处理在源码模式通过真实 `proxyMap` 校验，dist 模式通过订阅/初始快照计数校验。
- 脚本依赖当前代理节点卡片（`[data-group-name]`、`[data-index]`、`aria-busy`、`.proxy-active-card`）与
  设置页后端切换（`backendSettings.backendSwitch`）等 DOM 结构；UI 重构后需要同步维护选择器。
