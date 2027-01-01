# Changelog

## v0.11.7 — 2027-01-01

English:
- Every touch preview surface follows the touch point on every move and stays clamped inside the viewport edges (4 px margin): the slider card, the number-stepper card and the colour panel stay 12 px above the finger and pin to the nearest edge instead of leaving the screen.

中文：
- 每个触屏预览面都随触点每次移动跟随，并被夹在视口边缘内（留 4 px 边距）：滑杆卡片、数字步进器卡片和颜色面板始终位于手指上方 12 px，靠近屏幕边缘时顶在边缘而不会出界。

## v0.11.6 — 2027-01-01

English:
- Touch colour editing reuses the pointer colour panel above the finger (same `.color-panel is-card` with head, three L/C/H rows and rough border), replacing the compact channel list. Movement is classified per segment by the 45-degree diagonal boundaries: horizontal (`|dx| >= |dy|`) edits the active slider, steeper vertical advances the highlighted row in 40 px steps with wrap; the active row carries `.touch-active`. The pointer panel's face-header hiding rule is scoped to the pointer panel so the touch panel does not hide the read header.

中文：
- 颜色触屏编辑在手指上方复用指针颜色面板（同一个 `.color-panel is-card`，带表头、三条 L/C/H 行与手绘边框），取代紧凑通道列表。移动按每段位移的 45° 对角线分界：水平（`|dx| >= |dy|`）改当前滑杆，更陡的垂直移动以 40 px 步进循环高亮选择滑杆行；当前行带 `.touch-active`。指针面板隐藏 face 表头的规则限定在指针面板内，触屏面板不会隐藏读形态表头。

## v0.11.5 — 2027-01-01

English:
- Touch hold-to-edit surface (ADR 0120; PLAN 66 in progress): on touch, rest on a value row for 250 ms and drag horizontally to preview; lifting commits the field once with `Emit::IMMEDIATE`, and `pointercancel` restores the previous value. Implemented for the picker slider (the whole row maps `min..max` with step quantizing; the native range is guarded during touch so contact cannot jump it), the number stepper (10 px per unit) and the colour field (vertical 40 px channel cycling over L/C/H, horizontal edits the active channel). The top-layer `touch-surface` card opens 12 px above the touch point without moving the read shape. Pointer type is read per event (ADR 0079); mouse and pen are unchanged, and a quick tap still clicks (the colour panel opens).

中文：
- 触屏按住编辑输入面（ADR 0120；PLAN 66 进行中）：触屏上按住数值行 250 ms 后水平拖动预览，松手以 `Emit::IMMEDIATE` 写一次字段提交，`pointercancel` 恢复原值。已用于 picker 滑杆（整行映射 `min..max` 并按 step 量化；触摸期间保护原生 range，触点不会跳值）、数字步进器（每 10 px 一个单位）和颜色字段（垂直 40 px 在 L/C/H 间循环选通道，水平改当前通道）。顶层 `touch-surface` 卡片开在触点上方 12 px，读形态保持矩形不变。指针类型按事件判断（ADR 0079）；鼠标和笔不变，快速点击仍走点击（颜色面板打开）。

## v0.11.4 — 2027-01-01

English:
- A shaped `loom` is a stack container too (ADR 0119): a `.loom` with a direct `.stack` child gets the responsive stack trait (24rem column switch and `textarea[data-multiline="true"]` stacking); the appended `chips`/`tag`/shaped-loom rules are back inside `@layer components` so product stylesheet overrides apply.
- A freshly mounted tail-follow viewport opens at the tail (ADR 0099 amendment): remounting a list (for example switching conversations) lands at its bottom, while scrolling up inside a mounted viewport still stops following.

中文：
- 有形的 `loom` 也是 stack 容器（ADR 0119）：带直接 `.stack` 子节点的 `.loom` 获得响应式 stack trait（24rem 列切换和 `textarea[data-multiline="true"]` 折叠）；末尾追加的 `chips`/`tag`/shaped-loom 规则收回 `@layer components`，产品样式表覆盖恢复生效。
- 新挂载的跟随尾部视口从尾部开始（ADR 0099 修订）：重新挂载列表（如切换会话）落到底部，已挂载视口里向上滚动仍停止跟随。

## v0.11.3 — 2027-01-01

English:
- `color` picker: `slot.placeholder` is a read-only default reference; empty value shows the default as a muted dashed ghost (`data-state="unset"`, face `is-unset`), an explicit value equal to the default after displayed rounding is `is-default` (solid + muted dot), and other explicit values are `is-custom` (solid + primary dot).
- Menu pickers: `slot.placeholder` names a default option key; a folded picker with no value shows that option row as a muted ghost (`data-state="unset"`), an explicit default key is `is-default`, and another key is `is-custom`; the trigger carries the state class and a dot. No more `—` placeholder for an unset folded picker with a default.

中文：
- `color` picker：`slot.placeholder` 作为只读默认参考；值为空时把默认值画成 muted 虚线幽灵（`data-state="unset"`、face `is-unset`），显式值按显示精度归约后等于默认值为 `is-default`（实色 + 灰点），其它显式值为 `is-custom`（实色 + 主色点）。
- 菜单 picker：`slot.placeholder` 命名默认选项 key；没有值的折叠 picker 把该选项行画成 muted 幽灵（`data-state="unset"`），显式等于默认 key 为 `is-default`，其它 key 为 `is-custom`；trigger 带状态类和圆点。有默认值的折叠 picker 不再用 `—` 占位。

## v0.11.2 — 2027-01-01

English:
- `tree`: `guides` defaults to false; the twisty is a small filled rounded grey triangle (down open, right closed); partial checks (`H`) render as an `indeterminate` dash.
- `.loom.chips` / `.loom.chips.round` compact capsule shell; removable chips strip their inner frames; picker submenu caret is flat chrome; multi-channel slot/dest maps documented.

中文：
- `tree`：`guides` 缺省为 false；展开箭头改为小号实心灰色圆角三角（开朝下、关朝右）；部分选中态（`H`）显示 `indeterminate` 短横线。
- 新增 `.loom.chips` / `.loom.chips.round` 紧凑胶囊壳；可删 chips 去内框；picker 子菜单箭头改扁平菜单件；多通道 slot/dest map 文档补齐。

