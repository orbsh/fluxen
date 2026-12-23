# 0045 — 页面通过调用 `mount` 来 boot 我们，别的什么都不说

状态：**已接受**（2026-11-25；2026-12-22 修订——传输事实搬去 host.js）。已实现：
`crates/ui_leptos/src/settings.rs`（解析器）、`crates/ui_leptos/src/lib.rs`（`mount(element, options)` 与
`#fluxen` 缺省目标）、`crates/ui_leptos/host.js`（`mountFluxen`：host/path/query/policy、上传适配器与会话
钩子）、`crates/ui_leptos/index.html`。取代 ADR 0021 与 ADR 0044 曾携带的 `data-*` 词汇。

---

## 1. 问题：一个设置，两处可说

boot 从 `#main` 上的属性读它的配置——`data-host`、`data-path`、`data-codec`、`data-token`、
`data-config`、`data-transport`。属性是唯一的门时这没问题。加一个 JavaScript 入口
（`mount(element, options)`）把同样六个设置放到第二个地方，于是有意思的问题不再是「这些设置是
什么」，而是「**两者不一致时哪一个赢**」。

这个问题的每一个答案都要花：

- 每个字段一条优先级规则（如果把 URL 上的 `?token=`/`?codec=` 也算上，就是三个来源），
- 一份冲突报告，因为一个真相的两个来源悄悄不一致，正是本仓一直在拒的那种失败——一个页面读自己的
  HTML 又读自己的脚本，而且两个都信，
- 一条关于空属性是什么意思的规则，另一条关于缺席的属性是什么意思的规则，以及每一对的一条测试，
- 所有这些的文档，两种语言。

那套机制没有一样是为了做页面想要的任何事而存在的。它存在是为了让两扇门不互相矛盾。**所以只有一扇门。**

## 2. 决定：配置是一个参数，不是一个属性

    <div id="app"></div>
    <script type="module">
      import { mountFluxen } from '/static/vendor/fluxen/fluxen-host.js';
      await mountFluxen(document.querySelector('#app'), {
        host: 'prism.d', path: '/channel', codec: 'json',
        query: { token },                         // token 就是查询参数里的一条（ADR 0046）
        config: 'options',                        // '' 意味着：这个页面没有选项槽
        policy: { dead: 10000, retry: { base: 500 } },  // ADR 0044 §2 定义的形状
        upload: { url: '/upload' },               // 或者 hooks.upload / transport: window.mySocketHook
        hooks: { open: (ui) => ui.send('identify', { token }) },
      });
    </script>

boot 现在恰好有两个入口，而地址不是其中之一（ADR 0046）：`#fluxen` 缺省 boot，和一次调用。一个配置了
任何东西的页面就调其中一个；它的字段就是整份配置。自 2026-12-22 起选项分两层（ADR 0040/0044 修订）：

- **渲染器的 `mount(element, options)`** 只收 `codec`、`config`、`hooks`（`upload` / `slots` / `dests` /
  `create`）以及 `transport` 钩子（必填，或预先安装 `window.fluxenTransport`）。它不管 socket、传输事实
  和会话钩子。
- **`fluxen-host.js` 的 `mountFluxen(target, options)`** 包住它，掌管会话事实：`host` / `path` / `query` /
  `policy`、会话钩子 `open` / `close` / `handshake` / `ping`、上传适配器（`upload` 或 `hooks.upload`）；
  它建 `sessionTransport` 并作为 `transport` 传进去。

没了的：`data-host`、`data-path`、`data-token`、`data-config`、`data-transport`，以及随它们一起
没了的「这两个必须调和」这整个概念。解析器是对纯数据做的算术，里面没有 DOM（`settings::Boot::resolve`），
它的测试不需要浏览器。有一个幸存者：`#fluxen` 上的 `data-codec`，由页面自己的片段写——boot 不读
URL，所以缺省 boot（它没有 `mount` 调用）需要这一处由页面写的 codec 交接；`mount` 那条路一个
属性都不读。

钩子随选项走。`transport` 在其余部分被反序列化之前从同一个对象上读出来，由那个同时服务
`window.fluxenTransport` 的 `hook::wrap` 包起来，缺失或形状不对时也以同样的方式被拒。
`window.fluxenTransport` 仍然有效——它不是配置，是宿主接管 socket，而这么做的页面不想通过一次挂载
调用传对象。

## 3. `#fluxen`，不是 `#main`

还有一样东西必须在不被调用的前提下被找到：一个想要缺省值、不要脚本的页面。给它的 id 是**我们的**
——`#fluxen` 意思是「用缺省的那一套挂载我」——而它刻意不是 `#main`：

