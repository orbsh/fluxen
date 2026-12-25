# ADR 0027: A frame is one node — "will this be filled?" is a binding, not a type

状态：已接受
日期：2026-11-18
仓库：fluxen

## 背景

组件目录里有两个东西住在同一个文件（`components/case.rs`），却分属两条轴：

    case         case.rs:9    结构容器：children 写死，bind 只是个名字（class/id）
    placeholder  case.rs:52   数据区域：绑 Source 时画槽里的节点树并淡入，否则画 children

`placeholder` 的实现是 `case` 的超集——它的 else 分支就是 `case` 干的事。唯一
的差别是"绑了 source 时读不读槽"。

把它们分成两个组件，等于要求作者在写布局时预判这块将来会不会被数据填。而答案
会变：今天静态的容器，明天要变成某个区域。类型不能后加，绑定能。

这个代价在 prism 的外框上真实发生过：pager 的行用了 `case` + `source`，看起来
完全正确，渲染出来却永远是空盒子——因为 `case` 把 binding 当名字，不画槽里的东西。
一个组件如果是"画 children 的盒子"，另一个是"画槽的盒子"，那这条规则就该由
**绑定**表达，而不是由节点类型表达；否则同一个盒子在两种用法之间切换要换类型，
而写帧的人并不知道自己六个月后会不会需要它。

## 决定

1. `case` 改名 `frame`（结构体 `Case` → `Frame`，`CaseAttr` → `FrameAttr`）。
2. 删 `placeholder`。它的行为并入 `frame`：

       source 有值   槽有节点 → 画槽里的树（一次性淡入淡出）
       槽空          → 画 children（默认内容）
       无 source     → 画 children

3. `attrs` 统一用 `FrameAttr`（`class`/`selector`/`horizontal`/`grid`），所以原来
   `placeholder` 撑不起的 grid 布局现在一条路都通。
4. 淡入淡出改由 CSS 一次性动画承担（`trait.css` 里的 `.is-fade-in-and-out`）：元素随
   槽值重建，动画自己重播，不再需要 JS 去找 id 加类再删类。时长与缓动是语义令牌
   `--frame-fade-duration`（600ms）与 `--frame-fade-easing`（ease），由宿主的设置面暴露；
   `--frame-fade-duration: 0ms` 关闭闪动，reduced motion 下也不播放。
   闪动颜色从页面纸色派生：`--fade-in-out-color` 在派生令牌段计算为
   `oklch(from var(--bg) calc(l + (0.5 - l) * 0.22) calc(c * 2) h)`——浅米白背景闪出更深的米白，
   深背景闪出稍亮的暖深灰；宿主可在根/主题元素上覆盖 `--fade-in-out-color`。被动画的直接子节点
   同时带 `border-radius: var(--round)`，闪动区域与圆角挂载卡片一致。
   `.is-fade-in-and-out` 是通用的公开效果类，不是 frame 专属行为：任何容器都可以经 `class`
   带上它（槽绑定 frame 会自动加），后台更新重建该容器的直接子节点时动画重播——就是
   Discourse 那种“内容变了”的实时提示。要让服务端写槽触发它，最省事的形态是槽绑定 frame：
   把 frame 绑到槽上，后台任务更新槽即可。它是一次性的重建动画，不是持续状态样式：直接子节点
   必须被替换/重新渲染，keyframes 才会再次播放。

## 迁移

    {"type": "case"}         → {"type": "frame"}
    {"type": "placeholder"}  → {"type": "frame"}   （保留 bind，行为不变）

## 后果

- 一个盒子只有一种写法；"静态"与"被数据填"是同一个节点的两种状态。
- **隐藏耦合要记住**：`use_common_css`（`hooks.rs:12`）按类型名决定默认是否加
  `col`，表里原本写的是 `"Case"`。改名时这张字符串表必须同步，否则所有 frame
  都不再默认纵排——布局会整体散掉，而编译器不会提醒。
- DOM 里的 class 从 `case`/`placeholder` 变成 `frame`。`trait.css` 里没有这两
  个类的样式（`.f`/`.g`/`.col` 管布局），所以没有样式回退。
