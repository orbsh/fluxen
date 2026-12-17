# 0071 — 内联 style 是 unsafe：特质只通过类组合

状态：Accepted（2026-12-16）。

## 问题

节点的 `style` 映射允许生产端把任意 CSS 声明直接写进一个元素。这是线协议里的 `unsafe` 块：它越过层序、令牌面、主题规则和特质词汇，而且不能组合——下一个节点无法继承或覆盖已经写下的东西。带 `style={"flex": "0 0 180px", "width": "180px"}` 的商品卡片就是例子：宽度被冻在卡片里，按钮高度交给 flex 拉伸决定（实测各卡片按钮 39–127 px 不等），没有任何类能对它负责。

## 决定

1. **特质是类。** 几何、间距、颜色、边和效果来自 `core.css` 与宿主 profile 的类令牌。缺少的特质在 `core.css` 补一次（例如给占满所有轨道的网格项加 `.span-all`），所有需要它的节点复用；不给单个节点写 `style`。
2. **卡片墙用 grid，不用换行 flex。** 墙用 `display: grid`、`grid-template-columns: repeat(auto-fill, minmax(180px, 1fr))` 和 `align-items: start`。宽度归轨道：各列等宽；窗口不够宽时轨道数减少，下一张卡流向下一行。子项不带 `width` 或 `flex-basis`。flex wrap 适合子项有固有宽度的条带——它也能换行，但每个子项都要自己声明 basis，那正是当初写出内联宽度的原因。
3. **内联 style 只作为绑定保留，不作为特质。** 仅当值在运行期计算、类无法拼出时才允许——例如设置页的色片按当前令牌写 `background: var(--<token>)`。这类位置要注释说明原因。写死几何值从来不是合法例外。
4. **生产端只写变体名，宿主把变体换成类。** 技能选择令牌（`variant="card"`、`variant="tool-row"`），profile 将其映射为类。`style` 映射会把 profile 令牌通道特意关上的自由类名口子重新打开。

## 后果

- reSKILL 的聊天视图改用网格墙（`rx-views` 网格轨道，非卡片项跨所有轨道）；工具行、头部分区、通知层、登录卡片、技能正文与设置色片都改为类令牌。search-products 技能的商品卡不再带 style。
- fluxen 自己的示例也照同一条规则：`examples/yaml/{00.main,13.canvas.3dbrowser,16.canvas.splat,18.editor,20.forcegraph,21.forcegraph.addon}.yaml` 里的 addon 框从 `assets/custom.css` 的命名类取尺寸（`stage-fill`、`addon-model`、`addon-splat`、`addon-editor`、`addon-editor-short`、`addon-graph`），`examples/walkthrough.py` 用 `walkthrough-splat` / `walkthrough-model` / `walkthrough-editor`；`crates/stage/tests/examples.rs` 会在示例节点带 `attrs.style` 时失败。G2 图表 spec 里的 `style`（线宽、填充透明度）是模块载荷，不是节点 attrs，保留。
- 商品墙实测：951 px 宽下五条 187 px 轨道，按钮全部 122 × 39 px，卡片上没有内联 `style` 属性。
- 新的布局需求成为 `core.css` 特质（或宿主 CSS 类）；规则写进 `why-not-tailwind` 与 wiki。
