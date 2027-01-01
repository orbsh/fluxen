# 0120 — 触屏按住数值行进入编辑，输入面开在手指上方

状态：Accepted（2027-01-01）；已用于 picker 滑杆、数字步进器和颜色字段。缺口阶梯与菜单 picker 目前仍走点击路径，文本输入保留原生键盘。

触屏入口按事件判断（ADR 0079）：只有 `pointerType == "touch"` 才进入这条路径。没有启动时的 能力探测标记，鼠标和笔保持全部现有行为。

## 决定

1. **按住进入，拖动预览，松手提交。** 手指在数值行上停住 250 ms（且位移不超过 8 px 容差）才把 按压变成编辑；在那之前移动超过容差就把手势交还浏览器（正常滚动）。编辑期间阻止 `touchmove` 并抑制右键/上下文菜单，避免列表滚动或 WebView 长按菜单抢走手势。 2. **一个顶层输入面，开在手指上方。** `ui_core::touch` 在顶层层打开 `popover="manual"` 卡片， 位于触点上方 12 px（`translate(-50%, -100% - 12px)`）。它不进入行的布局且 `pointer-events: none`，所以读形态——数字、色块、字面量——整个手势期间的 `getBoundingClientRect()` 不变。 3. **预览只在本地，提交只写一次。** 按住时控件快照当前值，移动只更新本地显示；松手写一次字段并 调用 `field_changed(..., Some(Emit::IMMEDIATE))`；`pointercancel` 恢复快照。已提交的按住会吞掉 浏览器在触摸抬起后合成的兼容 click；未按住的快速点击仍走普通点击路径（例如颜色面板打开）。 4. **一维数值用整行。** 滑杆把整行宽度上的水平拖动映射到 `[min, max]`，按声明的 step 量化； 数字步进器每 10 px 移动一个单位，保留原有小数部分。滑杆的原生 `<input type="range">` 在每次 触摸期间由 `touchstart` 捕获监听器禁用（`data-touch-guard`），否则浏览器会在触点处立刻改值； 鼠标和笔仍驱动原生 range。 5. **颜色字段折成二维手势。** 水平移动改当前通道，垂直移动以 40 px 步长切换通道，并在当前三个 通道间循环（`L`、`C`、`H`，字段没有 alpha）。输入面列出三个通道并高亮当前通道；预览与面板 写同一个三元组。 6. **只有点名的控件加入。** `.touch-edit` 特质（`touch-action: pan-y`，关闭选择与长按菜单）挂在 滑杆、步进器与颜色根节点上；颜色面板内输入与步进器按钮被选择器排除，保留自己的触摸行为。

## 后果

- `crates/ui_core/src/touch.rs` 放纯识别器与拖动映射（`TouchHold`、`drag_value`、`drag_steps`、 `drag_channel`）及原生单测，另有 DOM 属性和共享顶层输入面。
- `assets/component.css` 在 `@layer components` 里放 `.touch-surface-*`，并把 `.touch-surface` 加进 popover reset 列表；`assets/trait.css` 放 `.touch-edit` 特质。
- 已在 Chromium 159 CDP 触摸仿真下对同时含三种控件的探针验证：按住时输入面出现在触点上方 （滑杆按住时仍是 32，+60 px 拖动到 43 并在松手时提交一次），步进器 +60 px 从 3 到 9，颜色 字段先把 L 从 0.70 改到 0.84，再垂直切到 C 后从 0.12 改到 0.18；读形态矩形在操作前、中、后 不变；快速点击仍能打开颜色面板；`cargo test -p ui-core touch::tests` 覆盖识别器与映射。
- 未做：缺口阶梯/菜单 picker 与文本输入；若宿主合成 `pointerType` 不匹配的指针事件，覆盖点应 在该适配器边界，不做设备探测。
