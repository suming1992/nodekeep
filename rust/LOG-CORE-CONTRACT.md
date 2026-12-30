# 日志核心接入契约

以 beta.8 `179e2c9ce34185d0c0a513f50399ce412d009cf2` 的 sing-box 日志订阅、缓冲与导出为准。原生 Cargo 和日志 WASM 直接编译同一个 `log-core.rs`，没有第三方 Cargo 依赖。WASM 沿用日志卡片的单实例、内存上限、页面挂载与释放生命周期。

本文记录历史 Vue 接入。下文的 src、test 和 pnpm 命令均以 [a10d6f5e 的完整检出](https://github.com/suming1992/nodekeep/tree/a10d6f5e3af456ac2321056fed8ca3863d852722) 为准。当前树可从根目录执行 `cargo test --offline --locked --manifest-path rust/Cargo.toml`。

## TypeScript

从 `src/components/logs/log-card-renderer.ts` 导入：

```ts
type LogCoreRecord = Readonly<Log & { time: string; wireLevel?: number }>

type LogCoreCommand = { generation: number } & (
  | { kind: 'start'; level?: string; paused?: boolean }
  | { kind: 'batch'; rows: readonly LogCoreRecord[]; reset?: boolean }
  | { kind: 'flush'; maxRows?: number }
  | { kind: 'pause'; paused: boolean; maxRows?: number }
  | { kind: 'clear' }
  | { kind: 'stop' }
)

type LogCoreResult = {
  rows: LogWithSeq[]
  changed: boolean
  schedule: boolean
  cancel: boolean
}

createLogCore(): { dispatch(command: LogCoreCommand): LogCoreResult }
LOG_CORE_REFRESH_MS = 500
```

- 用一个控制器管理一条订阅。每次新订阅（含级别切换）递增正整数 `generation`，在注册回调之前发送 `start`。定时器和传输回调捕获对应代次。旧代次、已停订阅及重复的 `start` 没有副作用。 `start` 重置历史和序号，默认 `info`、未暂停。
- `batch.rows` 使用传输原顺序。调用方提供 beta.8 映射后的 `type`、格式化的 `time` 和处理过的 `payload`。传入 `wireLevel`（sing-box protobuf 原始 int32）时，用它进行门槛判断，保留 beta.8 对未知枚举的行为。省略时使用规范行级别。订阅门槛支持七级、`warn` 别名和 `silent`，无效门槛默认 `info`。
- 调用方沿用 beta.8 的 500ms lodash throttle（leading/trailing）及当前保留设置。收到结果时先处理 `cancel` 取消该订阅的 throttle，再按 `changed` 更新 Vue 日志，最后按 `schedule` 调用 throttle。定时器回调发送 `flush`，传执行时的 `maxRows`，默认 1000。 `rows` 是最近一次发布的新至旧数组，请以只读方式使用。页面搜索、隐藏条件和级别/类型筛选只作用于视图。导出直接使用发布数组的原顺序。
- `batch.reset` 使用传输 reset 或重连首包信号，清除历史和待刷新行，保留序号，先取消旧调度再为本包安排刷新。空行或全部被门槛拒绝的普通包不调度。暂停期间合格行消耗序号但不入待刷新队列；暂停前的队列保留，恢复立即发布一次并取消旧调度。 `clear` 丢弃历史及待刷新队列，保留序号和订阅。 `stop` 还使代次失效。
- `getLogWasmDiagnostics()` 保留旧字段。 `calls.core` 计有效命令实际尝试 WASM 的次数，包含 trap；`core.batches` 计成功提交的 WASM batch（含全拒绝或空包）；`core.admitted` 计这些批次进入待刷新队列的行，不计暂停期间消耗的序号。返回值是统计快照。 `setLogWasmForcedFailure('core')` 在 Rust 已处理命令、TS 尚未提交时触发 trap。

## 提交、恢复与资源

Rust 决定订阅接纳、序号、待刷新队列、保留截取和发布时机。正常路径的 TS 根据 Rust 增量提交镜像，存放代次和活动状态、订阅门槛、暂停状态、历史、待刷新队列和已消耗的最大序号。入库增量只含当前批次的新行索引和序号，发布时按 Rust 给出的保留长度构建 Vue 数组。定时器仍在调用方，同一 dispatch 返回的 cancel/schedule 只执行一次。

每个同步 dispatch 在 WASM 的结果成功解码后提交 TS 镜像。加载未完成或失败时直接从镜像运行 TS。trap 或增量解码失败时释放当前 WASM，从故障前的镜像运行同一条命令一次。调用方直接使用返回结果；原订阅和定时器继续驱动同一控制器。首次使用新 WASM 实例时从镜像恢复一次；多个控制器共享实例时切换控制器同样恢复镜像。历史和待刷新队列只在恢复时整批传入 WASM。

新 WASM ABI 复用 `prepare_log_card` 和 `log_operation_output`。 `restore_log_core(generation)` 写入完整镜像，`apply_log_core(kind, generation, limit, hasLimit)` 应用一条命令并返回增量字数。文本以 UTF-16 原码元传输；u32 用两个小端 u16 字，序号用四个字。调用方使用上述 TypeScript API，避免依赖二进制布局。

## 已发布历史的类型与级别摘要

```ts
getLogSummarySnapshot(logs: readonly LogWithSeq[]): symbol | undefined
summarizeLogTypesWithWasm(
  logs: readonly LogWithSeq[],
  token?: symbol,
): { types: string[]; counts: Record<string, number> } | null
```

在消费端取实际发布的数组，用同一个数组调用两处接口，例如
`summarizeLogTypesWithWasm(rows, getLogSummarySnapshot(rows))`。取证和摘要应在同一次同步计算内，
在 `changed` 的结果已经交给视图之后执行。沿用原始只读数组身份，例如从 `shallowRef` 取值。
筛选、拷贝、响应式代理或另建的空数组走旧打包路径。接入层需把可选参数传到 WASM 摘要接口，
并保留当前返回 `null` 时的 TS 摘要、级别排序和视图处理。切页重新挂载后，从当前数组重新取证；
在新实例完成一次有效发布前，摘要仍走打包或 TS。当前前端调用均可继续省略凭证。

凭证是 JS 新建的唯一 `Symbol()`；活跃渲染器内部持有该凭证和确切的数组引用、代次与 Rust
发布版本。发布数组与行在运行时冻结。核心命令使用同步、稳定的值记录，调用方按只读契约消费
结果。普通 batch 只改变 pending 和序号，暂停也保留最近的已发布历史与凭证。恢复发布、flush、
清空、重连首包 reset、start 都在提交新的数组时作废上一凭证。stop 作废凭证，停订阅的结果不
签发新凭证。释放或更换实例以及切换核心控制器时立即作废；`restore_log_core` 恢复历史和 pending，
但不会签发凭证，也不推进发布版本。恢复后需等下一次有效发布。

`apply_log_core` 增量的第 10–13 个 u16 字（下标从零开始）是小端 u64 发布版本，随后是每行
6 字的索引和序号。0 表示无发布。实例内版本只在 Rust 产生发布增量时推进，跨 restore 和
start 继续递增，溢出触发 trap。Rust 运行及解码完成，并通过强制 core trap 检查后，TS 才提交镜像
并绑定新凭证。旧凭证不会指向已变更但尚未由 TS 提交的 history。若 core trap，释放实例，从故障前
的 TS 镜像应用同一命令，继续历史及序号。

JS 同时验证活跃实例上的凭证和确切数组身份。WASM ABI
`summarize_log_history(generation: f64, revision: u64) -> usize` 在 JS 调用时对应
`(generation: number, revision: bigint) => number`。Rust 只在活动代次及本实例当前可用的
发布版本均匹配时读取 `history`，返回与 `summarize_log_types()` 相同格式的输出字数。
直读无输入缓冲写入，仅传两个标量，pending 不参与。Rust 返回 0 表示拒绝。缺省、伪造、
陈旧、跨代、跨实例或数组身份不匹配的凭证均走旧 `type`/`payload` 打包路径。
加载未就绪、实例已释放或摘要 trap 时返回 `null` 供 TS 承接，强制 `summarize` trap
仍覆盖两个入口并释放实例。两条 WASM 路径共用 Rust 聚合、输出编码和 TS 解码，以保留
UTF-16 分类排序、级别顺序、未知级别首次出现顺序及数字键和 `__proto__`、
`constructor`、`toString` 的自有键语义。

`getLogWasmDiagnostics()` 保留原有字段，新增四个顶层累计计数。 `summarizeDirectHits` 计
Rust 接受凭证并返回输出的次数；`summarizePackedCalls` 计完成摘要打包并调用旧入口的次数；
`summarizePackedBytes` 计这一路径实际写入的字节（含行数及字符串长度字段）；
`summarizeMismatches` 计带凭证请求在活动实例的 JS 或 Rust 校验被拒的次数。
`calls.summarize` 计两个 WASM 摘要入口的调用总数。Node 用同一份 180 行发布历史实测，
打包路径调用 1 次，写入 308,024 字节；直读调用 1 次，输入打包 0 字节，输出逐项一致。

## 在历史检出中复建与检查

在仓库根目录运行，使用已安装 wasm32-unknown-unknown 目标的 Rust 1.100.1。

```sh
build_dir=$(mktemp -d)
for output in first second; do
  rustc +1.100.1 --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
    -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
    -C link-arg=--max-memory=16777216 rust/log-card-render.rs \
    -o "$build_dir/$output.wasm" || exit 1
done
cmp "$build_dir/first.wasm" "$build_dir/second.wasm" &&
  install -m 644 "$build_dir/first.wasm" src/components/logs/log-card-render.wasm
wc -c src/components/logs/log-card-render.wasm
shasum -a 256 src/components/logs/log-card-render.wasm
git ls-files -s src/components/logs/log-card-render.wasm
cargo +1.100.1 test --offline --manifest-path rust/Cargo.toml
node test/log-wasm-ops.mjs
pnpm type-check
pnpm exec eslint .
```

候选产物为 46,031 字节（beta.12 为 45,118 字节），SHA-256 为 `6ca760b50e33f9150cd795e821de64cca9674d073ec1216f667c4712f79a4ca6`。WASM Git 文件模式为 `100644`。

`rust/tests/old_numbering.rs` 独立复现 grayling `bba84f97` 原型先编号再筛选的旧行为。默认 info 的 A/debug B/C 输入显示 3 C、1 A，TSV 含 2 B。Cargo 和 WASM 测试用同一输入验证 beta.8 结果显示并导出 2 C、1 A。
