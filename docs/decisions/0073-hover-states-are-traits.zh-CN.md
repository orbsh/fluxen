# 0073 — 悬停状态自成特质，动画跟着属性走

状态：Accepted（2026-12-16）。扩展 ADR 0072（链接节点）与 ADR 0069（颜色角色）。

## 问题

链接原本只有一条立即出现的悬停下划线。页面需要悬停背景浅染或悬停边框：浅染从链接自己的颜色算出来，边框可以选择主题角色和任意几条边。样式表里没有对应的特质，而它唯一的通用过渡类（`is-ease`，`transition: all 1s ease`）范围太宽、时长太长，不能当悬停效果的运动部分。把动画单独做成特质也说不通：`transition-property` 必须由拥有被动画属性的那个特质携带。

## 决定

1. **两个悬停效果特质，不设通用动画特质。** `.is-hover-wash` 在元素背后画径向渐变，`.is-hover-line` 在元素四周长边线。各自只过渡自己负责的一个属性（浅染过渡 `opacity`，边线过渡 `background-size`）；独立的运动特质被拒绝，因为它只能写 `transition: all` 或需要一份开放式的属性表，`is-ease` 保持原样。
2. **浅染从 `currentColor` 算。** `::before` 画 `radial-gradient(circle at 50% 50%, color-mix(in oklch, currentColor 22%, transparent), transparent 70%)`，继承圆角、`pointer-events: none`，用透明度过渡淡入淡出。透明的混合对象保住当前色相，不会和白色平均成别的色。浅染不读令牌，跟着链接在自己底面上已有的颜色走。
3. **边线是四个独立的边层。** `::after` 里四层线性渐变分别贴住四条边；`--edge-top`／`--edge-right`／`--edge-bottom`／`--edge-left` 默认 0，`:hover` 把每条边长经 `background-size` 从 0% 过渡到 100%。`.edge-all` 把四条都设为 1，`.edge-bottom` 只设底边，四个单独的 `.edge-top`／`.edge-right`／`.edge-bottom`／`.edge-left` 可以任意组合。修饰类只把某一位从 0 抬到 1，类名顺序不决定画面。水平边从左向右长，垂直边从上向下长。
4. **边线颜色是角色或 `currentColor`。** 不带角色类时读 `currentColor`；与主题角色（`.primary`、`.secondary`、`.accent`、`.warn`、`.error`、`.is-disabled`、`.tone-clear`）同用时，现有角色规则写 `--hover-line-color: var(--tone)`；不增加颜色名。
5. **悬停特质替换默认下划线。** `.link` 不带这两个特质时保留下划线；`.link:is(.is-hover-wash, .is-hover-line):hover` 关闭 text-decoration，浅染或边线不会和下划线叠在一起。
6. **不改线协议，也不改组件。** 特质是 `core.css` 的类；`link` 本来就透传 `attrs.class`，线形状不变。

## 后果

- 链接用普通类选择状态：`is-hover-wash`、`is-hover-line edge-all primary`、`is-hover-line edge-bottom primary`、`is-hover-line edge-top edge-left accent`，两者可同时使用。
- 两个效果都是 `pointer-events: none` 的装饰层，不加节点、不引起布局变化；悬停仍是指针状态，触屏走原来的普通链接路径。
- `examples/yaml/25.links.yaml` 展示默认链接、浅染、全框、底框、两条边以及两者组合。
- 隐藏 `class` 的宿主（reflux 的 profile）要暴露这些特质需要自己的令牌或选项形状，本记录不决定。
- 被拒绝的形状：通用 `is-animation` 特质（说不出属性名）、直接过渡 `background-image`（渐变不能可靠插值，用透明度淡入绕开）、四个伪元素（一个元素只有两个，一个 `::after` 里的四层渐变同样能独立控制四条边）。
