# 0109 — 预置动画 glyph 取代现场生成的 glyph 几何

[English](0109-preset-glyphs.md) | 简体中文

- 状态：Accepted（2026-12-29）；2026-12-29 已实现
- 取代：ADR 0104 的现场生成 glyph（`ring | gear | block` + effects）

## 背景

ADR 0104 让 `glyph` 在运行时生成参数化 SVG 几何（`ring` / `gear` / `block` 与 `breathe` /
`blink` / `spin` 交叉），并带有几何缓存、逐实例渐变 id，以及针对小尺寸的参数调校。复杂度落在
渲染器里，成品在指示器尺寸下的效果也难以保证；产品需要一组固定的、有表现力的 agent 活动图标，
它们作为一套素材一起绘制和调过动画，因此效果可控。

## 决策

1. **glyph 节点只指定预置名，不再参数化几何。** `GlyphAttr` 收窄为 `class`、`selector`、
   `preset: GlyphPreset`、`size`。`GlyphPreset` 是闭集 54 个名字：`tool`、`workflow`、`search`、
   `thinking`（默认）、`streaming`、`document`、`code`、`database`、`voice`、`browser`、`image`、
   `inference`、`memory`、`done`（icons1 的 agent 图标），`retry`、`retry_warn`、`rate_limit`、
   `upload`、`download`、`cloud_sync`、`save`、`verify`、`send`、`export`（icons3 的应用任务图标），
   `reconnect`、`live`、`record_mic`、`record_video`、`notify`、`locate`、`delete`、`connect`、
   `boost`、`pairing`（icons4 的连接、硬件与系统状态图标），`pay`、`bill`、`analytics`、
   `metrics`、`write`、`sort`、`translate`、`archive`、`approve`、`delivery`（icons5 的商业、分析与
   编辑状态图标），以及 `deploy`、`security`、`biometric`、`alert`、`merge`、`container`、`key`、
   `polish`、`swipe`、`maintenance`（icons6 的部署运维、安全与交互状态图标）。
   删除 `shape`、`effect`、`form`、`stroke`、`fill`、`gradient`、`teeth`、`tooth`、`spores`、`spokes`。
2. **尾标预置也是固定打字光标（icons2）。** `TextAttr.tail` 变成闭集枚举
   `TextTailPreset { dot, bar, sparkle, ring, block, dots }`；没有字符串回退，也没有旧 `gear`。
   text 渲染器在最后字符后注入 `.text-tail` span 承载该预置的内联标记（注入最后一个 markdown
   块的 HTML 内，或纯文本之后）；CSS 负责布局、`live` 透明度与 `beat-a`/`beat-b` 周期重启，以及
   reduced motion。
3. **预置素材与动效是渲染器里的固定资产。** `ui_core::components::glyph` 构造每个 glyph 预置的
   静态内联 SVG 子元素（24×24 viewBox、`currentColor`、按预置的 `stroke-width` 与类名），
   `ui_core::widgets::text` 发出打字光标的标记；`assets/component.css` 拥有全部动效类与关键帧
   （`glyph-spin`、`glyph-spin-ccw`、`glyph-search`、`glyph-pulse`、`glyph-bounce`、`glyph-scan`、
   `glyph-blink`、`glyph-db`、`glyph-wave`、`glyph-radar`、`glyph-float`、`glyph-node`、
   `glyph-pop`，以及六个尾标的 `tail-*` 双胞胎）。不再有运行时几何生成、参数缓存或渐变 defs id。
4. **动效默认开启、可关闭。** glyph 和尾标在挂载/活跃时播放；`prefers-reduced-motion` 去掉全部
   运动但保留图标可见。宿主在 glyph 上设置 `--glyph-play-state: paused` 即可暂停；停止时图标不会
   自行隐藏。
5. **类名留在组件区域。** 每个 glyph 实例都是 `--glyph-- glyph preset-<name> _ __ <external>`；
   动画类都限定在 `.glyph` 之下，不占用页面自身的类词表。尾标的标记在 `.text-tail` 之下，动效在
   `component.css` 的 `.text` 之下，仍用 `live beat-a|beat-b` 重启周期。旧 `::after` 尾标 mask、
   `block`/`gear`/`ring` 字符串词表和 `gear` 预置删除。
6. **线上版本保持 20。** `GlyphAttr` 与 `TextAttr.tail` 在同一未发布线形修订里一起改，合并后的
   版本号就是 20（不升 21）。`examples/yaml/36.glyph.yaml` 展示全部 14 个 glyph 预置，
   `examples/yaml/42.typing.yaml` 展示六个尾标预置。DevTools 解码产物以及下游 schema/SDK/vendor
   副本按新线形重建。

## 理由

渲染器不该充当视觉标记的几何合成器。固定预置让图形与动效一起调校，线形很小，每个实例行为一致，
并移除了只为程序化 SVG 而存在的缓存和渐变 id 机制。

## 否决方案

- **保留生成几何并并列增加预置。** 两套图标系统都要维护，参数化组合在小尺寸下依然无法保证。
- **SVG sprite sheet 或外部素材文件。** 几个很小的内联标记不需要增加 fetch/宿主耦合；内联 SVG
  让节点自包含，`currentColor` 处处可用。
- **在标记里用 SMIL 或动画 SVG。** 宿主 CSS 难以暂停，也不易遵守 reduced motion；类驱动的 CSS
  动画与 fluxen 其他动效词表一致。

## 后果

- 使用 `shape`/`effect` 的旧生产者必须改到 `preset`；serde 会忽略未知旧字段，所以迁移前节点仍会
  渲染默认预置。`TextAttr.tail` 使用方必须改选六个新预置名之一（`block` 仍是终端方块；`gear` 删除）。
- `36.glyph.yaml`、`42.typing.yaml`、schema/SDK 夹具、`motion_traits.rs`、`accrete/tests/glyph.rs`、
  `llms.txt` / `llms.zh-CN.md` 和 ADR 0093 的词表列表跟着新字段集更新。
