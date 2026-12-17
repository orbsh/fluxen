# 0074 — 上传字段，及其字节归宿主所有

状态：**Accepted**（2026-12-17）。

## 问题

表单需要文件输入：选择文件、知道何时完成以及变成了什么，再让外层 loom 把结果和其他字段一起打包。上行线是 JSON/CBOR 控制面，必须保持单一只做控制面——把字节（base64 或二进制帧）放上去会把上传绑死在 WebSocket 上，让重连和背压变成渲染器的问题，也堵死直传对象存储的路。渲染器同样不能拥有 endpoint、凭证或存储策略（ADR 0040/0046：renderer 给开口，host 给意见）。

## 决定

1. **`upload` 是一个字段节点。** 新 Accrete 变体 `upload`，与 `input`/`picker` 共用字段契约（ADR 0032）：携带 `tag`，没有自己的出口，值由外层 loom 收集、打包、reset 和计数。形状：`{id?, tag?, attrs?, source?, placeholder?, accept?, multiple?, children?}`。`accept` 只是浏览器选择器提示，实际约束归宿主/服务端。`children` 是选择按钮的标签内容（ADR 0077）；`placeholder` 是字符串回退。
2. **值是记录信封；字节永不上线。** 单文件是 `{name, size?, type?, value?}`，空为 `null`；`multiple: true` 时是记录数组（空为 `[]`）。`name`/`size`/`type` 来自浏览器的 `File`；`value` 是宿主钩子返回的 JSON（例如 `{key}` 或 `{id, url}`），对渲染器不透明。服务端把同一条记录写回 `source.default` 即可预填；渲染器里没有任何转换器。
3. **字节走 `hooks.upload`，一个按 mount 提供的宿主回调。** 页面在 `mount(el, { hooks: { upload } })` 里提供 `upload(file, { id, signal, onProgress }) => Promise<any>`：
   - `file` 是浏览器 `File`；`id` 是 upload 节点的 id，用于分流；`signal` 是 `AbortSignal`（重新选择、移除、reset、卸载时 abort）；`onProgress(loaded, total)` 报字节，`total = 0` 表示未知。
   - resolve 的 JSON 值成为 `record.value`；reject 的消息显示在字段里，旧值保留。渲染器看不到 URL、header、token 或协议。
   - 没有钩子：控件渲染为禁用并警告一次；不静默发网络请求。
   - 机制沿用 ADR 0047：JS 函数放 `thread_local` 表，`Ctx` 只持有 id 和 `Send + Sync` 的 Rust 适配器；返回的 Promise 用 `JsFuture` await；进度经 `Closure` trampoline 跨回，取消经保存的 `AbortController`。
4. **状态与批次语义。** 一次选择是一个事务：显示每个文件的进度，只有全部成功才修改字段值；任何失败（宿主 reject）都保留原值并显示错误。重新选择会 abort 上一批并忽略其迟到回调。移除已有记录是即时操作。上传进行中，upload 字段把所有祖先 loom 标为 busy（`LoomState.busy`）：`submit` 拒绝、对应按钮渲染为禁用，点击不会发出上传即将替换的旧值。`sends: 0` 与其它字段一样禁用。`reset: clear` 使用字段自己的空值（`null` 或 `[]`），而不是 `empty_like` 的对象 → `{}` 规则。
5. **发布包附带 JS 宿主库，承载默认适配器。** 发布包包含 `fluxen-host.js`（零依赖 ESM，由 `scripts/ui_dist.py` 从 `crates/ui_leptos/host.js` 生成并把散列 glue/wasm 名填进去）。导出 `mountFluxen`（只初始化一次 wasm，把 `options.upload` 合并进 `hooks`）以及 `upload.multipart`（POST FormData 到常规 web 框架端点）、`upload.raw`（PUT File 本体，即 `curl -T` 形状）、`upload.presigned`（先向签名端点要 URL/headers，再 PUT——S3 预签名 PUT 或自家先签发后 PUT）、`upload.route`（按 upload 节点 id 选择）。进度、取消、错误文本与 JSON 解析共用同一层 XHR。特殊传输（S3 multipart、tus、自定义重试）仍写成普通 `hooks.upload` 函数，库原样透传。CDN/网址映射归签名端点或宿主的 value 回调——字段里存稳定 key，绝不存一次性预签名 URL。

## 后果

- 带附件的表单仍是一个 loom：`loom > upload(tag: doc)` 把 `{doc: {name, size, type, value}}` 和其它字段打进同一个 Outflow；渲染器和上行线都不含 HTTP。
- 直传 S3 时字节路径没有应用服务器，但仍有签名者（控制面）；下载/CDN 地址由签名端点或宿主派生，不归 fluxen。
- 每个消费者只需配置一个适配器，不必重写 XHR 进度/取消/错误处理；缺少 endpoint 会在调用处成为配置错误，不是静默默认值。
- 新门禁：accrete 的线形状测试、ui-core 的作用域/空值测试、假钩子的浏览器 e2e（进度、重选 abort、busy 阻止提交、打包值）、`fluxen-host.js` 适配器测试，以及发布 manifest 的六文件包。

## 明确不采用

- **用 addon 模块上传**：今天可行，但丢掉 loom 的 tag/reset/sends/皮肤集成，且每个应用都要为通用字段打包模块。
- **节点上写 URL 由渲染器 fetch**：把 endpoint、认证、CORS、重试放进渲染器；违反 host-owns-address 规则，且一页不能接多个后端。
- **字节走上行传输线**：把上传绑在控制 socket 上，重复对象存储的活；base64 膨胀载荷，大文件会堵住帧。
- **`input kind: file`**：input 的 kind 是文本元素和解析；文件字段是异步、多文件、带进度的，还有自己的空值——独立字段节点让两边都简单。
