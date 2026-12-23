# 0040 — transport 是一个运行时钩子，不是第二个产物

状态：**已接受**（2026-11-25；2026-12-22 修订——内置 transport 已删除）。已实现：
`crates/ui_leptos/src/hook.rs`（读取与包装，缺失或形状不对是 mount 报错）与 `crates/ui_leptos/host.js`
的 `sessionTransport`（默认的 JS socket，带 §3 交给它主人负责的重连——见 ADR 0044）。

---

## 1. 问题：一个需要我们没发布的 transport 的宿主

`Transport` 是原始字节上的两个方法（`emit`、`on`）。但要用我们这条 WebSocket 以外的东西，唯一的办法是写一个 **Rust** boot：实现那个 trait，再照抄 `mount()` 的组装（渲染器的 boot：读它的设置、codec、`Ctx::new`、`mount_to`、上行句柄）——169 行，每个宿主，每次都要。

人们真正想要的 transport，正是浏览器 `WebSocket` 表达不了的那些：POST + SSE、与页面其余部分共用一条 socket、鉴权头、宿主自己已经掌握的重连与退避策略、一个现成的客户端库、HTTP/3。这些每一样都天然住在宿主的 **JavaScript** 里。

所以问题是：一个 JS 宿主如何接管 transport，而不必分叉 boot？

## 2. 诱人的错误答案：第二个产物

把 `ui-core` 编成一个「core wasm」，导出一套 `#[wasm_bindgen]` 表面，让 JS 去 boot 它。否掉了，四条理由，每一条都活得比第一个发布更久：

- **它其实并没有把 boot 移出 Rust。** `Ctx::new` 必须在 Leptos 执行器里跑（`mount_to` 的闭包；提前调用会 panic 并说「before a global executor was initialized」）。所以导出的入口点*就是*一个 boot：它建响应式根、挂载它、发布页面句柄。JS 拥有的会是 transport，而不是 boot——这与钩子给的东西一样，还多出一份 ABI。
- **一份 ABI 就是一份版本契约。** 每一次碰到导出表面（或传字节的形状）的核心改动，都会弄坏所有照着它写的 JS boot，而两个产物必须同步发布。
- **codec 会有两个家。** `content::codec` 在 Rust 里编解码；JS boot 要么接收导出的 codec（又一份 ABI），要么重新实现它（同一条线上格式的两份实现，逐渐走偏）。
- **两个产物，两套测试矩阵。** 同一份源码编两次，同一批闸跑两次，两条发布流程——而且产物并不小：今天整个包是 2.86 MB 的 wasm，boot 只占其中 185 行，所以第二个产物就是第二个 2.86 MB。

而第二个产物比钩子多买到的唯一一样东西，是第三方 boot 作者——一个谁也没有的消费者。

## 3. 决定：一个必填的钩子，在 mount 之前读一次

产物仍然只有一个。boot 在构建任何东西之前先在 `options.transport` 里找这个钩子，再找一个全局：

```
window.fluxenTransport = {
  emit(bytes: Uint8Array): void        // 一帧上行，已编码
  subscribe(push: (bytes: Uint8Array) => void): void   // boot 把 sink 交给你；每条下行帧都由你来 push
}
```

存在 → boot 把它包装成一个 `Transport` 并挂载。缺失或形状不对 → mount 报错。自 2026-12-22 起没有内置
transport 可以回退：`transport-ws` crate、`LiveWs` 与 boot 里的 `TransportConfig` 都已删除；`fluxen-host.js`
里的 JS 会话（`mountFluxen` → `sessionTransport`）是默认宿主对这个钩子的实现（WS、重连、死窗、policy）。

规矩，每一条都是有意为之：

- **在 mount 时读一次。** transport 在 `Ctx::new` 之前选定，因为 `Ctx::new` 会把它吃掉。没有「事后再换 transport」这回事：在一个活着的响应式根下面换掉 transport，意味着重放我们并不保存的状态。
- **只搬字节流。** 钩子搬的是字节。`ActiveCodec` 仍然住在 Rust，仍然来自 `mount(el, {codec})` / `?codec=`（缺省 `acc`）；boot 编码上行、解码下行。一个连 codec 也选的钩子，会把「字节不对，页面空白」变成缺省的失败方式。
- **缺失或形状不对，是 mount 报错**，并在控制台里点名。fluxen 自己不打开任何 socket，所以没有可以躲在后面的回退。
- **框架里没有重连。** 框架什么都不重试：`Transport` 没有重连，`Ctx` 也没有。重连归 socket 的主人——宿主的 transport（ADR 0044）；默认宿主的 `sessionTransport` 实现了那份时间表。框架在一条关掉的 transport 上做的事，与它在一条关掉的 socket 上做的事一样：页面还在，连接不在。
- **无论谁搬字节，上行句柄都从 `mount()` 回来。** 页面代码不知道跑的是哪条 transport；句柄都是同一条通往 `Ctx::send` 的腿。

## 3.1 默认路径后来怎样了

直到 2026-12-22，默认路径是 boot 里的一条 Rust socket（`LiveWs`）：页面自己声明的死窗、带退避的重连、没有
探测（ADR 0044 §2）。修订：那条 socket 随 `transport-ws` 一起删了——渲染器没有 socket。默认宿主的 socket 住在
`fluxen-host.js` 的 `sessionTransport` 里（同样的死窗、同样的退避、同样的 256 帧发件箱、同样的
`mountFluxen` 上的 `policy` 对象），作为 `transport` 钩子交给 boot。ADR 0044 的数字跟着一起搬了过去。

## 4. 代价

- **每帧上下行各跨一次界。** 下行：JS → wasm。上行：wasm → JS。现在每个宿主都走钩子：没有默认路径；
  这是渲染器不拥有 socket 的代价。
- **一份公开契约。** `window.fluxenTransport` 是有文档、有测试的 API，而这个字段在 boot 里被读——那是一个
  以前完全属于我们的地方。
- **闸对着真 transport 跑。** 默认宿主的 `sessionTransport` 就是 harness 的 transport；页内极小的回环绕
  覆盖钩子那条路。

## 5. 这不是什么

- **不是「自带服务器」。** 宿主说的仍然是这份文档的线上格式：下行同一种动作列表，上行同一个 `Outflow`。
  钩子改变的是谁搬这些字节，不是它们是什么意思。
- **不是一个重连／退避框架。** 见 §3。
- **对每个宿主都是一次改动（2026-12-22）。** prism 与 reflux 以前挂不带钩子的默认 boot；内置 socket 没了
  之后，两家都得提供一条——reflux 用它自己的 `socketTransport`，prism 用它自己的会话，默认宿主用
  `fluxen-host.js` 的 `sessionTransport`。
- **不是「核心 + 自己的 boot」那一行。** 那一行是链接 `ui-core`、用 Rust 写自己 boot 的宿主；这一行是留着
  我们的 boot、只提供 transport 钩子的宿主。两行——`external-integration` 里的表两行都写明了。