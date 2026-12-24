# 0079 — 触屏读每次指针事件的类型，不在宿主启动时探测

状态：**Accepted**（2026-12-18）。

## 背景

ADR 0078 引入共享指针手势层之后出现一个问题：拖动源会调用 `gesture::is_touch(&ev)`，那是不是让宿主在启动时判断一次页面是否在触屏设备上，再通过 mount 参数传进 fluxen 更好？动机是省掉逐事件判断，并让 `host.js` 拥有这个决定。但宿主侧只能拿到设备级线索——`(pointer: coarse)`、`navigator.maxTouchPoints`、`'ontouchstart' in window` 或 UA 字符串——并在页面挂载时定死。

## 决定

触屏是事件的性质，不是设备或页面会话的性质。`gesture::is_touch` 在 `pointerdown` 时读一次 `PointerEvent.pointerType == "touch"`，结果存进 `PressDrag.touch`；同一次按压之后的每个步骤（阈值规则、长按判定、`touchmove` 抑制、幽灵上移）都读这个已存的标志。frame 与 tree 只在创建按压时调用一次，拖动启动分支给幽灵用的是 `PressDrag.touch`。笔（pen）故意不按触屏处理：它有 hover 和精细定位，走鼠标规则。

宿主不做触屏探测，`mount` 也不加这类选项。`crates/ui_leptos/host.js` 是 wasm 挂载与上传适配器模块（ADR 0074），输入识别属于渲染器；`mount` 对选项做严格校验（`deny_unknown_fields`），宿主传个 `isTouch` 会变成第二份不受校验的事实来源，每个宿主都得填，还要和浏览器的真实事件保持同步。

设备级探测在要紧的场景恰好不准。`(pointer: coarse)` 描述的是主指针；带触摸屏的笔记本 `maxTouchPoints` 大于 0；有触摸屏但正在用鼠标的设备也带 `'ontouchstart'`。混合输入设备（触摸屏笔记本、带触控板的平板、连蓝牙鼠标的手机）上，启动时定一个标志会逼整个会话只用一套输入规则，而用户会在手指和鼠标之间切换。`pointerType` 逐事件变化，不需要任何配置就能把每种交互判对。`trait.css` 里的 `@media (pointer: coarse)` 是另一件事——由 CSS 按主指针给点击目标定尺寸——手势识别仍按事件的指针类型；以后若要照顾混合设备的点击目标大小，用 `any-pointer: coarse` 即可。

addon 在各自的输入处理里遵循同一规则：`forcegraph` 检查 `event.pointer_type() == "touch"` 维护手指表并启用双指平移/缩放；`3dbrowser` 根本不需要类型判断，它按指针数量区分（单指针环绕、双指针平移/捏合），鼠标右键单独保留。

## 后果

- 不新增 `mount` 选项，没有宿主侧能力探测，也没有会与事件流不一致的状态；混合设备按每次交互正确工作。
- 判断是每次指针按压一次字符串比较，不是每次移动都判断；开销可忽略，而且结论来自浏览器权威字段。
- 测试通过 CDP 触摸仿真驱动（它发出 `PointerEvent.pointerType == "touch"` 并让 `(pointer: coarse)` 生效），fluxen 没有需要同步维护的第二条触摸测试路径。
- 如果将来有宿主伪造指针事件、其 `pointerType` 与真实输入不符（远程串流、回放），干净的做法是在那个适配器边界显式声明输入模式，而不是靠设备探测猜。目前没有这种选项。
