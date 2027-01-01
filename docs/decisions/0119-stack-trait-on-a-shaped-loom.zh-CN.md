# 0119 — 输入模板 stack trait 也适用于有形的 loom

[English](0119-stack-trait-on-a-shaped-loom.md) | 简体中文

- 状态：**Accepted**（2027-01-01，已实现）
- 范围：`component.css` 的 stack trait 选择器、`loom_layout` 契约测试、文档

## 背景

ADR 0101 为输入模板引入响应式 `stack` trait：模板根写 `.stack`、操作组写 `.stack-actions`，字段盒（`.input-box`）是命名的 `input-box` 容器。它当时只认一个容器的前提是普通单层 frame 不能查询自己的宽度。

ADR 0115 随后把 `loom` 做成有形的容器（`box`、统一内边距、stack 布局）。页面若想让表单盒自己拥有边框和内边距，就不再需要用输入模板做布局：composer 迁移（reSKILL ADR 0017）把可见盒放到 `#send` loom 上，把输入框、前缀贡献和发送按钮放进去。如果 stack 规则仍只认 `.input-box`，这个有形的 loom 就没有办法把内容和操作放在一行、并在窄宽度下切成列。

## 决定

stack trait 的尺寸容器是拥有布局的那个盒：`.input-box`（输入框模板，不变）或 `.loom`（有形的 loom 根）。原先点名 `.input-box` 的同一套规则同时点名 `.loom`：

1. `:where(.input-box, .loom):has(> .stack)` 是 `input-box` inline-size 容器（容器名仍为 `input-box` 保持兼容；形状就是「拥有布局的盒」）。
2. `:where(.input-box, .loom) > .stack` 是单行 flex 根，直接内容子项可伸缩，`.stack-actions` 固定。
3. 在 `@container input-box (max-width: 24rem)` 内，loom 的直接非操作子项与 `.input-inner` 一起变成 `flex: 0 0 auto`、拉伸对齐，操作组变为 `align-self: flex-end`。输入模板路径不变。
4. 多行钩子（`textarea[data-multiline="true"]`）同样在任何宽度将 `.loom > .stack` 切为列方向；直接非操作子项变成 `flex: 0 0 auto`，内容纵向生长。

不改 wire、schema 或协议：`classes` 本来就携带 `stack`/`stack-actions`，loom 本来就携带 `box`。现有输入模板 stack trait 不动。

## 为什么不

- **只在输入框上保留 trait，composer 用产品 CSS 复写。** 每个带操作组的有形 loom 表单都得在自己的样式表里重复容器查询和多行折叠规则。
- **把 loom 根本身当作 `.stack` flex 根（不要子模板 frame）。** CSS 容器查询不能改变被查询容器自己的 flex 方向；flex 根必须是被查询盒的子节点。
- **用 `LoomAttr.stack`（永远纵向）做 composer。** 它没有响应式切换，也没有操作组契约。

## 结果

- 带直接 `.stack` 子节点的有形 loom 获得响应式横排/纵排与多行折叠；没有 `.stack-actions` 的 `.stack` 仍会堆叠，但不会自动归组操作。
- 现有输入模板规则和容器名不变；页面无需改动。
- 测试：`crates/ui_core/tests/loom_layout.rs` 钉住合并后的选择器和 loom 多行规则。
- `component.css` 末尾追加的 shaped-loom/chips/tag 规则现在位于 `@layer components` 内；之前这段未入层拖尾会盖过产品样式表（reSKILL 的 `.loom.rx-composer-field` 圆角、边框和内边距被 `.loom.boxed` 覆盖），现已收回到层内。
