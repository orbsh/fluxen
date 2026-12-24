# 0078 — 触屏是同一套指针手势模型，不是每组件再写一份

状态：**Accepted**（2026-12-18）。

## 问题

渲染器以前能用鼠标、不能用手指：`frame` 与 `tree` 的拖放挂在 HTML5 `dragstart`/`drop` 上，而手机浏览器（以及微信 WebView）对触摸从不触发这些事件，于是可拖卡片和树行在手机上移不动；hover 打开的交互与极小的点击目标也默认了有 hover、有像素精度的指针。需要决定：是否每个组件内部再写一套触屏分支，以及是否用 trait 抽象「输入后端」。

## 决定

1. **单一输入模型，不设后端 trait。** 鼠标、笔、触摸是同一族 Pointer Events，浏览器已经做了归一；给 Mouse/Touch 各写一个实现，等于为一个浏览器伪造两个后端，把同一状态机复制进组件并把 view 层泛型化。真正的接缝是「纯识别器 + 薄 DOM 适配」：`ui_core::gesture::PressDrag` 是由 `down`/`moved(x, y, now)`/`release` 推进的纯 Rust 状态机，原生单测覆盖；DOM 半层只负责绑 pointer 事件、pointer capture 与命中测试。组件只声明节点语义（tap、drag、滑条），不判断「是不是触摸」来选第二条代码路径。
2. **触摸拖动是长按后拖，鼠标拖动是过阈值即拖。** 浏览器没有内置触屏拖放、没有长按识别、也没有手指遮挡处理，这些都得自己做。鼠标/笔按下后移动超过 `MOUSE_SLOP` = 5px 进入拖动；手指在 `LONG_PRESS_MS` = 350ms 内移动超过 `TOUCH_SLOP` = 8px 即取消按压、把这次手势让给浏览器（正常滚动）；按住不动超过 350ms 才开始拖动，此后阻止 `touchmove` 默认行为，页面不会在拖动底下滚动。`pointercancel` 干净收尾；按压在拖动源上时抑制 `contextmenu`，避免 Android/微信长按菜单抢走这次按住。
3. **鼠标与触摸共用一条拖拽路径，并带浮动副本。** `frame` 与 `tree` 都移除 HTML5 DnD（鼠标与触摸都走指针路径）；`upload` 从系统拖入文件仍保留 data-transfer 处理，它自己的选文件按钮本来就是点击。pointer capture 把事件流留在源元素；指针下的落点由 `elementFromPoint` 按页级注册表查出（frame 用 `data-drop-token`，tree 用 `data-tree-path` / `data-tree-token`）；上行负载不变（`frame`：目标 sink 上的 `{id?, tag?}`；`tree`：`{op: "move", from, to}`）。拖动开始时为源元素克隆一个 `position: fixed`、`pointer-events: none` 的幽灵副本跟随指针；触摸时它悬在指尖上方 28px，使被拖对象与手指下的目标都可见。源元素本身留在原位——cargo 仍是它自己的子树。
4. **能力差异交给 CSS，不做组件分叉。** 触屏适配是 `assets/trait.css` 里的能力查询：交互控件 `touch-action: manipulation`、`-webkit-tap-highlight-color: transparent`、`@media (pointer: coarse)` 下的最小点击区域（按钮、步进器、tree 展开/删除/行、picker chip/notch）、`.drag-source` 上的 `-webkit-touch-callout: none`、`-webkit-user-select: none`、`user-select: none`、`touch-action: manipulation`。tap/click、原生 `input[type=range]` 滑条、picker 行、面板原本就能用手指操作；同日修好的面板 top layer（0077 时期）覆盖 drawer 遮罩与 modal。
5. **addon 在模块契约内自持手势。** `3dbrowser` 单指环绕、双指平移 + 捏合缩放（复用鼠标拖动/滚轮的同一批相机函数，canvas 保持 `touch-action: none`）；`forcegraph` 单指仍用于拖节点/环绕，新增双指平移目标与捏合缩放；`splatviewer` 依赖 GaussianSplats3D 内置 OrbitControls 的触屏支持；`g2chart` 是点击驱动。

## 浏览器支持与限制

Pointer Events 得到现代 Chromium/Chrome、Safari/iOS 13+、Android WebView 与当前微信 WebView（Android 的 XWeb、iOS 的 WKWebView）支持；长按菜单抑制在微信里最要紧。更旧的微信内核（老 X5）缺少渲染器别处早已依赖的特性——CSS `:where()` 与面板用的 top-layer Popover API——所以实际下限是当代 WebView/Chromium，而非旧版微信。`anchor` 面板用的 CSS anchor positioning 更新一些（较新的 Chromium/Safari）；更旧的移动内核若必须支持 anchor 面板需要回退方案。这些浏览器都不内置「按住、拖动、避让手指」的原语；上述行为由我们自己实现。

## 验证

Chromium 159 headless 加 CDP 触摸仿真：长按把 frame 拖到目标上，出现 `drop-armed`/`drop-over`，上行 `dest: pin, id: rail, data: {id: m42, tag: message}`；长按把 tree 行拖到另一行，上行 `dest: tree.op, id: t, data: {op: move, from: a, to: b/a}`；鼠标拖动发出相同负载；两次触摸拖动过程中 `[data-drag-ghost]` 存在且 `pointer-events: none`、位置高于触点、松手后消失。`cargo test --workspace` 全绿（ui-core 库 112 例，含 4 条 `gesture` 识别器单测）；`cargo clippy --workspace --all-targets` 无新增警告。`stage` 的 YAML 校验现在也把 `tree` 列为可写 sink 的节点（accrete 的 tree 早就有 `sink`），之前带 sink 的 tree 会在加载时被拒。
