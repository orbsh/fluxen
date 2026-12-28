# 外部集成

写给任何把本渲染器送到浏览器的一方：Rust 网关、Python 宿主、一个内嵌页面。它说明复用哪些、
必须自备哪些、线上说什么、一帧怎么变成画面，以及两个实例——prism 会场（Rust，把已构建的产物挂成静态根）与
reflux（Python，钉住发布产物）。

全文只讲一条规则：**渲染器不为任何宿主适配。** 适配的是宿主——它提供 transport 与 boot，
并说渲染器的线上格式。

## 1. 复用与自备

复用（核心，不做 I/O，不假设浏览器）：

| crate | 内容 |
|:--|:--|
| `accrete`（+ `accrete_macro`） | 节点词汇与九个动作 |
| `content`（+ `codec`） | `Outflow` / 动作结构体；JSON 与 `acc` 编解码 |
| `ui-core`（今天的 `ui_leptos` 去掉 boot） | `Ctx`（layout/data/list/vals/drag 信号）、`render::dispatch`、组件、widgets |
| —（仓库根 `assets/modules/forcegraph`） | 三维图 Addon 模块（相机、布局、拾取）——不认框架、不认 DSL、不认协议 |
| ——（仓库根 `assets/`） | 样式表与模块：静态源，不是 crate。`ui-assets` 只为 `manganis` 包过一层，而那张登记表在 dioxus 后端退场时就失去了唯一读者 |

刻意不在表里的：boot（`ui_leptos`）与它的 JS 宿主库（`fluxen-host.js`）。它们也是 crate/文件，但它们是
**我们自己的宿主**——参考构建要发的支持性代码，不是消费者依赖的面。线上格式那条 transport crate
`transport-ws` 已经退场：boot 自己不带 socket（ADR 0040、ADR 0044，2026-12-22 修订），浏览器侧的
transport 是宿主提供的钩子，而 `fluxen-host.js` 是它的一个实现。判据一句话：`crates/` 只放外部按名字
依赖的东西；`assets/` 是页面资源与页面加载的 JS/wasm 模块的源；`examples/` 只有可运行的线上示例。
核心不依赖 boot，也不依赖宿主的 transport。

自备：

1. **transport**——Rust 侧是 `transport::Transport` 的一个实现；浏览器侧是 JS 钩子
   `{emit(bytes), subscribe(push)}`，传给 `mount(element, { transport })` 或挂载前装在
   `window.fluxenTransport` 上。出字节，入原始帧流。它不编码、不解帧，该 crate 的注释原话如此。
   `fluxen-host.js` 的 `mountFluxen` 用 WebSocket 会话实现了这样一个 transport。
2. **boot**——页面从哪来、socket 在哪、页面是否得到一个 JS 上行把手。
3. **帧**——应用的视图操作；若应用有静态骨架，还有一份布局文档。

接缝只有一处：`Ctx::new(transport: Rc<dyn Transport>, codec: ActiveCodec)`。它之上不知道字节
从哪来，它之下不知道 Accrete。

## 2. 线上格式

下行，一帧**就是**动作列表——`create` / `set` / `append` / `move` / `remove` / `patch` / `tmpl` / `stamp` / `empty`
八个动作按序组成的数组；整槽写由 `set` 的三种载荷形态承担（ADR 0067）。渲染器这一侧没有信封（ADR 0021 决策 6）：`content` 只剩动作与
`Outflow`；宿主只有在「帧不止一类」时才需要信封——prism 有（`connected`、`init.error`、
`echo.result`），`stage` 与 reflux 各只有一个动词，所以都没有。

所以一帧永远是数组——单条动作也是「一个元素的数组」——线上要么是 JSON 数组，要么是 `acc` 二进制帧。其余
形状在入口就被拒，并且说清理由：旧的信封形状（JSON 对象或 CBOR map）解出来是
`frame is an envelope (map), not an action list`，于是还在发 `Message` 的宿主看得到原因，而不是一片
空白。

宿主动词（`connected`、`login.result`、`turn.delta`）走宿主自己的信封、走宿主自己的腿。渲染器从
来看不到它们，也不提供过滤——ADR 0003 的 `ev` 闸跟着信封一起走了。

