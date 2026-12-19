# 0070 — 主题、排版、装饰、动效：语义基础段的四块

状态：Accepted（2026-12-16；2026-12-17 由 ADR 0076 扩出动效块）。把 ADR 0069 的颜色角色扩展成整个令牌面。

## 问题

基础段是长出来的：主题色、形式旋钮、字旋钮混在一起；“只用内边距”这条原则仍让每个容器都带留白，
却没说留白归谁，也没有行距、缩进、留白、阴影浓度、模糊这些令牌。

## 决定

1. **语义基础段分四块**（三十一个叶子，全部是可设置令牌）：
   - **主题**（13 色）：`primary`/`on-primary`、`secondary`/`on-secondary`、`accent`/`on-accent`、
     `disabled`/`on-disabled`、`warn`/`on-warn`、`error`/`on-error`、`border-color`。主题只拥有颜色
     角色；装饰与排版从不自写颜色。
   - **排版**（7）：`fg`/`bg`（文字与页面端点，缺省是 `light-dark()` 成对值）、`font-size`、
     `font-family`、`line-height`、`indent`、`pad`（留白）。
   - **装饰**（7）：`round`、`input-round`、`border-width`、`border-style`、`focus-width`、
     `shadow-opacity`、`blur`。
   - **动效**（4，ADR 0076）：`motion-duration`、`motion-easing`——所有效果特质读取的缺省节奏；
     以及 `frame-fade-duration`、`frame-fade-easing`，槽绑定 frame 的一次性闪动（ADR 0027）。
   派生段十七个：`surface`、`muted-fg`、`wash`、`ring`、`ink`、`gloss`、`shadow-color`、
   `shadow-ink`、`pad-sm`、`pad-md`、五个字号台阶与 `motion-fast`／`motion-slow`。
2. **留白归排版。** 全面禁用 `margin`。`padding` 是排版特质：文字、按排版壳包裹的图标+文字组合、
   输入框的文字编辑区。媒体节点（图片、图表、视频）单独存在时没有 padding，占可用空间并保持宽高比；
   与文字同处时共享文字壳的 padding。兄弟间距用 flex/grid 的 `gap`；居中用对齐；点击热区用最小尺寸；
   滚动条空间用 `scrollbar-gutter`。滚动容器为露出阴影/焦点环所需的自身 inset 归滚动特质，不借排版；
   安全区 inset 归环境特质；浮层偏移归定位（`inset`、`calc`），不是 margin/padding。
3. **不要表格。** accrete 的 table 一族已经删掉；数据布局用 `grid`/`tiles`。需要无障碍表格内容时输出
   Markdown，不做 HTML table。
4. **阴影与模糊是装饰令牌。** `--shadow-ink` 读 `--shadow-opacity`；`.is-glass` 读 `--blur`，弹层遮罩
   取它的 0.6 倍。`--border` 简写保持删除：边框直接拼宽、线型、颜色。
5. **测试与设置面一致。** `tests/tokens.rs` 数出 31 个基础叶子和 17 个派生名；`type_variants.rs` 读
   行距令牌；设置表把 31 个叶子分进四组，共 32 个控件（含 `sketch`）。基础叶子喂派生值时，浏览器侧
   表在区域根上重算对应派生值。

## 后果

- 设置页四块：主题、排版、装饰、动效。`--pad` 驱动 `.box`、`pad-x-sm/md/lg`、`pad-y-sm/md/lg`；
  `--line-height` 驱动正文与标题的更紧行距；`--indent` 驱动树与分组列表的缩进。
- 纯媒体盒可以零 padding；旧的“容器内边距”通则退场。
- wiki（`css-without-a-framework`）与 reflux／reSKILL 设计说明沿用同一套词汇。