## v0.11.1 — 2026-12-31

English:
- Protocol 43/44 channel maps are exercised end to end; examples migrated to `slot`/`dest`; legacy `Source`/`Sink` compatibility structs removed.

中文：
- 协议 43/44 的通道 map 端到端验证；示例迁到 `slot`/`dest`；移除旧的 `Source`/`Sink` 兼容结构。

## v0.11.0 — 2026-12-31

English:
- Protocol 43/44 (wire protocol 22 → 44): node channel maps (`slot`/`dest` over `SlotBind`/`DestBind`) replace the flat `source`/`sink`/`options`/`placeholder`/`data`/`updates`/`view`/`open` fields; `attrs.selector` becomes `attrs.role` and the rendered row attribute becomes `data-role`; the `tree` node folds into `tiles` tree mode with `dest` gestures; `tiles`/`picker` row templates are `roles`; `addon` placeholder is `element`; picker live options/prefetch; shaped loom `box`/`stack` staging (`dest.remove`/`dest.add`); `fill` action and path-addressed list operations.
- Protocol 44 adds the display-only `chips` node (`ChipAttr.part` = -1/0/1) and `h.chips`; examples `51.chips.yaml` and the Python `chips` builder follow.
- Follow acc v0.12.2 (wire 12) and its children-block descriptor; examples and DevTools decoder rebuilt.

中文：
- 协议 43/44（线协议 22 → 44）：节点通道收拢为 `slot`/`dest` map（`SlotBind`/`DestBind`），取代平铺的 `source`/`sink`/`options`/`placeholder`/`data`/`updates`/`view`/`open` 字段；`attrs.selector` 改为 `attrs.role`，渲染出的行属性改为 `data-role`；`tree` 节点并入 `tiles` 树模式并改用 `dest` 手势；`tiles`/`picker` 行模板改叫 `roles`；`addon` 的占位字段改叫 `element`；picker 支持实时选项/prefetch；有形 loom 的 `box`/`stack` 暂存区（`dest.remove`/`dest.add`）；新增 `fill` 动作与按路径寻址的列表操作。
- 协议 44 新增只显示的 `chips` 节点（`ChipAttr.part` = -1/0/1）与 `h.chips`；示例 `51.chips.yaml` 与 Python `chips` builder 同步。
- 跟随 acc v0.12.2（wire 12）及 children-block descriptor；示例与 DevTools 解码器重建。

## v0.10.1 — 2026-12-29

English:
- Native FoF `chart`: CSS token style mapping, partial style merges, canvas legend and tooltip, wheel axis zoom, pointer brush drag, keyboard row navigation, and selection/hover/click events.
- Fix `value_of` to read `Payload { value }` nodes (slot payloads), restoring chart/slot payload parsing.

中文：
- 原生 FoF `chart`：CSS token 样式映射、Style 局部合并、画布图例与 tooltip、滚轮轴向缩放、指针拖选、键盘行导航，以及 selection/hover/click 事件。
- 修复 `value_of` 读取 `Payload { value }` 节点（槽载荷），恢复 chart/槽载荷解析。

## v0.10.0 — 2026-12-29

English:
- Native FoF `chart` component (ADR 0112): closed `Chart` node, protocol 22, fluxen depends on `fof` core + `fof-web`; FoF Addon and g2chart module removed; examples migrated to `chart`/`tiles`; DevTools decoder rebuilt; fof companion release v0.4.0.

中文：
- 原生 FoF `chart` 组件（ADR 0112）：封闭的 `Chart` 节点，协议 22，fluxen 直接依赖 `fof` core + `fof-web`；移除 FoF Addon 与 g2chart 模块；示例迁到 `chart`/`tiles`；重建 DevTools 解码 wasm；FoF 同步发布 v0.4.0。

All notable changes to fluxen from v0.8.0 onward. Entries are written in English and Chinese; add a new entry for every tag.

## v0.9.8 — 2026-12-29

English:
- New native `tag` component (ADR 0111): a path-valued tag whose value is `[[id, name], ...]` with a producer-fed multi-level option menu. `Tag`/`TagAttr` (`id`, `attrs: {class, selector, placeholder, leaf_only, clearable}`, `source`, `options`, `sink`); gestures leave on `sink` as `["add", []]`, `["add", [ids...]]`, `["delete", [ids...]]`; the producer answers with `["option", level, [[id, name], ...]]` in `options` and writes the current path in `source`. Rendering is one 18px outer pill with 14px connected path segments (dividers, tinted leaf), self-drawn SVG `+` and hover/focus-revealed SVG `×`; size is tunable via `--tag-height`/`--tag-inner`/`--tag-font`/`--tag-mark`. The menu and its scrim are top-layer popovers (`popover="manual"` + CSS anchor positioning); Escape/scrim close. Docs: `docs/tag.md` (+ zh-CN), runnable backend `examples/tag_backend.py`, example `examples/yaml/44.tag.yaml`.
- `PROTOCOL_VERSION` 20 → 21; DevTools decoder wasm rebuilt.

中文：
- 新增原生 `tag` 组件（ADR 0111）：路径值标签，值为 `[[id, name], ...]`，菜单由生产方逐级供给。`Tag`/`TagAttr`（`id`、`attrs: {class, selector, placeholder, leaf_only, clearable}`、`source`、`options`、`sink`）；手势通过 `sink` 发出 `["add", []]`、`["add", [ids...]]`、`["delete", [ids...]]`；生产方在 `options` 回复 `["option", level, [[id, name], ...]]` 并在 `source` 写当前路径。渲染为一个 18px 外层胶囊，内含 14px 相连路径分段（分隔线、末级底色）、自绘 SVG `+` 与悬停/focus 才显示的 SVG `×`；尺寸可用 `--tag-height`/`--tag-inner`/`--tag-font`/`--tag-mark` 调整。菜单与遮罩为 top-layer popover（`popover="manual"` + CSS anchor positioning），Escape/点遮罩关闭。文档：`docs/tag.md`（+ zh-CN）、可运行后端 `examples/tag_backend.py`、示例 `examples/yaml/44.tag.yaml`。
- `PROTOCOL_VERSION` 20 → 21；重建 DevTools 解码 wasm。

