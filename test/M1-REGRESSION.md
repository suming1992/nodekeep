# M1 本地模拟回归（中文）

## 入口命令

默认直接由 Vite 加载真实源码，不需要先构建 `dist`（适合改动后快速自检）：

```bash
node test/m1-regression.mjs
```

构建后可对 `dist` 运行黑盒测试。

```bash
pnpm build
node test/m1-regression.mjs --dist
```

- 需要 Node 22+ 与任意 Chromium 浏览器（Chrome / Edge / Chromium；找不到时用 `CHROME_BIN` 指定）。
- 浏览器每次启动都用临时 profile，不读写用户浏览器配置。
- 测试只连接 `127.0.0.1` 上的一次性模拟服务；页面层与 Chrome DNS 层双重拦截所有外网请求，
  不会访问真实后端、真实订阅/日志、真实更新源或部署环境。
- 脚本不修改 `package.json` 或项目其他文件；Vite 缓存放在系统临时目录，不写入仓库。

## M1 覆盖项

1. **旧后端混合列表迁移**
   - 列表同时包含：旧 `type: 'singbox'`、`type: 'dae'`、`type: 'clash'`、无 `type`、
     带附属 `singboxChannel` 的旧记录。
   - 断言旧 `type: 'singbox'` 记录不被过滤且字段不变；`dae`/`clash` 类型不被误改；
     无 `type` 补全为 `clash`；`singboxChannel` 拆分为独立 `singbox` 后端并从基记录移除。
   - 断言页面刷新后 localStorage 列表逐字节幂等（记录数量、顺序、生成 UUID 均不变）。
   - 断言无论活跃后端是 `clash` 还是旧 `type: 'singbox'`，原生记录地址都不会收到 Clash `/version` 探测
     （由独立陷阱模拟服务计数请求）。
   - M2 起该陷阱改为原生 gRPC-Web 模拟服务：断言限定为不出现 Clash `GET /version`，允许合法原生请求，
     并验证活跃原生记录确实通过原生 `GetVersion` 探测；01 加入的 A→B→A Clash 请求隔离回归保持不变。
2. **内核版本识别与自动升级隔离**
   - `/version` 分别返回：`sing-box`、`honk`、`meta: true` 的 Mihomo、未知版本字符串、无 `meta` 的纯版本号。
   - 默认源码模式直接读取真实 `core`/`can()` 状态；`--dist` 模式进入
     `#/settings?section=backendSettings`，按真实的 `data-setting-key="backendSettings.backendSwitch"`
     与 `data-setting-key="backendSettings.upgradeCore"` 读取品牌链接/图标与升级入口，并明确断言后端设置项内
     显示了预期版本号（未知内核品牌链接和图标为空时也验证实际版本文本，不依赖默认折叠的侧栏版本号）。
   - 在 `config/check-upgrade-core=true` 与 `config/auto-upgrade-core=true` 同时打开时：
     - sing-box / Honk / 未知版本：不产生任何非 GET 写请求（无 `/upgrade`、`/restart`、
       `PATCH/PUT /configs`、`PUT /proxies` 等），也不请求核心更新源；
     - `meta: true` 的 Mihomo：仍识别为 Mihomo 并触发一次 `POST /upgrade`（更新源请求在测试内被假响应拦截）。
   - 进入设置页会挂载概览设置里的 IP 检查卡片，测试将 `config/auto-ip-check` 置为 `false` 避免无关外部请求；
     所有外部请求仍由页面层与 DNS 层拦截。控制台详情只打印可读摘要，不打印完整模拟后端列表、密码/凭据或 base64 图标。
3. **providers 404 不阻断节点与规则**
   - `/providers/proxies` 与 `/providers/rules` 均返回 404 时，`/proxies` 与 `/rules` 正常加载：
     代理页仍显示代理组卡片，规则页仍显示规则文本。
4. **错误认证不入库**
   - URL 参数携带错误 secret 打开设置页：`/version` 收到 `401`，`setup/api-list` 与
     `setup/active-uuid` 均不写入，停留在 `#/setup`。
   - 对照场景携带正确 secret：正常写入一条 `clash` 后端并进入面板，后续面板请求携带正确
     `Authorization: Bearer <secret>`。

