# 0069 — 语义色角色分两层，语义层内分基础段与派生段

状态：Accepted（2026-12-16）。取代 ADR 0055 的颜色面。

## 问题

ADR 0055 用色相给六个调色板名字命名（`accent`／`primary`／`secondary` 加三个状态名），并且每个角色
只有一个 `--tone`。它优化的是变量个数，不是角色。两个实测问题：

- `--primary` 其实是浅黄高亮，`--accent` 才是青绿操作色，名字和组件用途相反；角色只能画文字、边框、
  阴影，不能当背景并配出可读的前景文字（没有配对的 `on-*`）。
- `--border` 在 `:root` 上合成，`var(--border-color)` 在那里只代入一次；子元素覆盖
  `--border-color` 到不了它（`.accent.is-border` 算出来是 secondary 灰）。

## 决定

1. **两层。** `@layer semantic` 放颜色角色与形式／字体旋钮；`@layer semantic` 内部再分两个 `:root`
   段：**语义基础**（宿主可整体替换，直接值或 `light-dark()` 对 `--bg`/`--fg`）与**语义派生**
   （从基础算出来，不是设置项）。组件与工具类只读语义名。运行时没有色相色板层：主题就是一组语义
   值，gruvbox 式的黄底可以直接命名成 `--bg`，不必对着名字撒谎。
2. **角色成对。** `--primary`／`--on-primary`、`--secondary`／`--on-secondary`、`--accent`／
   `--on-accent`、`--disabled`／`--on-disabled`、`--warn`／`--on-warn`、`--error`／`--on-error`，再加
   `--border-color`。青绿操作色挪到 `--primary`；浅黄高亮挪到 `--accent`。对比色显式给值，不靠
   `color-mix` 猜。语义基础段现在有三十一片叶子、分四块（ADR 0070，2026-12-17 由 ADR 0076 扩出动效块）；颜色块十三个角色，`--bg`／`--fg` 在排版块里，设置成员有值时按单值覆盖。
3. **派生值留在派生段。** `--surface`、`--muted-fg`、`--wash`、`--ring`、`--ink`、`--gloss`、
   `--shadow-color`、`--shadow-ink` 与五个字号台阶在第二段。`--surface` 直接混合成对的 `--bg`／`--fg`
   （一次 `color-mix`，不再套外层 `light-dark()`）。没有 `--border` 简写：每个消费点自己拼
   `--border-width`、`--border-style`、`--border-color`，所以局部改 `--border-color`（或 `--tone`）
   能到达边。子树覆盖不会重算根上的派生值，所以 `.inverse` 直接写
   `color: var(--bg); background-color: var(--fg)`。
4. **涂色位与特质分开。** 角色通过 `.text`、`.is-border`、`.is-shadow`、`.fill`（背景加 `on-tone`）
   或 `.is-highlight:hover` 涂色。内边距（`pad-x-sm/md/lg`、`pad-y-sm/md/lg`）、边框（`is-border`／`is-borderless`）、
   阴影（`is-shadow`）、反转（`.inverse`）仍是单独的类，不塞进颜色角色。
5. **测试守着边界。** `tests/tokens.rs` 读 `@layer semantic` 的两个 `:root` 段：基础段是三十一个设置项
   （叶子，或 `--bg`/`--fg` 用 `light-dark()` 成对值）；派生段与它不重名；语义层之外的规则
   不写颜色字面量。`type_variants.rs` 把 `muted` 跟到 `--muted-fg`。设置表导出三十一个基础叶子、分主题／排版／装饰／动效四组，并
   逐条说明表外的令牌。

## 后果

- 设置页画十三个带语义标签的颜色控件，不再用色相标签。
- 按钮默认走 `primary` 角色；导航栏的无边框填充按钮是 `primary` + `fill` + `is-borderless`，导航栏
  由导航栏和导航栏下方的 body 容器各自带 `pad-x-lg`；根 shell 无内边距。
- `reflux.css` 不再需要角色边框兜底和图片 `object-fit` 兜底，两者都回到 `trait.css`（`.is-border`
  直接读成分；全局 `img` 设 `object-fit: contain`）。
- 按钮暴露组件域变量（`--button-bg`、`--button-fg`、`--button-border-*`、`--button-radius`），
  缺省读语义角色；宿主可以只重画按钮，不必新造语义令牌。
- `@layer options` 与 `@layer tokens` 不再是独立两层；宿主覆盖写在
  `@layer semantic { :root { … } }`。
