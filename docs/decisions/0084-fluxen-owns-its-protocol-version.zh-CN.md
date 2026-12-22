# 0084 — fluxen 拥有自己的协议版本；连接建立时确认一次

状态：**已接受**（2026-12-22）。

## 问题

fluxen 二进制帧目前以一个字节开头：`acc::VERSION`。这个字节是 acc 格式的帧版本，但 fluxen 一直把它当作自己的动作协议版本用。于是每次 fluxen 的 action schema 改动都被迫升上游 acc 的版本（ADR 0080 记下了这些升位：v2 `SetData`、v3 `stamp`、v4 `Records`……），即使 acc 的值模型、schema 语法和 collection 编码完全没有变。所有权是反的：acc 是一个有自己成帧契约的独立格式；fluxen 是拥有自己闭合动作词表的消费方。

这个字节还是按帧付的：每个值都带同一个连接级事实。一帧的协议版本不会逐帧变化，把它逐帧携带还会引出不该属于编解码器的逐帧版本探测。

## 决定

1. **acc 保留自己的版本；fluxen 拥有自己的版本。** `acc::VERSION` 保持 10，只描述 acc 编码。fluxen 定义 `content::PROTOCOL_VERSION`（这次 stamp schema 改动用 11；之后走自己的计数）。fluxen 的 action schema 变化只推进 fluxen 的计数，绝不推进 acc。
2. **fluxen 帧不再带版本字节。** 二进制帧只是 action list 或 `Outflow` 的 acc 编码；JSON 帧只是 JSON 编码。版本是连接状态，不是负载。逐帧 `decode_auto` 退役：连接固定 codec（目前 `?codec=acc|json`），页面按该 codec 解码，不再逐帧嗅探格式或版本。
3. **连接建立时确认一次版本。** socket 打开后，客户端发一个极小的外层协议 ping 帧，内容是十进制协议版本的短 UTF-8 文本消息（例如 `11`，两字节；不是 JSON 对象，也不是 `Outflow`）。服务端在业务层之前剥离这一帧、检查版本，不匹配就关闭连接。主服务端路径按自己支持的版本回答；框架不重试版本不匹配的握手。服务端如需应答，同样在动作列表之外。
4. **`host.js` 通过握手钩子暴露版本。** wasm 库导出 `protocol_version()`（`content::PROTOCOL_VERSION`）；`host.js` 从 wasm glue 读取它，并放进 `hooks.handshake` 回调的上下文（上下文还带宿主需要的连接信息）。内置 transport 用这个上下文发 ping 帧；自定义 transport 可以用同一上下文做自己的握手。每次 socket 打开（包括重连）调用一次钩子。
5. **静态 HTTP blob 不需要版本字段。** 缓存的 `.acc` 字节按内容寻址：协议版本不同，帧字节就不同，hash 也就不同。`/_reflux/frame` 的 302 跳转表和 blob 映射由服务端维护；如果一台服务端同时服务多个 fluxen 版本，它自己维护映射。缓存元数据、路径或响应约定里都不加版本标记。
6. **清理错误的 v11 落地。** 上一次为了 fluxen 单方面的改动强行发布了 acc，所以撤回 acc `v0.11.0` tag，`acc::VERSION` 回到 10，acc crate 版本回到 0.10.3。fluxen 已发布的 `v0.7.12` 实现撤回后按本方案重切；reflux 未推送的 0.6.8 一起跟改。

## 后果

- `acc` 不再受 fluxen 动作变化影响。fluxen 二进制帧就是 acc 值编码本身，不带前缀；所有 fluxen golden 去掉首字节，devtools 解码器不再检查版本字节。
- 每条连接上客户端→服务端的第一帧是短版本 ping；服务端在解码动作前剥离。重连会重发。错误或缺失的握手是连接错误，不是坏动作。
- `host.js`/wasm 增加协议版本导出与 `hooks.handshake` 上下文；transport hook 从 boot 拿到同一个版本，不猜测。
- 静态缓存 hash 会变；旧 blob 不会被新服务端的跳转表再引用，不需要缓存迁移。
- ADR 0080 的逐帧版本字节与逐帧 `decode_auto` 表述、ADR 0083 的 `acc::VERSION` 10 → 11 表述，被本记录取代。