## v0.9.7 — 2026-12-29

English:
- FoF Addon pin moves to fof v0.3.0. FoF `Data` is now a schema-bearing `TypedRecords` batch on the acc carrier; JSON `Data` and `DataDelta` are columnar (`ids` + `columns`, optional `missing` indices, columnar delta `append`/`update`), the acc JSON bridge helpers are renamed `acc_json_spec*`, and the table Addon converts columnar data at its boundary. The Docker wasm build pin and tarball sha256 follow the new FoF commit.
- No fluxen wire or schema change (protocol 20).

中文：
- FoF Addon 钉到 fof v0.3.0。FoF 的 `Data` 在 acc 载体上改为自带 schema 的 `TypedRecords` 批；JSON 的 `Data` 与 `DataDelta` 改为列式（`ids` + `columns`、可选 `missing` 行索引、增量的 `append`/`update` 列式），acc JSON 桥函数改名为 `acc_json_spec*`，表格 Addon 在边界处转换列式数据。Docker 的 wasm 构建 pin 与 tarball sha256 跟到新 FoF commit。
- 无 fluxen wire/schema 变化（协议 20）。

## v0.9.6 — 2026-12-29

English:
- `glyph` now draws a closed vocabulary of 51 preset animated SVG icons (`GlyphPreset`: `tool`, `workflow`, `search`, `thinking`, `streaming`, `document`, `code`, `database`, `voice`, `browser`, `image`, `inference`, `memory`, `done`, `retry`, `retry_warn`, `rate_limit`, `upload`, `download`, `cloud_sync`, `save`, `verify`, `send`, `export`, `reconnect`, `live`, `record_mic`, `record_video`, `notify`, `locate`, `delete`, `connect`, `boost`, `pairing`, `pay`, `bill`, `analytics`, `metrics`, `write`, `sort`, `archive`, `approve`, `delivery`, `deploy`, `security`, `alert`, `merge`, `container`, `key`, `swipe`, `maintenance`). `GlyphAttr` is `{class, selector, preset, size}`; generated geometry, its cache and per-instance gradient defs ids are gone; preset motion lives in `assets/component.css` and hosts pause it with `--glyph-play-state` (ADR 0109). `TextAttr.tail` is the closed typing-tail vocabulary from the same preset set (`42.typing.yaml`).
- `tiles` is its own scroll viewport on its flow axis (`overflow-y` for `col`/wall, `overflow-x` for `row`); `.scrolly` is no longer needed on a tiles node (ADR 0110). `entry` renders its `attrs.selector` as `data-selector`; `examples/yaml/43.glyph-gallery.yaml` shows all presets in a card wall. `stage /send` broadcasts through each peer's own codec (`ui_only` skips CLI peers).
- `PROTOCOL_VERSION` 19 → 20; the DevTools decoder wasm is rebuilt. Examples, ADR 0109/0110, `llms.txt` / `llms.zh-CN.md` and `docs/{data-areas,PLAN}` are synced.

中文：
- `glyph` 改为 51 个预置动画 SVG 图标的闭集词表（`GlyphPreset`：`tool`、`workflow`、`search`、`thinking`、`streaming`、`document`、`code`、`database`、`voice`、`browser`、`image`、`inference`、`memory`、`done`、`retry`、`retry_warn`、`rate_limit`、`upload`、`download`、`cloud_sync`、`save`、`verify`、`send`、`export`、`reconnect`、`live`、`record_mic`、`record_video`、`notify`、`locate`、`delete`、`connect`、`boost`、`pairing`、`pay`、`bill`、`analytics`、`metrics`、`write`、`sort`、`archive`、`approve`、`delivery`、`deploy`、`security`、`alert`、`merge`、`container`、`key`、`swipe`、`maintenance`）。`GlyphAttr` 为 `{class, selector, preset, size}`；现场几何、其缓存和逐实例渐变 defs id 删除；预置动效在 `assets/component.css`，宿主用 `--glyph-play-state` 暂停（ADR 0109）。`TextAttr.tail` 为同一素材集的闭集打字尾标词表（`42.typing.yaml`）。
- `tiles` 按自身流向自动成为滚动视口（`col`/墙为 `overflow-y`，`row` 为 `overflow-x`），tiles 不再需要 `.scrolly`（ADR 0110）。`entry` 把 `attrs.selector` 渲染为 `data-selector`；`examples/yaml/43.glyph-gallery.yaml` 用卡片墙展示全部预置。`stage /send` 按每个 peer 自己的 codec 广播（`ui_only` 跳过 CLI peer）。
- `PROTOCOL_VERSION` 19 → 20；重建 DevTools 解码 wasm。示例、ADR 0109/0110、`llms.txt` / `llms.zh-CN.md` 与 `docs/{data-areas,PLAN}` 同步。

## v0.9.3 — 2026-12-28

English:
- Dependencies: `acc` follows v0.11.0 (wire 11: closed `enum` schema kind at 24, variable kinds renumbered with `variant` 25 and `ref` 26) and the DevTools decoder wasm is rebuilt from the new codec. No fluxen wire or schema change (protocol 19).

中文：
- 依赖：`acc` 跟到 v0.11.0（wire 11：闭集 `enum` schema kind 24，变长 kind 重排，`variant` 25、`ref` 26），DevTools 解码 wasm 用新编解码器重建。无 fluxen wire/schema 变化（协议 19）。

## v0.9.2 — 2026-12-28