上行（页面 → 宿主）：`content::Outflow { dest, id?, data }`——**目标**：这次交互调起宿主上的哪个
处理器。它刻意不叫 `slot`，两个方向不对称。`event` 在这条线上根本不出现（ADR 0023）。

编解码：默认 `acc`（schema 驱动的二进制编码，ADR 0080）；读侧按帧首字节逐帧自适应，`?codec=` 只钉客户端**发**什么。宿主可以自由混用。文本形态是 JSON。

纪律：帧的形状在生产端检查，不在渲染器里碰运气。字段不对的动作是解码失败加一条日志，绝不是
画出一半。reflux 仓的 `reflux/wire.py` 是这道闸的完整例子——词汇封闭性加取值域检查，都发生在
帧被构建的地方。

## 3. 渲染流程——进来的是字节，出去的是画面

帧不是对 DOM 的补丁。它是对一个信号的写入，重画的也是那个信号。两个方向都穿过同一处接缝：以下
全部发生在 `ui-core` 加上你自备的 transport 之内。

### 3.1 下行：宿主 → 页面 → 屏幕

1. **字节。** 字节由宿主提供的 transport 送来——boot 包装的 JS 钩子（`options.transport` 或
   `window.fluxenTransport`），或者宿主自己的 Rust boot 喂给同一个 trait。一个读循环把每条入站帧推进
   无界通道——字符串取 UTF-8 字节，二进制原样。`Transport::on()` 把这个通道暴露为
   `Stream<Vec<u8>>`。你的 transport 到此为止：不编码，不解帧。
2. **字节进队列。** `Ctx::new` 起一个循环，把每帧字节 push 进 `ctx.transport.frame`——那是待处理的
   **队列**（`RwSignal<Vec<Vec<u8>>>`），不是「最近一帧」信号。读循环一次可以连取多帧，而 Effect
   要等微任务边界才跑；用单值信号就是后到覆盖先到，症状是连上就推的布局丢掉、页面空白。次序在这里
   是语义，队列把它守住。socket 因此在渲染路径之外，调度归 Leptos。
3. **解码。** 该队列上一个 `Effect` 取走整批，逐帧调
   `ActiveCodec::decode::<Vec<Content<Accrete>>>`，使用连接固定的 codec（ADR 0084；没有逐帧
   版本字节或格式嗅探）。解不出的帧记日志后丢弃，绝不半应用。
4. **应用。** 动作列表按序应用，每个动作只写一个信号：

   | 动作 | 写入 | 细节 |
   |:--|:--|:--|
   | `tmpl` | 模板表 | `{name, params, data}`：body 带 `type` 是节点树（由 `stamp` 节点实例化），带 `action` 是 op 模板（由 `stamp` 动作实例化）；`"$name"` 整值替换（ADR 0037） |
   | `stamp` | —（原地展开） | `{name, data}`：一个参数 map 展开成一条动作，map 数组展开成一批，按线上顺序 splice 到当前位置——动作列表直接变长（ADR 0037） |
   | `create` | `ctx.layout` | 根文档；页面的响应式根重画 |
   | `set` | 数据槽 `slot` | 一个具名节点 |
   | `append` | 列表槽 `slot` | 行身份取自 `data.id`；重复 id 拒收；`position` 从尾往内数（0 = 末尾） |
   | `move` | 列表槽 `slot` | 行 `id` 必须已在列表里；`position` 记法与 `append` 同向，但按"该行先拎出来"之后的列表数；域外拒收 |
   | `remove` | 列表槽 `slot` | 按行 id |
   | `patch` | 布局根、某一行、或数据槽 | 对节点的**线上形状**打 JSON Pointer（RFC 6901）；`slot: ""` 是根，带 `id` 是那一行，其余是具名槽 |

   **一个词一个意思。** 树里的地址叫 `slot`——`create` 用 `slot: ""` 指向根，其余都写槽名（或带 `id`
   指向某个列表槽里的一行）。上行不是槽（`Outflow.dest`，以及节点 `kind: dest` 绑定里的 `dest`）——
   两个方向并不对称，所以不共用一个词：下行往页面里的某个位置写，上行调起宿主上的一个处理器，形状也
   不同。`event` 留给 DOM 与后端自己的领域事件（槽见 ADR 0022，目标见 ADR 0023）。

   这些写入一律先 untracked 读、再 `set`：dispatch 运行在消费该帧的 Effect 里，tracked 读会让
   这个 Effect 订阅自己马上要写的槽。
