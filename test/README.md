# Beta 原生回归

使用本地合成 sing-box gRPC-Web / grpc-websockets 数据和临时 Chromium 浏览器配置。通过 `CHROME_BIN` 可指定浏览器可执行文件。构建与产物回归使用同一 `VITE_NODEKEEP_UPDATE` 值。

```bash
pnpm type-check
pnpm test:unit
node test/proxy-group-aggregation.mjs
VITE_NODEKEEP_UPDATE=nodekeep pnpm build
VITE_NODEKEEP_UPDATE=nodekeep node test/m2-regression.mjs --dist
VITE_NODEKEEP_UPDATE=nodekeep node test/m2-regression.mjs --dist --mobile
VITE_NODEKEEP_UPDATE=nodekeep node test/m3-regression.mjs --dist
VITE_NODEKEEP_UPDATE=nodekeep node test/m3-regression.mjs --dist --mobile
node test/m3-compat.mjs --dist dist --update nodekeep
node test/m3-compat.mjs --update disabled
```

- M2 覆盖鉴权、探测、代理切换与确认回读、后端会话隔离。
- M3 覆盖测速、连接、流量、日志、重连、旧配置拒绝及零探测。M2 和 M3 均可用 `--mock-only` 单独验证本地模拟协议。
- M3 可以用 `--singbox-only --stream-speeds --wasm-load-failure` 回放 WASM 加载失败后的 TS 降级。用 `--beta-storage-only --dist` 回放同源隔离时，设置 `NODEKEEP_STABLE_TEST_DIST` 指向已验证的 v3.32.5 构建。设置 `NODEKEEP_BETA_TEST_DIST` 可指定 M2/M3 构建目录。
- 面板更新回归检查原生后端零升级请求、设置里的 Releases 链接和旧偏好值隔离。

[M1](./M1-REGRESSION.md)、[M2](./M2-REGRESSION.md) 与 [M3](./M3-REGRESSION.md) 记录历史版本的协议范围及证据。