English:
- FoF Addon updates (pinned to fof 2032157): a gear button at the legend corner slides out the settings panel with the universal display choices (coordinate, mark `bar`/`line`/`point`/`text`, stack, fill/stroke, colour and legend); canvas changes animate (~220 ms, reduced-motion respected), controls keep the panel open across refreshes, and pointer loss/focus loss/Escape dismiss it. The 2D mark vocabulary drops `rect` and `rule` (fof ADR 0111: heatmaps defer to a 3D data mark; reference lines belong to annotations). Smooth lines follow AntV G2/d3 (Steffen monotone cubic, centripetal Catmull-Rom polar), continuous-axis stacking/bars and wheel zoom with axis hover highlighting work on time/linear axes, fills are translucent with optional bar/line strokes, and wide-glyph legend widths no longer truncate labels.
- Tiles gained the generic sort/filter/page view query in `ui-core` (ADR 0108, `tiles_query.rs`, example 41); sortable headers cycle the query. Picker hover paints the row wrapper, sink looms shrink, and text rows truncate.
- No fluxen wire or schema change (protocol 19).

中文：
- FoF Addon 更新（钉 fof 2032157）：图例同角齿轮滑出设置面板，承载通用显示选项（坐标系、mark `bar`/`line`/`point`/`text`、堆叠、fill/stroke、颜色与图例）；画布变化带过渡动画（约 220 ms，遵守 reduced-motion），控制刷新不关闭面板，失焦或 Esc 收回。2D mark 词汇移除 `rect`/`rule`（fof ADR 0111：热力格留给三维数据 mark，参考线归标注层）。平滑线采用 AntV G2/d3 方案（Steffen 单调三次；极坐标向心 Catmull-Rom），连续轴堆叠/柱与滚轮缩放（轴悬停高亮）在时间/线性轴上可用，填充为半透明、bar/line 描边可选，宽字形图例不再截断。
- Tiles 在 `ui-core` 增加通用排序/过滤/分页视图查询（ADR 0108、`tiles_query.rs`、示例 41），表头排序循环切换查询；picker hover 画在行包装上，sink loom 收缩，文本行截断。
- 无 fluxen wire/schema 变化（协议 19）。

## v0.9.1 — 2026-12-28

English:
- Tab stays in the focused field and picker menus gain keyboard navigation (ADR 0107). Tab / Shift+Tab move an `.active` picker row (wrap; a folded picker opens on first Tab), Enter opens a folded picker or chooses the active row, Escape still closes a folded picker; row `mousedown` prevents blur. A text-like input consumes Tab: with no candidates a multiline inserts a literal `\t` and a single-line swallows it. A menu picker in the input `children` template is the input's candidate list: Tab/Shift+Tab move its rows while DOM focus stays in the editable control, Enter (only when a row is active) or a click accepts it and writes the row's visible label through the normal change path; accepting or typing clears the active row.
- Client-only; no wire or schema change (protocol 19). ADR 0107 (en + zh), `docs/forms` (en + zh), `assets/component.css` active-row style, `next_active` unit test; Chromium probe verified Tab/Enter/click and focus retention; reSKILL `tools/gate_extensions.py` 18/18.

中文：
- Tab 留在聚焦的输入控件内，picker 菜单支持键盘导航（ADR 0107）。Tab / Shift+Tab 移动 `.active` 行（首尾循环；折叠 picker 首次 Tab 打开），Enter 打开折叠 picker 或选择活动行，Escape 仍关闭折叠 picker；行 `mousedown` 阻止失焦。文本类输入框消费 Tab：无候选时多行输入插入字面量 `\t`，单行输入吞掉。输入框 `children` 模板里的菜单 picker 是候选列表：Tab/Shift+Tab 移动行而 DOM 焦点留在可编辑控件内，Enter（仅在有活动行时）或点击接受该行并按普通变更路径写入行可见标签；接受后或继续键入清除活动行。
- 纯客户端；无 wire/schema 变化（协议 19）。ADR 0107（英 + 中）、`docs/forms`（英 + 中）、`assets/component.css` 活动行样式、`next_active` 单测；Chromium 探针验证 Tab/Enter/点击与焦点保持；reSKILL `tools/gate_extensions.py` 18/18。

## v0.9.0 — 2026-12-28

English:
- Data paths are expressions (ADR 0106). `Source.path` becomes a JSON value: a select path (`$.a.b`, `.'quoted key'`, a numeric segment is an array index; `$` is the slot value, `$name` variables, `$$` escapes) or a JSON literal template (`{a: "$.b"}`) evaluated on the slot value. `Accrete::get_at` / `get_at_value` use the new grammar, `hooks::extract` / `value_of` and `loom.source` honour the expression (before tag distribution). Structural paths keep `/` (RFC 6901 for `patch`, tree row paths `a/b`).
- `Sink.path` is removed; `Sink.merge: bool` replaces it: on the local half, `merge: true` merges the payload object's members into the root of `vals[dest]` (siblings kept, a `null` member removes that key); without `merge` a local write still stores the `Outflow` wrapper. A remote-only sink with `merge` is refused at load. `write_local_at` / `write_into` and the local pointer machinery are gone.
- `PROTOCOL_VERSION` 18 → 19; the DevTools decoder wasm is rebuilt. Examples (`00.main.yaml`, `14.local_routing.yaml`, `15.tabs.yaml`, `17.controls.yaml`), README/llms, `docs/loom`, `docs/external-integration`, `docs/why-not-json-render` and ADR 0008/0031/0038/0039/0063 updated; design note in `docs/data-path.md` (+ `.zh-CN.md`).

中文：
- 数据路径改为表达式（ADR 0106）。`Source.path` 变成 JSON 值：选择路径（`$.a.b`、`.'带引号的键'`、数字段是数组下标；`$` 是槽值，`$name` 变量，`$$` 转义）或 JSON 字面量模板（`{a: "$.b"}`），在槽值上求值。`Accrete::get_at` / `get_at_value` 用新语法，`hooks::extract` / `value_of` 与 `loom.source` 认这个表达式（在按 tag 分发之前）。结构路径保留 `/`（`patch` 仍 RFC 6901，tree 行路径仍是 `a/b`）。
- 删除 `Sink.path`，改为 `Sink.merge: bool`：本地半边 `merge: true` 把载荷对象的成员合并进 `vals[dest]` 的根（同级保留，`null` 成员删掉该键）；不带 `merge` 时本地写仍存 `Outflow` 包装。只有远端 scope 的 sink 写 `merge` 在加载时拒绝。`write_local_at` / `write_into` 与本地指针机件删除。
- `PROTOCOL_VERSION` 18 → 19；重建 DevTools 解码 wasm。示例（`00.main.yaml`、`14.local_routing.yaml`、`15.tabs.yaml`、`17.controls.yaml`）、README/llms、`docs/loom`、`docs/external-integration`、`docs/why-not-json-render` 与 ADR 0008/0031/0038/0039/0063 同步；设计笔记在 `docs/data-path.md`（+ `.zh-CN.md`）。

