# 0073 — 悬停状态自成特质，动画跟着属性走

状态：Accepted（2026-12-16；2026-12-17 修订：按指针起点展开的动画与默认淡入淡出特质）。扩展 ADR 0072（链接节点）与 ADR 0069（颜色角色）。

## 问题

链接原本只有一条立即出现的悬停下划线。页面需要悬停背景浅染或悬停边框：浅染从链接自己的颜色算出来，边框可以选择主题角色和任意几条边。样式表里没有对应的特质，而它唯一的通用过渡类（`is-ease`，`transition: all 1s ease`）范围太宽、时长太长，不能当悬停效果的运动部分。把动画单独做成特质也说不通：`transition-property` 必须由拥有被动画属性的那个特质携带。悬停效果还需要鼠标进入点来做径向展开，而纯 CSS 读不到指针位置。

## 决定

1. **两个悬停效果特质，不设通用动画特质。** `.is-hover-wash` 用一个实心新颜色层（`::before`）从指针起点把表面颜色换掉；`.is-hover-line` 从同一原点把边线层（`::after`）露出来。颜色变化是圆形擦除（`clip-path: circle(0% → 150%)`），不是渐变插值；各自只过渡自己负责的属性，所以不需要单独的运动特质，`is-ease` 保持原样。
2. **新颜色是 `--hover-color`，角色类下亮一号。** 中性缺省是 `color-mix(in oklch, var(--fg) 14%, var(--bg))`；角色类设为 `oklch(from var(--tone) calc(l + 0.08) c h)`。`::before` 写实心 `background-color: var(--hover-color)`，继承圆角、`pointer-events: none`，从 `var(--hover-x) var(--hover-y)` 用 0%→150% 的圆形裁剪展开。`--hover-color`、`--hover-duration`、`--hover-easing` 让宿主类调整；默认是 `var(--motion-duration)`／`var(--motion-easing)`（180ms ease，ADR 0076）。
3. **边线是四个独立的边层。** `::after` 里四层线性渐变分别贴住四条边；`--edge-top`／`--edge-right`／`--edge-bottom`／`--edge-left` 由 `.edge-all`／`.edge-bottom`／`.edge-top`／`.edge-right`／`.edge-left` 从 0 抬到 1，这一层的 `clip-path` 按指针起点把这些边展示出来。修饰类只抬某一位，类名顺序不决定画面。边线颜色是 `currentColor`；与主题角色（`.primary`、`.secondary`、`.accent`、`.warn`、`.error`、`.is-disabled`、`.tone-clear`）同用时由 `--hover-line-color: var(--tone)` 给出。
4. **指针起点是运行时变量契约。** 样式表把 `--hover-x`／`--hover-y` 默认设为 `50% 50%`。`ui_core::hover::watch_pointer(root)` 在挂载元素上装一对委托的 `pointerover`／`pointerdown` 监听，把相对最近 `.is-hover-wash, .is-hover-line` 元素的指针偏移（px）写进去。参考启动器在 `rough::watch_skin` 旁调用它；自写启动器的宿主也要调用，没有它时效果仍从中心工作。键盘 `:focus-visible` 走中心回退。
5. **悬停特质替换默认下划线。** `.link` 不带这两个特质时保留下划线；`.link:is(.is-hover-wash, .is-hover-line):hover` 关闭 text-decoration，浅染或边线不会和下划线叠在一起。
6. **默认淡入淡出微交互是对擦除动画的另一种选择。** `.is-hover-fade` 在旧颜色和新颜色之间过渡 `color`、`background-color`、`border-color`、`box-shadow`、`opacity`，由 `--fade-duration`（`var(--motion-duration)`，180ms）、`--fade-easing`（`var(--motion-easing)`，ease）和同一个 `--hover-color` 控制；`.link` 与 `.button` 继承这组过渡，悬停/聚焦时把背景淡入到 `--hover-color`——带 wash 或 line 特质时不这样。宿主类覆盖变量即可自定义。`prefers-reduced-motion: reduce` 下时长降到 0.01ms。
7. **不改线协议。** 特质是 `trait.css` 的类；`link` 与 `button` 本来就透传 `attrs.class`，线形状不变。

## 后果

- 链接用普通类选择状态：`is-hover-wash`、`is-hover-line edge-all primary`、`is-hover-line edge-bottom primary`、`is-hover-line edge-top edge-left accent`，两者可同时使用。波纹从鼠标进入点展开；一个伪元素只呈现一个波纹，重复点击不会叠出多层。
- 两个悬停效果都是 `pointer-events: none` 的装饰层，不加节点、不引起布局变化、没有与浏览器无关的状态；悬停仍是指针状态，触屏走普通路径，键盘焦点用中心回退。
- `examples/yaml/25.links.yaml` 展示默认链接、浅染、全框、底框、两条边以及两者组合。G2 图表模块自己的 `style` 键仍是模块载荷，不是节点属性。
- 隐藏 `class` 的宿主（reflux 的 profile）通过开放的 `classes=` 使用这些特质；`variant=` 只保留为可选预设。
- 被拒绝的形状：通用 `is-animation` 特质（说不出属性名）、直接过渡 `background-image`／`radial-gradient`（渐变不能可靠插值，用实心裁剪层 + `clip-path` 绕开）、四个伪元素（一个元素只有两个，一个 `::after` 里的四层渐变同样能独立控制四条边）。
