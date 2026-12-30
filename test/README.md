# 概览卡片顺序回归

保留的 `overview-card-order.mjs` 使用本地 sing-box 模拟服务、临时浏览器配置和指定的已解包目录。用 `CHROME_BIN` 指定 Chromium 可执行文件。脚本沿用 beta 版存储和页面选择器，实测不适用于当前 Rust 页面。

```sh
node test/overview-card-order.mjs --dist /path/to/extracted/dist
```

旧 Vue 测试、构建说明和 M1–M3 记录见 [a10d6f5e 的 test 目录](https://github.com/suming1992/nodekeep/tree/a10d6f5e3af456ac2321056fed8ca3863d852722/test)。当前离线发布自测和本机核包见[发布流程](../docs/release-process.md)。
