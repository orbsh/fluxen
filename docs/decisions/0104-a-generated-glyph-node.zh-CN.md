# 0104 — 生成的 glyph 节点：参数化 SVG，三种图标，三种效果

状态：**已被 ADR 0109 取代**（预置动画 glyph，2026-12-29）；本文保留为历史记录。原状态：**Accepted**（2026-12-25，已实现）。验证：`cargo test --workspace` 全绿；Chromium 探针在
经 reflux 渲染的 glyph 页面与 reSKILL 探针头部上：圆环呼吸、齿轮转动、方块闪烁；预览文本的
`live` 消失后动画停止而图标仍可见；同一页两个渐变 glyph 有不同的 defs id；卡片贴合文字、没有
行尾箭头。`36.glyph.yaml` 由 stage 示例解析测试覆盖。

## 问题

流式卡片需要头部动效（思考时呼吸圆环、工具时转动齿轮），文字尾部也已有三个流式图形——但尾标是
三个 CSS mask 预设，每个绑定一个效果，头部也无从选择几何。mask 无法参数化（粗细、渐变、齿形、
孢子数）；一次性 CSS 精灵也无法两处共用。火柴人精灵观感差，同时退役。

## 决定

1. **`glyph` 节点从参数生成 SVG 几何。** `attrs.shape` 取 `ring | gear | block`（block 是填充
   方块别名）。ring/block 取 `form: circle | square`、`stroke`、`fill`、`gradient`；gear 取
   `teeth`、`tooth: square | pointed`、`spores`、`spokes`；所有形状取 `size`（CSS 长度，缺省
   `1em`）和 `effect: breathe | blink | spin`（缺省：ring→breathe、gear→spin、block→blink）。
   效果轴与形状轴正交。
2. **渲染器现场生成 SVG，缓存几何而不是 DOM。** `ui_core` 的 glyph 组件用 `f64` 计算外齿路径、
   用 evenodd 挖出的孢子/辐条孔以及描边细节；`GearKey` 映射到 `OnceLock<Mutex<…>>` 缓存里的
   `Arc<GearGeom>`。填充时齿轮是一条 `fill-rule: evenodd` 的 path；描边时分别画外轮廓、孢子圆和
   辐条线。ring/block 直接用 `circle`/`rect` 图元。几何用 `currentColor`；`gradient: true` 增加
   每实例独立的 `<linearGradient>`（`currentColor` → 透明），其 id 不进缓存——同页两个 glyph
   不会共用 defs id。`size` 只走 CSS，不进入缓存 key。默认值按 1em 指示器调：24 网格上描边 1.6；
   齿轮缺省 8 齿、齿深且窄（根半径 6.9、外半径 10.1；根部半角 0.26 pitch，顶部 0.20 方齿 /
   0.07 尖齿），让齿谷保持张开、齿形读起来是齿轮而不是圆环；孢子缺省为 0——内部孢子和辐条是给
   大尺寸的细节，Rust logo 式孢子传 `spores: 5`。请求时五颗孢子位于半径 4.1、自身半径 1.4。
3. **效果是类，不是几何：** `.glyph.breathe` 跑 `glyph-breathe`（opacity + scale），
   `.glyph.blink` 跑 `glyph-blink`（steps），`.glyph.spin` 跑 `glyph-spin`（rotate），与文字
   尾标的三种效果一致。`prefers-reduced-motion` 去掉动画。宿主可以停掉动效而不隐藏图标
   （停止时 `animation: none`）；图标不会自行淡出。
4. **文字尾标保留三个预设并共用同一套词表：** `tail: block | gear | ring` 对应闪烁方块、转动
   齿轮、呼吸圆环；`runner` 移除。尾标活跃态现在按**任意变化**判定，新增的
   `TextAttr.live: true` 只报告同样的 `live beat-a|beat-b` 类而不画尾标——旁边的宿主指示
   （reSKILL 折叠头部 glyph）用这个状态控制自己的动画。安静一秒后状态消失；外层尾标淡出，
   而头部 glyph 保持可见且静止。

## 形状

```yaml
type: glyph
attrs: {shape: gear, tooth: pointed, teeth: 12, spores: 5, spokes: 2, gradient: true}
```

`36.glyph.yaml` 展示三种形状、block 别名、带孢子/辐条的尖齿齿轮和渐变圆环。

## 后果

- `content::PROTOCOL_VERSION` 从 17 升到 18：`Accrete::glyph` / `GlyphAttr` 增加节点与字段，
  `TextAttr` 增加可选 `live` 布尔。DevTools 解码 wasm、reflux 的 schema 快照/profile/SDK 与
  acc-py 绑定同轮重建。
- 不引入新依赖：几何用标准库数学；缓存只按页面实际用到的参数 key 增长，规模很小。
- 圆环缺省是描边圆；`form: square, fill: true` 得到方块光标；`block` 形状名只是这个别名，
  不是第二套几何。

## 为什么不用

- **全靠 CSS mask。** 表达不了任意的齿形、孢子数、辐条数或渐变；mask 预设会按组合数量膨胀类，
  而不是用一个参数化节点。
- **addon JS 模块。** 一个常驻的小内联图标不该付出模块下载/导入或宿主挂载钩子的成本。
- **缓存 DOM 或渐变 defs。** DOM 归 Leptos 所有，必须按挂载重建；缓存的 defs id 会在多个
  glyph 之间相撞。