5. **渲染。** 树是数据。`render::dispatch` 把节点映射到组件（`gen_dispatch!` 由 `accrete` 的枚举
   生成匹配），每个组件把自己的主体放进一个读取它所需槽的闭包里——`text_` 经 `use_source_value`，
   `tiles` 读它的列表槽。于是 `set` 或 `append` 只重画绑在该槽上的节点：没有 diff，没有虚拟 DOM
   ——信号图**就是**更新范围。空的 data 槽不渲染、不占空间（ADR 0012），所以流式段落可以先出现，
   它的框后长出来。

一个洞，以及谁来填。布局按名字声明槽，生产端就写那个名字：

```yaml
# 布局里（create）
- type: text
  source: {slot: intro}
```
```yaml
# 之后某一帧
action: set
slot: intro
data: { type: text, source: {default: "hello"} }
```
`set` 写这个槽，读 `intro` 的节点重新渲染。要让同一段继续长，用 `patch` 带 `slot: intro` 和指向
槽节点字段的指针——`patch` 是流式动词，`set` 是整值动词。列表则由布局给壳和行模板：

```yaml
- type: tiles
  source: {slot: chat}
  children:
  - type: frame
    attrs: { class: [as-stretch, box, is-border, round] }
```
此后每次 `append { slot: chat, data: { id: m42, ... } }` 加一行，按 `data.id` 认身份，所以追加
不会重建它上面的行。

### 3.2 上行：页面 → 宿主

1. **组件发射。** 节点的写口是 `sink`：`Sink { dest, scope, path }`（ADR 0031 §2）。有写口的节点经
   `use_target` 拿到一个闭包，它调 `ctx.emit(&sink, id, payload)`；没有 `sink` 的节点拿不到闭包，
   它只读。`id` 是发射节点自己的 id（没有则 `None`）；`payload` 是该组件产出的东西——表单值、
   拖拽货物、页码。`dest` 缺席的 sink 无处可去：`emit` 返回 false，什么也不发。`input` 的改动按它自己的
   时钟到达 loom（`emit`：缺省 250ms 静默，另有 `{throttle: ms}` 与 `{debounce: 0}`，ADR 0032 §8），所以
   `submit: [change]` 发几帧是生产端选的速率，不是击键次数。
2. **`Event` 上线。** `ctx.send` → `Transport::emit(transport::Event)` → 宿主的 transport
   `emit(bytes)`：组装 `content::Outflow { dest, id?, data }`，用页面构建时钉住的编码（JSON → text
   帧，`acc` → 二进制帧）编码后发出。socket 还没打开时发出的 emit 由宿主 transport 排队、打开时按序
   冲出（`fluxen-host.js` 留 256 帧的发件箱），所以抢在 `open` 之前的发射不会丢。
3. **`scope: local` 不出页面。** 带 `merge: true` 的本地写把载荷对象的成员合并进那个槽值的根（同级保留，ADR 0106）；
   不带 `merge` 的把整个 `Outflow` 存进以 `dest` 命名的槽——本地 emit 与上行帧因此共一种形状
   （ADR 0010），整条链可以在没有 socket 的情况下演练。
4. **页面自己的把手。** `mount()` 返回一个带 `send(name, data)` 的句柄，它汇入同一个 `Ctx::send`。
   页面脚本与组件共用一条上行、一种帧形状。
5. **宿主收到的只有** `Outflow`：`id` 是发射者，`data` 自由，完全属于产出它的那个组件。渲染器
   不加自己的信封，也不加自己的元数据。

### 3.3 这套流程承诺什么，假定什么

- **次序。** 一帧之内动作按列表顺序应用；帧之间按到达顺序应用。
- **失败按动作计，且留痕。** 被拒的动作记日志、同帧其余动作照常应用；解不出的帧记日志、一个动作
  也不应用。形状错误由生产端负责（§2）——解出来但字段错的帧只能被跳过，不能被修补。