## v0.8.20 — 2026-12-25

English:
- Loom roots now default to `flex: 0 0 auto` (`component.css` `:where(.case)`), with a new `grow` trait (`trait.css`) to opt into taking a parent row's free space; examples that need a filling loom declare `grow`. ADR 0105 records the trade-off: the wrapper stays (CSS marker/debug handle), and a growing child cannot make a no-grow loom grow.
- FoF Addon integration completed (M91): FoF wasm commit/tarball pin updated; the module exposes grid/focus/sequential/donut style tokens and returns wasm call results; the example mounts from a `data` slot, appends deltas through the `updates` list slot and routes interaction to `sink`; README lists the `fof` Addon.
- No wire or schema change (protocol 18).

中文：
- loom 根节点默认 `flex: 0 0 auto`（`component.css` 的 `:where(.case)`），新增 `grow` trait（`trait.css`）用于显式占用父级横排的剩余空间；需要填充的示例声明 `grow`。ADR 0105 记录权衡：保留 wrapper（CSS 标记/调试把手），内层子元素增长不能把不增长的 loom 撑大。
- 完成 FoF Addon 集成（M91）：更新 FoF wasm 提交与 tarball 钉；模块暴露 grid/focus/sequential/donut 样式令牌并返回 wasm 调用结果；示例从 `data` 槽挂载、通过 `updates` 列表槽追加增量并把交互路由到 `sink`；README 列出 `fof` Addon。
- 无 wire/schema 变化（协议 18）。

## v0.8.19 — 2026-12-25

English:
- Default gear glyph tuned for small sizes: stroke `1.6`, outer radius `10.1`, root radius `6.9`, default `teeth` `8` (clamped `3..32`) with narrower teeth/gaps (`square` half-angles `0.26`/`0.20`, `pointed` `0.26`/`0.07`), default `spores` `0` (pass `5` for the Rust-logo spore ring), spore radius `4.1` with `r = 1.4`, and spoke cut `0.08`. `GlyphAttr` docs, ADR 0104 and `llms.txt`/`llms.zh-CN.md` follow the new defaults. No wire or schema change (protocol 18).
- DevTools decoder lockfile refreshed.

中文：
- 默认齿轮 glyph 针对小尺寸调整：描边 `1.6`，外半径 `10.1`，齿根半径 `6.9`，默认 `teeth` `8`（限制 `3..32`）并收窄齿与齿谷（`square` 半角 `0.26`/`0.20`、`pointed` `0.26`/`0.07`），默认 `spores` `0`（传 `5` 得到 Rust-logo 式孢子环），孢子半径 `4.1`、`r = 1.4`，辐条切口 `0.08`。`GlyphAttr` 文档、ADR 0104 与 `llms.txt`/`llms.zh-CN.md` 同步新默认值。无 wire/schema 变化（协议 18）。
- 刷新 DevTools 解码器 lockfile。

## v0.8.18 — 2026-12-25

English:
- New `glyph` node: a generated inline SVG icon with parametric geometry. `shape: ring | gear | block`; ring/block take `form: circle | square`, `stroke`, `fill`, `gradient`; gear takes `teeth`, `tooth: square | pointed`, `spores`, `spokes`; all take `size` (default `1em`) and `effect: breathe | blink | spin` (defaults ring/breathe, gear/spin, block/blink). Geometry is computed in the renderer and cached by parameter key; gradient defs ids stay per instance; paint is `currentColor`. `36.glyph.yaml` shows the variants.
- Unified streaming vocabulary: the text tail is `block` (blinking square), `gear` (spinning gear), `ring` (breathing ring); the stick-figure `runner` preset is removed. Tail liveness now reacts to any text change, and `TextAttr.live: true` exposes the same `live beat-a|beat-b` state without drawing a tail (for a sibling glyph). `PROTOCOL_VERSION` 17 → 18; the DevTools decoder wasm is rebuilt.

中文：
- 新增 `glyph` 节点：参数化几何的现场生成内联 SVG 图标。`shape: ring | gear | block`；ring/block 取 `form: circle | square`、`stroke`、`fill`、`gradient`；gear 取 `teeth`、`tooth: square | pointed`、`spores`、`spokes`；全部取 `size`（默认 `1em`）与 `effect: breathe | blink | spin`（默认 ring/breathe、gear/spin、block/blink）。几何在渲染器计算并按参数 key 缓存；渐变 defs id 每实例独立；画笔用 `currentColor`。`36.glyph.yaml` 展示各种组合。
- 统一流式词表：文字尾标为 `block`（闪烁方块）、`gear`（转动齿轮）、`ring`（呼吸圆环）；移除火柴人 `runner`。尾标活跃态改为任意文本变化触发；`TextAttr.live: true` 只暴露同样的 `live beat-a|beat-b` 状态而不画尾标（供旁边的 glyph 使用）。`PROTOCOL_VERSION` 17 → 18；重建 DevTools 解码 wasm。

## v0.8.17 — 2026-12-25

