# 0097 — 相对位置是一个二维点

状态：**Proposed**（2026-12-24，尚未实现）。

## 背景

`frame` 有可选的 `head` 和 body（`children`/`source`），但二者的相对位置几乎是固定的：inline frame 的 head 永远在正常流里作为第一个子节点；`place: anchor` 用 `attrs.direction: U|D|L|R`（默认 `D`，CSS `data-dir`）把 body 摆在 head 旁边；`viewport` 抽屉也把 `direction` 当作贴边方向。inline head 没有办法放在边框角上（composer 的 LLM 状态标记要压在输入框边框上，只能靠应用 CSS 类）。

折叠 `picker` 没有使用 frame：`picker.rs` 自己画顶层 `picker-pop` popover，内联写死 `position-area: bottom span-right; margin: 4px 0 0 0`。`PickerAttr.dir` 是选项流向（`row`/`col`），不是弹出方向，所以独立 picker 菜单只能向下弹。菜单太常用，每个菜单都套一层 `frame(place: anchor)` 会很麻烦；所以 picker 保留自己的菜单行为，但**摆放词表**应该共用一套。

一维的 `U|D|L|R` 说不出角位，而且菜单本来就需要两根轴：向上弹同时左对齐，或向下弹同时右对齐；状态标记要四个边框角之一。相对位置本质上是二维的，不是四个方向的枚举。

## 决定

1. **用二维 `Spot` 取代 `Direction`。** 一个 spot 在每根轴上各选一个值：
   - `h`：`left | center | right`
   - `v`：`top | center | bottom`

   线上形状是对象，例如 `direction: {h: left, v: top}`；两根轴都写出来。九种组合包括四个角、四条边的中点和中心。不保留 `U|D|L|R` 拼写，也不留兼容别名（一维方向表达不了角位）。

2. **frame 的 head 摆放与 body 摆放共用同一个 spot。**
   - `FrameAttr.direction: Option<Spot>`：`place: anchor` 时摆 body 相对 head 的位置；`place: viewport` 时选抽屉贴的边。缺省：anchor `{h: left, v: bottom}`（下方、起始对齐），drawer `{h: left, v: center}`。抽屉只允许一根轴偏离中心；给角位会被拒绝/警告。
   - `FrameAttr.head_pos: Option<Spot>`：摆 `inline` frame 的 `head` 相对 body 的位置。缺省保持今天的正常流 head 在 body 前（现有 frame 不变）；出现时 head 贴在 body 边框的该点上（`{h: left, v: top}` = 左上角，`{h: center, v: top}` = 上边框居中标签，等）。`head_pos` 只用于没有 `open` 的 inline frame；anchor/disclosure/open frame 保持 head 的交互语义。
   - 只有一个维度的消费者只读它拥有的那根轴；另一根轴忽略。

3. **折叠 picker 读同一个 spot。** `PickerAttr.direction: Option<Spot>` 控制菜单 popover，缺省 `{h: left, v: bottom}`（今天的下方、起始对齐菜单）。向上弹是 `{h: left, v: top}`；九个位置和 frame anchor popup 共用同一套 CSS anchor positioning 映射（纵向为 `top` 时触发箭头翻转）。picker 仍是 picker：`dir` 仍是选项流向，不新增节点/包装。独立 `expand: true` picker 是常用菜单；`frame(place: anchor)` + `picker` 仍用于自定义内容弹层组合。

4. **CSS 映射。** 渲染器由 spot 发 `data-dir`/`data-pos` token（不写内联几何），`component.css` 把九个位置映射成 `.popup` 和 `.picker-pop` 的 CSS `position-area`；`head_pos` 映射成 head 相对 frame 边框的位置。缺省不写属性的路径保持原 DOM 与几何。

5. **线上/schema。** 两个新改字段都是可选的；frame 与 picker 的 schema 变化使协议版本 13 → 14（ADR 0084）。DevTools 解码 wasm、schema、SDK 与上游示例同轮迁移。现有 `direction: U|D|L|R` 示例改用两轴拼写，不留别名。

6. **文档经典案例。** `docs/loom.md` 在现有复合输入框案例（§11，`24.compose.yaml`）之前新增「经典案例：frame + picker 的弹出菜单」一节，并配可运行的 `examples/yaml/33.popup-menu.yaml`，演示 frame anchor + picker 以及向上弹出。`frame.md`、`forms.md`、`llms.txt` / `llms.zh-CN.md` 与 `HeadPos`/`Spot` 词表同步。

### 否决的方案

- **保留 `U|D|L|R` 再加角位别名。** 同一种摆放出现第二套词表，读者会分裂；两轴 spot 已覆盖四个一维值。
- **所有 picker 菜单都塞进 frame。** 语义上正确，但让最常见的菜单变成多节点组合；picker 保留便利，共用摆放类型。
- **只做一个九值平铺枚举。** 两根轴才是两个组件共同需要的东西；分开写，让一维消费者只读一根轴，并把抽屉角位的校验留在局部。

## 后果

- `FrameAttr.direction` 改类型；`FrameAttr.head_pos` 与 `PickerAttr.direction` 追加。解码器/schema/SDK 随协议 14 一起升级；下游构造 `Direction` 值的代码要迁移。
- 现有 `place: anchor` 的 `direction: D/U` 示例以及 `12.placeholder.yaml`/`24.compose.yaml` 改成 `{h: left, v: bottom}` / `{h: left, v: top}`。
- `reSKILL` 的 composer 状态标记改用 frame 的 `head_pos: {h: left, v: top}`，不再用应用级 `rx-corner-*` 类；composer 的 head/children 结构保持不变。
