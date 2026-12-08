# ADR 0057: 语义变体由样式表命名，页面只写变体名

状态：已接受
日期：2026-12-08
仓库：fluxen

## 背景

MVVM 的 `variant=` 是一条「变体名 → 类字符串」的表：页面只说意图（`muted`、`heading-1`），类串归样式表所有。本仓库今天只有工具类——`text-xl` 是尺寸档、`is-card` 是效果、`secondary text` 是「角色 + 画在哪」的两词组合——没有一个能一条表项对一个类。页面若自己拼 `secondary` + `text`，变体通道就退化成页面写类串，令牌表也就没有存在的意义。

## 决定

**语义变体由本仓库的样式表命名，一格一个类，与 `.text` 并列。**

- 位置：`@layer components` 的 `:where(.text)` 里，与 `.bold` 同列。文本节点必带 `.text`（`widgets/text.rs` 把它放进 class 列表），所以变体类单独出现在 `attrs.class` 里就能生效。
- 名字：`heading-1` / `heading-2` / `heading-3` / `muted` / `danger`。
- 为什么不是 `is-*`：`is-` 前缀在本仓库的语法里承诺「不改布局」；标题改字号就是改布局，所以它走 `.bold` 那一路——只在与基类同用时才有意义的修饰词。
- 尺寸读 token：`--size-sm/md/lg/xl/xxl` 进 `@layer tokens`，`text-*` 工具类和标题同读一份。此前 `text-*` 的尺寸是各自的裸值，标题再抄一遍就是第二份真相。
- 颜色只走角色：`muted` → `var(--secondary)`，`danger` → `var(--error)`，一个色值都不写。

## 后果

- 令牌表可以一对一如实映射（`text.muted → "muted"`），页面里永远不出现类串。
- `crates/ui_core/tests/type_variants.rs` 把名字钉在画法上：改名、换档、写裸色值都会红。
- 没做 `code`：仓库没有等宽字体栈，凭空加一个字体族等于替设计做主。要用时先把字体栈作为 token 加进 `@layer options`，再给变体。
- 变体表本身（谁声明、怎么随场地下发）是场地侧的事，不在这份记录里。