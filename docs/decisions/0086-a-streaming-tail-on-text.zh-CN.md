# 0086 — `text` 的流式尾标：节点上的声明，重起周期的指示器

状态：**Accepted**（2026-12-23，已实现）；**已由 ADR 0109 修订**：`tail` 现在是闭集六预置枚举
`dot | bar | sparkle | ring | block | dots`，`::after` 图形改为注入的 `.text-tail` span。原状态：**Accepted**（2026-12-23，已实现）。验证：`cargo test --workspace --offline` 通过；Chromium
探针在带 `tail: block` 的 markdown `text` 节点上：追加一个词加上 `live` 与 `beat-a`/`beat-b`，
`::after` 图形从第一帧开始运行交替的 `tail-blink-a`/`tail-blink-b`；0.3 秒后再来一个增量切换 beat
类并重新起跳；安静 1.25 秒后 `live` 消失、opacity 为 0，之后的增量又能重新显示；控制台零错误。

## 问题

流式 `text` 槽按词级 PATCH 逐段长出来。读者需要看到段落还在继续写——LLM 式的打字指示器——
但指示器不能在每个词之间闪没并重新起跳，也不能让生产方每帧多带一个“光标开/关”字段。

## 决定

1. **`TextAttr` 增加一个可选字段：`tail`。** 取值为预设（未知值回退到方块）：`block`（闪烁的
   实心方块）、`gear`（转动的齿轮）、`ring`（呼吸的圆环）。三种图标、三种效果；这套词表与折叠
   探针卡片的头部指示器共用。不新增节点，不要求写入端保存状态。

2. **渲染器从任意变化推导活跃态。** `ui_core::widgets::text_` 保留上一个字符串，将 `now != prev`
   视为活动。每次变化置 `live`、重置 1 秒空闲定时器，并交替 `beat-a` / `beat-b`（两份相同关键帧名，
   让每次更新都从原周期的第一帧重新开始）；旧变化的超时用代际计数器忽略。初始内容保持安静；安静
   1 秒后去掉 `live`、停止动效。替换或缩短文本同样算一次更新（头部预览可能从上一行或上一个工具
   标签切到另一个）。`attrs.live: true` 请求同样的 `live beat-a|beat-b` 状态但不带尾标类，
   旁边的 glyph 可以跟随同一活跃态。线上帧不发每帧的开关。

3. **淡出与动效分离。** 纯文本（`format: plain`）的图形是文本节点自身的 `::after`，默认 markdown 模式是最后一个 markdown
   块的 `::after`，两种情况都紧跟最后一个字符且不多出 DOM 节点。图形动画（`tail-blink-a/b`、
   `tail-spin-a/b`、`tail-breathe-a/b`）在每次更新时从第一帧重新开始并按自身周期循环；`live`
   同时过渡图形 opacity（180 ms）。安静 1 秒后外层图形淡出。宿主可以自行定位或保留图形
   （reSKILL 的探针头部把它移到左端，并覆盖 opacity 让它在动画停止后仍然可见）。
   `prefers-reduced-motion: reduce` 停止运动但保留淡出。

## 形状

```yaml
type: text
attrs: {tail: block}
source: {slot: summary}
```

## 后果

- walkthrough 的打字段落只声明一次 `tail: block`；Python 生产方仍然只发文本 PATCH。
- 图形固定占行内空间（`inline-block` 宽高），出现与淡出不会让最后一行回流。
- 换样式只需要换 CSS 类；定时器、增长判定和淡出逻辑共用。
