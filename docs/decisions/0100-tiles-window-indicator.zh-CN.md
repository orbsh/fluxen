# 0100 — tiles 的内置窗口指示器

状态：**Accepted**（2026-12-24）。以一个有边界的表面修订 ADR 0099 §6（状态显示）。

## 背景

带窗口的 `tiles`（`window: {size: N}`、`step: timer|slot`、一次一项时的 `rot`）不是 scroll-snap 轨道：它让所有条目保持挂载，用 `active`/`off` 换窗口。没有可滚动轨道，所以原生滚动条不能当它的指示器，除非把轮播改成另一套状态模型。外部 picker 驱动的方案需要在内容上叠一个浮动透明层并做位置/指针同步；`frame` 能借助 `style`/`place` 画覆盖层，但命中测试与往返同步的复杂度不值得这么窄的使用场景。

## 决定

1. **一个可选字段：`TilesAttr.indicator: top | bottom | left | right`。** 缺席不上线；有 `window` 时默认 `bottom`。有窗口的 `tiles` 总显示指示器；无窗口的 `tiles` 没有，且没有 `window` 却写 `indicator` 在加载时拒绝（绕过 stage 的直接帧由渲染器警告并画空）。

2. **它是内置状态显示，不是控件。** 渲染器按列表中的每个条目/位置画一条细长条，高亮窗口的第一个条目（`start`）；`window: {size: N}` 高亮窗口起点并保持相同的条，所以 `window: {size: 1}` 就是通常的轮播指示器。激活条跟随定时器 tick、`step: {slot}` 写入和条目列表变化，走现有响应式 `start`/`keys` 信号——没有新时钟、没有 JS 状态通道、没有 click 处理器。它不接收指针输入（`pointer-events: none`）、不写任何槽，并设 `aria-hidden="true"`（装饰；窗口里的条目仍是内容）。只有一种激活风格：激活条全不透明，其余条同色但降到 `--tiles-indicator-dim`（0.5）；没有 `expand`/形变风格。条是 flex 线（`flex: 1 1 0`，上限 `--tiles-indicator-length`），所以条目少时按最大长度居中，条目多时等比例收缩——和 skiff 页面指示器同一条几何规则。

3. **位置与几何在 `component.css`：用 flex + CSS 自定义属性，不新增线上字段。** 根 `.tiles` 增加 `position: relative` 和默认变量；指示器是带 `data-side="top|bottom|left|right"` 的 `.tiles-indicator` 子元素，子项是 `.tiles-bar`（激活项加 `.active`）。`top`/`bottom` 是水平 flex 线并用 `padding-inline` 居中，`left`/`right` 是垂直 flex 线并用 `padding-block` 居中；空指示器自动隐藏。每个样式要求都是一个 CSS 变量，默认值相对 `em`、靠 flex 按比例分配：`--tiles-indicator-inset`（沿条轴两端的间距，0.5em）、`--tiles-indicator-gap`（条间间距，0.25em）、`--tiles-indicator-length`（单条最大长度，2em）、`--tiles-indicator-width`（条宽/厚度，0.1875em）、`--tiles-indicator-color`（`var(--primary)`）、`--tiles-indicator-dim`（非激活透明度，0.5）、`--tiles-indicator-offset`（离 tile 边缘，0.5em）。这些是外观 trait，不是协议轴：页面/类用 CSS 覆盖（frame 的 `attrs.class` 落在 `.tiles` 根上），线上只带语义方向。本轮没有线上开关。

4. **外部控制仍是已有的入口槽；不新增对外状态输出。** `step: {slot}` 继续按 `scope: both` 读（本地赋值优先），接受 key 字符串或 `{dest, id, data: "key"}` 信封，所以页面确实想从外部 picker/按钮驱动窗口时可以继续用。`tiles` 不新增状态输出字段（`key`/`index`/`total`）：目前没有消费方，而决定负载、写入时机和与同一个 `step` 槽的回写保护要跟真实用例一起定。外部发布以后仍可作为可选的 local/remote 写入实现，不改变这个指示器。

5. **协议与下游。** `TilesAttr` 增加可选 `indicator`；`content::PROTOCOL_VERSION` 15 → 16，随后因 `rotate` → `stack` 改名（ADR 0099）从 16 → 17；DevTools 解码 wasm、schema 与 SDK 拷贝同轮重建。发布版本携带协议 17。现有 `15.tabs.yaml` 的窗口 pager 现在默认显示底部细长条（注释同步）。

### 否决的方案

- **把轮播做成 scroll-snap 视口，用原生滚动条同时当滑块和指示器。** 它把 `window` 从“哪些条目在台上”变成滚动偏移，并要求所有条目在一条轨道里；当前 `window` 是隐藏 `active`/`off` 条目，不是滚动容器。
- **外部 picker + 浮动透明覆盖层 `frame`。** `frame` 可以带 `style` 与 `place` 画覆盖层，但它要负责透明层的命中测试并与窗口状态同步，点击还会和底下条目竞争；对少见的外部控制不划算。
- **现在就从 `tiles` 发布 `key`/`index`/`total`。** 没有内建消费方，也没有外部显示需求；提前加字段会把负载和写入时机钉死。
- **让条可点击。** 点击要写回 `step` 槽（或内部本地覆盖），还要防止槽的 effect 覆盖它；这是输入控件，不是 ADR 0098 说的状态显示，留给后续决定。
- **无窗口列表也显示指示器。** 没有窗口位置可显示；滚动视口本来就有原生滚动条。

## 后果

- 每个带 `window` 的 tiles 默认显示底部居中的细长条；`indicator: left` 等可移动位置；CSS 变量按比例调两端间距/条间距/长度/宽度/颜色。
- 无 `window` 的 `indicator` 是加载错误；没有该字段的旧帧线上不变，带窗口时仍画默认细长条。
- 指示器不重建条目、不写 local/remote 槽；外部控制仍通过 `step: {slot}` 单向驱动；对外状态发布仍未实现。
