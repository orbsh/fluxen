# Fluxen（中文）

> 本文是 [README.md](README.md) 的中文镜像；表述冲突时以英文版为准。

AI 原生 UI 渲染库：Accrete DSL + Leptos 渲染 + 操作协议（create/set/rows/append/move/remove/drop/patch/tmpl/empty）+ `acc` 二进制编码（ADR 0080）。自 Fluxora 拆出（事件总线/Gateway 半区成为 [Prism](../prism/)；Fluxora 本体迁向 Leptos 并保留原名）。

设计文档：[Fluxora 架构](https://github.com/orbsh/wiki/blob/main/projects/fluxora-architecture.md)（wiki —— Accrete DSL、操作协议、codec 决策均在彼处）。

给 AI 帧编写者的组件说明：[llms.txt](llms.txt)。表单与控件的字段地图：[docs/forms.zh-CN.md](docs/forms.zh-CN.md)；loom 的完整机制在独立文档：[docs/loom.zh-CN.md](docs/loom.zh-CN.md)。承载内容、head、显式 open 状态与 place 的 frame（吸收 panel，折叠/popup/模态/字段壳）见：[docs/frame.zh-CN.md](docs/frame.zh-CN.md)。Bento Grid 卡片组合、网格跨度特质、可选 squircle 圆角与响应式跨度重置见：[docs/bento-grid.zh-CN.md](docs/bento-grid.zh-CN.md)。

## 迁入内容

- **Accrete DSL**（`accrete` / `accrete_macro`）：闭合类型 enum，`#[serde(tag = "type")]`，Bind 系统，面向 AI 生成的 JsonSchema 校验
- **操作协议**（ADR 0005，取代原流式合并）：create/set/append/move/remove/patch/tmpl/empty 动作；`set` 整槽写——一个节点、一张列表的行、或什么都不写（名字就此结束，ADR 0067）；`move` 把已在列表里的行挪位、行本身不重建；`patch` 以 JSON Pointer 寻址任意节点的线上形状；`tmpl` 注册 stamp 定义——一棵节点树，`"$name"` 整值在实例化时填进去（ADR 0037）
- **编码**（`codec`）：`ActiveCodec` 枚举分发（Json/Acc），URL 参数握手定版，`encode_ws()` 辅助函数

## 定位

只做渲染层——没有事件总线，没有 gateway，没有传输。上游（Prism / Aura realm / 任何生产者）发送 Accrete 操作，Fluxen 负责渲染与操作应用。厚壳原则不变：AI 生成经 schema 校验的结构化 JSON（内容 + 结构），框架掌握样式与渲染确定性。

## 架构一览

Fluxen 是三层栈的渲染层：reSKILL 应用跑在 Reflux 上，Reflux 产生帧，Fluxen 负责画出来。渲染器不认识上面两层；它拥有词表、绘制和确定性，不拥有事件总线、网关或传输。

引擎由四部分组成：

- `accrete` / `accrete_macro`：闭合的强类型节点词表（`#[serde(tag = "type")]`），面向生成的 UI 提供 schema 校验。节点是数据；只有渲染器知道怎么把它画出来。
- Leptos 渲染内核：Rust 编译到 WebAssembly，细粒度响应式，没有虚拟 DOM；release wasm 约 3 MB。
- `codec`：`acc`（schema 驱动的二进制编码，ADR 0080）与 JSON 编解码，收到的每一帧按首字节识别，所以网关可以自由混用；`codec` 也承载页面自己发出去的编码。
- `chart`：FoF 原生图表组件（ADR 0112）。载荷来自 `data` 槽（`{spec, data?, state?, style?}`），`updates` 列表行应用 FoF 增量，交互事件发到 `sink`；不再保留 FoF Addon 或 g2chart 模块。
- `assets/modules/*`：Addon 渲染器（editor、diagram、3dbrowser、splatviewer、forcegraph）。它们按需加载，且只在载荷非空时加载，不编进核心包。

一帧**就是**动作数组——JSON 数组或 `acc` 二进制帧，外面没有信封。动作有八个：

- `create`：替换唯一的布局根（`slot: ""`）——整页重建。
- `set`：写一个槽。载荷的形状决定落在哪张表、是什么意思（ADR 0067）：

      data: {type: …}      一个节点 → data 表；绑在那个槽上的节点把它画出来
      data: [{type: …}]    一个 list 槽的行，整表写；`[]` 写成空的并接管这块区域
      data: null / 缺省     名字离开所有表，容器的 `children` 重新画出来

  一个 list 槽一行一个节点。`tiles` 与 `tree` 在首次渲染把 `children` 铸进去，所以 `append` 是延长这张图的行、不是替换它们；此后只有一张表、一个键空间——`remove`、`move`、带 id 的 `patch` 和别的行一样够得着铸出来的行。`data` 内行 id 重复，或某行的子树闭合了槽循环，告警并拒绝该帧。
- `append`：加一行，或者一批（`data: {…}` / `data: [{…}, …]`——动词说**加**，形状说**加几个**）。`position` 为整批选落点：`0`（缺省，线上不写）是末尾，`+n` 从尾部往里数，`-n` 从头部数；越界拒绝，绝不夹取。id 重复——撞列表里的，或批内自撞——整条拒绝。一批是一次写：一次列表拷贝、一次 diff，所以服务端可以自行攒批提吞吐，不必改变线上形状。
- `remove`：按 `data.id` 删掉一行；行不在则拒绝并告警。
- `move`：把已有行放到另一个位置，不重建它——焦点、动画和滚动位置都还在。`position` 用 `append` 的词汇，在把该行拿出去之后的列表上计数。
- `patch`：按 JSON Pointer（RFC 6901）改节点线上形状里的一个值，`op` 是 `"replace"` 或 `"append"`（字符串拼接、数组增长，用于 token 流）。三个平面：`slot: ""` 是布局根，带 `id` 是那一行，其余是具名数据槽。
- `tmpl`：注册一个 stamp 定义——一棵带 `$name` 洞的节点树，实例化时整值填入（ADR 0037）。
- `empty`：空操作。

`Source` 和 `Sink` 是绑定的两个方向：`Source { slot?, scope?, path?, default? }` 读一个值（作用域有 `remote` / `local` / `both`；`path` 是数据路径表达式，ADR 0106），`Sink { dest?, scope?, merge? }` 指定一次交互去哪里。`loom` 把带 `tag` 的字段打成一个对象，并管理提交时机（`enter` / `button` / `change`）、发送次数、重置行为和实例 `id`；字段自己没有网络出口。本地 sink 带 `merge: true` 时把载荷对象的成员合并进槽根；不带则存 `Outflow` 包装。

容器的默认值不是合并策略（ADR 0067），关系由动词承担。`frame` 绑 data 槽，槽空时读它的默认值——值没有增量语义，覆盖是唯一的关系。`tiles` 与 `tree` 绑 list 槽，在首次渲染把 `children` 铸成行：`append` 接在它们后面，整表 `set` 换掉它们，必须只装世界的行的容器由世界写一次 `set`。列表的默认值属于铸它的那张图——第二个容器绑已铸的名字时画槽并告警——所以共享或动态的列表不写 `children`：它是真实存在的行，不是空态，同一张列表的两个视图差别在 `items`。`source.default` 属于带值的节点；写在布局里的 `frame`、`tiles`、`tree` 上会被拒。

组件用 padding（`pad-*` / `gap-*`）撑开自己，不用 margin；线框遵循同一条规则，画在 padding box 上。页面用 `mount(el, options)` 挂载渲染器，可以传入 `transport`、`query`，以及四个钩子接缝（`open` / `close`、`create`、`slots`、`dests`）。`stage` 是开发网关：WebSocket 镜像、把双向帧流以 YAML 打印的控制台 REPL、静态/代理服务器、协议校验，以及为热重建代理到 `trunk serve`。

## 布局：用 padding，不用 margin

Fluxen 的组件只用 padding 撑开自己，不用 margin。布局词表里有 `pad-*` 和 `gap-*`，没有 `m-*`：节点的内部留白是它的 padding（`.box`），兄弟节点之间的距离属于父容器的 padding 或 `gap`，不由子节点自己的 margin 决定。这样盒子才能自由嵌套：子节点不会把父容器没要过的外部空隙带进去，移动子节点时它自己的留白也不受影响。线框模式遵循同一条规则——边框画在 padding box 上，所以笔迹不会落进 margin，被祖先的裁剪切掉。浏览器给正文元素（`p`、`nav`、标题）的默认 margin 属于 reset 层的排版，不是组件间距。

## 在页面里挂载

渲染器是库，不是应用：页面点名一个元素，把设置当数据传进来（ADR 0045）。它自己不带 socket（ADR 0040）：transport 由宿主提供。发布包里的 `fluxen-host.js` 为常见情形包了一层——`mountFluxen(target, options)` 加载 wasm、掌管 WebSocket 会话（重连、死窗、可选的 `handshake`/`ping`/`open`/`close` 会话钩子）并提供上传适配器。自带 transport 的宿主从胶水层调裸的 `mount(element, options)` 并传入 `transport` 对象（或挂载前安装 `window.fluxenTransport`）。没有传输属性——唯一的一个是 `#fluxen` 上的 `data-codec`，由页面自己的脚本写——所以"我这两份配置谁赢"这个问题不存在。**地址也不是它的输入**（ADR 0046）：`?codec=` 由页面自己的四行脚本读出来交给它，token 是宿主塞进 `query` 的一个普通参数。

```html
<div id="app"></div>
<script type="module">
  import { mountFluxen } from '/vendor/fluxen/fluxen-host.js';
  await mountFluxen(document.querySelector('#app'), { codec: 'json', path: '/ws' });
</script>
```

`mountFluxen(target, options)`（fluxen-host.js）的字段都可省：

- `host` —— socket 去哪；不写即文档自身的 host。
- `path` —— socket 路径（缺省 `/channel`），必须以 `/` 开头。
- `codec` —— 这个页面**发出去**的编码：`acc`（缺省）或 `json`。收到的帧按首字节逐帧识别，所以网关可以自由混用。
- `query` —— 额外拼进 socket 地址的参数（`Record<string, string>`），保序、逐项转义；键名的含义是宿主的，不是渲染器的。**token 就在这里**：它是一个普通查询参数，不再是一个特殊设置。
- `config` —— 本页选项所在的槽（缺省 `__CONFIG__`）；空串表示本页没有选项槽（ADR 0038）。
- `policy` —— socket 自己的那几个数：`{dead, retry: {base, max, jitter}}`（ADR 0044 §2）。`dead` 是"入向静默多久算断"（缺省或 `0` = 不设窗）；`retry: false` 表示只连一次，之后是终态 `closed`。会话层从不问"你还在吗"——那会是一条用生产端词汇写的事件。
- `hooks` —— 会话钩子 `open(handle)` / `close()` / `handshake({fluxenVersion})` / `ping({fluxenVersion})`（由 JS 会话层在每次 socket 打开时调用，重连也算），以及渲染器自己的钩子（`create`、`slots`、`dests`、`upload`，ADR 0047/0074）。
- `upload` —— 上传适配器（`multipart`/`raw`/`presigned`/`route`，ADR 0074）；把同一件事写成函数就是 `hooks.upload`（两者只能择一）。
- `templates` —— 一个 URL 或 URL 列表，指向 JSON 模板定义（ADR 0102）；在挂载存在之前抓取，并在第一帧之前注册进 `Ctx`；响应可以是单个 `{name, params?, data}`、数组或 `{templates: [...]}`；后出现的同名定义覆盖前面的；抓取/解析失败会拒绝挂载。
- `transport` —— 自带 transport `{emit(bytes), subscribe(push)}`，不走内置会话（ADR 0040）。

wasm 胶水层裸的 `mount(element, options)` 只收渲染器自己的事实：`codec`、`config`、`templates`（已经加载好的定义，不是 URL）、`hooks`（`upload`、`slots`、`dests`、`create`）和 `transport`——后者**必填**（或预先安装 `window.fluxenTransport`）。传输事实（`host`/`path`/`query`/`policy`）与会话钩子（`open`/`close`/`handshake`/`ping`）在那里会被拒：它们属于 JS 会话层。

`<div id="fluxen">` 的意思是"用缺省挂我"：加载模块会走这条路，而它现在也需要装上 transport（`window.fluxenTransport`），因为渲染器自己不再带 socket。它是我们的 id，不是页面的地标：宿主的 `#main` 什么都不挂，所以"这页有渲染器"和"这页配置了渲染器"不会重叠，也就不需要撤销开关来仲裁。

值给了但不可用是拒绝，不是降级：未知键、形状不对或缺失的 transport、既不是 `json` 也不是 `acc` 的 codec（`mountFluxen` 检查，`mount` 也拒）、不以 `/` 开头的 `path`、数值说不通的 policy。`mount` 抛出原因；在 `#fluxen` 那条路上，同一句话还会写进元素——空白页面加一行 devtools 日志，正是把配置错误读成渲染 bug 的方式。

上行走 `mount()` 返回的句柄——`handle.send(event, data)`——或者由宿主自己的 runtime 驱动：reflux 用它的客户端 runtime 驱动渲染器，从不碰这个句柄。

## 数据绑定

两个方向各一种类型：读是 `Source` —— `{slot?, scope?, path?, default?}`，写是 `Sink` —— `{dest?, scope?, merge?}`
（ADR 0031 拆开的是通道，ADR 0039 拆开的是类型）。两者都描述一个值和一个作用域；不同的是每个方向各自需要说什么。

```yaml
type: text
source: {slot: "notice", path: "$.title", default: "untitled"}
```

- `slot` —— 值住在哪个名字下。不写 = 没有槽：只剩 `default` 就是一个常量。
- `dest` —— 值送到哪里去。和上行帧用的是同一个词（Outflow `{dest, id?, data}`，ADR 0023），所以 sink 和帧对同一个地址说的是同一句话。
- `scope` —— 谁权威：`remote`（缺省；由 op 写入、重放）、`local`（只在这个页面，随树消亡）、`both`（先落本地，再镜像上行）。
- `path` —— 只在读侧（ADR 0106）：数据路径表达式（`$.a.b`、`.'带引号的键'`、数字段是数组下标）或 JSON 字面量模板（`{a: "$.b"}`），`$` 绑定该槽携带的值求值，所以形状归生产端、节点自行适配。`$.a.b` 取代旧 JSON Pointer `/a/b`；`$name` 变量和 `$$` 转义沿用 stamp 的整值词表；模板用来适配结构读取（如 `{a: "$.b", b: "$.a"}`）。`patch` 路径仍是 JSON Pointer `/a/b`。
- `merge` —— 只在写侧、只在本地半边：`merge: true` 把载荷对象的成员合并进 `vals[dest]` 值的根处（同级保留；`null` 成员删掉该键），而不是存 `Outflow {dest, id?, data}` 事件包装。只有远端 scope 的 sink 拒绝 `merge`。
- `default` —— 只在读侧：没有值时显示什么。写用不到它，sink 也不接受它。

`source` 和 `sink` 是两条通道，不是同一个类型用两次。哪种节点能有它，是设计的一部分 —— `text`、`tiles`
是读；**字段不写**：`input` 只有 `source` + `kind`（哪种字段：`number`、`bool`、`text`、`password`，
元素类型和解析同一处声明），`select` 只有 `source` + `options`，两者都由 `tag` 命名。发出去的是外面那层 **loom**：它把带 tag 的字段打成一个对象，
拥有出口、时机（`submit: [enter, button, change]`）、次数（`sends`）、善后（`reset`），以及上行携带的 `id`
（ADR 0032）。那个 `id` 是请求的身份 —— 下发表单的服务端用它匹配答复 —— 而 `tag` 是对方在 `data` 里读到的名字：

```yaml
type: loom
id: "login-42"                       # 这次请求：回来的答复按它匹配
sink: {dest: "session"}              # 打好的对象送到哪
attrs: {submit: [enter, button]}     # 什么时候送
children:
- {type: input, tag: user, kind: text}
- {type: input, tag: pass, kind: password}
```

loom 可以嵌在 loom 里：内层按自己的时机打包（比如自动补全用 `change`），外层在自己的时机把全部字段打包 ——
一个字段，几种发送方式（docs/interaction-patterns.zh-CN.md §4）。

## 开发工作流（`stage`）

`stage` 是开发网关：WS 镜像 + console REPL + UI 服务器，一条命令跑通整个闭环，不需要任何上游生产者。镜像从不解析载荷——只在 peer 之间路由原始帧。`examples/yaml/` 下的可运行示例（包括 FoF 图表）由 `stage serve` 按顺序为每个 UI 连接加载，因此 `stage` 同时也是 FoF 的示例宿主。

启动后的端点（默认端口 3002）：

- `GET /channel` —— UI 渲染端连接此处（宿主会话的 socket 路径，例如 `fluxen-host.js` 的 `sessionTransport`）；下行缺省 `acc` 二进制，`?codec=json` 固定文本（渲染端按连接固定的 codec 解码）
- `GET /cli` —— 程序化 peer（console、curl-ws、你自己的工具）；缺省 JSON 文本，`?codec=acc` 固定二进制；未知 codec 返回 400
- `POST /send` —— 请求体为 YAML（或 JSON）；解析成动作列表后逐 peer 按各自 codec 广播
- 其余路径 —— UI 本体：启动时若 trunk 端口（默认 8281）可达则反向代理过去，
  否则静态托管 trunk 产物目录（默认 `crates/ui_leptos/dist`）。探测仅看 TCP
  且一次定终身（sticky）——先起 trunk 再起 stage；中途启动 trunk 需重启 stage。

启动后直接打开 <http://localhost:3002/>：

```
cargo run -p stage -- serve            # 镜像 + UI + console，单进程
cargo run -p stage -- serve examples/yaml/00.main.yaml examples/yaml/34.fof.yaml examples/yaml/37.fof.table.yaml  # 启动时按顺序为每个 UI 连接预加载示例
cargo run -p stage -- serve --trunk 8281 --dist crates/ui_leptos/dist   # 显式指定
```

UI 的 WS 地址默认取页面 origin，无需配置。连接固定 codec（`?codec=acc|json`）；帧不带版本字节，也不逐帧嗅探。UI 用该 codec 编码和解码（ADR 0084）。默认 `acc`。

要在浏览器里查看抓到的 WebSocket 帧，加载 `extensions/devtools/` 的 Chrome DevTools 扩展（见其 README.md）：它在被检查页面里包住 `window.WebSocket`，用 fluxen 自己的 Rust 编解码器编译的 wasm 解二进制帧，没有第二套 JS 格式实现。

console REPL 把每一帧回显成 YAML——单独一行 `<-`，其后是缩进正文，JSON 与 `acc` 上行皆然——包括 UI 上报的事件：既是发送端也是事件监视器。命令：`/send <file.yaml>`、`/raw <json>`（发送裸 `Message<Accrete>`）、`/quit`。

推送任意帧批次（YAML 文件 = 一个 Content 项或其数组；action 头被保留：create/set/append/move/remove/drop/patch/tmpl/empty，见 docs/decisions/0005-operation-layer-value-patch.md。KDL 载体已于 2026-10-02 退役，只维护 YAML/JSON）：

```
curl -X POST --data-binary @examples/yaml/00.main.yaml http://localhost:3002/send
```

`x.nu`（仓库根）是该载体的 nushell 封装（`send <file> [-p <patch>]` 按扩展名
分派，另有 border-flashing / message-concat / message-replace 演示循环），
`examples/push_demo.py` 经裸 `/cli` WebSocket 流式推 Set/Append/Patch 帧：

```
nu -c 'use x.nu *; send 02.concat.yaml'
python3 examples/push_demo.py
```

帧必须携带渲染通道：顶层 `"ev": "draw"`（见 docs/decisions/0003-ev-channel.md），
非 draw 帧被 UI 忽略。

要在不重建布局的前提下流式推更新帧，经 console 的 `/raw` 发裸消息，例如向 `m1` 行追加一个聊天 token（JSON Pointer 指向行的线上形状）：

```
/raw {"ev":"draw","sender":"demo","content":[{"action":"patch","event":"chat","id":"m1","path":"/bind/value/default","op":"append","value":"hello "}]}
```

流入 rack 的行应携带 `id`——补丁寻址与 DOM keyed 身份都以它为键（见 docs/PLAN.md 约定）。

Bind 路由（ADR 0008）：`kind: event` 走动作协议上行；`kind: local { slot }`
把载荷留在浏览器内的 `vals` 表（`ctx.vals`），任意读方组件订阅同槽（可选
`path` 提取——`kind: source` 也获得了同一 `path`，指向节点的线上形状）。
`examples/kdl/14.local_routing.kdl` / `examples/yaml/14.local_routing.yaml`
演示菜单→标题的频道模式，零 transport 往返。

UI 开发要热重建时，在 `stage serve` **之前**起 `trunk serve`（:8281）——网关会代理到它而不是读盘。trunk 是可选开发工具，不是运行时依赖。

离线助手（不需要起服务）：

```
cargo run -p stage -- tojson examples/kdl/chat_layout.kdl   # KDL -> Accrete JSON
cargo run -p stage -- schema                                # Accrete 线上形状 JSON Schema
```

流式语义、行身份行为、codec 细节：见上文 wiki 链接与 `docs/decisions/` 下的 ADR。

## 发布渲染器

渲染器以 release 资产的形式发布，宿主因此既不需要这个仓，也不需要 `trunk`：

```
python3 scripts/ui_dist.py            # 构建，然后装配到 dist-release/
python3 scripts/ui_dist.py --no-build # 装配已有的 crates/ui_leptos/dist
```

打 `v*` tag 时 CI 跑同一个脚本（`.github/workflows/ui-release.yml`），发布：

- `manifest.json` —— `entry.js`／`entry.wasm`、`page`（入口文档），以及每个文件的 sha256 与大小
- 它点名的七件（`ui_leptos-<hash>.js`、`…_bg.wasm`、`assets/trait.css`、`assets/component.css`、
  `assets/overlay.css`、`index.html`、`fluxen-host.js`）
- `SHA256SUMS`，以及 `fluxen-ui-<tag>.tar.gz`（同样七件 + manifest）

按 tag 取用（例如 `https://github.com/orbsh/fluxen/releases/download/v0.3.3/manifest.json`），把七件
拷进静态根，`/` 就是入口文档：它把 fluxen 挂到 `<div id="fluxen">` 上，用缺省（`codec: acc`）。自 fluxen
v0.7.13 起渲染器不带 socket，所以入口文档在模块加载前自己给 `window.fluxenTransport` 装了一条最小
WebSocket transport（带重连）；要自己配置的宿主用 `fluxen-host.js` 的 `mountFluxen(el, {codec, path})`
或自己的 `transport` + `mount` 换掉那页。

`index.html` 是**默认值**，不是唯一入口。boot 属于宿主（ADR 0045）：要自己配置的宿主用自己那页替换它
（reflux 那页是 `#main` 加一句 `mount(el, {codec, path})`）。保留这份自带的页面时有两件事要知道：它的
引用是**绝对路径**（`/ui_leptos-…`），所以只在「bundle 就是 origin」时成立（prism、reflux 都是），挂在
子路径下就不对了；它的 `<title>` 是 fluxen 自己的。无论用哪页，传给 `init({ module_or_path })` 的必须是
**带哈希的** wasm 路径 —— glue 的默认 `ui_leptos_bg.wasm` 在 trunk 的哈希名下并不存在（PLAN §24）。

不含：`assets/3dbrowser`、`assets/splatviewer`、`assets/monaco`、`assets/mermaid.min.js`、
`assets/editor` 与 `assets/mermaid.min.js`。这些是模块媒体，只有帧点名时才加载，由部署侧自行组装（见 Dockerfile）。

### 宿主接管那五个口子

```js
await mountFluxen(document.querySelector('#app'), {
  codec: 'json',
  path: '/ws',
  query: { token },                       // 会话就是查询参数，不是特殊设置（ADR 0046）
  hooks: {
    // 会话钩子（host.js 会话层）：每次 socket 打开（含重连）调用。
    // 句柄就是这次挂载返回的上行句柄，也是页面发第一条的地方。
    open: (ui) => ui.send('identify', { token }),
    close: () => {},
    // 渲染器钩子（wasm mount）：create 在根被替换时触发；slots 报告槽值；dests 改写上行。
    create: (root) => {},
    slots: { 'ui:token': (token) => localStorage.setItem('token', token) },
    dests: { '*': (dest, data) => ({ ...data, trace: myTrace() }) },
  },
});
```

另外两个会话钩子是 `handshake({fluxenVersion})` 与 `ping({fluxenVersion})`；渲染器自己的钩子是 `create`、`slots`、`dests` 与 `upload`。全部语义见 [ADR 0044](docs/decisions/0044-a-socket-that-says-it-is-alive.md)、[ADR 0047](docs/decisions/0047-one-table-four-seams.md) 与 [ADR 0074](docs/decisions/0074-an-upload-field-and-its-host-hook.md)。