English:
- Styling defaults follow the warm paper: `--bg` defaults to warm off-white (`oklch(0.975 0.016 92)` light / `oklch(0.16 0.012 92)` dark), `--surface` fades lighter with half the chroma (`oklch(from var(--bg) calc(l + 0.02) calc(c * 0.5) h)`), and `--canvas` defaults to `oklch(0.93 0.03 112)`. The slot-mount flash `--fade-in-out-color` moves to the derived token layer (warm hue, doubled chroma) so a host can override it on the root, and its animated children carry `border-radius: var(--round)`. Images get `border-radius: var(--round)`.
- Default card style: `.is-card` carries a soft shadow and no border by default; `.is-border` remains opt-in and picker/colour/date-time panels stop applying it. Scrollbars are 4px wide with a pill-ended thumb derived from `--bg` (warm deeper cream in light mode) and no arrow buttons.
- New traits and docs: grid spans `.span-col-2|3|4` / `.span-row-2|3|4`, opt-in `.is-squircle` (`corner-shape: squircle`), the Bento Grid guide `docs/bento-grid.md` / `docs/bento-grid.zh-CN.md` and `examples/yaml/35.bento.yaml`; input multiline stack wrapping and sketch field-host width are stabilised; the colour picker panel is padded inside its rounded corners and its square wrapper wash is opted out.
- Dependencies and build: `acc` follows `v0.10.11` and unused direct deps are dropped; the Docker build compiles the FoF wasm module from a pinned commit; `clippy -D warnings` is clean. No wire change (protocol 17).

中文：
- 样式默认值跟随暖纸色：`--bg` 默认暖米白（浅色 `oklch(0.975 0.016 92)` / 深色 `oklch(0.16 0.012 92)`），`--surface` 向更浅、半彩度派生（`oklch(from var(--bg) calc(l + 0.02) calc(c * 0.5) h)`），`--canvas` 默认 `oklch(0.93 0.03 112)`。槽挂载闪动 `--fade-in-out-color` 移入派生令牌层（保留暖色相、彩度加倍），宿主可在根元素覆盖；被动画的直接子节点带 `border-radius: var(--round)`。图片也加 `border-radius: var(--round)`。
- 默认卡片样式：`.is-card` 默认带柔和阴影、无边框；`.is-border` 保留为可选特质，picker / 颜色 / 日期时间面板不再默认应用。滚动条宽 4px，滑块两端圆角并由 `--bg` 派生（浅色下是更深的米白），去掉上下箭头按钮。
- 新特质与文档：网格跨度 `.span-col-2|3|4` / `.span-row-2|3|4`、可选 `.is-squircle`（`corner-shape: squircle`）、Bento Grid 指南 `docs/bento-grid.md` / `docs/bento-grid.zh-CN.md` 与 `examples/yaml/35.bento.yaml`；稳定了多行输入框的 stack 换行与线框字段宿主宽度；颜色选择面板增加内边距并在圆角内裁切，方形包装层的 hover 水波被排除。
- 依赖与构建：`acc` 跟到 `v0.10.11` 并移除未直接使用的依赖；Docker 构建从固定提交编译 FoF wasm 模块；`clippy -D warnings` 干净。无 wire 变化（协议 17）。

## v0.8.16 — 2026-12-25

English:
- Dependency refresh across the workspace and wasm modules: `leptos 0.8.23`, `wasm-bindgen 0.2.131`, `syn 3.0.10`, `tokio-tungstenite 0.30.0`, `rustyline 19`, `serde 1.0.230`, `serde_json 1.0.157`, `ryu`/`schemars`/`thiserror` and the other direct crates move to their latest versions; `acc` follows `f2e4b28` (which drops the leftover `serde_json` `preserve_order` feature). The Dockerfile wasm-bindgen CLI and the 3dbrowser/forcegraph module locks/lockstep pins match `0.2.131`; unused `itertools` is removed from `ui_core`. No wire or schema change (protocol 17).

中文：
- workspace 与 wasm 模块依赖刷新：`leptos 0.8.23`、`wasm-bindgen 0.2.131`、`syn 3.0.10`、`tokio-tungstenite 0.30.0`、`rustyline 19`、`serde 1.0.230`、`serde_json 1.0.157`，`ryu`/`schemars`/`thiserror` 等直接依赖升到最新版本；`acc` 跟到 `f2e4b28`（顺带删掉遗留的 `serde_json` `preserve_order` feature）。Dockerfile 的 wasm-bindgen CLI 与 3dbrowser/forcegraph 模块的 lock/同步钉都对齐 `0.2.131`；移除 `ui_core` 未使用的 `itertools`。无 wire/schema 变化（协议 17）。

## v0.8.15 — 2026-12-24

English:
- `text` markdown rendering is incremental: each node keeps one `brookmd-core` stream parser, prefix growth feeds only the appended chunk, and top-level blocks render as keyed `.text-block` elements so committed blocks keep their DOM/HTML and only the active tail updates. A non-prefix replacement resets the parser; `format: plain` is unchanged; tail selectors follow the last block (ADR 0103). No wire protocol change (protocol 17).

中文：
- `text` 的 markdown 渲染改为增量：每个节点持有一个 `brookmd-core` 流式解析器，前缀增长只喂追加片段，顶层块渲染为键控的 `.text-block` 元素，已提交块保留 DOM/HTML，只有活动尾块更新。非前缀替换重置解析器；`format: plain` 不变；尾标选择器跟随最后一个块（ADR 0103）。无 wire 协议变化（协议 17）。

## v0.8.14 — 2026-12-24

English:
- Template definitions can be preloaded from URL before the first frame: `mountFluxen(el, {templates: URL | URL[]})` fetches JSON definitions (one `{name, params?, data}`, an array, or `{templates: [...]}`) before creating the session; the raw wasm `mount` accepts the already-loaded definitions list. Node templates are validated at mount, definitions are registered into `Ctx` before the frame consumer runs, and fetch/parse/shape failures reject the mount (ADR 0102). No wire protocol change (protocol 17).

中文：
- 模板定义可以在第一帧前按 URL 预加载：`mountFluxen(el, {templates: URL | URL[]})` 在创建会话前抓取 JSON 定义（单个 `{name, params?, data}`、数组或 `{templates: [...]}`）；裸 wasm `mount` 接收已经加载好的定义列表。节点模板在挂载时校验，定义在帧消费者运行前注册进 `Ctx`，抓取/解析/形状错误会拒绝挂载（ADR 0102）。无 wire 协议变化（协议 17）。