- **地址必须先存在。** 往空槽 `patch`、删不存在的行、用重复 id `append`，一律「跳过并告警」。
  生产端可以连着发 `create` 与 `patch`；但不能指望渲染器替它重放或改写任何东西。
- **transport 里没有状态。** 重连就重发布局；页面只是它挂载以来收到那些帧的投影。

### transport 归宿主

渲染器自己不带 socket（ADR 0040，2026-12-22 修订）。每次挂载都需要一个 transport 钩子：
`window.fluxenTransport = { emit(bytes), subscribe(push) }` 在 mount 之前装好，或者把同一个对象作为
`mount(element, { transport })` 传进来。boot 读一次、只搬字节（编解码仍在 Rust，仍由 `mount(el, {codec})`
／`?codec=` 决定），上行下行都经它。没有钩子、或钩子缺 `emit`/`subscribe`，都是 mount 错误——没有内置
socket 可以回退。重连、退避与恢复正常是宿主的责任（ADR 0040 §3）；`fluxen-host.js` 的 `mountFluxen` 是
现成的 JS 会话：它建一个 `sessionTransport` WebSocket，页面自己声明死窗（入向静默多久算断，静默判死后由
页面自己关掉 socket），重连从 500ms 起翻倍到 10 秒封顶并加抖动（ADR 0044）。整条策略写在 `mountFluxen`
的选项里：`policy: {dead: 0}` 不设死窗、`{retry: false}` 关掉重连，两个数字与退避表都可以写出来；
不认识的键是这次调用报错，不是"设了但没用的旋钮"。`mountFluxen` 还提供 `host` / `path` / `query` 以及
会话钩子 `handshake` / `ping` / `open` / `close`；渲染器自己的 `mount` 一概不收这些。

### 上传：`hooks.upload` 与 `fluxen-host.js`

`upload` 字段从不把字节放上行线（ADR 0074）。页面提供 `mount(el, { hooks: { upload: (file, { id,
signal, onProgress }) => Promise } })`，回调负责协议、凭证和 endpoint（FormData POST 到应用框架、
原始 PUT、S3 预签名 PUT 等），用 `onProgress` 报字节，遵守 `signal`（重新选择/移除/reset/卸载时
abort），并 resolve 字段保存的 JSON 值。发布包附带 `fluxen-host.js`——与散列 glue/wasm 同放的零依赖
ESM——导出 `mountFluxen` 与默认适配器 `upload.multipart`、`upload.raw`、`upload.presigned`、
`upload.route`（进度、取消和错误文本已经处理）。消费者 import 它、传入 endpoint/签名配置，不必重写
XHR 层；自定义 `hooks.upload` 函数始终是可用的逃生口。没有钩子时字段渲染为禁用并警告；缺少配置
是调用处的错误，绝不是默认 endpoint。

## 4. boot，以及它为什么该独立成 crate

`ui_leptos::mount(element, options)` 是渲染器的 boot：页面自己指定挂载元素、把渲染器自己的事实作为数据传入
——`codec`、`config`、`hooks`（`create` / `slots` / `dests` / `upload`）以及 `transport` 钩子（必填；
或预先安装 `window.fluxenTransport`）——挂响应式根，并返回这个实例的上行句柄（`{ send }`）。它自己不管
socket、传输事实和会话钩子：`host` / `path` / `query` / `policy` 以及 `open` / `close` / `handshake` /
`ping` 属于 JS 会话层，发布包以 `fluxen-host.js` 提供（`mountFluxen(target, options)` 建一个
`sessionTransport` 并作为 `transport` 传进去）。一页只想用全部缺省、不写脚本时，放一个
`<div id="fluxen">` 即可——那是我们的 id，不是宿主的 `#main`（ADR 0045）——并在模块加载前装上 transport
（`window.fluxenTransport`）。自己调 `init` 的页面必须把 wasm 路径传进去
（`init('/vendor/fluxen/ui_leptos-<hash>_bg.wasm')`）：带哈希的文件名只有 trunk 生成的页面知道，而 `init()`
不带参数会去找 `ui_leptos_bg.wasm`，那个文件不存在。这对**钉住的发布产物**是好 boot，对"在自己二进制里
重新包装核心"的宿主是不合身的。

决定（2026-10-29）：把 `ui_leptos` 拆成

