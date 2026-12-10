# GPUI 作为第二个宿主

收集在这里，因为这个问题还会回来。这里的任何东西都没有排期，也没有一条是决定：它写的是树已经支持什么、代价会是什么，以及一个真正的提案必须先通过的判断。

## 两句话说结论

接缝允许——`accrete`、`content` 和 `transport` 不认框架、不认 DOM，所以一个 GPUI 渲染器能正好接在 `ui_core` 接的地方。渲染那一半不是移植而是重写，而它落成的形状是一个原生窗口，不是浏览器。

## 已经成立的部分

- 词汇是纯数据：`crates/accrete/src/lib.rs` 是一个封闭枚举加 `Bind`，`crates/content` 承载帧，`crates/transport/src/lib.rs` 是 31 行的 `emit` / `on`，压着原始字节。入 = `Vec<Content<Accrete>>`，出 = `Outflow`。三者谁都没有提到 leptos 或 `web_sys`。
- 这一半能原生构建，已经是证明过的，不是期望：`crates/stage` 就是一个压在这三个 crate 上的原生二进制（外加 `tokio-tungstenite`，那本来也是原生宿主需要的 WS 客户端）。
- ADR 0002 的判断不是「只许一个后端」。它结尾那句才是实际的规则：第二个后端可以接受，前提是它的渲染模型仍留在同一条零编译期结构的约束里，*并且*它不要求 DSL 携带运行时句柄。GPUI 两条都满足——它每一帧都从数据构建自己的元素树，而它的任何东西都不会进入 `accrete`。所以在现行 ADR 之下，答案是「重新评审，可能通过」，不是「禁止」。
- `crates/forcegraph` 的数学那一半——`camera`、`force`、`frame`、`pick`——是纯的、可在宿主上测试、不依赖平台的；只有它的 WebGL2 渲染那一半属于浏览器。

## 账单

- **`ui_core` 带不过去。** `src/` 有 3706 行：`components/` 的 17 个文件和 `widgets/` 的 8 个都是 `leptos::html::*` 加 `web_sys`；`ctx.rs` 的四个平面在构造上就是 `RwSignal` / `Owner` / `SendWrapper`；`render.rs` 是一次 `gen_dispatch!` 调用，产出 leptos 视图。一个 GPUI 后端是一个体量相当的平行 `ui_gpui`。唯一可复用的那段逻辑是 `dispatch_msg`（`ctx.rs:236`–`382`，压过 layout / data / list / vals 的 reducer），而它可作为*形状*复用，不是作为代码——它写的是信号。
- **词汇的一部分是 DOM 事实，不是数据。** `panel` 的四个 cell（固定定位与堆叠上下文，从 `float`/`layer`/`portal` 折出来）、`tiles` 的跟随尾部滚动、`frame` 的 `attrs.draggable` / `attrs.accept`（`web_sys::DragEvent`）、`svg` 的路径数据、`input` / `textarea` 的回车语义与 IME。GPUI 对其中大多数有答案，但每一条语义——事件何时触发、携带什么——都得重新决定，并用新的闸门重新钉住。
- **五个宿主类型是部署产物，而它们是那道硬缺口。** `addon`（模块宿主）、`g2chart`（G2 spec）、`editor`（Monaco）、`diagram`（`mermaid.min.js`）和 `forcegraph`（three-d + WebGL2）都是在一个容器上挂载渲染器（`components/addon.rs` 共用同一个 `mount_module`）。在原生宿主里，每一个要么需要自己的实现——一个图表渲染器、一个从 `cosmic-text` 起步的编辑器、一条走 GPUI canvas 的 3D 路——要么从 profile 里被去掉。这就是「一个跑得起来的 GPUI 宿主」和「一个可用的 GPUI 宿主」之间的全部距离。
- **样式通道消失。** 令牌通道是 `variant` → 类 → `reflux.css` 的 `@layer reflux` 里的一条规则。GPUI 窗口里没有 CSS，所以「样式归外壳所有」变成 Rust 里的一个主题表，而 `profile.json` 里的每一个令牌都要在那儿有一个值。
- **反应式语义变了。** Leptos 的细粒度信号是 ADR 0002 自己写下的选它的理由：一个流式的 `Concat` 只重跑它碰到的那个文本节点。GPUI 是 entity 加 `notify()`，每帧重建一次 `Render`；按节点的粒度意味着按节点的 entity，而这份代价得量出来，不能假定（Zed 在里面流式输出文本，所以它是可能的——不是免费的）。
- **浏览器事实无处可去。** `reflux:path` → `pushState`、`reflux:title` → `document.title`、`hello` / `reflux:nav` 上的 `location.query`，以及 `mount()` 返回的上行把手，全都是*客户端运行时的*，而那个运行时按定义就是浏览器形状的。原生窗口没有地址栏：路由要么自己长出一个画出来的地址栏，要么路由契约被重新决定。原生的 `Transport` 是容易的那一部分（gloo-net → `tokio-tungstenite`）。
- **分发整个变了。** 今天 fluxen 以 trunk 构建的 wasm 织机形态发布，reflux 把它钉进一个页面和一个 wheel。GPUI 宿主是一个原生二进制；`pip install reflux` 这条路对它完全不适用。

## GPUI 自己的状态

crates.io 上的官方 `gpui` crate 是 0.2.2，2025-10 发布，此后没有更新；它已经不能再对着当前的 `libc` / `ashpd` 构建，所以今天 `cargo add gpui` 是一步就断的开头。跟上游意味着一个 git 依赖，或者 `gpui-unofficial` 镜像（1.28.x，跟随 Zed 的 tag，Apache-2.0）。它在 1.0 之前，版本之间有破坏性变更，约 66K SLoC，而它的 Linux 支持是真的（wayland 和 x11 后端，Zed 跑在它上面）。

## 三种读法，三个不同的答案

- **「fluxen 长出一个原生宿主。」** 可以接受。价钱是第二个渲染器，外加对五个部署产物和令牌通道的一次裁决。这是 ADR 量级的工作：先按 ADR 0002 的判断写后端评审，然后建一个最小的宿主，能画出八个动作和词汇里不含产物的那个子集。
- **「reflux 变成一个桌面应用。」** 这是另一个大得多的问题：reflux 的浏览器假设——地址栏是路由的权威、一次刷新就是一台新设备、令牌搭在 `hello` 上、wheel 分发一个页面——全都要重新回答。在这个前提下，GPUI 是贵的那条路；一个只说线上协议、不理 `accrete` 的原生客户端更便宜。
- **一个套在现有织机外面的原生外壳**（wry / tauri 承载当前的 wasm）。这不是「GPUI 做前端」，而是唯一一个能把今天的渲染器放进桌面窗口、且渲染器零工作量的选项。

## 一个提案必须先定下什么

五个带产物的类型（`addon` / `g2chart` / `editor` / `diagram` / `forcegraph`）：实现、推迟到模块宿主接缝之后，还是从原生 profile 里删掉。上面那张单子上的其余每一条都是代价；这一条是产品决定，而它决定了 GPUI 宿主是一个更小的 fluxen，还是一个形状不同的 fluxen。