## v0.8.13 — 2026-12-24

English:
- `tiles` overflow is now an explicit axis set (`overflow: wrap | wrap-reverse | grow | stack`; absent = `grow`): `stack` switches a horizontal `row` / `row-reverse` to a stacked column under the CSS `24rem` breakpoint; `min_column` is now a parameter of `overflow: wrap`; `header.side` (`start | end`) replaces the old `wrap-reverse` header flip; `follow` makes tail-follow explicit (`false` turns it off, only without `window`); retired `attrs.wrap` is refused at load (ADR 0099). The axis-switch value was renamed from `rotate` to `stack` before release (no alias kept).
- Windowed `tiles` draw a built-in thin-bar indicator (`attrs.indicator: top | bottom | left | right`, default `bottom`; one active style; geometry via CSS custom properties; display-only) — ADR 0100. Wire protocol 17.
- Input templates gain the responsive `stack` trait: `.stack` on the template root plus a child `.stack-actions` action group keeps content and actions in one row at wide field widths and stacks content above the action group below the `24rem` container breakpoint; `.input-box` is the named `input-box` size container; rules live in `component.css`, no wire change (ADR 0101). Example 30 uses it.

中文：
- `tiles` 的溢出改为明确的轴集合（`overflow: wrap | wrap-reverse | grow | stack`；缺席 = `grow`）：`stack` 在 CSS `24rem` 断点以下把横向 `row` / `row-reverse` 切换成纵列堆叠；`min_column` 改为 `overflow: wrap` 的参数；`header.side`（`start | end`）取代原来由 `wrap-reverse` 造成的表头翻转；`follow` 显式声明尾部跟随（`false` 关闭，仅无 `window` 时有效）；退役的 `attrs.wrap` 在加载时拒绝（ADR 0099）。换轴值在发版前由 `rotate` 改名为 `stack`，不留别名。
- 带窗口的 `tiles` 绘制内置细长条指示器（`attrs.indicator: top | bottom | left | right`，默认 `bottom`；只有一种激活风格；几何通过 CSS 自定义属性调整；仅显示）——ADR 0100。wire 协议 17。
- 输入模板新增响应式 `stack` trait：模板根写 `.stack`，子级 `.stack-actions` 操作组配合，在字段盒较宽时内容与操作保持一行，低于 `24rem` 容器断点时内容堆在操作组上方；`.input-box` 是名为 `input-box` 的尺寸容器；规则在 `component.css`，无 wire 变更（ADR 0101）。示例 30 已使用。

## v0.8.12 — 2026-12-24

English:
- `frame` head/body and `picker` popup placement use a two-axis `Spot` (`h`/`v`, three choices per axis): `FrameAttr.direction`, `FrameAttr.head_pos` and `PickerAttr.direction` (ADR 0097). Wire protocol 14.
- The input template box uses a uniform compact `0.35em` inset on all four sides.
- Add the FoF chart Addon module and example.
- Timers and async upload callbacks no longer touch disposed page state: loom debounce/throttle timers keep and clear their timeout handles on replacement/submit/reset/unmount, text streaming-tail idle timers cancel on unmount, and upload progress/done callbacks reject stale batches through an atomic generation. No wire or schema change.

中文：
- `frame` 的 head/body 与 `picker` 弹层位置改用两轴 `Spot`（`h`/`v`，每轴三选一）：`FrameAttr.direction`、`FrameAttr.head_pos` 与 `PickerAttr.direction`（ADR 0097）。wire 协议 14。
- 输入框模板盒四边统一使用紧凑的 `0.35em` 内距。
- 新增 FoF 图表的 Addon 模块与示例。
- 定时器与上传异步回调不再触碰已释放的页面状态：loom 的 debounce/throttle 定时器在替换/提交/重置/卸载时保存并清除超时句柄，text 流式 tail 空闲定时器随卸载取消，upload 的 progress/done 回调通过原子 generation 拒绝过期批次。无 wire/schema 变化。

## v0.8.11 — 2026-12-24

English:
- `tiles` gains a one-dimensional card wall via `min_column`: rows flow `auto-fill` tracks, `wall` marks the root class and `--tile-min-column` carries the width; combinations with `fields`, non-row `dir` and non-wrap `wrap` are refused (ADR 0096). Wire protocol 13.
- `gap` is a container trait: `.flex.gap` stays `1em` while `.grid.gap` is the tighter `0.5em`; the fixed `gap-*` steps still apply to both containers. No wire or schema change.
- `docs/ideas/masonry{,.zh-CN}.md` records the batch-loaded masonry direction.

中文：
- `tiles` 通过 `min_column` 增加一维卡片墙：行内按 `auto-fill` 轨道流动，根 class 带 `wall`，`--tile-min-column` 携带宽度；与 `fields`、非 row 的 `dir`、非 wrap 的 `wrap` 组合会被拒绝（ADR 0096）。wire 协议 13。
- `gap` 是容器 trait：`.flex.gap` 保持 `1em`，`.grid.gap` 使用更紧的 `0.5em`；固定 `gap-*` 步长在两种容器上仍然适用。无 wire/schema 变化。
- `docs/ideas/masonry{,.zh-CN}.md` 记录按批加载瀑布流的方向。

## v0.8.10 — 2026-12-24

English:
- `tiles` table rules share one colour (`--tile-rule-color: var(--fg)`); the outer frame and the header's leaf boundary use twice the normal stroke width (`--tile-rule-strong`), while inner rules keep the normal width. No wire or schema change.

中文：
- `tiles` 表格规则线统一为一个颜色（`--tile-rule-color: var(--fg)`）；外框与表头叶子层界线使用普通线宽的两倍（`--tile-rule-strong`），内部规则保持普通宽度。无 wire/schema 变化。

## v0.8.9 — 2026-12-24

