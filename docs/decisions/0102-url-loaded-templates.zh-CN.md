# 0102 — 首帧前按 URL 加载模板定义

状态：**Accepted**（2026-12-24）。关闭 ADR 0098 待办里的按 URL 加载预定义模板。

## 背景

模板由 `tmpl` 动作注册（ADR 0037/0080/0083），所以想用共享模板定义的页面必须先收到一帧携带它的内容。页面可能想复用跨页面的模板文件（或把定义写成独立文件），并在 producer 的第一帧页面帧到达之前加载。页面 JS 自己加载会重复注册逻辑，还可能与 transport 抢跑；CSS 不属于模板，仍留在样式表（ADR 0098）。

## 决定

1. **`mountFluxen(target, options)` 接收 `templates: URL | URL[]`。** 挂载还在准备时、transport 会话创建之前，逐个 URL 抓取并解析 JSON。接受的响应是单个模板定义 `{name, params?, data}`、定义数组，或 `{templates: [...]}`。定义按 URL 顺序、再按文件顺序追加；同名后者覆盖前者，与 `tmpl` 动作的 last-writer 规则一致。HTTP 错误、非 JSON 或缺少 `name`/`data` 的定义会直接拒绝挂载（不挂载页面）。

2. **渲染器裸 `mount(element, options)` 的 `templates` 是已经加载好的定义列表。** boot 保持同步，不抓 URL。`Opts.templates` 是 `InfluxTmpl` 定义列表（形状与 `tmpl` 动作的负载相同），所以自带加载器的宿主可以传同一份数据；`host.js` 继续拥有网络/会话层（ADR 0040/0045）。

3. **校验失败是挂载错误，不是告警。** `Boot::resolve` 在 `mount_to` 之前用与 `tmpl` 相同的 `Templates::register` 检查每个节点定义；坏的节点树让 `mount` 带着定义名拒绝。op 模板按 ADR 0083 原样存储、只在实例展开时失败，与 `tmpl` 一致。不会留下半挂载的页面。

4. **注册发生在消费任何帧之前。** `Ctx::register_template` 是 `tmpl` 动作和预加载定义共用的唯一路径。`boot` 在 `Ctx::new` 之后立刻调用它，早于宿主接缝和响应式帧消费者运行。从 `transport.subscribe` 同步推入的帧已经能看到按 URL 加载的模板。

5. **不改线上格式，也不改 CSS。** 模板文件只是节点/op 数据；CSS 留在样式表。`templates` 是挂载选项（宿主层），不是动作或协议字段，所以 `PROTOCOL_VERSION` 不变。

### 否决的方案

- **页面自己抓模板再先发 `tmpl` 帧。** 每个页面都要重复处理顺序问题，而且仍可能和第一帧抢跑；这个选项属于挂载——它本来就掌握帧开始流动之前的时刻。
- **在 wasm `mount` 里抓 URL。** 裸 mount 是同步的，网络 I/O 属于宿主会话层；塞进去会强迫每个裸宿主改用异步入口。
- **把 CSS 放进模板文件或注入样式表。** ADR 0098 要求 CSS 留在样式表；模板只是数据和布局。
- **接受 YAML 模板文件。** 动作线上已经是 JSON；在挂载边界再加一个解析器，是为没有消费方要求的文件格式增加维护面。
- **抓取失败只告警并用空模板表继续。** 缺失 URL 是配置错误；静默挂载会把问题变成以后某次空白渲染且找不到原因。

## 后果

- 页面可以写 `mountFluxen(el, {templates: "/templates/chat.json", ...})`（或列表），定义在第一帧前注册；缺失或坏文件在挂载时失败，错误里带 URL 或模板名。
- 自带加载器的裸宿主可以通过 `mount` 传同样的定义；`#{fluxen}` 自动入口没有选项通道，在收到 `tmpl` 帧前保持无模板。
- 第一个浏览器探针在 `transport.subscribe` 里同步推帧，渲染出 URL 定义的 `stamp`，加载第二个 URL 且其 `hello` 覆盖第一个，缺失 URL 会拒绝挂载且不挂载；Rust settings 测试覆盖选项解析、节点模板校验与 op 模板接受。
