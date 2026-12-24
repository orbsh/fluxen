# 0092 — 默认朝向是组件元数据

Status: **Accepted**（2026-12-24，已实现）。验证：`cargo test --workspace` 全绿；`default_col_metadata`
集成测试检查五个纵向组件及其余组件为 false；`class::tests::col_follows_the_component_metadata_and_horizontal_override`
检查 `common_internal`。

## 背景

`crates/ui_core/src/class.rs` 里的 `common_internal` 用一个硬编码类型名列表决定哪些组件默认加 `col`：

    t != "Tiles" && ["Box", "Frame", "Entry", "Text", "Tab", "Picker", "Tree"].contains(&t)

这份列表在渲染器里复制了一份组件集合的知识，并已和组件集合漂移（`Box` 和 `Tab` 早就不在 Accrete kind 里），而且新组件的默认朝向在组件定义处完全不可见。组件类型本身已经通过 `AccreteOps`/`Classify` 携带元数据；默认轴向也应该放在那里。

## 决定

1. **`AccreteOps` 增加 `fn default_col(&self) -> bool { false }`**——组件元数据：“本组件根元素默认是纵向单元（`col`），除非 attrs 写了 `horizontal: true`”。缺省 false。
2. **组件在自己的 struct 上声明**：`#[cfg_attr(feature = "ops", ui_acrete(default_col = "true"))]`。`AccreteOps` derive 读取这个标记并生成方法；`Accrete` 枚举的 impl 把每个 variant 的 `default_col` 转发给内部类型，所以解析出的节点不用渲染器 match 就能回答元数据。
3. **纵向组件声明 true**：`Frame`、`Entry`、`Text`、`Picker`、`Tree`。其余保持 false 默认：`Tiles`（自己管理轴向 class）、`Loom`（旧 `case` class 是显式的）、`Input`、`Button`、`Link`、`Svg`、`Path`、`Upload`、`Addon`、`Image`。
4. **`common_internal` 查询元数据**：`vertical = accrete.default_col()`，然后 `attrs.horizontal == Some(true)` 强制 false，再压入 `col`。没有类型名列表，也没有 `get_type` 字符串比较。
5. 该标记只是 Rust 编译期元数据；不是 wire 字段，不出现在 JSON/schema 里。

## 为什么不

- **保留列表只修死名字**：下一个组件仍然要记得去改另一个 crate 的文件；元数据放组件定义处才有更短的反馈环。这份列表已经漂移过一次。
- **放到 `Attr`/`Classify` 上**：朝向是组件类型的属性，不是这个节点 `attrs` 的属性；没有 `attrs`（或 `attrs: None`）的组件仍然有默认朝向。`Classify` 是每节点的 class/selector 视图；`AccreteOps` 是静态节点元数据的家。
- **新增 wire 字段**：组件默认值不是页面数据；生产方不应该每个 frame 都写 `default_col: true`，旧帧也必须继续解码。

## 后果

- 新组件在类型旁声明 `default_col`；忘了就是非纵向默认（显式 false），不再是渲染器里看不见的例外。
- `common_internal` 不再导入组件列表；它只问节点和它的 attrs。
- 宏 helper 属性 `ui_acrete` 新增 `default_col` 键（现有 `has_id`/`skip` 键不变）。