English:
- `tiles` gains explicit table rules (`rules`: any subset of `outer-horizontal`, `outer-vertical`, `inner-horizontal`, `inner-vertical`) and per-field vertical alignment (`valign`); header layers are wrapped in `tiles-hlayer` and rules draw on the row/entry boxes and container gaps (ADR 0094). Wire protocol 12 (presence bitmap 2 bytes for `TilesAttr`).
- The stylesheets are named by ownership: `assets/core.css` → `assets/trait.css` (shared trait vocabulary) and `assets/widget.css` → `assets/component.css` (component-only rules), loaded trait → component → overlay; no alias kept, published bundles from this release ship the new paths (ADR 0095).
- Follow acc v0.10.9.

中文：
- `tiles` 增加显式表格规则（`rules`：`outer-horizontal`、`outer-vertical`、`inner-horizontal`、`inner-vertical` 任意子集）与 per-field 纵向对齐（`valign`）；表头每层包进 `tiles-hlayer`，规则画在行/entry 盒与容器间隙上（ADR 0094）。wire 协议 12（`TilesAttr` presence 位图变 2 字节）。
- 样式表按归属命名：`assets/core.css` → `assets/trait.css`（公共 trait 词表）、`assets/widget.css` → `assets/component.css`（组件专属规则），加载顺序 trait → component → overlay；不留别名，从本版本起发布包携带新路径（ADR 0095）。
- 跟随 acc v0.10.9。

## v0.8.8 — 2026-12-24

English:
- Component root classes are split into three regions with fixed `_` and `__` separators: own semantic tokens (dimension, direction, picker mode, …), shared traits, and external classes; component state tokens lose the `is-` prefix (ADR 0093).
- Semantic tokens live in one block; component-only rules move to a separate `widget.css` loaded after `core.css` and before `overlay.css`; core.css carries only shared traits (ADR 0093).

中文：
- 组件根 class 拆成三段固定 `_` / `__` 分隔：自己的语义 token（维度、方向、picker 模式等）、共享 trait、外部类；组件状态 token 去掉 `is-` 前缀（ADR 0093）。
- 语义 token 集中一块；组件专属规则移到单独的 `widget.css`，加载顺序 core.css → widget.css → overlay.css；core.css 只留公共 trait（ADR 0093）。

## v0.8.7 — 2026-12-24

English:
- Component roots carry `--<name>--` as their first class token; `__` separates component-internal classes from consumer-supplied classes (ADR 0091).
- Components declare their default orientation as metadata, and the layout reads that metadata instead of a central hard-coded component list (ADR 0092).

中文：
- 组件根元素的 class 首 token 为 `--<组件名>--`；`__` 分隔组件内部类与消费方传入的类（ADR 0091）。
- 组件用元数据声明默认朝向，布局读取该元数据，不再集中硬编码组件清单（ADR 0092）。

## v0.8.6 — 2026-12-24

English:
- Row templates (`picker.items`, tiles/tree rows) carry one hole for row content; controls inside a template do not select the row (ADR 0090).

中文：
- 行模板（`picker.items`、tiles/tree 行）带一个行内容洞；模板内的控件点击不触发选中行（ADR 0090）。

## v0.8.5 — 2026-12-23

English:
- `frame` absorbs `panel`: optional `head`, explicit `open` (bool, local toggle, or slot/source), and `place` (`inline` / `anchor` / `viewport`) (ADR 0089). Closing hides the body without unmounting it; `panel` is retired.

中文：
- `frame` 吸收 `panel`：可选 `head`、显式 `open`（布尔、本地 toggle 或槽/源）与 `place`（`inline` / `anchor` / `viewport`）（ADR 0089）。关闭只隐藏 body、不卸载；`panel` 退役。

## v0.8.4 — 2026-12-23

English:
- Multiline input can choose its newline modifier; Enter is aligned with the loom trigger chord; newline insertion handles every modifier and keeps the caret after the inserted line; multiline fields grow from one line and align trailing buttons.
- Follow acc v0.10.8.
- Loom documentation covers the ordinary flow and the compose-box case study.

中文：
- 多行输入框可选择换行修饰键；Enter 与 loom 的触发和弦对齐；换行插入覆盖各修饰键并把光标留在新行之后；多行输入框从一行起随内容增长，尾部按钮对齐。
- 跟随 acc v0.10.8。
- loom 文档补充普通流程与输入框组合案例。

## v0.8.3 — 2026-12-23

English:
- Add the loom mechanism reference.
- Document placing the send button inside the input box.
- Keep the trigger input when an anchored menu opens.

中文：
- 新增 loom 机制参考文档。
- 文档说明发送按钮放在输入框内部。
- 锚定菜单打开时保留触发输入框。

## v0.8.2 — 2026-12-23

English:
- Keep long English month titles inside the calendar header.

中文：
- 日历标题中的英文长月份名保持在标题栏内。

## v0.8.1 — 2026-12-23

English:
- `input.children` is a layout template with an input hole (ADR 0082).
- Correct the streaming-tail comment in the text documentation.

中文：
- `input.children` 是带输入洞的布局模板（ADR 0082）。
- 修正 text 文档中流式 tail 的注释。

## v0.8.0 — 2026-12-23

English:
- Streaming tail on text (ADR 0086); text defaults to markdown (ADR 0088).
- One unified 3D viewer entry detects the input format (ADR 0087); the 3dbrowser renders and decodes in an OffscreenCanvas worker.
- Datetime pickers draw header arrows as inline SVG chevrons and support range shading; picker bounds are constrained.
- g2chart applies incremental rows to series-chart item data.
- Walkthrough reveals most paragraphs by punctuation and the graph by words, streams paragraphs word by word, adds `--auto` seconds, and covers the input-with-button and both datetime pickers.

中文：
- text 支持流式 tail（ADR 0086）；text 默认按 markdown 渲染（ADR 0088）。
- 统一 3D 查看器入口自动识别输入格式（ADR 0087）；3dbrowser 在 OffscreenCanvas worker 中渲染和解码。
- 日期时间选择器的标题箭头改用内联 SVG chevron，支持范围底纹，并约束选择器边界。
- g2chart 把增量行应用到系列图表的条目数据。
- 走查大体按标点揭示段落、按词揭示图，并逐词流式显示段落，新增 `--auto` 秒数，覆盖带按钮输入框和两种日期时间选择器。