- **`ui-core`**——`ctx` / `render` / `components` / `widgets`。不挂载，不管 transport。
- **`boot`**——`mount(element, options)`、`#fluxen` 默认目标、它返回的上行句柄。它不再接 socket：
  transport 是宿主的钩子，`fluxen-host.js` 的 `sessionTransport` 是它的 JS 实现。

这样 `fluxen` 门面才有内容：它总是重导出 `ui-core`，`boot` 走一个 feature。三种消费方式从此有名字，
不靠口口相传：

| 方式 | 谁 | 复用 | 自备 |
|:--|:--|:--|:--|
| 核心 + 自己的 boot | 今天没有消费者（这条路留给要进程内包装核心的宿主） | `ui-core`、`accrete`、`content` | 自己的 transport、自己的页面入口 |
| boot + 自己的帧 | prism（Rust，挂产物）、reflux（Python，钉住产物） | 渲染器 boot 加宿主会话（`mount(el, opts)` + 一个 transport 钩子；`fluxen-host.js` 提供 WebSocket 会话） | 帧本身与宿主的 transport；prism 另备静态根与 `/app.css` |
| boot + 自己的 transport | 自带 transport 的宿主（ADR 0040） | 渲染器 boot（`mount(el, opts)`、返回的上行句柄） | 只有 transport 钩子：`{emit(bytes), subscribe(push)}`，作为 `transport` 传入或装在 `window.fluxenTransport` 上，字节进出；codec 仍归 Rust |

两条路的判据是「谁建 socket」，不是「谁写 Rust」：prism 用 Rust 写的是**生产端**（网关、身份、turn），
渲染器那一侧它和 reflux 一样只挂产物——`crates/prism` 唯一的 fluxen 依赖是 `content`（线上词汇），
没有 `ui-core`，也没有自己的 boot。

### transport 钩子：字节唯一的路

需要 POST+SSE、与页面其它 JS 共用一条 socket、带鉴权头、或自己那套重连退避的宿主，不必写一个 Rust boot，也不必另编一个 `ui-core` 的 wasm（那条路的代价见 ADR 0040 §2：它并没有把 boot 移出 Rust，只多出一份 ABI、一份 codec 与第二个产物）。每个宿主都要提供一个 transport 钩子，作为挂载选项，或者挂载前装在全局：

```
window.fluxenTransport = {
  emit(bytes)      { /* 一帧上行，已编码 */ },
  subscribe(push)  { /* 收下 sink；每条下行帧交给 push(bytes) */ },
}
```

`fluxen-host.js` 的 `mountFluxen` 是一个实现：给了 `host` / `path` / `query` / `policy`，它就建 `sessionTransport` 并作为 `transport` 传进去；自带 socket 的宿主写同样形状的对象。

规矩：**在 mount 之前读一次**（`Ctx::new` 构造时就吃掉 transport，之后不能换）；**只搬字节**——codec 仍归 Rust，仍来自 `mount(el, {codec})` / `?codec=`；**缺失或形状不对 = mount 报错**——没有内置 socket 可以回退；**重连归宿主的 transport**（ADR 0040 §3），渲染器从不重试；`mount()` 无论谁搬字节都返回同一只上行句柄，页面代码不知道跑的是哪条 transport。每帧上下行各跨一次 JS↔wasm——没有别的路。

### 页面脚本看到什么

一次工厂调用，回来一个对象。`mountFluxen(element, options)`（或裸的 `mount`）的结果就是这个实例的上行句柄：

```js
const ui = await mountFluxen(document.querySelector('#main'), {
  codec: 'json',
  path: '/ws',
  hooks: { open: (h) => h.send('hello', where()) },   // 每次 socket 打开，重连也算一次
});
ui.send('nav', where());                              // 之后任何地方，例如 popstate 的监听里
```

由此有三条规矩，合起来就是整个页面侧的契约：