5. **跨后端请求隔离（仅源码模式）**
   - 在 A 发起切节点请求后同步切换 A → B 或 A → B → A。两次请求只写入 A，过期回包全部丢弃。

## 首版九项回归用例（M1 更新）

状态说明：✅ 已有脚本直接覆盖；◐ 部分覆盖或仅模拟数据；✗ 尚无脚本；⛔ 当前已移除/不支持。
以下脚本均为本地模拟回归，真实内核行为仍需按“实测需求”另行验证；禁止在模拟回归中接触真实服务/订阅/日志/更新源。

| 编号 | 回归项 | 前置条件 | 操作步骤 | 预期结果 | 可用脚本 | 模拟/实测要求 | 当前状态 |
|---|---|---|---|---|---|---|---|
| 1 | 鉴权失败 | 后端启用 secret；准备正确/错误/空凭据；隔离模拟服务可返回 401 | 用错误 secret 打开 `#/setup?...` 或面板；检查 `/version` 及面板 API、WS `token` 请求；确认 localStorage 不新增记录 | 401 归类为未授权，留在设置页或打开编辑后端提示；错误凭据不写入 `setup/api-list`/`active-uuid`；正确凭据可入库并携带 Bearer；WS 带 `token` 且错误 token 有明确失败表现 | `node test/m1-regression.mjs`（覆盖错误/正确 HTTP `/version` 与面板请求鉴权、不入库）；`pnpm test:setup`（`/version` 401/secret/自动登录） | 模拟：已覆盖本地 401 与不入库；实测：真实内核的 API 401 弹窗、WS 鉴权/CORS、空密码行为 | ◐ 部分覆盖（WS 鉴权与活动后端 401 UI 未覆盖） |
| 2 | 切换节点与回读 | Selector 组至少 2 个节点；后端 `/proxies` 可读写 | 展开组并点击非当前节点；观察组头 `now`/延迟；等待重新拉取并刷新页面；抓包核对 `PUT /proxies/{group}` 与 `GET /proxies` | PUT 成功且 UI 乐观更新；重新拉取与刷新后仍为所选节点；失败时提示错误且不保留假状态 | `pnpm test:verify`（`Group-003` 切换节点与延迟刷新） | 模拟：覆盖乐观 UI 与 mock 重拉；实测：真实内核的 PUT 请求体、回读一致性、嵌套组与编码 | ◐ 部分覆盖（未独立断言 PUT/失败回读） |
| 3 | 切换内核后数据隔离 | 同时存在多个后端（Mihomo、sing-box Clash API、dae 或旧记录）；各自 mock 数据不同 | 检查混合列表迁移与刷新；切换活跃后端；检查旧连接/日志/流量/规则/配置是否残留、旧 WS 是否关闭、慢响应是否覆盖新数据 | 列表保留不可用/原生记录但绝不误当 Clash 探测；切换后清空并重新拉取各后端数据；旧请求/WS 不得写回新会话 | `node test/m1-regression.mjs`（覆盖旧列表迁移幂等、原生不探测、同步切换后请求归属与过期响应丢弃） | 模拟：旧列表/原生隔离已覆盖，需补长时间慢响应竞态与 WS 关闭用例；实测：真实多内核互切 | ◐ 部分覆盖（运行时数据隔离端到端未覆盖） |
| 4 | 重连去重 | 活跃连接/日志持续产生；可控制 WS 断开、恢复与重放 | 断开 `/connections`、`/traffic`、`/memory`、`/logs` 后恢复；检查连接行、已关闭列表、日志与曲线是否重复 | 连接按 id 去重、已关闭列表不重复、日志不重复追加、曲线无异常重复点；恢复后与内核一致 | 暂无（`test/mock-server.mjs` 无断线/重放控制，且无 `/logs` 消息） | 模拟：需扩展 mock 支持断线、重复快照/日志、`closed` 补发；实测：真实内核重连快照与日志补发语义 | ✗ 未覆盖 |
| 5 | 延迟 | 节点/组有历史；测速端点可用或可模拟成功/失败/超时 | 单节点测速；dashboard 模式逐节点写入；core 模式组测速重拉；检查排序、不可用状态、请求参数 | 延迟实时刷新并按测速 URL 分桶；失败显示不可用且不污染其他节点；重拉后排序/颜色正确 | `pnpm test:verify`（三种延迟写入路径，mock 固定值 999/延迟控制） | 模拟：已覆盖 UI 刷新；实测：真实测速成功/失败/超时、provider healthcheck、独立测速 URL | ◐ 部分覆盖 |
| 6 | 流量 | 有流量与连接推送；模拟 `/traffic`、`/memory`、`/connections` | 打开概览/代理页观察速率、总量、内存、连接数、组速率；模拟归零/断流/大数值/重连 | 按推送更新且字段缺失或归零不显示旧值/NaN；组速率按 chains 汇总不重复；切换后端清空重同步 | 暂无断言脚本（`test/mock-server.mjs` 可推送基础字段，`test/bench.mjs` 仅测帧率） | 模拟：需新增数据断言与 sing-box 载荷变体；实测：真实内核速率/总量/内存字段与单位 | ✗ 未覆盖 |
| 7 | 关闭单连接 | 存在至少 1 个活跃连接；连接页可操作 | 点击单行关闭按钮；核对 `DELETE /connections/{id}`；观察目标移入已关闭列表且其他连接不受影响；模拟失败 | 仅目标连接关闭；列表收敛且已关闭记录不重复；失败时有错误提示且不误删 | 暂无（`test/mock-server.mjs` 对关闭请求仅返回 `{}`，不改状态） | 模拟：需扩展 mock 删除指定连接并推送新快照；实测：真实内核关闭效果与错误响应 | ✗ 未覆盖 |
| 8 | 日志 | 后端有日志输出；可打开 `/#/logs` 并调整等级/暂停/过滤 | 订阅 `/logs?level=...&token=...`；验证多等级日志实时显示、暂停/搜索、保留上限、重连、切后端清空 | 日志实时追加且类型/内容正确；等级集合匹配内核能力；过滤/暂停生效；重连不重复；切后端清空 | 暂无（`test/mock-server.mjs` 无 `/logs` WS 消息；`test/mock-dae-server.mjs` 有 SSE 日志但未被任何脚本使用且非本三端） | 模拟：需增加 `/logs` WS 推送、等级过滤、重放与鉴权；实测：真实内核日志字段、等级枚举、断线行为 | ✗ 未覆盖 |
| 9 | 规则显示 | `/rules` 返回非空规则；可选测试 providers 404、规则集与禁用 | 打开 `/#/rules` 检查类型/payload/代理链与搜索、规则集 tab、禁用刷新；在 providers 404 下重复 | 规则顺序与字段正确展示、`route(x)` 正确处理、搜索命中；providers 404 时规则仍显示；空响应不崩溃 | `node test/m1-regression.mjs`（providers 404 下规则仍显示）；无规则集/禁用/搜索端到端脚本 | 模拟：已覆盖 providers 404 规则可见与 mock 规则数据；实测：真实规则字段差异、规则集、禁用接口；需补搜索/规则集/禁用回归 | ◐ 部分覆盖 |

## 本轮未验证项

- 修改源码后，应重新构建并复跑 `--dist`。源码模式额外覆盖同步切换，产物模式通过设置页核对版本与操作入口。
- 首版九项中的重连去重、流量、关闭单连接、日志端到端，以及节点回读/切换内核运行时数据隔离
  仍缺少脚本覆盖或仅部分覆盖，详见上表。
- sing-box 原生 gRPC-Web 仍不在当前实现范围；M1 只验证 sing-box 版本识别、混合列表保留/不探测、
  providers 404 兼容与鉴权边界，不宣称恢复原生 gRPC-Web。
- 所有结论来自本地模拟与源码静态路径，真实 Mihomo / sing-box 的 CORS、WS、字段差异与错误码仍需
  在隔离测试环境用真实内核另做实测。
