# 0084 — fluxen 拥有自己的协议版本；连接建立时确认一次

状态：**已接受**（2026-12-22）。

## 问题

fluxen 二进制帧目前以一个字节开头：`acc::VERSION`。这个字节是 acc 格式的帧版本，但 fluxen 一直把它当作自己的动作协议版本用。于是每次 fluxen 的 action schema 改动都被迫升上游 acc 的版本（ADR 0080 记下了这些升位：v2 `SetData`、v3 `stamp`、v4 `Records`……），即使 acc 的值模型、schema 语法和 collection 编码完全没有变。所有权是反的：acc 是一个有自己成帧契约的独立格式；fluxen 是拥有自己闭合动作词表的消费方。

这个字节还是按帧付的：每个值都带同一个连接级事实。一帧的协议版本不会逐帧变化，把它逐帧携带还会引出不该属于编解码器的逐帧版本探测。

## 决定

1. **acc 保留自己的版本；fluxen 拥有自己的版本。** `acc::VERSION` 保持 10，只描述 acc 编码。fluxen 定义 `content::PROTOCOL_VERSION`（这次 stamp schema 改动用 11；之后走自己的计数）。fluxen 的 action schema 变化只推进 fluxen 的计数，绝不推进 acc。
2. **fluxen 帧不再带版本字节。** 二进制帧只是 action list 或 `Outflow` 的 acc 编码；JSON 帧只是 JSON 编码。版本是连接状态，不是负载。逐帧 `decode_auto` 退役：连接固定 codec（目前 `?codec=acc|json`），页面按该 codec 解码，不再逐帧嗅探格式或版本。
3. **连接建立时确认一次版本——在宿主的会话层。** 握手、ping、pong 属于传输之上的宿主会话层，不属于 fluxen。会话层可以在打开连接时发一个极小的二进制握手帧，携带十进制协议版本；**检查是可选的，默认关闭**（知道客户端匹配的宿主直接忽略，需要防守的服务端记住不匹配并关闭）。大多数部署完全不需要：WebSocket 有内置 ping/pong，刷新浏览器就会下载当前构建。
4. **fluxen 只暴露版本，不再多管。** wasm 库导出 `protocol_version()`（`content::PROTOCOL_VERSION`）；宿主的 JS 会话层需要握手时从 wasm glue 读取它。fluxen 没有 `hooks.handshake` / `hooks.ping`、没有定时器、没有外层帧解析、没有 pong 处理，也不带内置传输：连接和会话归宿主（`host.js` 用 WebSocket，也可以换成 HTTP 或其它）。fluxen 只接收宿主提供的字节流。
5. **静态 HTTP blob 不需要版本字段。** 缓存的 `.acc` 字节按内容寻址：协议版本不同，帧字节就不同，hash 也就不同。`/_reflux/frame` 的 302 跳转表和 blob 映射由服务端维护；如果一台服务端同时服务多个 fluxen 版本，它自己维护映射。缓存元数据、路径或响应约定里都不加版本标记。
6. **清理错误的 v11 落地。** 上一次为了 fluxen 单方面的改动强行发布了 acc，所以撤回 acc `v0.11.0` tag，`acc::VERSION` 回到 10，acc crate 版本回到 0.10.3。fluxen 已发布的 `v0.7.12` 实现撤回后按本方案重切；reflux 未推送的 0.6.8 一起跟改。

## 后果

- `acc` 不再受 fluxen 动作变化影响。fluxen 二进制帧就是 acc 值编码本身，不带前缀；所有 fluxen golden 去掉首字节，devtools 解码器不再检查版本字节。
- 握手/ping/pong 在宿主会话层，不在 fluxen；wasm 只通过 `protocol_version()` 暴露 `content::PROTOCOL_VERSION`。不用握手的宿主什么都不发。
- wasm 库增加 `protocol_version()` 导出，宿主会话层从 glue 读取；fluxen 不获得任何传输/会话知识。
- 静态缓存 hash 会变；旧 blob 不会被新服务端的跳转表再引用，不需要缓存迁移。
- ADR 0080 的逐帧版本字节与逐帧 `decode_auto` 表述、ADR 0083 的 `acc::VERSION` 10 → 11 表述，被本记录取代。