- **句柄属于这次挂载，不属于页面。** `window.fluxen` 不存在——v0.3.10 之前它在，而它只有一个页面级的槽位，于是挂两个区域的一页拿到的是最后一次挂载的句柄，`hello` 和 `nav` 跟着走上一条随机的渲染通道。现在挂两个区域就持有两个句柄，各在自己的 socket 上。
- **`open` 是会话钩子，拿到的是同一个对象**，每次 socket 打开调用一次（重连同样），签名是 `open: (ui) => ui.send('hello', where())`——是对象，不是裸函数。宿主会话层从 `mount()` 收到它，socket 一开就调 `open`；那里它不可能是 `null`。
- **自动入口没有句柄。** `<div id="fluxen">` 仍然按全部缺省挂载（并需要装上 transport），但它把句柄交给谁都不交——要发上行的页面必须自己调 `mount`。那条入口留给静态 demo，以及自己写 boot 的宿主。

这些都不变：渲染器的选项对象（`codec` / `config` / `templates` / `transport` / `hooks` = `upload` / `slots` / `dests` / `create`）、host.js 的选项（`host` / `path` / `query` / `codec` / `config` / `policy` / `templates` / `upload` / `transport` / `hooks`，其中含会话钩子 `handshake`、`ping`、`open`、`close`）、传输钩子的 `{ emit(bytes), subscribe(push) }` 形状与"挂载前读一次"，以及帧的词汇表本身。

模板定义可以在第一帧前按 URL 预加载（ADR 0102）：`mountFluxen(el, {templates: "/templates.json", …})` 或 URL 列表会在创建会话前抓取 JSON 定义（`{name, params?, data}`、数组或 `{templates: [...]}`）；`host.js` 把解析好的定义作为 `templates` 交给 boot，`Boot::resolve` 校验节点模板并在挂载时拒绝坏定义，`Ctx` 在帧消费者运行前注册它们。CSS 留在样式表；裸 wasm `mount` 接受同一份预加载定义列表，自己不抓取。

还有一件事页面脚本必须知道，因为它的落点变了：页面选项以 `data-<member>` 属性送到**被挂载的那个元素**上，不是 `<html>`，样式表读的是 `[data-*]`。把属性变成 CSS 变量的页面，要从自己那块区域上读：

```js
const root = document.getElementById('main');   // 不是 document.documentElement
root.style.setProperty(`--${member}`, value);
```

### 两块互不相识的区域

最常见的混合部署：角落一个悬浮聊天窗口连对话后端，导航栏一条状态连监控后端。两块区域不共享任何东西——没有状态、没有回合、没有 socket——而这是一次挂载的参数，不是一道网关：

```js
mountFluxen(document.getElementById('chat'), { host: 'talk.example:443', path: '/ui', codec: 'acc' });
mountFluxen(document.getElementById('nav'),  { host: 'ops.example:443',  path: '/ui', codec: 'json' });
```

`host` / `path` / `codec` / `policy` 都是 `mountFluxen` 的参数，每次调用里的 `sessionTransport` 各建一条 socket，所以这就是两条 WebSocket 直连两个生产端，中间不需要任何东西替它们分流。实测：两次调用指向两个 WS 后端，加载后约 0.4 秒，两块区域各画出自己后端送来的那张画。

另一种形状是一个后端驱动多块区域——那是一个实例、多个槽名，隔离靠地址模型（区域是一个名字，不是一条 socket）：一次排序、一次翻页，那一页上的每块区域都属于同一个生产端的那张画。要哪种形状，由一个问题决定：这几块区域是不是同一个生产端的。

地址是页面级的事实，而且只能有一个主人。一页只有一个 URL，路由因此不可能是按区域的：`popstate` 是页面的监听器，它必须决定这条导航说在哪只句柄上——两只都说，就等于告诉一个管监控的后端"用户去了一个既不由它提供、它也答不了的页面"。下行是同一个形状：reflux runtime 的 `mirror()` 按 id 找路径标记（`document.getElementById('reflux:path')`），两个生产者都画这个标记就是两个写者抢一个地址栏，第二个的翻页会一声不响地失效。不是地址权威的那块区域，树里就不该有路径标记。

这些名字没有一个是 fluxen 的。渲染器的契约止于 `Outflow.dest`，它是不透明字符串、从不解释；`hello`、`nav`、`location` 是宿主的词汇，而且各宿主之间并不共享方言——reflux 把 `reflux:hello` / `reflux:nav` 注册成自己的内建名字（`reflux/reflux/dests.py` 专门把"框架自己的名字"和"应用的名字"分档），prism 说的是 `location`，一条按路径判权的事件（匿名设备发起的 `auth` 页 `location` 不会进平面），没有摊位认领该路径时还要答一条 not-found（prism ADR-0060）。渲染器一个都不认识，这也正是两个实例无法在渲染器内部协调的原因：它只给出两只句柄，哪一只替地址说话，是页面的决定。