- `#main` 是**宿主的**地标（HTML 的 `main` 区域）。把它当成我们的魔法 id，意味着宿主不能把标准 id
  用在它自己的布局上，否则会悄悄在里面 boot 起一个渲染器。
- id 加了命名空间，就没有冲突要调和，因此也不需要 `__fluxenAutoMount` 这个退出开关：一个带
  `#fluxen` 的页面拿到缺省 boot，一个带别的 id 并调用 `mount` 的页面拿到它要的恰好那些。没什么
  要仲裁，没什么要警告。

带 `#fluxen` 的页面拿到缺省值，而它仍能在 HTML 里说的唯一一件事是 `data-codec`——发布页面的片段
从 `?codec=` 设置它。token 不再是地址参数（ADR 0046）：需要它的页面调 `mount` 并给一个 `query`
条目。

## 4. 为什么这不是「要求 JavaScript」

它不是新增对脚本的依赖：渲染器**就是** wasm，wasm 是一个脚本，它通过 JS API 驱动 DOM。一个跑不了
JavaScript 的页面根本跑不了这个渲染器，所以「没有 JS 的页面」从来不是一类消费者——它是一类*样板*，
而上面那五行是装配，不是逻辑。属性真正买到的，是「宿主不必写那五行」，代价是每一个设置都多出一个
配置面。

## 5. 后果

- `reflux` 的页面已经迁移（后来按 ADR 0040/0044 再修订）：`<div id="main">` 加一个模块，按钉住的名字
  导入产物并挂载；今天它通过 `mount(el, { codec, transport })` 提供自己的 `transport`，不再是 `path`。
  它的测试与闸门继续断言 `#main`——那个 id 仍是它们的，这正是 §3 的要点。
- boot 的产物现在是**库**（`cdylib`），不是二进制：同一个 wasm 同时带着自动的 `#fluxen` 启动和
  导出的 `mount`。`crates/ui_leptos/src/main.rs` 没了。
- 自己调 `init` 的宿主必须把 wasm URL 交给它：trunk 的带哈希文件名只有 trunk 生成的页面知道，所以
  不带参数的 `init()` 会去找 `ui_leptos_bg.wasm`，那个文件不存在（硬着头皮发现的——wasm 上一个
  404 看起来和「模块从没跑过」一模一样）。上面那五行包含它。
- `data-transport` 的词汇活下来了，但只是作为宿主会话里的数据：`mountFluxen` 选项里的 `policy` 就是同一个
  对象（`fluxen-host.js` 的 `policyOf`），所以 `{"dead": 9000}` 与 `{"retry": false}` 的意思就是
  ADR 0044 §2 说的意思。
- 拼错的选项键、不可用的值，或一条自相矛盾的策略，是一次**被拒的挂载**——`mount` 的 promise 带着
  原因被拒，页面的 `catch` 看到它，什么都没挂上。自动路径上的挂载失败仍会落进目标元素的文本里，
  同时进日志（ADR 0044 §5）。

## 6. 被拒

**保留属性并定义优先级。** 这个先实现了（三个来源、逐字段优先级、两个不一致就警告），然后被删掉。
它能用，而且是本仓为了回答一个没被任何页面问过的问题所携带过的最多代码：*我的两份配置里哪一份是
真的*。每个字段都要永远带着那条规则，写在文档所用的每一种语言里。

**保留属性，让调用整体替换它们。** 说起来便宜，实践更糟：一个传了一个选项的页面会丢掉它没碰的属性，
而丢失是静默的——正是警告机制存在的那个失败模式。

**启动时读一个 `window.fluxenConfig` 对象。** 同样的两扇门问题，只是赢家挪到了 JS，还多一个次序
问题（对象必须在模块运行前存在）和一个没人声明的全局。

**在 `#main` 上自动 boot，用一个 `__fluxenAutoMount` 退出。** 能用，但往契约里放了一面旗，它唯一
的职责是撤销契约的另一半。`#fluxen`（§3）让两种情况互不相交。

## 7. 验证（2026-11-25，真浏览器五页）

下面每一个用例都在真浏览器里对着构建出的产物跑过。五个而不是一个，因为每一个演练这条决定的不同一半：

| 用例 | 通过条件 |
|---|---|
| `#fluxen` 默认路径 | 页面渲染出帧，没有任何 `mount` 调用 |
| `mount(#app, {codec:'json'})` | 页面渲染出帧，`data-*` 都不在场 |
| `policy: {dead: 0}` | 静默 7 秒，socket 一条上行都没有，也不自断 |
| 坏 codec | `mount` 的 promise 被拒，原因写明是哪一个值 |
| `transport` 按值传入 | 页面无 `__fluxenConn`，且能渲染钩子推来的帧 |