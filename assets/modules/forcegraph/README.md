# forcegraph Addon module

`crates/forcegraph` 的 wasm 边界。图形逻辑仍在 Rust/wasm 里；本目录只把它包装成
Addon 契约（ADR 0061）：

```text
mount(el, data, host, options) -> ctx
update(ctx, data) / apply(ctx, delta) / resize(ctx, w, h) / unmount(ctx)
```

`data` / `delta` 是宿主编码的 `acc` 值层字节（ADR 0080）。`apply` 是增量路径：每次只合并一行
delta，不重发历史；`update` 仅保留给没有 `updates` 的模块兼容。delta 可以带
`nodes` / `links` / `focus`，也可以只带 `theme: "light" | "dark"`——主题是表现层，
不进累积快照，改的是宿主 `data-theme` 与调色板，不移动布局。

挂载失败（WebGL2 不可用）时宿主元素带 `data-forcegraph-failed="webgl2"`。

构建，产物放在 `crates/ui_leptos/assets/forcegraph/`（该目录不在 git 中）：

```sh
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir pkg \
  target/wasm32-unknown-unknown/release/forcegraph_module.wasm
cp pkg/forcegraph_module.js pkg/forcegraph_module_bg.wasm index.js \
  ../../../crates/ui_leptos/assets/forcegraph/
```

`wasm-bindgen` CLI 与 `Cargo.lock` 的 `wasm-bindgen` 版本必须一致；Dockerfile
用同一个版本构建。示例：`examples/yaml/21.forcegraph.addon.yaml`。