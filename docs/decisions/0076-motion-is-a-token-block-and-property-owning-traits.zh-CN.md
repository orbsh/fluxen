# 0076 — 动效是令牌块，它的特质拥有自己驱动的属性

状态：**Accepted**（2026-12-17）。

## 问题

时间参数原本是散的：`.is-hover-wash` / `.is-hover-line` 带 `--hover-duration/easing`，`.is-hover-fade` 带 `--fade-duration/easing`，胶囊带 `--pill-duration/easing`，tiles 有 `--leave-ms` 和硬编码的 `180ms ease` 入场，每个新效果都要自己再挑一遍默认值。没有一个语义位置能让宿主一次改掉"这个界面的节奏"，悬停特质旁边也没有一组具名的动效特质：抬起、按压、加载态都是各页面临时写的 CSS。

## 决定

1. **第四块基础令牌：motion。** `@layer semantic` 基础段新增两个叶子（共 29 个，原为 27 个）：`--motion-duration: 180ms` 与 `--motion-easing: ease`，以及两个 frame 挂载闪烁叶子 `--frame-fade-duration: 600ms` 与 `--frame-fade-easing: ease`（共 31 个；2026-12-19，ADR 0027 的槽绑定 frame 一次性闪动）。派生 `:root` 新增 `--motion-fast: calc(var(--motion-duration) * 0.5)` 和 `--motion-slow: calc(var(--motion-duration) * 2)`（派生共 17 个）。reduced motion 不是令牌：`prefers-reduced-motion: reduce` 仍是媒体查询，因为系统偏好不能被主题覆盖。`tests/tokens.rs` 数 31/17。
2. **现有效果默认读 motion 令牌，局部覆盖照旧。** `--hover-duration/easing`、`--fade-duration/easing`、`--pill-duration/easing` 默认改为 `var(--motion-duration)` / `var(--motion-easing)`；tiles 入场过渡也用它们，`--leave-ms` 默认改为 `var(--motion-slow)`。类仍可单独覆盖某个效果的变量。easing 对径向展开有效：`clip-path: circle(0% → 150%)` 插值的是半径，所以 `--hover-easing`（默认 `ease`）决定展开快慢曲线——`linear` 匀速，`ease-out` 快起慢收，`cubic-bezier(...)` 任意曲线。
3. **新动效特质放 `@layer utilities`，各自只拥有一个属性族**（不新增层，不做通用动画类——ADR 0073 的属性归属规则仍成立）：
   - `.is-hover-lift`——hover/focus-visible 时独立的 `translate: 0 calc(-1 * var(--lift-distance))`；`--lift-distance: 2px`、`--lift-duration: var(--motion-duration)`、`--lift-easing: var(--motion-easing)`。
   - `.is-press`——`:active` 时独立的 `scale: var(--press-scale)`；`--press-scale: 0.97`、`--press-duration: var(--motion-fast)`、`--press-easing: var(--motion-easing)`。
   - `.is-shimmer`——`::after` 覆盖层扫光（`fx-shimmer` keyframes，渐变由 `--fg` 派生），`--shimmer-duration: calc(var(--motion-duration) * 8)`、`--shimmer-easing: linear`。
   - `.is-pulse`——只动 opacity 的 `fx-pulse` keyframes，`--pulse-duration: calc(var(--motion-duration) * 10)`、`--pulse-easing: ease-in-out`。
4. **组合是显式的。** 一个元素只有一个 `transition` 值，所以可动效的选择器（`.link`、`.button`、`.button.is-shadow`、`.is-hover-fade`、`.is-hover-lift`、`.is-press`）共用一份过渡列表：fade 的颜色属性加上 `translate`（读 `--lift-duration`，缺省 0ms）和 `scale`（读 `--press-duration`，缺省 0ms）。lift 与 press 用独立的 `translate` / `scale` 属性，所以可以并存，不会覆盖共用的 `transform`。fade 的 `--fade-duration/easing` 默认只属于 link/button/fade 选择器。`.is-shimmer` 占用 `::after`，因此文档写明不与同样占用 `::after` 的 `.is-hover-line` 叠用；`.is-pulse` 只占用 opacity，可与两者叠用。
5. **reduced motion 去掉运动、保留颜色。** `prefers-reduced-motion: reduce` 下共用过渡时长仍降到 `0.01ms`，lift 设 `--lift-distance: 0px`，press 设 `--press-scale: 1`，shimmer 隐藏覆盖层并停止动画，pulse 设 `animation: none`。

## 后果

- 语义基础段四块：主题 13、排版 7、装饰 7、动效 4（两个全局动效缺省加两个 frame 挂载闪烁令牌）；宿主设 `--motion-duration` / `--motion-easing` 即改变所有未单独覆盖的效果节奏。
- 胶囊默认从 240ms 并到共享的 180ms（`--motion-duration`）；宿主类可用 `--pill-duration: 240ms` 恢复。
- `examples/yaml/26.motion.yaml` 以普通类演示 lift、press、shimmer、pulse；`motion_traits.rs` 守门钉住令牌、特质、共用过渡列表和 reduced-motion 规则。
- 发布包（v0.5.3）带了第一版动效 CSS；当前树另有 frame 挂载闪烁令牌，reflux 设置页（`examples/{zh,en}/demo_settings.py` 与 `www/static/reflux.js` 的 `TOKENS`）和 reSKILL 的 settings 扩展把语义基础段分成 31 个叶子、四组，`duration`／`easing` 两种控件种类并把 `motion-fast`／`motion-slow` 列进 `DERIVED`；它们 vendor 这份样式表并断言与 `trait.css` 一致。prism 没有 CSS 令牌设置表——它的 `ui::tokens()` 是 variant→class 预设表，不受影响；reflux 的 `profile.tokens` 同样是类预设，不是 CSS 变量。

## 明确不采用

- **新增第四种 CSS 层 `motion`**：层管优先级，不是主题分类；加一层会改变每条既有规则的层叠，仍不会给动效一个名字。
- **通用 `.is-animate` / `.is-ease-all` 词汇**：`transition: all` 会和组件打架，也说不清自己动的是哪个属性（ADR 0073）。
- **把时长塞进装饰块**：动效是时间性的，不是形状/边/阴影；单列才让四块宿主表诚实。
- **把 reduced motion 做成令牌**：会让主题覆盖读者的系统偏好，是错的。