## 5. 实例一：prism，会场

prism 是 WS 连接面（网关、身份、turn）。它的渲染器腿是 `/channel`，这条腿说**本文件这套**线上格式，
不是 prism 自己的 `{ev, args}` 动词帧（那些留在 `/ws`——CLI 与对端的程序腿；先例是 stage：
页面走 `/channel`，对端走 `/cli`）：

- **布局。** 连接一建立 prism 就往下推，不等任何上行：先是凭证那一帧，然后是外壳（`shell.yaml` 的 `create`：导航 + 每个 island 一个空区域），再是这一位看客的数据帧，最后在平面上通告 `ui:connect`——声明它的摊位用普通帧作答。没有「请求布局」这个动词，也没有布局信封：布局就是连接的回答。
- **prism 自己的动词**走**它自己的**信封，不是渲染器的。今天那个信封恰好长得像
  `{ev, args}`，渲染腿只运动作列表、别的什么都不解（决策 6 已落地）——prism 的动词因此整条留在它自己
  那一侧，关心它们的客户端（比如登录表单）在那边读
  ——所以动词整个留在 prism 一侧，渲染腿只运动作列表。在意的客户端（比如登录表单）自己读。
- **流式。** 格式由生产端决定。gravity 的 turn 调用带一个 `protocol` 参数：默认 `data`（裸
  delta，给非 UI 消费者），`fluxen`（视图帧——对布局声明的槽做 `append`/`set`）。应用知识留在
  摊位，渲染器保持通用，槽名不编进 loom。
- **认证。** 连接即有 device 身份，`login` 只是普通上行，没有登录墙：认证是逐 event 的业务
  决策，纯阅读的布局一个都不声明。
- **prism 自备：** transport（它的 `/channel` 腿）、帧（布局 + 应用的 view 事件），以及——只在它想要时
  才需要——自己的页面。客户端一侧什么都不用索取：**连上就推布局**，所以示例 loom 不改一行就能配 prism。
- **prism 不许做：** 教会 `ui-core` 认 `{ev,args}`，或者自带第二个渲染器。

## 6. 实例二：reflux，Python 宿主

reflux 是"钉住产物"这条路的参考宿主：Python 生产端用 SDK 节点与九个动作构建帧
（`reflux/wire.py`），静态壳（`www/`）加载钉住的渲染器 loom，页面上行走 `mount()` 返回的那个把手。它的线上格式就是动作列表本身（裸数组），与本文件的契约逐字段一致。

在拆分后它消费 **`boot`**（它的 loom 就是一次 boot 构建），不直接碰核心。若将来需要进程内渲染，
它再迁到"核心 + 自己的 boot"——那条路今天没有消费者，prism 也不在它上面。

按现在的标准，它欠两处调整：

- **public URL。** 发布产物在构建时声明挂载点。两个宿主都把它挂在页面根（bundle 就是 origin：
  `/` 出它的 `index.html`，产物里的 `/ui_leptos-…js`、`/assets/trait.css` 按原样解析），所以一份
  根相对的构建两边通用——宿主从不改写产物的链接，也不为挂载点另建一份构建。
- **上行把手属于 `boot`。** `reflux.js` 用的是 `mount()` 返回的把手；它的契约若要改，改在
  `boot`，reflux 跟着 crate 走，不是反过来。

## 7. 本文不是

- 不是第二种协议。渲染器的词汇**就是**线上词汇；宿主需要更多东西就发更多 Accrete，不发新帧型。
- 不是对生产端语言的限定。Python、Rust，或任何能写 JSON / `acc`（ADR 0080）的东西。
- 不是允许你教会核心认你的 transport、你的认证、你的数据库。那些以帧、动词、文档的形式到达。

参见：`docs/decisions/0021-external-integration.md`（本文件解释的那条决定）、`docs/PLAN.md`
（`ui-core`/`boot` 拆分作为排期工作）。