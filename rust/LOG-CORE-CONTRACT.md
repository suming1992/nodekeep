# 日志核心接入契约

以 beta.8 `179e2c9ce34185d0c0a513f50399ce412d009cf2` 的 sing-box 日志订阅、缓冲与导出为准。原生 Cargo 和日志 WASM 直接编译同一个 `log-core.rs`，没有第三方 Cargo 依赖。WASM 沿用日志卡片的单实例、内存上限、页面挂载与释放生命周期。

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

## 复建与检查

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
cargo +1.100.1 test --manifest-path rust/Cargo.toml
node test/log-wasm-ops.mjs
pnpm type-check
pnpm exec eslint .
```

候选产物为 45,118 字节，SHA-256 为 `f4c43df19bc8f51ba5fab9836f984dd649ba50aa8628c6e79724700eb95f1540`。WASM Git 文件模式为 `100644`。

`rust/tests/old_numbering.rs` 独立复现 grayling `bba84f97` 原型先编号再筛选的旧行为。默认 info 的 A/debug B/C 输入显示 3 C、1 A，TSV 含 2 B。Cargo 和 WASM 测试用同一输入验证 beta.8 结果显示并导出 2 C、1 A。
