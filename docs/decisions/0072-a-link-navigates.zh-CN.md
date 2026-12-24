# 0072 — 链接负责导航，按钮负责提交

状态：Accepted（2026-12-16）。

## 问题

导航项原本是 loom 里的按钮。按钮的默认类表带着 `is-shadow`，reset 层又给每个 `button` 边框和背景；要让它像导航项，就得加 `is-borderless`、`is-shadowless`、`is-ghost` 三个关闭项，再带上 loom 的 `div.case` 包装，还为了标当前项加了 `ButtonAttr.route`。问题在于原语用错了：按钮提交一组表单值，导航项是链接。

## 决定

1. **新增 `link` 节点。** `LinkAttr` 带必填 `href`；`Link` 带 `id`、`attrs` 和可响应的标签——`source` 是字符串回退，`children`（ADR 0077）存在时是组合标签。它渲染 `<a class="link" href="…">`，没有边框、底色或阴影，也不需要外层 loom。`trait.css` 的 `.link` 只给文本链接行为：颜色继承、悬停下划线、焦点环——当前项外观由宿主画。
2. **导航由宿主运行时接管点击。** `reflux.js` 拦截同源路径链接的普通左键点击（无修饰键、无 `target`、无 `download`）：更新地址栏并发送与浏览器前进/后退相同的 `reflux:nav` 宿主事件。带修饰键的点击和外链交回浏览器。服务端路径（`_on_nav`、`location`、只写一次 `routes` 槽）不变。
3. **`aria-current="page"` 标当前项。** `mirror()` 把每个 `a[href]` 路径与页面路径比较并打标；宿主 CSS 给这个状态上色（reSKILL 的主色顶栏把当前链接画成主色的反转）。前缀路径（`/skills/…`）保持所属分区高亮。
4. **按钮收回职责。** 移除 `ButtonAttr.route`、`.is-ghost` 和 `.is-shadowless`；按钮回到只管提交。角色 `.inverse` 保留为角色组合（反转主色按钮即 `primary inverse`）。

## 后果

- reSKILL 的导航项改为 `h.link(label, href=…)`，不再有 loom 包装和点击闭包。
- 两套 SDK 都暴露 `link(value, href=…)`；schema 臂列表多一个类型，可绘制夹具也补上。
- 链接没有运行时也是普通 `<a>`；有运行时则变成页面切换。
