# ADR 0058: 槽的生命到它所属的那次绘制为止

状态：已接受
日期：2026-12-08
仓库：fluxen

## 背景

三张槽表都在 `Ctx` 上，按装的东西命名：`data`（`set` 写）、`list`（`append`/`remove`/`move` 写）、`vals`（裸 `Value`）。每个槽是**第一次被引用时**才建的——`slot_for_list` / `slot_for_data` / `slot_for_value` 查不到就 `RwSignal::new(...)` 挂到根 Owner 下，再 memoize 进表；外层 map 用 `get_untracked` 读，所以键集合变化不会打扰任何读者。监听是 Leptos 反应式：组件读 per-slot 的 signal，写时只唤醒读过它的组件。宿主另有一条缝（`hooks.slots` + `pending` + `drain_slots`），按名字合并后在本帧之外回调。

这套机制里没有删除路径：表只增不减。一个页面每次翻页（SDK 侧先 `remove` 掉旧行、再往新名字里 `append`），就会留下一个空条目；一次会话的导航次数就是条目数。行清了、键还在，这不是「SDK 忘了撤」，是 wire 上没有能让键离开的操作。

## 决定

**加一条丢弃槽的操作：`{"action": "drop", "slot": "<名字>", "kind": "list" | "data" | "value"}`。**

- `kind` 必须显式：同一个名字可以同时存在于不同域（三张表是独立的），猜会删错表。
- 语义是「这个名字离开表」。之后的读者按「第一次引用」的规矩重新建一个空的——正是新一次绘制想要的状态。
- 名字的所有权在 SDK：槽名是它创建的，所以也只有它知道什么时候死。渲染端不做任何推断（不扫树猜「新树还引用哪些槽」——今天树通过 `source.slot` 引用，明天可能有 sink、模板展开，扫漏就是悄悄清掉别人在用的槽）。

## 后果

- 一次绘制的槽随这次绘制结束：翻页时 SDK 对它这一版创建过的列表槽发 `drop`，条目数封顶于「页面里的槽个数」，不再随导航增长。
- `crates/ui_core/src/ctx.rs` 的反向测试 `a_drop_ends_a_slots_life` 钉住语义：`drop` 之后表里没有这个名字，重新读它是空的。
- 三张表各有**自己的**生产者，因为「谁要过这个名字」各自知道：`list` 是 SDK 的 `tiles`（行和名字一起结束）、`data` 是绑定的那几类（字段绑定、区域、页面自己的 `set` 槽）、`vals` 是树里 `scope: local` 的 source/sink（effector 记下它画过的名字，翻页时发 `kind: "value"`）。删除键的能力与域无关，所以 `drop` 只有一个动词，`kind` 只是说去敲哪张表。