# PLAN

决策在 `docs/decisions/`（ADR 0003 … 0053）；本文件是索引——什么时候落了什么、什么还开着、宿主必须知道什么。

## 执行中的计划（2026-09 … 2026-11）

- [x] 0 — brick → accrete 更名 — ADR 0004 — 2026-09-26
- [x] 1 — `ev` 操作通道 — ADR 0003 — 2026-09-26
- [x] 2 — KDL 解析换到 kdl 6.7.1（真 KDL v2 语法）— 2026-09-26
- [x] 3 — YAML 载体并存，保留全表达力兜底 — 2026-09-26
- [x] 4 — 示例迁移：fluxora 的 `data/message/*.yaml` 进 `examples/yaml/` — 2026-09-26
- [x] 5 — nushell 发送工具 `examples/fluxen.nu` — 2026-09-26
- [x] 6 — 操作层：`Value` 与 `Patch` — ADR 0005 — 2026-09-30
- [x] 7 — Addon 组件（原 Canvas）：外部渲染模块原位挂载 — ADR 0007 — 2026-10-01
- [x] 8 — 移除 minijinja，template 降为纯槽位替换 — ADR 0006 — 2026-10-01
- [x] 9 — bind 本地路由：Local 落点与 `vals` 表订阅 — ADR 0008 — 2026-10-01
- [x] 10 — Chart 渲染器：G2 spec 与模块通道 — ADR 0009 — 2026-10-01
- [x] 11 — Pages 组件与统一事件形状 — ADR 0010 — 2026-10-02
- [x] 12 — 远程 Vars 注入 — ADR 0011 — 2026-10-02；2026-11-24 撤除（`inject` 删除，ADR 0031 §2 由 ADR 0038 执行）
  - [ ] 页面状态快照/恢复 — 2026-10-02 暂缓（先不做）
- [x] 13 — 流式内容走订阅槽，并修好模块 update 通道 — 2026-10-02
- [x] 14 — 容器子节点级 Memo — 实测否证 2026-10-12：流式只走数据槽
- [x] 15 — 空载荷的模块宿主不占位 — ADR 0012 — 2026-10-10
- [x] 16 — Float overlay：背景模糊、不可操作 — ADR 0013，被 ADR 0014 取代 — 2026-10-10
- [x] 17 — 聊天框自动滚动：只在已经位于底部时跟随 — 2026-10-10
- [x] 18 — Addon 模块的加载过渡 — 2026-10-10
- [x] 19 — custom CSS 层排在最前 — 2026-10-10 已修
- [x] 20 — layer + portal：模态层渲染到哪里 — ADR 0014 — 2026-10-12
- [x] 21 — 组件库按需加载：宿主 import 时机、模块求值、mermaid 预加载 — ADR 0015 — 2026-10-14
- [x] 22 — editor 组件：Monaco 走模块通道，保存走上行 — ADR 0016 — 2026-10-15
- [x] 23 — `append` 的落点参数 position — ADR 0005 — 2026-10-16
- [x] 24 — 页面级上行把手：入口读 `data-path` / `data-codec`，对外发 `window.fluxen.send` — 2026-10-19（那只 window 全局已于 2026-12-09 由 `mount()` 的返回值取代，docs/why-not-json-render.md §5）
- [x] 25 — 渲染器的发布产物：一份页面能直接引用的 UI bundle（tag `v*` → release 资产）— 2026-10-20
- [x] 26 — Addon 的模块选项与 forcegraph 变体 — ADR 0017 — 2026-10-23
- [x] 27 — 删 `inject`：op / 消费臂 / 同值守卫 / 测试 / 示例帧 / wire 文档行 — ADR 0031 §2、0038 §1 — 2026-11-24
- [x] 28 — 页面选项就是槽：挂载选项的 `config` 指定槽名（默认 `__CONFIG__`），选项对象是节点的载荷（`source.default`）；`sink` 带 `path` 写进 local 面并按成员合并，读侧按成员回落；`config` op / `Ctx.config` / `set_config` / 每个选项一个 signal 全部退役 — ADR 0038 §2 — 2026-11-24
- [x] 29 — 皮肤：`config.skin` 镜像到 `<html data-*>` + roughr 实时画边（frame / panel / loom；帧自己声明 `is-border` 才挂）— ADR 0038 §3-4 — 2026-11-24
- [x] 30 — 开关落在控件本身：`bool` 字段读自己写的槽、change 即出口（文本字段仍以 Enter 为出口），复选框读 `checked()` 而非 `value()`；示例把它放进图的右下角（`panel place: anchor` 浮层，卡片向上开，占图的空边角），shell 不加任何栏 — ADR 0030、0038 §2、§5 — 2026-11-24
- [x] 31 — 字段没有自己的上行：无 tag 的 sink 只剩本地落地（remote/both 报警告），清空改由 loom 的 `reset: keep|clear|default` 决定；`sends: n` 每发一次减一、为 0 锁定（字段 disabled、拒发），缺省/-1 无限 — ADR 0032 §2、§6、§7 — 2026-11-24
- [x] 32 — 字段的 `sink` 整个删掉（shape 也不再接受，`Input`/`Select` deny unknown keys）：字段只剩 `source` + `kind`（number/bool/text/password，缺省 text，元素类型与解析同一处声明）；本地落地归 loom（`sink: {scope: local, path: /}` 把打包对象并进槽根，`write_local_at` 的根路径按对象合并）；例子里的 13 处字段 sink 全部改成 loom — ADR 0032 §2 — 2026-11-24
- [x] 34 — 嵌套 loom 的打包键只认 `tag`：`id` 是身份（按它匹配答复）、`dest` 是它自己发送的去向，两者都不是名字，`loom_key` 不再从 `id` 后备；无 `tag` 的内层 loom 不进外层的包（它的字段留在自己包里，自己有 `dest` 就自己发）；顶层 `tag` 不读 — ADR 0032 §4 — 2026-11-24
- [x] 33 — 读和写分成两个类型：`Source {slot, scope, path, default}` / `Sink {dest, scope, path}`（`dest` 与上行帧同名，`emit` 不再翻译；sink 没有 `default`，两个类型各自 deny unknown keys，`sink: {slot: …}` 解码即错）；例子/文档 29 处 `sink: {slot: …}` 改 `dest`，两条死 `default` 一并删掉 — ADR 0039（0031 §2 加 amend）— 2026-11-24
- [x] 32 — 皮肤的边角：`picker` 的层是盒子的子节点、行在它里面重建（换选项不重画）；`button` 的 `attrs.class` 接进来了（原来写死类名）；`input` 是 void 元素装不下子节点，所以画在上一层：`span.rough-host` 平时 `display: contents`、进皮肤后承载盒子和层。宿主是布局的一部分，两处曾错：它必须是**块级**的（inline 宿主会收缩包裹子节点，画出的盒子跟着子元素宽度走，于是"输入框宽度是固定的"），以及**开关不吃它被给的宽度**（`is-checkbox`：`flex: 0 0 auto` + `align-self: center` + 子元素 `1.15em`；此前 `bool` 字段带着所有字段共有的 `flex` 类，复选框长成整行宽、对勾浮在中间）。对勾也用同一支笔画（`path.check`，CSS 那份填色字形在皮肤下 `content: none`）— ADR 0038 §4 — 2026-11-25
- [x] 35 — `move` 动作：把一个**已经在**列表里的行挪到另一个位置，行本身不重建 — ADR 0005 加一节 — 2026-11-24
- [x] 36 — 节点改名 `bundle` → `loom`：`bundle` 只说"打包"，对"收集输入"与"字段按 `tag` 命名"两层都沉默，读起来又像是 `frame`/`panel`/`tiles` 那一类"装东西的盒子"；`loom` 一次说出三件事——线=字段、织法=`tag`→键、布=送出的对象，且织机天然可嵌套（ADR 0032 §4）。`bus` 否（Prism 自己就是总线、共享通路不属于哪一组、总线不嵌套）、`trunk` 否（本仓构建工具、git 主干、方向朝根而载荷离树） — ADR 0032 §1 — 2026-11-25
- [x] 37 — 字段的时钟：`input.emit` = `{debounce: ms}` | `{throttle: ms}`，闭枚举互斥，缺省 `{debounce: 250}`；`{debounce: 0}` 回到"每键一帧"。被定时的只有"通知 loom"，字段自己的显示信号照旧每键同步写，所以打字不等窗口；`submit` 先取消挂起的窗口再打包（Enter／按钮永远送屏幕上的值），`reset` 也取消（不让旧值复活） — ADR 0032 §8（§3 加"两个 owner"段）— 2026-11-25
- [x] 38 — 传输钩子 + 活着的 socket：`window.fluxenTransport` 在 mount 前读一次（形状不对 = 挂载错误，不回退），默认路径换成带心跳与重连的 `LiveWs`，整条策略是挂载调用里的一个 `policy` 对象 — ADR 0040 §3、§3.1、ADR 0044 — 2026-11-25
- [x] 39 — 一个门：页面用 `mount(element, options)` 启动，`data-*` 那套属性全部退役，随之消失的是"两个来源打架时谁赢"的整台机器；调用静默覆盖地址，值不可用就拒绝挂载、绝不降级；默认目标改成**我们的** id `#fluxen`（`#main` 是宿主的地标，不再当魔法 id）；`transport` 作为选项按值传，与 `window.fluxenTransport` 同一个 `hook::wrap`；产物从 bin 变成 lib（cdylib），`src/main.rs` 删除。真浏览器五页验证通过 — ADR 0045 — 2026-11-25
- [x] 40 — 一张 hooks 表、四个口子：`mount(el, {hooks: {open, close, create, slots, dests}})`；函数住 `thread_local` 表、`Ctx` 只拿 id（`js_sys::Function` 不是 `Send + Sync`）— ADR 0047 — 2026-11-25（单测待补）
- [x] 41 — `disc`：`oklch` 平面上的一个盘，角度=色相、半径=彩度，亮度由 `attrs.light` 钉住；值是 `"L C H"` 三元组，所以成员校验与宿主侧的 `oklch()` 合成都不知道有盘参与 — ADR 0048 — 2026-11-25
- [x] 42 — `picker` 的三种形状：`expand`（折起来）、`dir`（一排/一列）、`multiple`（打包成键的列表）；开合状态是渲染器自己的信号，不上线 — ADR 0049 — 2026-11-25
- [x] 43 — 两种字段节点的两种减词法：`input` 是一种行为的六种形式（`InputKind`，原样，不含区间），`picker` 是三种组件共用一个名字（`PickerKind`：菜单 / 滑块 `min`+`max`+`step?` / 开关），`kind` 缺席 = 菜单所以旧帧不动；区间只挂在滑块上，`min`/`max` 不可省、`step` 可空（空 = 连续）。数字框与滑块空着都打包 `null`，不是 0。`select` 更名 `picker`（`selector` 224 处 vs 节点名 8 处）。类型层已落；未落：滑块与开关的画法、`input` 内联 ±、`input.dir`、`picker` 的 `on`/`off`（2026-11-26 复核：`picker.rs` 里仍没有 range / switch 分支）— ADR 0050 — 2026-11-25，2026-11-26 落类型层
- [x] 44 — 图的图例是画出来的：G2 内置图例关掉，自绘 HTML 图例项（色块 + 名字）；名字点击隐藏该序列、色块点击出该序列的选项（形态 interval/line/area/point + 颜色 L/C/H）；模块把「一个 mark + color 编码」归一层成 `view` + 每序列一个 child，形态即 child 的 `type`、颜色即其 `style.fill`/`style.stroke` 定值（全都是柱时整层一个 `type`，见 46 条）；不加齿轮，坐标改由右上角一个显示当前值的图标按钮循环切换（名单**只来自** `options.coordinate`，帧不声明就没有按钮——同日改，见 46 条） — ADR 0051 — 2026-11-26；实测：两序列图例/形态/颜色/隐藏/坐标循环全通，雷达四图仍出画（11682→11420），`00.radar.yaml` + `08.g2chart.series.yaml` 两轮 e2e
- [x] 45 — 颜色字段改成方片 + 三滑块面板：`disc` 改名 `color`，行内是一块 16px 方片加可复制的 `oklch()` 字面量，悬浮/聚焦弹出包含头部在内的整块面板，`L`/`C`/`H` 各一滑块加一个数字输入框两向同步，拖动走字段自己的 `emit` 窗口；`attrs.light` 删除；值仍是 `"L C H"` 三元组 — ADR 0052 — 2026-11-26；实测：面板/双向同步/Esc/上行 `accent: 0.90 0.18 33` 全通，`cargo test --workspace` 绿
- [x] 46 — 多序列的柱子折回一层：全部可见序列都是 `interval` 且至少两个时并回**一个** interval child（`dodgeX` 分组 / `stackY` 堆叠，`scale.color` 带各自选过的颜色，隐藏仍是拿掉行），混合图（柱 + 线）不折；分组/堆叠是图级的（右上角第二个按钮，图标即当前态），拐角是序列级的（`line` / `area` 的 折角 / 平滑 → `style.shape = "smooth"`）；坐标每次显式写（`options()` 是 patch，删掉节点等于没改）；G2 内置图例每次 render 显式 `false` — ADR 0053、0051 §1/§3/§5/§6 — 2026-11-26；实测：坐标三轮三个画面、分组/堆叠/平滑三态的像素对照见「已修」
- [x] 47 — 聊天流的 tile 撑满列：`dir-col wrap` 的行按内容算宽，`ac-start` 让它不吃剩余宽度，于是 `as-stretch` 的 tile 撑的是那一行（730px 列里 120px 的图卡）；三份布局 yaml 改 `ac-stretch` — ADR 0024 补记 — 2026-11-26
- [x] 48 — 把"面"提升为框架原语：`.is-card`（`--surface` 填充 + 圆角 + `--card-pad` 内边距）进 `utilities`，皮肤下改由笔描边——正常模式靠色阶、线框靠笔，两套皮肤各自用自己有的工具分层；`border_layer` 认 `is-card`，`position: relative` 列表也补上（否则绝对定位的层落到页面上，三张卡被画成一条横线，实测过）— ADR 0038 §3-4 — 2026-11-25；`.round` 仍只在 `.is-border` 旁生效，暂不解绑
- [x] 49 — boot 不读页面 URL — ADR 0046：`codec` 与地址参数由宿主显式传入，`?token=` 在地址上不再生效（2026-11-26 复核：`settings.rs` 已按单门走、测试重写于 `174ed92`，`cargo check -p ui_leptos --tests` 0 错——这条原先挂着的 21 个编译错已经不存在）
- [x] 50 — 颜色只在 token 层：六个调色板名字（accent/primary/secondary 说"是什么"，disabled/warn/error 说"什么意思"）＋两个模式端点（fg/bg）是仅有的源；`--surface` 改成 `color-mix` 派生、`--wash`/`--ring` 取代三处裸灰、12 处 `var(--secondary)` 归位成 `--border-color`/`--wash`（`--border-style` 保留：写它的是宿主，`gate_settings` 第 8 步就是量它）；`--ink`/`--gloss` 作为两个绝对量（影子与高光不随主题）；图表模块 6 处行内 `rgba()` 换成注入的四个类规则读 token — ADR 0055 — 2026-11-26；`crates/ui_core/tests/tokens.rs` 把规则变成测试（切掉 token 两层后逐字扫描，`--bar` 的三条内容渐变按名放行）；随后这一面按主人切成两层：`@layer options` 排层序最前（十三个叶子 = 六色 + 形式四 + 字三，宿主 `@layer options { :root { … } }` 追加即胜），`@layer tokens` 只放端点与派生
- [x] 51 — 布局工具的类名就是属性加值：`ac`/`ai`/`as`/`jc`/`ji`/`js`（align-/justify- × content/items/self）后面跟 CSS 值自己的词 —— `jc-between`、`ac-stretch`、`as-baseline`；唯一的压缩是 `space-*` 去掉 `space`，因为没有别的值以 between / around / evenly 结尾。这六个类原先是 `jc-s-between` 这种缩写套缩写，其中两个还把 `evenly` 拼成 `evently`（类名错、声明的值对），全仓无一处使用所以一直没人发现 — 2026-11-26；`crates/ui_core/tests/utilities.rs` 把类名钉到属性与值上（把 `jc-between` 改回 `jc-s-between` 立刻红）

- [x] 52 — 静态源并成一棵树：`crates/ui-assets/assets/{core,custom}.css` 与 `loading.js` 移到仓库根 `assets/`（模块源码 `assets/modules/**` 旁边），服务目录 `crates/ui_leptos/assets/` 保持不变、这三处改指 `../../../assets/…` —— 服务布局与源码布局不是恒等映射（`/assets/g2chart/index.js` 来自 `assets/modules/g2chart/index.js`），所以不能整目录链接；`loading.js` 的服务 URL 仍是 `/assets/loading.js`，帧里存的地址一个都不用改。`favicon.ico`/`header.svg` 是零引用孤儿，直接删。`crates/ui-assets` 这个 crate 随之退场（它的 `manganis` 登记表自 dioxus 后端退场后就没有读者），两组样式表测试搬到 `crates/ui_core/tests/`。**不显然的耦合**：`Dockerfile` 的 `COPY assets/modules ./assets/modules` 必须改成 `COPY assets ./assets`，否则镜像里符号链接悬空、dist 静默没有 CSS — 2026-11-26

- [x] 53 — `mermaid.min.js` 退出仓库：它与 `mermaid@11.6.0/dist/mermaid.min.js` 逐字节相同（2666850 B，sha256 `3a93016a…`），于是照 G2 / Monaco 的做法改由 Dockerfile 钉版本 + sha256 从 unpkg 取，`.dockerignore` 不再收本地副本（本地取法写在 `crates/ui_leptos/assets/.gitignore` 的注释里）。`git rm --cached` 只让工作树不再跟踪它，历史里那份 blob 仍在 — 2026-11-26

- [x] 54 — 画布的主题由帧声明：`theme` 是 chart spec 的顶层键、G2 自己的名字（`classic` / `classicDark`），随 `chart.options()` 热应用，换主题不重挂载；宿主不替模块读 CSS 变量，`addon.options` 也不加 `theme`（那是挂载期一次性的模块私有配置，ADR 0017）。模块自己的 chrome（图例）仍跟页面 token，所以帧的声明应与页面一致 — ADR 0056 — 2026-12-02；实测：真机探针（系统 chromium + chromedriver，模块与 `g2.min.js` 拷进临时目录）给 `Chart.prototype.options` 装记录器，两次挂载分别记到 `classic` / `classicDark`；同一份数据的像素从 1472 个（均值 60.3，暗 919 / 亮 0）变成 2757 个（均值 226.9，暗 4 / 亮 2197）

- [x] 55 — 模块实例在宿主重建后不进 `unmount`（2026-10-23 实测，ADR 0007「视图销毁时必调」当时不成立）：根因是登记点——清理写在 `spawn_local` 的异步段里，那时 `on_cleanup` 绑到的 owner 比视图活得久，宿主被换掉时没人调 `unmount`。改为在视图构造处登记（`components/addon.rs`），异步段只把 `cid` + `unmount` 填进 `SendWrapper<Rc<RefCell<…>>>` 槽，ResizeObserver 的断开并进同一处清理 — 2026-12-02；实测：`tests/wasm_addon.rs` 用 Blob URL 模块把四个契约调用记在 `window.__fx`，换掉布局后断言 cid 对得上——改前 `mount=1 / unmount=0`，改后 `1 / 1`

- [x] 56 — 语义变体由样式表命名：`@layer components` 的 `:where(.text)` 里加 `heading-1`/`heading-2`/`heading-3`/`muted`/`danger` 五个变体（一格一个类，供 MVVM 的 `variant=` 令牌表一对一映射），尺寸读新进 `@layer tokens` 的 `--size-sm/md/lg/xl/xxl`（`text-*` 工具类同读，此前是各自裸值）；`is-` 前缀不改布局的语法因此不适用——标题走 `.bold` 那一路的修饰词。`crates/ui_core/tests/type_variants.rs` 钉住名字与画法 — ADR 0057 — 2026-12-08
- [x] 57 — `picker` 的另外两种组件画出来了（ADR 0050 §三「还没做」的第一条）：`kind: {type: number, min, max, step?}` 画成原生 range（区间就是控件的声明，钳制与键盘/触摸拖动都由浏览器给；`step` 缺席写 `step="any"`，连续拖动），值走在右侧读数，整数不印 `.0`；`kind: bool` 画成复选框（`checked` 就是值，所以它可以跟随 source 槽而不回声），翻转即出口。菜单行那套 `> * > *` 的 hover 对两者退出；拖动走 loom 默认的 250ms 窗口而不是每移动一帧就发一次。同一趟补上 `candidates` 的行：ADR 0050 说词表是「死声明、跟帧走」，可它此前既解得出也 round-trip，就是没人画——现在非空的 `candidates` 就是行（空的才落到 `options` 槽）。实测（真 Chromium + `stage serve`，`examples/yaml/17.controls.yaml`）：`input[type=range]` 的 `min/max/step/value` 为 `0/64/1/32`，复选框 `checked=true`，三行菜单选中 `dashed` — 2026-12-08

- [x] 58 — `Canvas` 改为 `Addon`，占位 DOM 由 `tag` 指定，`attrs` 是原样落 DOM 的动态字典，`id` 由宿主生成；模块数据走 `data` 槽里的 `payload` 数据信封（`gen_dispatch` 跳过渲染），上行走 `sink`，模块不命名 slot/dest — ADR 0059 — 2026-12-09
- [x] 60 — Addon 的运行时更新改为普通 list 槽 `updates`：`data` 只初始化，`append` 一行一个 delta，宿主按游标调用模块的 `apply(cid, delta)`；移除挂载后把完整 payload 重编码给 `update` 的全量腿。打字机文本仍用 token 级 `patch`（增量且载荷小）— ADR 0060 — 2026-12-09
- [x] 61 — ForceGraph 全量迁到 Addon：独立 wasm 模块 + JS glue，`data` 初始化、`updates` 增量；`00.main` / `20.forcegraph` / `21.forcegraph.addon` 都走 Addon；删除 `ForceGraph`/`ForceGraphStyle`/`LinkShape`/`Theme`、`ui_core::forcegraph` 与框架依赖；主题用 delta 行 `{theme}` 切换，WebGL2 失败写 `data-forcegraph-failed` — ADR 0061 — 2026-12-09
- [x] 62 — 线框画在 padding box：`svg.rough` `inset: 0`，Rust 用 `clientWidth/Height` 量 padding box，笔迹再内缩 2.5px 吃掉 roughr 的向外抖动；边框不再落入 margin。顺带移除 picker 菜单的 `margin-top`，改用 `top: calc(100% + 4px)`；README / ADR 0038 明确 Fluxen 组件只用 padding 不用 margin — ADR 0038 §4 — 2026-12-09

- [x] 63 — 3dbrowser 的 GLB/纹理同步解码移入 Web Worker（`decode-worker.js`）：主线程只上传完成后的 CPU model；Worker 生命周期就是取消信号——Addon 切页 `unmount` 时 terminate，未完成的解码不会落地。不缓存模型；`three-d-asset` 打开 `serde`，Worker 把 `Model` 编成 CBOR 回传，主线程只做 GPU 创建。实测走查页切回 `/demo` 的最长 long task 从 4112 ms 降到约 364 ms，CPU profile 中 `browser3d` 的 `powf`/JPEG 解码不再出现在主线程 — 2026-12-09

- [x] 59 — 数字框画出了自己的手势（ADR 0050 §二，原「还没做」的第一条）：`kind: number` 的 `input` 现在渲染成 `.stepper > [.step −, input, .step +]`，原生 spinner 按不到的问题不再由浏览器承担。点击是离散动作、立刻发（`Emit::IMMEDIATE`），拖动那种等待窗口只属于连续手势；空框被按一次得到 `0 ± 1` 而不是仍为空——`null` 是「没写」，按钮写出的是一个数；锁定 loom 时按钮随字段一起禁用。没有朝向字段：减在左、加在右是常数级差别，`input.dir` 仍开着（ADR 0050「还没做」）。`stepped()` 有单测（数字加减 / 空框起算 / 整数不印 `.0`）；实测（真 Chromium + `stage serve`，`examples/yaml/17.controls.yaml` 新加 `seats`）：DOM 为 `<div class="stepper flex"><button class="step" type="button">−</button><input type="number" value="3"><button class="step" type="button">+</button></div>`，点 `+` 两次得 `5`、点 `−` 一次回到 `4` — 2026-12-09

- [x] 64 — `tree`：节点编辑器而不是布局（ADR 0063）。行身份 = 路径（`a/b`），嵌套靠前缀派生、同级顺序 = list 顺序；结构操作全部走上行 `{op: move|delete|check}`，展开是浏览器状态不上行；行模板沿用 `tiles` 的 shell 机制；复选框三态（F/H/T），父行取子树折叠（九格查表：同值保持、不同则 H），点击只写 F/T；HTML5 拖拽（本地会话，不占 frame cargo），拖到自己子树被拒；删除控件由 `deletable` 声明；键盘 Enter/Space/←/→ 与上下移动焦点。`crates/ui_core/src/components/tree.rs` 含 5 个单测（真值表、折叠、拖拽拒绝），`cargo test -p ui-core` 87/0。**未做**：`accrete/tests/tree.rs` 的 wire 往返、示例帧与真 Chromium 走查 — 2026-12-10

- [ ] 66 — 触屏层：设备决定编辑形态**如何进入**，形态本身不变。初始化时读一次能力（`(hover: hover) and (pointer: fine)` → 指针设备，否则视为触屏优先），控件按这个标记分流——有指针的设备完全走今天的路径，桌面侧零改动。触屏上：按住弹出输入面，不松手滑动就是编辑，松手提交（拖动是预览；手指按在控件上只是一个动作的开始，不是意图，所以触点落下就写入是错的）。一维数值从手指落下的位置开始横向拖动——目标是**整行**，不是四像素宽的轨道。多维数值（颜色面板的 H/S/L/A）收进二维手势：上下选维度、左右改当前维度的值；之所以折叠，是因为四条滑杆竖排会占掉半屏，通道数变化时值得重议。两条随手指而来的约束写进验收：输入面展开在触点的**上方**并留一小段距离（手指遮挡触点下方，被压住的区域也读不到第二根手指——传感与显示共用一层），以及长按阈值（约 250 ms）或按住即锁定该行，因为"按住再拖"和"按住一划"开头是同一个动作，而列表本身要滚动。**稳定性属于同一条**：读形态——数字、色块、旁边的字面量——在输入面展开时不得移动，用切换前后的 `getBoundingClientRect()` 证明，不靠眼睛。落点：`crates/ui_core/src/widgets/` 下的控件（颜色、picker 的数值/步进、input）、`assets/trait.css` 的 coarse-pointer 规则、`docs/interaction-patterns.md` 增一节。暂无 ADR——实现定下词汇前，本条目就是决策文本。截至 2026-12-11 未动工；设计正文在 wiki（`ui-interaction-layering.md` §2「触屏：手势取代悬停」）。

- [x] 65 — `tree` 的默认样式照 IDE 文件树：缩进改为 spacer（`--tree-indent`，每层一条竖线；行距用 `padding-block` 而不是 gap，连线跨行不断），`guides` 可选（默认关）；没有 `├─` 拐角（拐角要兄弟延续信息，VS Code/JetBrains 也只有竖线）；勾选框由 `check` 控制，缺席 = 不画框，不另设 `checkable`；一次点击只发一条 op，子树由上游写 — ADR 0063 — 2026-12-10
- [x] 70 — 画出来的行留住它的节点（ADR 0068）：`tree` 改走 keyed 列表——一趟画出一张 `Table`（按画序的行、按路径索引的同一批行、勾选态），每行一个 `Memo` 补上只有容器知道的东西（`open`、`state`），各在自己的 `Owner` 下；`tiles` 本来就是这样。顺带挖出两个缺陷：树经 `rows_view()`（调用，不是闭包）画，所以折叠和槽写入都不更新；`hidden()` 把行当成自己的祖先，折叠会把被折叠的那一行也删掉。验证：`cargo test -p ui-core --lib` 97（新增：收起的行遮住孩子、不遮住自己）、`cargo test --workspace` 51 个目标全绿、新增 `tools/gate_tree.py` 在 Chromium 里 8/8 PASS——六条路径按序画出、层级来自路径、twisty 只收自己的子树、折叠再展开后没被碰过的行仍是同一个 DOM 节点、零 console 错误 — 2026-12-13
- [x] 71 — crate 报的版本就是 tag 停在的版本：十一个 workspace crate 还写着 `0.1.0`，而 release 已经到 `v0.4.0`，于是清单里的号与宿主钉的号是两件互不相干的事实；现在全部改为 `0.5.0`，workspace 内部的 `version = "^0.5.0"` 约束随之移动，release `v0.5.0` 从这次提交切出。线仍是 `v0.4.0` 的——没有节点类型、槽名或帧形状变化——但字节照样移动，因为版本串被编进 wasm：CI 发布 `ui_leptos-e9d794c5a69f1b76.js`（67912 B）与 `…_bg.wasm`（3225415 B）、tarball 1073123 B；reflux 按 rev `6d0569b` 重新 vendor，gravitational-prism 的 `FLUXEN_TAG` 从 `v0.3.11` 移过来 — 2026-12-14
- [x] 69 — 列表的默认值在容器首次渲染时铸进槽（ADR 0067 同日修订）：`tiles`/`tree` 把 `children` 写成槽里的行（`Arc` 克隆，不做深拷贝），先到的行被接在它们后面；此后只有一张表、一个键空间，`remove`/`move`/`patch` 够得着铸出的行，重复 id 的拦截也看得见它们。`ListSlot` 变成 `RwSignal<ListState{rows, cast, cast_rows}>`：`cast: false` 只在写入早于渲染时出现，整表 `set` 铸成不含图里那些行的样子，`set` 的空形态删掉条目、下次渲染重新铸。`frame` 保持渲染期读默认值（值没有增量语义）。第二个容器画到已铸的名字时画槽、每个名字告警一次——屏幕上是第一个铸造者的行。验证：`cargo check --workspace --all-targets` 干净，`cargo test --workspace` 51 个目标全绿，新增四个用例（只铸一次、渲染前到达的 append 落在铸出行之后、整表 set 接管、只有空 set 交还）— 2026-12-13
- [x] 68 — `append` 接受一行或一批：`data: {type: …}` 是一行，`data: [{type: …}, …]` 是一批，从同一个 `position` 起按线上顺序连续落下（动词说加，形状说加几个——与 `set` 同一条载荷规则）。它是一次写：`AppendOp.data` 在线两侧都是 `Vec`（单行仍然写成它自己，既有帧不变），分发只做一次 `splice`、一趟批内加列表的重复 id 检查、一次整批环检测——N 行只付一次列表拷贝、一次 diff，而不是 N 次。空批什么也不加、不算错误。id 重复——批内自撞或撞列表——整条拒绝。验证：`cargo check --workspace --all-targets` 干净，51 个测试二进制全绿（新增：`append_takes_a_batch` 查顺序与 `-1` 落点，`append_refuses_a_duplicate_in_a_batch` 查两种重复与空批）— ADR 0067（修订）— 2026-12-13
- [x] 67 — 容器的内容区只有一个所有者：`attrs.mode`（`replace` | `append`）从 `frame`/`tiles`/`tree` 撤除——槽有值就画槽，没有就画 `children`（这张图的默认内容）。`set` 整槽写，载荷形状决定表：一个节点 → data 槽，数组 → 一张列表的行（`[]` 即清空），什么都不写 → 名字离开所有表（`drop` 并进来，`SlotKind`／`DropOp` 删除）。空只有一种（`ListSlot` 仍是普通快照），所以清空带默认值的容器会让默认值回来——只该装世界那些行的容器，在布局里就声明成空的。布局里容器上的 `source.default` 被拒（它从来没被读过）；`set`／`append`／`tmpl` 的载荷仍可带，模块的数据正是这样搭在槽里送的（ADR 0059）。验证：`cargo check --workspace --all-targets` 干净，51 个测试二进制全绿（新增：`set` 整表写/清空/重复 id、空 `set` 结束名字、proto 拒绝），`examples/` 全部可解析（`01.no_layout.yaml` 里 frame 上那个过期的数字默认值已随规则删掉）— ADR 0067（0020 修订，0058 形态被取代；**69 部分取代**：list 槽有已铸／未铸两态，整表 `set` 之后再清空不会让默认值回来）— 2026-12-13

- [x] 72 — `loom` 增加 `attrs.flatten`：展平的 loom 把直接子 loom 的键拉进自己的作用域，而不是留在子 loom 的 `tag` 下面；一个键空间，碰撞在加载时拒绝（`stage/proto.rs`，说出相撞的键名；绕过检查的帧由渲染器记录错误）；只有一层——子 loom 只有在自己也设置 `flatten` 时才拉自己的子级；被拉入子 loom 的字段就是父 loom 的字段条目（共享信号），因此输入、`reset` 与 `loom.source` 分发走同一条路径；声明了自己 `source` 的被拉入子 loom 仍读自己的地址。验证：`cargo check --workspace --all-targets` 干净，`cargo test -p ui-core --lib` 103 个通过（新增展平作用域/冲突测试），`cargo test -p stage --lib` 13 个通过（新增展平拒绝测试），`cargo test -p accrete --test loom_reset` 5 个通过（线默认值/省略）— ADR 0072 — 2026-12-16
- [x] 73 — 链接悬停状态是特质，不是通用动画类：`.is-hover-wash` 用 `::before` 画从 `currentColor` 算出的径向渐变，经 `opacity` 淡入淡出；`.is-hover-line` 在 `::after` 上用 `background-size` 长出四层线性渐变边线，`.edge-all`／`.edge-bottom`／`.edge-top`／`.edge-right`／`.edge-left` 各自只抬一位，任意边组合可叠且不依赖类名顺序；`.is-hover-line` 旁的角色类（`.primary`、`.secondary`、`.accent` 等）写 `--hover-line-color: var(--tone)`，否则边线用 `currentColor`；两个特质都会替换链接默认下划线，不改线协议、不改组件 — ADR 0073 — 2026-12-16；验证：`cargo test --workspace` 329 个通过（新增 `hover_traits` 2 个用例），`stage tojson examples/yaml/25.links.yaml` 可解析，Chromium 探针对六个链接变体（等同 `examples/yaml/25.links.yaml`）通过：普通链接悬停是下划线、带特质时为 none，浅染 `::before` 的径向渐变 `opacity` 0→1 且过渡 `opacity 0.18s`，全框／底框／两条边的 `::after` `background-size` 0→100% 且过渡 `background-size 0.18s`，primary／accent 边线颜色与各自令牌一致，悬停无布局位移

- [x] 74 — 示例节点不再写内联 style：`00.main.yaml`、`13.canvas.3dbrowser.yaml`、`16.canvas.splat.yaml`、`18.editor.yaml`、`20.forcegraph.yaml`、`21.forcegraph.addon.yaml` 的 addon 框从 `assets/custom.css` 的命名类取尺寸（`stage-fill`、`addon-model`、`addon-splat`、`addon-editor`、`addon-editor-short`、`addon-graph`）；`examples/walkthrough.py` 用 `walkthrough-splat` / `walkthrough-model` / `walkthrough-editor`；`crates/accrete/tests/addon_options.rs` 的动态属性袋只留 `class` 与 `aria-label`。G2 spec 的 `style` 是模块载荷，不是节点 attrs。`crates/stage/tests/examples.rs` 新增 `no_example_sets_inline_style_on_a_node`；`cargo test --workspace --offline` 全部目标通过（52 行结果，examples 2 个通过）— ADR 0071 — 2026-12-17

- [x] 75 — 悬停效果是圆形换色，并加默认淡入淡出特质：`.is-hover-wash` 用实心新颜色层（`background-color: var(--hover-color)`），由 `clip-path: circle(0% → 150%)` 从 `var(--hover-x) var(--hover-y)` 展开；中性缺省 `color-mix(in oklch, var(--fg) 14%, var(--bg))`，角色类亮一号 `oklch(from var(--tone) calc(l + 0.08) c h)`；`.is-hover-line` 的四条边层用同一径向裁剪，保留 `.edge-*` 的边选择位；`ui_core::hover::watch_pointer` 在挂载根上装一对委托的 `pointerover`／`pointerdown` 监听，写入指针偏移；`--hover-color`／`--hover-duration`／`--hover-easing` 可调，缺省回退 50% 50%。`.is-hover-fade` 是另一种：经 color／background／border／box-shadow／opacity 过渡淡入到 `--hover-color`，由 `--fade-duration`／`--fade-easing` 控制；`.link` 与 `.button` 默认继承这组过渡；reduced motion 下缩短。验证：`cargo test --workspace --offline` 全绿，`cargo check -p ui-core --target wasm32-unknown-unknown --offline` 干净，Chromium 探针在 reSKILL 导航链上看到 pointerover 写 `--hover-x: 15px`，实心 `background-color` 经 `clip-path` 0% → 150% 在 180ms 内展开、过渡属性为 `clip-path`，导航链自身背景不变，无控制台错误 — ADR 0073（修订）— 2026-12-17

- [x] 74 — `upload` 字段 + 宿主钩子 + 默认 JS 宿主库：新 Accrete 节点 `upload`（与 input/picker 并列的字段：`tag`、`source`、`placeholder`、`accept`、`multiple`；值是单条记录 `{name,size?,type?,value?}` 或列表；空为 `null`/`[]`，`Field.empty` 携带节点自己的空值，`reset: clear` 正确）；字节不走上行线，走按 mount 提供的 `hooks.upload(file, {id, signal, onProgress}) => Promise`（重新选择/移除/reset/卸载时 abort；上传中把祖先 loom 标 busy，submit 拒绝、按钮禁用；失败保留值并显示错误）；ui_leptos 桥接 await Promise 并用表+Closure+AbortController 传递进度/取消；发布包包含 `fluxen-host.js`（`ui_dist.py` 从 `crates/ui_leptos/host.js` 生成），导出 `mountFluxen` 与 `upload.multipart/raw/presigned/route`。验证：`cargo check --workspace --all-targets` 干净，`cargo test --workspace` 全绿，假钩子浏览器 e2e（进度、重选 abort、busy 阻止提交、打包值），host 适配器 node 测试，`ui_dist.py --no-build` 产出六文件 manifest 且 host 导入名已解析 — ADR 0074 — 2026-12-17

- [x] 76 — `picker` 菜单增加胶囊形状：`attrs.pill: true` 把菜单（kind 缺席/`text`，candidates 或 `options` 槽）画成一条横向胶囊，等宽段加上跟 `chosen` 的 `.picker-pill-thumb`（`--pill-at` / `--pill-count`），用 CSS `transform` 过渡滑动；单选、常显，沿用单键打包/发送路径（`Emit::IMMEDIATE`）；点击已选中段是空操作；`stage/proto.rs` 的 `pill_conflict` 在加载期拒绝 `pill` 配 `multiple`、`expand`、纵向 `dir` 或非菜单 kind。不新增节点/kind/input。验证：`cargo test --workspace` 全绿，clippy 干净，`cargo test -p stage --lib` 14 个通过（新增 `a_pill_menu_refuses_the_shapes_that_contradict_it`），tokens 测试通过，Chromium 探针在 stage :3102：三段 `[auto, light, dark]`，缺省 `light` 选中且滑块 `--pill-at: 1` / `transform: translateX(63.78px)`，点 `dark` → 选中 `dark` / `--pill-at: 2` / `translateX(127.56px)` 且 `transition-property: transform,width,opacity`，再点当前段不产生第二条 outflow，非法 `pill + multiple` 帧 → HTTP 400 并带冲突消息；滑动/颜色过渡读 `--pill-duration`（缺省 240ms）/ `--pill-easing`（ease），宿主类可覆盖，`prefers-reduced-motion: reduce` 下计算时长降到 `1e-05s`（Chromium：缺省 0.24s/ease → `--pill-duration: 1s` / `--pill-easing: linear` → 1s/linear → reduced 1e-05s）— ADR 0075 — 2026-12-17

- [x] 77 — 动效是第四个语义令牌块，也是一组拥有自己所驱动属性的特质（ADR 0076）：基础段新增 `--motion-duration: 180ms` 与 `--motion-easing: ease`（基础 29 叶 / 派生 17 个，新增 `--motion-fast: calc(var(--motion-duration) * 0.5)`、`--motion-slow: calc(var(--motion-duration) * 2)`）；现有悬停/淡入淡出/胶囊计时与 tiles 入场/离场默认读 motion 令牌（`--leave-ms: var(--motion-slow)`），胶囊缺省 240ms → 180ms；utilities 新增 `.is-hover-lift`（`translate`，`--lift-distance: 2px`，`--lift-duration/easing`）、`.is-press`（`:active` 时 `scale`，`--press-scale: 0.97`，`--press-duration: var(--motion-fast)`）、`.is-shimmer`（`::after` 扫光，`fx-shimmer`，`calc(var(--motion-duration) * 8)`）、`.is-pulse`（`fx-pulse` 透明度，`calc(var(--motion-duration) * 10)`）；共用过渡列表用 0ms 回退组合 fade 颜色 + translate + scale；reduced motion 去掉抬升距离/按压缩放、停掉 shimmer/pulse 并缩短过渡。验证：`cargo test --workspace` 全绿，clippy 干净，`tokens.rs` 29/17 通过，`motion_traits.rs` 2 个通过，examples 测试 2 个通过（新增 `examples/yaml/26.motion.yaml`），Chromium 探针 :3102：根 `--motion-duration: 180ms`、`--motion-easing: ease`，lift 悬停 `translate: 0px -2px`，press 按下 `scale: 0.97`，shimmer `fx-shimmer 1.44s`，pulse `fx-pulse 1.8s`；根覆盖 `--motion-duration: 400ms` → lift 过渡 0.4s、press scale 0.2s、shimmer 3.2s、pulse 4s；wash `::before` 过渡 `clip-path` 时间函数 `ease` → 设 `--hover-easing: linear` 后为 `linear`；reduced motion → lift `0px`、press `1`、shimmer `display: none`、pulse `animation: none` — ADR 0076 — 2026-12-17

- [x] 78 — 发布 v0.5.3：aec2f50 打标签并由 CI 发布（2026-12-17T08:50:13Z）六文件包 `ui_leptos-a5adf2f197f0e6e2.js`（70,103 B）+ `ui_leptos-a5adf2f197f0e6e2_bg.wasm`（3,394,038 B）、`assets/trait.css`（87,441 B）、`assets/custom.css`（6,914 B）、`index.html`（1,721 B）、`fluxen-host.js`（9,149 B），tarball 1,131,041 B，manifest.json／SHA256SUMS；release 正文已补 v0.5.2 以来的变更与产物清单。reflux fetch v0.5.3（`versions.json` rev `aec2f50`），`tools/vendor.py` 接受并忽略 `fluxen-host.js`（可选宿主库，和 fluxen 的 `index.html` 一样）；reflux 与 reSKILL 设置表已更新为 29 叶四组、新增 `duration`／`easing` 校验；gravitational-prism `FLUXEN_TAG` 默认 v0.5.0 → v0.5.3。验证：本地 `ui_dist.py --tag v0.5.3` + `sha256sum -c` 通过，CI `ui-release` 成功；reflux settings gate 14/14（动效字段浏览器探针：输入 `300` → `--motion-duration: 300ms`，`cubic-bezier(0.4, 0, 0.2, 1)` 到达 `--motion-easing`），reSKILL settings gate 6/6；— 2026-12-17

- [x] 79 — 带标签控件携带 `children`（ADR 0077）：`upload`、`button`、`link` 增加 `children: Option<Vec<Accrete>>`；非空 children 通过共享的 `widgets::label_view` 渲染进可点击元素，`placeholder`（upload）与 `source`（button/link）保持字符串回退；`upload.source` 仍是文件记录值，永不接收树。reset 的 button、`.link`、`.upload-choose` 加 `gap: 0.35em` 供直接子节点（图标+文字）留隙。术语：内容容器（有区域的 `frame`、`tiles`、`tree`、`panel` body）不变，不改名“布局容器”；这三个控件是带标签控件，不是容器。验证：`cargo check -p ui-core --all-targets` 干净；`cargo test -p accrete --test serialize` 4 过（children 上线与缺席省略）；`cargo test -p stage --test examples` 2 过（`27.label-children.yaml`）；Chromium e2e :3102：link 文本 `↗link with children`（2 个元素子节点）、button `↑button with children`（1 个 frame 子节点）、upload 按钮 `⇪upload with children`（1 个 frame 子节点），20px 字号下计算 gap `7px` — 2026-12-17

- [x] 80 — 发布 v0.5.5（跳过 v0.5.4）：`45bb4af` 打标签并由 CI 发布（2026-12-17T09:32:18Z）六文件包 `ui_leptos-5eb0cdd6aec17ab9.js`（70,103 B）+ `ui_leptos-5eb0cdd6aec17ab9_bg.wasm`（3,392,543 B）、`assets/trait.css`（87,483 B）、`assets/custom.css`（6,914 B）、`index.html`（1,721 B）、`fluxen-host.js`（9,149 B），tarball 1,141,377 B，manifest／SHA256SUMS；release 正文已替换为 ADR 0077 说明与 CI 产物清单。版本从 0.5.3 升到 0.5.5：所有 crate、workspace 依赖 caret 与两处模块 lock 同改；后续 `45bb4af` 恢复被全量替换误改的三个第三方 lock 条目（`open-enum`、`open-enum-derive`、`tower`／`zune-core`）。reflux fetch v0.5.5（`versions.json` rev `45bb4af`，3,557,043 B），同步 `schema/accrete.schema.json`（新增 `upload`、`PickerAttr.pill`、`Button`/`Link` children；`upload` 在 reflux 挂上宿主 hook 前 profile 标为未暴露），重新生成两套 SDK（`gen_sdk.py --check` 同步），576 测试通过；`gravitational-prism` 的 `FLUXEN_TAG` 默认值从 v0.5.3 移到 v0.5.5（`4e5fc72`）。验证：本地 `ui_dist.py --tag v0.5.5` + `sha256sum -c` 通过；CI `ui-release` 成功；reflux `gate_t10` 9/9、`gate_settings` 14/14 PASS — 2026-12-17

- [x] 81 — input 在字段盒内携带内联内容，并删掉 `Picker.children` 死字段（ADR 0082）：`Input.children: Option<Vec<Accrete>>`（缺席不上线，搭 wire v8）通过 `render_accrete` 画在字段盒内、可编辑元素之前；widget 把 `children` ++ 可编辑元素包进 `.input-box`（携带节点自己的类 `input`、`is-shadow`、`flex`、`attrs.class`），内部元素是 `.input-inner`（`trait.css` 去掉自己的边：border 0 / 透明底 / padding 0 / flex 1、`:focus-within` 边框、sketch 规则把 `.input-box` 当字段子元素 flex 并清边框），开关的 children 坐在 host 里 checkbox 之前。`children` 是内容不是值（`source`/`tag`/loom 持有值；打包/emit/reset 不碰它）；动态标签是绑定槽的 `tiles`/`frame` 子节点，删除是 chip 的 `loom`（`id` + `sink`、`submit: [button]`）包 `button`，上行 `Outflow {dest, id, data: {}}`；字段节点终止 `collect_scope`，chip loom 是自己的发送者。删掉自 ADR 0050 起没人读的 `Picker.children`——带它的 picker 帧解码即被拒（`deny_unknown_fields`）。验证：`cargo fmt --all -- --check` 干净；`cargo check --workspace --all-targets` 干净；`cargo clippy` 无新增警告；`cargo test --workspace` 全绿（`accrete` serialize 6 过含 `an_input_carries_inline_children_and_omits_the_absent_field` 与 `a_picker_no_longer_takes_children`；`stage` examples 过含新 `28.input-tags.yaml`）；`trunk build --release` 通过；Chromium 159 e2e（:3132）：`.input-box` display flex / flex-wrap wrap / align-items center / gap 4px / border 1px solid / radius 7px，内部 `input.input-inner` border 0px / 透明底 / padding 0 / flex-grow 1，两个 chip（`rust ×`、`wasm ×`）同一行 310×44，点 × → stage `Outflow {dest: tags.remove, id: rm-rust, data: {}}`，点 picker 行 → `Outflow {dest: tags.pick, data: {q: "", pick: "acc"}}`；开 sketch → host `display:flex; position:relative; data-rough=ready`，`.input-box` `border-color transparent; box-shadow none`，svg 在，window errors [] — ADR 0082 — 2026-12-21

- [x] 82 — 锚定浮层的 body 自己画表面：`trait.css` 的 `.popup > .body` 增加 `align-items: flex-start; max-height: 100%; overflow: auto; overscroll-behavior: contain; background-color: var(--surface); border-radius: var(--round); box-shadow: 0 4px 12px var(--shadow-ink)` 与 `.popup > .body > * { max-width: 100% }`，所以补全菜单（以及每个锚定浮层）会盖住后面的页面——原来 body 透明，因为 `.box` 不画底色、只画了边和阴影。`24.compose.yaml` 与 `00.main.yaml` 的锚定 body 去掉现在重复的 `box/is-border/round/is-shadow` 类。Chromium 159（:3132）实测：28 的菜单 body `background-color oklab(0.959 0 0)` 不透明、圆角 10px、阴影 `oklch(0 0 0 / 0.1) 0px 4px 12px`、overflow auto、max-height 100%、`:popover-open` true；body 矩形 [263,157,574,94] 与下方文字矩形 [263,177,574,60] 重叠，`elementFromPoint` 中心命中 body 内；00.main 角落 body 同样表面且已打开 — 2026-12-21

## 审计（2026-12-01）

全仓审计（门禁 + 缺陷扫描，四个只读审查员）后落地的东西，已全部关闭。逐条证据在 `~/.hermes/cache/scratch/fluxen-audit-20261201/`（`parent-findings.md`、`r1-protocol.md`、`r2-ui-core.md`）。

### 已落地

- 门禁：`cargo fmt --all`（51 文件）、12 处测试的 lint 逃逸头、`schema.rs` 两处窄 allow；`.github/workflows/check.yml` 三门（fmt / clippy / test，**不含** `-D warnings`）
- HIGH 6：H-1 `append_at` 非字符串臂返回 `None`；H-4 `tile_keys` 滤空 id；H-6 `build_ws_url` 抽纯函数（secure → wss）；H-3 `Content::Set`/data-slot Patch 走 `ctx.set`；H-5 forcegraph 空批守卫（连同 wasm 测试架）；H-2 死链结束 attempt（`Shared.done` + generation 守卫）
- 权威冲突终态化：A-5 ADR 0017 §4 指向原生后继；A-1 地址不是来源（ADR 0045 §2/§3、0046）；A-3a 具名 dest 先于 `*`；A-3b dest rewriter 抛错＝丢弃该帧（ADR 0047 §5，`DestRewrite::Keep/Replace/Drop`）；A-4 README 属性措辞、默认 codec `cbor`、去掉 replay 承诺
- F 系：F5 重连补发按 codec 选帧型且全量计丢；F6 发送端 `RefCell` → `futures::lock::Mutex`；F10 `None` 的 id/strength 不上线；F12 `Step`/`PickerStated` `deny_unknown_fields`；F13 退避地板至少 1 tick；F21 `decode_auto` 接受前导空白的 JSON
- M 系：M1 `value_of` 死 `Err` 臂；M7 `field_default` 读 `PickerKind`；M12 Patch 植入的 stamp 在写回前展开；M13 `slots::note` 事务化（拒环回滚）；M14 自带 sink 的 loom 自成语义；M4 addon/panel 绑定带 `path` 并 `extract`；M5 frame 按 `scope` 读值面/数据面；M6 untagged 字段（input/picker/color）加 tracked 跟进；M8 锁定 loom 的 picker 行/color 滑块按锁阻断（div 的 `disabled` → `aria-disabled`）；M9 picker Escape 关闭；M10 color 面 `tabindex` + focus 打开；M11 drawer 竖向不再被 `align-items: stretch` 覆盖
- ◇ MED 复核批（逐条对源码核过）：M4 host 校验（空/空白/带 scheme 即挂载错误）；M9 serve 默认值单一常量化；M10 控制台连接重试（20ms×100）取代 300ms sleep 竞态；M11 断开的 peer 立即剪除（`select!` 任一条腿结束）；M14 `selected` 按 id 跨 reindex 重映射；M15 dispose 移除 3 个 switch 并 drop 闭包；M16 `pointercancel` 清理取消的拖拽；M18 `fit` 按窄轴；M19 拾取深度优先；M20 link 的 color/kind 进 `Scene::link_style`；loom 卸载时从父 `children` 摘除。M2（0046 措辞）经核对是误报：原文已区分「查询串读取移除」与「host/protocol 仍取 location」。
- r1 的 12 条 LOW（逐条核过）：F11 指针语法收紧（索引 `0|[1-9][0-9]*`、`~` 后必须 0/1、空指针读整值/写拒绝，ADR 0005 记终态并把 `event` 扫成 `slot`）；F14 注释里的退役词（`event`→`slot`、`Outflow.event`→`Outflow.dest`、`accrere`→`accrete`、`dismiss` 已是真实字段）；F15 删死代码（`content::Table`/`Empty`、孤儿 `props.rs`、空 `info` 宏、注释掉的枚举）；F17 宏单测改为真断言（`impl AccreteOps for Frame` 且读 attrs/children），删写仓库文件的副作用与空测试；F18 `delete_class` 去 `unwrap`；F19 WsTransport 记读错并过滤传输帧。F10/F12/F13/F16/F21 已在此前的批次修过；F20 的 `cfg_attr(test, allow)` 头现状已满足。
- A-2 `Transport` 字节级：`emit(bytes)` 取代 typed `Event{name,id,data}`，`Ctx::send` 用页面 codec 编码一次 `Outflow`（`dest` 一个词），删掉三个 impl 的 `name→dest` 翻译与 hook 持有的 codec，实现与 ADR 0040 §1「two methods over raw bytes」/§3「the boot encodes uplink」一致；ADR 0040 的「31 lines」随事实更新。测试：捕获的上行字节按页面 codec 解码回 `Outflow{dest,id,data}`。
- X1（reflux 同批）：`scripts/ui_dist.py --tag v0.3.3` 从 HEAD 出 release 包（wasm 3.25 MB，dev 是 12.7 MB），`tools/vendor.py build --fluxen .. --no-build` 装进 reflux（`versions.json` 的 rev = `c52bfd8`，`git cat-file` 可验证），reflux `tests/test_page.py` 13/13。此前的 `e9515ea-dirty` 是 fluxen 历史里不存在的 rev + dev 产物。
- M6 / M8 的运行时测试：`crates/ui_core/tests/wasm_behavior.rs` 在无头浏览器里挂真实组件（宿主构建编译掉），钉住「未打 tag 的 input 显示并跟随 `source.slot`」与「`sends: 0` 的 loom 渲染 `aria-disabled` 且行点击不落值」；两条都做过 RED 验证（去掉跟进 Effect / 去掉 `locked` 门即失败）。
- M8 的「已用尽」外观：`assets/trait.css` 加 `[aria-disabled] { pointer-events: none; opacity: 0.5 }`——`<input>` 用真实 `disabled`，div 宿主的 picker/颜色只能靠属性，ADR 0032 §7 的「花完的表单看起来就是花完的」由此可见；`locked()` 仍是权威拒绝。随之重出 release（v0.3.4，`4d72f40`）并重新 vendor reflux。
- 零警告：`cargo clippy --workspace --all-targets` 0 warning / 0 error；清掉未用依赖（workspace 的 gloo-net / indexmap / indoc / regex / chrono，content 的 serde_with / chrono，accrete 的 itertools 与 classify 门控的 regex），`[workspace.package]` 只剩无人继承的 rust-version，整段删；gloo-net 留在 transport-ws（`gloo_net` 真用）
- ui_core 的 wasm 组件测试架：`crates/ui_core/tests/wasm_harness.rs`（`wasm-bindgen-test` + `run_in_browser`），一条探针 + 一条 mount 后读回 DOM
- 状态：288 测试、0 警告、fmt clean、`ui-core` 与 `transport-ws` 的 wasm32 编译通过；ui_core 另有 4 条 wasm 测试（2 条探针 + 2 条行为）

## 约定（非代码）

- 组件只加 padding，不加 margin；间距属于容器（父容器的 padding 或 `gap`）。这样嵌套不产生父容器没要过的空隙，线框也只画在 padding 区域内，不会落进 margin 被裁掉。
- 流式行要带 `id`。
- 导航（以及任何同质分组）走数据；`frame` 只是静态骨架。
- 流式值只落在 `data` 表，永不进 `layout` 根树。
- 图的渲染器是场景层，边住在场景里 — ADR 0018 — 2026-10-26。

## 外部集成（2026-10-29）

- [x] `ui-core` / `boot` 拆分 — ADR 0021
- [x] 信封归宿主 — ADR 0021 决策 6
- [x] 线上槽位的词是 `slot` — ADR 0022
- [x] 上行目标叫 `dest` — ADR 0023
- [x] 探针从协议里拿走：`content` 不再导出 `__ping__` / `__pong__` / `is_transport_frame`，`LiveWs` 也不再发探针——存活是宿主的会话（用各自的事件名说），框架只留页面自己声明的死窗与退避；`policy` 的 `heartbeat` 随之删除，`dead` 缺省不设窗 — ADR 0044（修订）— 2026-12-09
- [x] 一个区域一个实例、一条通道：`mount()` 返回该实例的上行句柄（`{ send }`），`window` 上不再有 `fluxen`；印章表搬到 `Ctx`；选项镜像与墨线写在该实例的挂载元素上（`trait.css` 的 `[data-*]`）；`mount` 仍可一页多开、各连自己的后端 — docs/why-not-json-render.md §5 — 2026-12-09
- [x] 传输是一个运行时钩子：`{ emit(bytes), subscribe(push) }`，挂载前读一次（`window.fluxenTransport`，或作为 `mount` 的 `transport` 选项按值传）、只搬字节（codec 仍归 Rust）、形状不对即挂载报错且不静默回退、心跳与重连归钩子（没有 `close`：socket 是钩子的，不是我们的）；默认路径仍是内置的 `LiveWs`，reflux/prism 不装钩子 — ADR 0040，ADR 0045 §2 — 2026-11-25
- [x] `anchor` + `shown`：面板的第五格——跟着槽出现、同时留在触发器旁边的浮层（自动补全）——打开是一次写入，Esc / 点外面 / 按触发器清空槽，落在 input/textarea/select 里的按压不关它，body 隐藏时仍挂着所以列表保住滚动位置 — ADR 0030、docs/forms.md「一个控件，几种行为」— 2026-12-12；浏览器实测（写入即开、body 在触发器下方 0,0、Esc 关闭、按输入框不关），ui-core 88 例

## 触屏交互（0.6.x）— 2026-12-18

- [x] 单一指针手势模型，不做每组件触屏分叉、不设输入后端 trait — ADR 0078；`ui_core::gesture` 放纯 `PressDrag` 识别器（鼠标 5px 阈值；触摸 350ms 内移动 8px 判滚动取消、按住后启动拖动）、落点注册表与浮动幽灵；4 条原生识别器单测
- [x] frame/tree 用指针拖动替换 HTML5 DnD（鼠标与触摸共用，上行负载不变；高亮与落点由 `elementFromPoint` 命中；幽灵副本跟随指针，手指上移 28px；按压期间抑制 `contextmenu`）
- [x] 触屏能力 CSS：`touch-action: manipulation`、`-webkit-tap-highlight-color: transparent`、`@media (pointer: coarse)` 最小点击区域、`.drag-source` 关 callout/选择；`tree` 补进 stage 的 sink 写者白名单
- [x] addon 手势：3dbrowser 单指环绕 + 双指平移/捏合，forcegraph 单指节点/环绕 + 双指平移/捏合，splatviewer 用内置控件；Chromium 159 CDP 触摸仿真实测（frame 与 tree 上行、幽灵出现/移除），`cargo test --workspace` 全绿（ui-core 库 112 例）

## 二进制线上格式（已落地）— 2026-12-19

- [x] 1 — 格式名 `acc`、crate `crates/acc`；已写进 ADR 0080 状态行
- [x] 2 — `accrete_macro` `#[derive(AccWire)]`：与 serde 同出一份声明的 Encode/Decode/Fields/Schema，presence 位图、节点/动作头字节打包、闭合枚举 id；`stage vocab` 从线上根类型（`Accrete`、`Content`、`Outflow`，没有手写类型表）可达性遍历导出词表，`stage decode <file.acc>` 输出 JSON 动作列表
- [x] 3 — `content::codec`：`CodecType::{Json, Acc}`（缺省 `Acc`，帧版本字节 `0x04`），`decode_auto`（`[` JSON / `0x04` acc）；测试在 `crates/acc`、`content/tests/codec.rs`、`stage/tests/wire_codec.rs`（43 个示例帧全部往返到同一 JSON 值，字节规范）
- [x] 3b — acc v2：`SetOp<T>.data` 改为封闭的 `SetData<T>::Node(T) | Rows(Vec<T>)`（外加缺席），用动作头两个备用位选形状（0/1/2）；`Content::Set` 编解码走带类型的节点树而不再用 `Option<Value>`，所以 `set` 帧（包括 reflux 的 `set routes <树>`）不再带 schema 字段名或枚举字符串。`SetData` 进入 `content::wire_vocab()`。版本字节 `0x01` → `0x02`；回归测试 `set_payloads_use_the_typed_node_encoding_not_value_maps`；ADR 0080 中英修订。开放值仍是 `PatchOp.value`、`Outflow.data`、`InfluxTmpl.data`、动态 attrs 包/映射。
- [x] 3c — acc v3 + op 模板（ADR 0037 修订、ADR 0080 改终态）：`Content::Stamp(StampOp{name, data})`——`data` 走 `one_or_many`（一份参数 map → 一条动作，数组 → 一批，splice 进动作列表）；`tmpl` 的 body 带 `action` 时注册进按连接的 op 表（`ui_core::op_tmpl`，校验 = 洞↔params 一对一 + 洞作空串时 body 可解析成动作），带 `type` 仍是节点表；`dispatch_op` 按帧内顺序原地展开，嵌套上限 16，被拒实例 warn 后跳过、其余照常。动作 kind 3 → 4 位（头字节 `head & 0x0f`，标志 `head >> 4`）；版本字节 `0x02` → `0x03`。devtools golden/wasm 重建；测试：`an_op_template_expands_a_batch_of_actions_in_place`、`an_op_template_registration_is_checked_and_refusals_do_not_enter_the_table`、`a_stamp_action_carries_its_parameters_one_or_many_and_roundtrips`；ADR 0037/0080 双语、llms.txt 对、external-integration 对已同步。
- [x] 3d — acc v4 + struct array（`acc::Records`；ADR 0080 改终态）：`stamp` 的参数 map 编成一个 struct array——字段名一次（`keys`），然后每行一个值列表（行式、每格带 tag），取代每行重复字段名与 map 头的形态；行与行字段不一致在编码（`stamp_records`）和入站校验（reflux）都拒收；JSON 形态仍是一个或一组 map。版本 `0x03` → `0x04`；devtools golden/wasm 重建（`acc_decoder.wasm` 141 325 B）；测试 `records_write_the_field_names_once_and_rows_as_value_lists`、`wire_codec.rs` 里 stamp 批的字段名出现一次 + 参差批拒收；ADR 0080 双语、PLAN 双语、版本字节文档同步。
- [x] 4 — `ui_core` / `transport-ws` / `ui_leptos` / `stage`：codec 枚举与帧类型跟随（acc → Binary 帧）；JSON 路径不动
- [x] 5 — 模块 payload 边界：`assets/modules/{g2chart,diagram,editor,splatviewer}/acc.js`（通用值层解码器 + 编辑器编码器；替换 `cbor.js` 副本，Dockerfile 拷贝已改）；forcegraph 与 3dbrowser 的 Rust wasm 按 `crates/acc` 重编（3dbrowser 的 `ciborium` 只留在 worker → 主线程的 `Model` 传输）
- [x] 6 — content/ui_core/forcegraph 已去掉 `ciborium`（3dbrowser worker 边界如上）；CBOR 陈述已清扫 external-integration、data-areas、why-not-json-render、README、llms.txt / llms.zh-CN.md、Dockerfile
- [x] 7 — 与 JSON 的 e2e 对照：walkthrough 与 addon 模块渲染——2026-12-19 在 Chromium 159 / `stage serve` :3002 实测（镜像改为逐 peer 编码：`/channel` 缺省 `acc` 二进制，`?codec=json` 文本，未知 codec 400；裸探针缺省看到 opcode 2、字节 `01…`，json 为 opcode 1 文本）。八个示例在各自新页面先发 `00.main` 再发示例（00.main、00.radar、08.diagram、08.g2chart.series、18.editor、21.forcegraph.addon、13.canvas.3dbrowser、16.canvas.splat），acc 与 JSON 的 DOM、canvas 数量/尺寸、addon 与失败标记全部一致；splat 只差瞬时加载浮层文案 `Processing splats...`。`walkthrough.py --auto` 画出 forcegraph（canvas `data-fg="nodes=29 links=37 …"`）、四个 g2chart canvas、splat three.js canvas、3dbrowser 模型 canvas、Monaco 编辑器（3 canvas + textarea）、两张表与全部段落，控制台无错误；页面消息输入框回车后以 acc 二进制上行到达 stage console：`Outflow {dest: message, id: test, data:{message: "acc uplink probe"}}`。`cargo test -p stage --bin stage mirror` 3 过。43 帧语料实测帧大小：JSON 52 910 B → acc 28 187 B（JSON 的 53.3%；CBOR 为 41 361 B）；布局型帧 0.2–0.4（00.main 1 239 B），payload 重型 0.83–0.92（00.radar 8 099 B）
- [x] 8 — Chrome DevTools 扩展 `extensions/devtools/`（MV3）：MAIN world 的 `hook.js` 在 document_start 包住 `window.WebSocket` 与帧形状的 `window.fetch`（静态/HTTP GET+POST 帧）（文本/二进制/Blob，2 MiB 封顶），隔离世界的 `bridge.js` 转发，service worker 为每个 tab 留最后 400 帧供面板打开时回放，`panel.js` 画可过滤帧列表 + JSON 树 + 原始十六进制（主题跟随 DevTools 的 `chrome.devtools.panels.themeName`），解码走 `decoder/`——工作区的 `acc`/`content`/`accrete` crate 编成 `acc_decoder.wasm`（141 325 B，手写 `alloc`/`release`/`decode`/`decode_value` ABI，无 wasm-bindgen，CSP 加 `wasm-unsafe-eval`）。没有魔数也没有词表文件：二进制首字节必须是 acc 版本 `0x04`，AUTO 先试动作列表再试 Outflow 根。验证：`node extensions/devtools/test/decoder.test.mjs`（下行/上行/值层 golden + 错误路径）通过；wasm 解全部 43 个示例帧与 `stage tojson` 相等（43/43）；Chromium 159 无头 + `--load-extension`：页面 hook 生效（`__fluxenAccHook`），抓到 `open` + 1 239 B 二进制下行 + 页面输入框回车后的 43 B `Outflow → message` 上行；面板页在 CSP 下加载 wasm 成功（decoder ready (wasm)），渲染 `2 action(s): create, set` 与 JSON 树。扩展文档见 `extensions/devtools/README.md`。跟随重定向时记录最终 URL（例如 reflux `/_reflux/frame/...` 302 → `/cache/<hash>.acc`），详情显示 `entry` 与 `redirected: true`。
- [x] 9 — addon 边界传普通 JS 值（ADR 0081，修改 ADR 0059）：宿主对 `mount` 初始数据与每行 `apply` delta 用 JSON 文本把 `Value` 转成 JS 值一次，`host.send(event, value)` 转回；四个 JS 模块删掉各自的 `acc.js` 解码副本，两个 Rust wasm 模块（3dbrowser、forcegraph）改收 `JsValue` 并用 `serde_json` 解析（glue 用 wasm-bindgen 0.2.129 重新生成）；`ui_core` 与模块 crate 去掉 `acc`，Dockerfile 不再拷贝 `acc.js`。验证：`cargo test --workspace` 全绿、trunk build 成功、浏览器逐例 e2e 的 DOM 对照在 main/radar/diagram/g2chart.series/editor/forcegraph/3dbrowser/splat 上不变，边界探针 addon 收到的 `{hello:"world",n:5,arr:[1,2]}` 是对象，其 `host.send("probe", {got:data, kind:"object"})` 以 `Outflow {dest: addonProbe, id: addon-2, data:{got:…, kind:"object"}}` 到达 stage console。

## Frame 挂载闪烁令牌 — 2026-12-19

- [x] `trait.css` 的 frame 数据区域（`.is-fade-in-and-out`）不再写死 `0.6s ease`：动画改读语义令牌 `--frame-fade-duration: 600ms` 与 `--frame-fade-easing: ease`（基础段 motion 块现四个叶子：主题 13、排版 7、装饰 7、动效 4；基础 31 / 派生 17），用 `animation-timing-function` 取代无效的 `transition-timing-function`，`prefers-reduced-motion: reduce` 设 `animation: none`；`tokens.rs` 数 31/17，`motion_traits.rs` 钉住新令牌与绑定；ADR 0027 / 0070 / 0076 / 0069 与 why-not-tailwind 双语更新；闪动颜色随后改为按 `--bg` 亮度算中性灰（不带强调色色偏）

## 已修 — 这条路付过的代价

- [x] 定时器和上传异步回调可能在页面释放后触发：loom 的 debounce/throttle 定时器丢弃了 `TimeoutHandle`，只靠已释放的 `RwSignal` 检查 generation；text 的 tail 空闲定时器形状相同；upload 的 progress/done 回调也读 reactive 的 generation 信号。2026-12-24 修：字段在替换/提交/重置/卸载时保存并清除超时句柄，text 的 tail 定时器改为可取消句柄 + 原子 generation，upload 的批次标识改为 `AtomicU64`，宿主 hook 的迟到回调在触碰任何 reactive 信号前就返回。Chromium 实测：打字后立刻离开页面 0 条 console error（原 2 条）；流式 tail 文本在 1 s 空闲窗口前卸载 0 条（原 2 条）；未完成上传随页面卸载中止 0 条（原 4 条）；`cargo test -p ui-core` 通过。
- [x] 浮动面板会画在其它组件下面、点不到：`.tiles > *` 带 `translate: 0 0`（祖先的 transform / isolation / opacity 也造同样的陷阱），行因此成为 stacking context 与 `position: fixed` 的包含块，内联 `z-index: 100` 出不了这个上下文，浮层还会被列表滚动容器裁掉。修前实测：放在聊天行里的 modal 矩形是 `[11, 11, 963, 657]` 而不是视口 `[0, 0, 1000, 657]`，`elementFromPoint(中心)` 命中的是 `"OTHER COMPONENT"` 而不是 modal。2026-12-18 修：所有浮动面板格改走浏览器 top layer（Popover API，`popover="manual"` + `showPopover`/`hidePopover`，由同一份槽/本地开关驱动）：`viewport` 根与 drawer 视口是 popover；`anchor` 的 body 是 popover 并用 CSS anchor positioning 贴在触发器上（每实例唯一 `anchor-name`、`data-dir` 选 `position-area` 对应 D/U/R/L、`min-width: anchor-size(width)`），UA 的 popover 默认外观在 trait.css 的 `reset` 层归零，组件类照常上色。Chromium 159 / :3102 实测：tile 行里的 modal 矩形 `[0, 0, 1000, 657]`、`:popover-open` 为真、中心 `elementFromPoint` 落在 modal 内；行内 anchor 浮层在触发器下方 `[13, 218.6, 974, 66]`，后面有行重叠时中心仍命中 `SUGGESTION B`，Esc 关闭、写槽重开；`00.main` 角浮层向上右对齐命中 `drawn borders`；`17.login` 回车开 modal、点遮罩关；行内 drawer 铺满视口、Esc 关；`cargo clippy --workspace --all-targets` 无新增警告，`cargo test --workspace` 全绿（含 ui-core 108 例）。未修（同一陷阱，仅记录）：颜色面板仍在行内用 `fixed`/`absolute`，留待后续同样改 top layer。给 AI 的组件说明新增仓库根 `llms.txt`。
- [x] 折叠 picker 的菜单与遮罩被下一行盖住（下游报在 v0.5.6，v0.6.1 仍存在）：菜单用 `position: absolute; z-index: 30`、遮罩用 `position: fixed; inset: 0; z-index: 20`，都是 `.tiles-row`（常驻 `translate: 0 0`，形成 stacking context 和 fixed 包含块）里的普通子节点，于是下一行盖住菜单、遮罩只盖住这一行。2026-12-18 修：改用与 panel 相同的 top layer 方案——折叠菜单外层是 `popover="manual"` 并锚定到本 picker（每实例唯一 `anchor-name`、`position-area: bottom span-right`、`min-width: anchor-size(width)`、4px 间距），遮罩也是 top-layer popover（先 show 遮罩再 show 菜单）；`top_layer` 共用函数从 panel.rs 提出，两组件共用同一份 show/hide。Chromium 159 实测（三行 tiles、第一行折叠 picker）：菜单矩形 `[250, 266, 750, 130]` 位于触发器 `[250, 232, 750, 30]` 下方，`:popover-open` 为真，与 2–3 行重叠时菜单中心 `elementFromPoint` 落在 `.picker-menu` 内，遮罩矩形 `[0, 0, 1000, 657]` 等于视口且点外部可关，点选项选到 `beta` 并关闭，第二个 picker 在各自触发器下方打开，Esc 可关；`cargo test --workspace` 全绿（ui-core 库 112 例）。
- [x] picker 的行从来没到过：`row_views` 读的是 `source`（picker 的**值**通道）而不是 `options`，于是 `options: {slot: rows}` 加上 append 进列表的行什么都不画，值槽还被当成装行的槽来读 — 2026-12-12 修（`ba2be7e`）；验证：探针 append 两行即画两个选项，组合式自动补全示例也能看到行
- [x] 聊天流的 tile 撑不满列：`tiles` 是 `dir-col wrap`，换行后的**行**按内容算宽，`ac-start` 让它不吃剩余宽度，于是 `as-stretch` 的 tile 撑的是那一行——730px 的列里挂出一张 98px 的图卡（两份都没写错，叠起来是错的）— 2026-11-26 修：聊天流的 `tiles` 改 `ac-stretch`（`00.main` / `01.chat_layout` / `01.default_layout`），实测图卡 120→710px、画布 98→688px，两个序列的柱并排出现（ADR 0024 补记）
- [x] 图表模块四件事一起坏：内置图例一直画着（`legend: true` 从未显式关过）、切回平面直角坐标不重绘（`options()` 是 patch，删掉 `coordinate` 节点等于没改）、两个序列都画成柱时叠成一根（分组与堆叠是层的 `transform`，每序列一个 child 里没有那个通道）、折线只有直段 — 2026-11-26 修（ADR 0053）；实测：坐标三轮切换三个不同画面且第三轮与初始逐像素相同，分组/堆叠画布哈希互异且切回一致，平滑与折角同像素数不同几何，`legend:false` 的 A/B 让画布顶部那块墨整块消失（9 行起密集色块 → 16 行起一条 6px 竖线）
- [x] 镜像构建死在 truck 场景那步，`curl: (23)`：`crates/ui_leptos/assets/` 自 `c57e5b8` 起整棵被 gitignore，干净检出里没有 `splatviewer/` 目录，`curl -o` 写不进去（同类坑 3dbrowser 那步已修过、这步漏了）；顺带补 `assets/modules/splatviewer/index.js` 的拷贝，原先镜像里只有场景、`/assets/splatviewer/index.js` 是 404 — 2026-11-26 修；实测：`git archive HEAD` 出的干净树 + 改好的 Dockerfile，`docker build` 全程通过（`cargo build -p stage` 48s、`trunk build` 出 dist），镜像 `0cbc86d`；CI 上 27 次全红（`0b5caae` 之后）应随之转绿
- [x] 颜色面板的三条腿一起坏：悬浮打开时 Esc 无效（keydown 挂在面板自己身上，而悬浮不聚焦），点外部关不掉（遮罩的 click 冒泡到方片的开关，关掉后立刻被重新钉上），`H` 拖到末端跳回起点（`rem_euclid(360)` 把 `360` 折成 `0`，值经 loom 回来又折一次）— 2026-11-26 修；实测无焦点 Esc 关、点外部关、点面板内部不关，`H` 停在 `360`，`gate_settings` 13/13（ADR 0052 §3/§6/§7）
- [x] trunk 0.22 拒绝 copy-dir 的绝对 href，`x start` 在装配阶段就死 — 2026-10-23 修
- [x] 文本节点第二次 `.class()` 抹掉第一次；markdown 正文没有排版规则 — 2026-10-12 修
- [x] 镜像构建的 glTF 拉取死在 `curl: (23)`：被 gitignore 的目录在 CI 里不存在 — 2026-10-12 修
- [x] rack 的自动跟随只在列表写入时触发，内部变长的一行永远不跟 — 2026-10-12 修
- [x] 模块 update 通道是死的：G2 v5 没有 `chart.update()` — 2026-10-02 修
- [x] 写一行会重建那一行并重挂所有模块宿主 — 对流式值 2026-10-02 已修
- [x] 发出的事件不带节点 id：wrapper 的 `id` 一直是空的 — 2026-10-02 修
- [x] Enter 什么也不做：console 把 CBOR 上行丢了 — 2026-09-30 修
- [x] 输入框回车即清空（dioxus 移植遗留）— 2026-09
- [x] 槽的键永远不离开表：一次会话的导航次数就是条目数 — 2026-12-08 加 `drop`（ADR 0058），SDK 翻页时丢弃它那一版创建的列表槽；三张表如今各有自己的生产者（`list` 行槽、`data` 绑定/区域/`set` 槽、`vals` 的 `scope: local` 名字）

## custom.css 退场，默认样式并入 trait.css，新增 overlay.css — 2026-12-23

- [x] 删除 `assets/custom.css`（及其符号链接）：默认样式只剩 `trait.css` 一张表。`custom` 层与 `@import url("custom.css") layer(custom)` 一并去掉——层序为 `semantic, reset, components, utilities`；页面自己的样式表在 `trait.css` 之后加载、写进同一层（同层后出现者胜）。
- [x] 有用的规则并入 `trait.css`：颜色面板的滑块条（`.color-row`、`--bar` 渐变）进 `@layer components`；`.hide { display: none }` 进 `@layer utilities`；示例/页面类（`--body`、`--header`、`--leftside`、`--cart`、`stage-fill`、`stage-graph`、`stage-corner`、`stage-stream`、`addon-*`、`walkthrough-*`、`--rail` 及其媒体查询）进文件末尾的 `@layer utilities` 页面类块。作为过时/未用删掉：`#main`（不是 fluxen 的元素）、`--tooltip`（无引用）、`.markdown img { max-width: var(--img-max-width) }`（变量从未定义）。
- [x] 新增 `assets/overlay.css`（`crates/ui_leptos/index.html` 在 `trait.css` 之后链接它，`crates/ui_leptos/assets/` 下有符号链接）：逐节镜像 `trait.css` 的空骨架，是本仓自己用来集中调整、再并回 `trait.css` 的覆盖层；`scripts/ui_dist.py` 以它替换 `custom.css` 进发布包（`CSS = ("assets/trait.css", "assets/overlay.css")`），README 文件清单与 Trunk.toml 代理同步。
- [x] 测试/文档：`crates/ui_core/tests/tokens.rs` 去掉 `custom.css` 那张表的检查，框架表的颜色字面量检查包一层 `without_the_bars`（滑块条是声明的例外）；`color.rs`、`panel.rs`、`g2chart/index.js`、`walkthrough.py`、`00.main.yaml` 的注释与文档（why-not-tailwind、why-not-json-render、emergent-ui、ADR 0038、ADR 0071——双语）改指 `trait.css`；`cargo test --workspace` 通过。

## socket 归宿主：文档同步 — 2026-12-23

- [x] 自 v0.7.13 起 fluxen 不带 socket（ADR 0040/0044 于 2026-12-22 修订）：`transport` 钩子必填（或 `window.fluxenTransport`），`mount` 只收 `codec`/`config`/`hooks`（`upload`/`slots`/`dests`/`create`）/`transport`，`fluxen-host.js` 的 `mountFluxen` 掌管 `host`/`path`/`query`/`policy`、上传适配器与会话钩子（`open`/`close`/`handshake`/`ping`）。
- [x] 双语同步：`README` 的「在页面里挂载」与「宿主接管那些口子」；`docs/external-integration`（复用/自备、§3.1/§3.2 传输、transport 一节、上传、§4 boot、三行走法表、页面脚本契约、两块区域）；`docs/why-not-json-render` §5 与嵌入代价；ADR 0021（背景/决策 3/归属表）、ADR 0040（状态、§3/§3.1/§4/§5）、ADR 0044（状态、§2/§3/§5）、ADR 0045（状态、§2 选项分层、§5）、ADR 0047（状态、决定代码块、实现形状、规则 1）；`scripts/ui_dist.py` 文档串与 `README` 发布段改为：自带 `index.html` 需要在模块加载前装上宿主 transport。
- [x] 后来修掉了入口文档：`crates/ui_leptos/index.html` 现在在 `<head>` 里用内联脚本给 `window.fluxenTransport` 装了一条最小 WebSocket transport（带重连），wasm 模块加载前就装好，于是发布页的 `<div id="fluxen">` 默认挂载又能跑，不再以 `fluxen: no transport` 失败。

## 日期时间选择器 — 2026-12-23

- [x] `accrete`：`PickerStated::DateTime { lang, range, precision }`（`type: datetime`），配 `DateTimeLang`（缺省 `zh` / `en`）与 `DateTimePrecision`（`date` / `hour` / `minute` / `second`，缺省 `second`）、`has_time()`、`PickerKind::is_datetime()`。
- [x] `ui_core`：新增 `widgets/datetime.rs`，由 `picker_` 分派；严格 RFC 3339 解析器（完整日期 `YYYY-MM-DD` 或带 `Z`/`±HH:MM` 的完整时间戳，小数丢弃，校验日历）、纯 Rust 公历算术、zh/en 文字表、值形状（点：RFC 3339 字符串；区间：`[start, end]` 数组）、精度截断、保留偏移；`loom::field_default` 保留区间数组默认值；日历面板含内联 SVG chevron 年月头部（年双箭头、月单箭头）、已选/今天日期+星期一行、星期行、六周网格，精度细于日时点日期弹出时分秒可滚动单选滚轮时间二级面板，区间两块并排面板，top-layer 弹层锚定触发器，Esc/遮罩关闭，`Emit::IMMEDIATE` 写入。
- [x] CSS：`assets/trait.css` 里 `.picker.datetime` / `.dt-*`（只用令牌，无颜色字面量）；示例 `examples/yaml/29.datetime.yaml` 覆盖 zh 日期、en 分钟、zh 秒与 zh 分钟区间。
- [x] 验证：`cargo test --workspace` 全绿（含 4 个 datetime 解析/日历测试）；开发构建真浏览器探针（4 个 picker 都渲染、中英文头部与星期、点日期即关、分钟点击弹 2 个滚轮并选中 15:45、Esc 关闭、区间选 10:00 并保留终点 18:30、控制台零错误）。
- [x] 文档：ADR 0085（中英双语）、`docs/forms{,.zh-CN}.md`、`llms.txt` / `llms.zh-CN.md` 的 picker kind 表与段落。

## g2chart 序列图增量更新 — 2026-12-23

- [x] `assets/modules/g2chart/index.js`：`apply` 之前只往 `state.data` 追加，而 `state.data` 只存在于 `layers` 模式；带颜色字段的单 mark 图会归一化成 `series` 模式，数据挂在每个 item 的 `child.data` 上，所以增量全落在一个没人读的字段上，折线图永远不会增长。新增 `appendDelta`：`layers` 追加到 `state.data`，series 按 child 的颜色字段对行分组（出现新值就新建 series item），单序列整体追加，多序列固定子节点按字段/名字匹配。
- [x] `examples/yaml/00.radar.yaml`：部门名对齐 walkthrough 的 `DEPTS`（`R&D`、`Marketing`、`Operations`），15 天的尾部增量才会延长原有三条序列，而不是多出三条新序列。
- [x] Chromium 实测：walkthrough 更新步骤之后折线图三个序列各 30 行（初始 15 行 + 增量 15 行）；单独追加一条 delta 画布摘要发生变化，模块零 JS 错误。

## 日期时间选择器：SVG 箭头、区间高亮与边界 — 2026-12-23

- [x] 头部箭头改为内联 SVG chevron：`.dt-nav` 里是 `svg.dt-icon > path`，`stroke: currentColor`、圆头圆角，同一约 120° 顶点夹角（外侧一对是年的双箭头、内侧一对是月的单箭头；右侧用 `scaleX(-1)` 镜像），不再用文字符号也不再用 `clip-path` 形状。
- [x] 区间模式按侧铺选中区间底色（`in-range` 类）：左面板从选中起点到当月月末（不超过选中的终点），右面板从当月月初（不早于选中的起点）到选中终点；同月时两块面板同时高亮同一段区间，而 `.selected` 仍只出现在各自那一侧的端点（左起右止）。
- [x] 区间边界禁用会越界的格子（`disabled` + `--muted-fg` 灰色、opacity 0.55）：左面板禁用晚于选中终点的日期，右面板禁用早于选中起点的日期；点禁用格不改变选择。顺带把整个 datetime CSS 里未定义的 `--muted` 改为 `--muted-fg`。
- [x] Chromium 实测（29.datetime）：12 月两块面板在区间模式下都高亮 23–24，选中填充左 23 右 24；左禁用 25–31、右禁用 1–22，计算色为 muted，点 25 后选择不变；所有 `.dt-nav` 文本为空，每块面板都是干净的单 chevron 图标；控制台零错误。
- [x] 长英文月份标题适配：`.dt-head` 改为 `20px 20px minmax(0, 1fr) 20px 20px`、`gap: 0`（箭头更近），`.dt-title` 为 `0.85em` 并加 `min-width: 0` + ellipsis，长月份/年份不能撑宽 224px 侧栏或把箭头推出去。Chromium 探针在 en 分钟 picker 翻到 November 2018：head 224/224、side 224、四个 nav 都在面板内、标题完整可见、无横向溢出、控制台零错误。

## text 流式尾标 — 2026-12-23

- [x] `accrete::TextAttr` 新增可选 `tail`（预设字符串，未知值回退 block）；`ui_core::widgets::text_` 把图形画成文本节点（`format: plain`）或最后 markdown 块（默认 markdown）的 `::after`，以 `now.len() > prev.len() && now.starts_with(prev)` 判定增长，置 `is-live`、重置 1 秒空闲定时器（代际计数忽略旧超时），并交替 `beat-a` / `beat-b`：两份相同关键帧名（`tail-blink-a/b`、`tail-spin-a/b`、`tail-run-a/b`），让每次增长从原周期第一帧重新开始而不是保持同一相位。ADR 0086（中英双语）、`llms.txt` / `llms.zh-CN.md`。
- [x] CSS：`.text.tail-block` / `.tail-gear` / `.tail-runner` 伪元素图形（闪烁走 background-color、齿轮旋转、火柴人精灵 mask）；`is-live` 过渡图形 opacity（180 ms），beat 类选择交替动画名；`prefers-reduced-motion` 停动效。walkthrough 的 `text_node(slot, tail)` 在七个段落上分配 `block`、`gear`、`runner`。
- [x] 文本默认 markdown（ADR 0088）：`text_` 默认按 GitHub 风格 markdown 渲染，只有 `attrs.format: plain` 输出纯文本（显式 `md` 仍是别名）；现有示例不再逐个声明 plain，直接继承默认 markdown。walkthrough 段落加入 `**粗体**`、`*斜体*`、`` `code` `` 与三项目列表。
- [x] Chromium 实测：默认文本渲染出 `<strong>/<em>/<code>`，`format: plain` 保留字面标记；尾标增长在 `beat-b`→`beat-a` 与 `tail-blink-b`→`tail-blink-a` 间切换，闲置 1.25 秒去掉 `is-live`/动画且 opacity 0，之后追加恢复显示；三种预设均清晰渲染（截图核对）；walkthrough 渲染出 2 个 `<strong>`、4 个 `<em>`、15 个 `<code>`、三项列表与七个尾标（`block`/`gear`/`runner`）；控制台零错误。
- [x] 日期时间代码不依赖时钟/日期库：`widgets/datetime.rs` 保留纯公历算术辅助函数，当前时间读 `js_sys::Date`。移除了 `accrete` 里未使用的 `schemars` `chrono04` feature，`Cargo.lock` 中的 `chrono` 随之消失（因为没有用到日期库，未添加 `jiff` 依赖）。

## 走查打字节奏 — 2026-12-23

- [x] 所有文字段落都按单词逐帧输出（`split_by_words`），每个单词的默认间隔：`--auto` 0.01 s、交互 0.015 s；末尾图段落缩短到 850 字符。`--auto` 现在可带可选秒数（`--auto` = 每步停 1 秒，`--auto 3` = 每步停 3 秒；stdin EOF 切到 1 秒）。验证 `python3 examples/walkthrough.py --auto --port ...` 以 exit 0 结束。

## 3dbrowser：OffscreenCanvas 渲染 worker — 2026-12-23

- [x] `assets/modules/3dbrowser/index.js` 只留主线程壳（canvas + 指针/滚轮事件 + 加载遮罩）；`render-worker.js` 掌管 OffscreenCanvas WebGL2 上下文、16ms 渲染循环、fetch、GLB/JPEG 解码与 GPU 上传；卸载时 terminate worker 即取消路径。
- [x] Rust `mount` 接收 `OffscreenCanvas`；`load_model(ctx, id, url, bytes)` 在 worker 内解码并落地。删掉 `decode_model`/`land_model`、42–151 MB 的 CBOR/bincode worker→主线程模型传输、`decode-worker.js` 以及 `ciborium`/`bincode` 依赖；Dockerfile/README 的拷贝清单改为 `render-worker.js`；wasm-bindgen 仍为 0.2.129。
- [x] Chromium/SwiftShader 实测（13.canvas.3dbrowser）：改前加载鞋子在主线程出现约 1770 ms long task 与 2420 ms 最大卡顿间隔；改后加载期间主线程最长 long task 仅 76 ms（初始布局 gap 251 ms），加载遮罩正常隐藏，鞋子与 ToyCar 都正常渲染（截图核对）。

## 统一 3dbrowser 入口 — 2026-12-23

- [x] `/assets/3dbrowser/index.js` 成为网格与高斯泼溅的唯一入口（ADR 0087）：检查 `data.assets` URL，`.ksplat/.splat/.ply/.sog` 动态导入 `../splatviewer/index.js` 后端，其余走新拆出的 `mesh.js` 后端；两者导出同样四个契约函数，种类变化时先 unmount 旧后端再 mount 新后端。Dockerfile/README 的拷贝清单包含 `mesh.js`；`16.canvas.splat.yaml` 与 walkthrough 的网格和 splat 都指向统一 URL。
- [x] 修复 mesh 外壳的 worker 消息：drag/pan/wheel/resize/update 漏了 `ctx`，被 `render-worker.js` 丢弃；OffscreenCanvas worker 下的视角旋转、平移、双指与滚轮缩放现已恢复。
- [x] Chromium 实测：统一 `.glb` addon 上拖拽与滚轮都会改变画布截图哈希；`.ksplat` 载荷挂载 splat 后端（three.js canvas + GS3D 进度条；无效极小文件只触发解码错误）；入口零控制台错误。

## 输入框 children 改为带洞模板 — 2026-12-23

- [x] 修订 ADR 0082（中英双语）：`Input.children` 是字段的盒内布局模板；模板里嵌套的已有 `{type: input}` 节点就是洞，真实可编辑控件填在洞里（位置占位符：自己的 `source`/`tag`/`kind`/`multiline`/`emit`/`placeholder` 忽略；可选 `attrs.class` 叠到控件根元素——输入框/多行文本框，数字字段是 stepper 外壳）。不新增节点类型、字段或线形状；无洞帧保持旧的 children-在输入框前布局且字节不变；多于一个洞记错误日志并且不画字段。模板是静态布局（不要把洞放进会替换 children 的 source 绑定 frame）。
- [x] `ui_core::widgets::input`：递归穿过模板容器查找洞，替换为运行时 text 标记；控件只渲染一次（藏在隐藏 host span 里），挂载后移进标记位置（监听、node ref、响应式都保留）；`.input-box .input-inner` CSS 匹配任意深度，嵌套模板 frame 生效；洞的 class 挂到控件根元素。新增 `examples/yaml/30.input-template.yaml`（放大镜 + 洞 + 发送按钮）；`28.input-tags.yaml` 注释说明旧末尾布局。
- [x] Chromium 实测：图标/输入框/按钮在同一个边框盒内，输入框位于两者之间（`input.input-inner text-sm`），可输入且焦点正常；数字字段整个 `.stepper` 移进洞里并带上洞 class `text-sm`；两个洞的模板什么都不画；旧 28 示例仍是 chips 在输入框前；控制台零错误。
- [x] 文档：ADR 0082 中英、ADR 0077 备注、`docs/data-areas{,.zh-CN}.md`、`docs/forms{,.zh-CN}.md`、`llms.txt` / `llms.zh-CN.md`、`crates/accrete` 的 `Input.children` 注释、示例注释。

## class 三段区域：组件词、trait、语义 token — 2026-12-24

计划：ADR 0093（中英双语）。**done 2026-12-24。**

- [x] `class.rs`：`component_class(component, own, traits, external)`、`root_class(component, own, traits)`、`inner_class(own, traits, external)`；输出 `[--<wire 名>--] <组件词> _ <trait> __ <外部类>`，`_` 与 `__` 总在；`common_internal` 改名 `common_traits`（推入 traits 数组）；单元测试 `marker_own_state_separator_traits_external`、`col_follows_the_component_metadata_and_horizontal_override`。
- [x] 调用点分成组件词与 trait：tiles（`d1`/`d2` 取代 `cols`，按模式发 `flex` 或 `grid`，方向在 `d1` 是 flex trait `col`/`rev`、在 `d2` 是 `dir-*` token）、picker（`menu`/`pill`/`slider`/`interval`/`switch`/`color`/`datetime`、`folded`/`multiple`，`is-pill`→`pill`、`is-checkbox`→`checkbox`、`is-slider`→`slider`）、text（`markdown`、`tail-*`、`is-live`→`live`，动态 `live beat-a|beat-b` 移到 `_` 左侧）、input（host `checkbox`/`boxed`/`multiline`，控件组件词 `input`、trait `is-shadow flex`，`stepper`/`input-box`/`input-inner` 走 `inner_class`）、frame/area（组件词 `frame <id> open|popup|layer|panel`；trait `grid|flex col drop drag-source drop-armed drop-over is-fade-in-and-out`）、loom（`case` 名词 + `flex`）、tree/entry/upload/image/svg/path/addon/button/link；`rough.rs` 改判 `checkbox` token。
- [x] 拆表：`assets/trait.css` 只留 trait（选择器不含组件词；1933 行），新增 `assets/component.css`（1471 行，`@layer components/utilities/reset`）放组件结构与皮肤，选择器改名（`.tiles.d2`、`.picker.pill`、`.picker.slider`、`.rough-host.checkbox`、`.text.live`）；混合选择器（`.link`/`.button`/`.is-hover-*`、触摸目标表、皮肤 `is-shadow`/`relative`、`.tone-clear.text`）拆成 core 里的 trait 版与 widget 里的组件版；`.tiles` 块删掉已失效的 `dir-*` 规则。接线：符号链接 `crates/ui_leptos/assets/component.css`、`index.html`（core → widget → overlay）、`Trunk.toml` 代理、`.gitignore`、`scripts/ui_dist.py` 的 `CSS` 元组、README 中英七件清单、`overlay.css` 镜像说明。
- [x] 测试：`tests/tokens.rs` 对 `component.css` 做同样的字面量检查；`motion_traits.rs` / `hover_traits.rs` 跨两张表查，`type_variants.rs` 从 `component.css` 读 `.text` 块。`cargo test --workspace` 全绿（各 crate 0 failed）。
- [x] 文档：`llms.txt` / `llms.zh-CN.md` 三段规则与两表归属；`docs/why-not-tailwind{,.zh-CN}.md` 两表措辞、`.tiles` 不再是 trait；ADR 0091 修订指针；ADR 0035 `.cols`→`.d2`；ADR 0086 `is-live`→`live`；ADR 0093 状态 Accepted 并附实测串。
- [x] Chromium 实测（stage :3102，trunk release dist）：`--frame-- frame root _ flex col __ box gap-md`、`--text-- text t1 markdown tail-block _ col __`、`--tiles-- tiles d1 _ flex col wrap __ gap`、`--tiles-- tiles d2 dir-col _ grid wrap __`、`--picker-- picker menu|pill|slider|interval|switch|datetime _ … __`、`--input-- input rough-host checkbox|multiline|boxed _`；`d2` 计算样式 `display: grid`、`grid-template-columns: 120px`、行 `subgrid`，`d1` 为 `display: flex; flex-direction: column`。`FAILED: none`。

## 二维 tiles 的表格规则线与垂直对齐 — 2026-12-24

计划：ADR 0094（中英双语）。**done 2026-12-24。**

- [x] `crates/accrete/src/lib.rs`：`TilesAttr.rules: Option<Vec<Rule>>`（闭集 `outer-horizontal` / `outer-vertical` / `inner-horizontal` / `inner-vertical`，追加在 `header` 之后）；`Field.valign: Option<Align>`（追加在 `selectors` 之后）；文档注释；`crates/content/src/lib.rs` `PROTOCOL_VERSION` 11 → 12；重建 `extensions/devtools/acc_decoder.wasm`（`build.sh` 与 `decoder.test.mjs` 通过）。
- [x] `crates/ui_core/src/components/tiles.rs`：规则词按声明顺序发在 tiles 根上（`rules-outer-horizontal` …）；`cell_view` 发 `align-*` / `valign-*` token，去掉内联 `justify-self`；`head_view` 把表头层包进 `.tiles-hlayer.group` / `.tiles-hlayer.leaf`（span 仍放在 group 单元格上），表头叶子单元格带字段的 align/valign token。
- [x] `assets/component.css`：单元格始终填满轨道（纵向 flex，`justify-content` 承担 valign，`text-align` 承担 align）；entry 轴规则是行/entry 盒上的边框（跨过字段间隙连续）；字段轴规则是落在 `--tile-gap` 正中的 `::before` 伪元素（实测 10 px 列间隙，线在间隙中心）；外框是容器边框；表头强界线 `0.1em --fg` 跟随 entry 轴内侧规则，`wrap-reverse`/反向 dir 时层的 `order` 翻转且强线换边到朝表体的一侧；没有规则就不画线。
- [x] `examples/yaml/06.table.yaml` 加 `rules: [inner-horizontal]`；新增 `examples/yaml/31.table-rules.yaml`（col + row、四条规则全开、align/valign）。
- [x] 测试：`accrete/tests/tiles.rs::the_four_rule_words_combine_freely`（各子集往返、缺省不上线、未定义词被拒）；`accrete/tests/fields.rs` 往返 `valign`；`cargo test --workspace` 全绿（55 个 test result 块，0 失败）。
- [x] 文档：ADR 0094 中英双语含实测读数；`llms.txt` / `llms.zh-CN.md` 的 tiles YAML、二维段落、rules 条目与 class token 列表；`docs/data-areas{,.zh-CN}.md` 的轨道/对齐说明。
- [x] Chromium 探针（stage :3113，trunk release dist）：`t1` col 全规则：容器 431.2×227、四边 1 px、表头叶子线 2 px `--fg`、第 2 行 `border-top` 1 px、单元格宽 120/120/169.2 px = 轨道（`align: end` 不再缩盒）、valign start/center 内容顶 67/101、竖线伪元素 1 px 在 10 px 间隙中 `left: -5.5px`；`t2` row 全规则：表头 `border-right` 2 px、第 2 entry `border-left` 1 px、字段界线是第二格 `border-top` 1 px（y 293）；`t3` 两层表头：group 层 `border-bottom` 1 px / 叶子层 2 px；`w1`/`w2` wrap-reverse：表头在下/右，叶子层贴表体，强线在上/左；`w3`–`w5` 单个规则子集只画各自的线；`t4` 无规则：边框全 0、无伪元素；反向 dir 表头在远端，强线朝表体。控制台零错误；`FAILED: none`。

## 两张表按归属命名：trait.css / component.css — 2026-12-24

计划：ADR 0095（中英双语）。**done 2026-12-24。**

- [x] `assets/core.css` → `assets/trait.css`，`assets/widget.css` → `assets/component.css`（`git mv`）；符号链接 `crates/ui_leptos/assets/{trait,component}.css`、`.gitignore` 白名单、`index.html`（trait → component → overlay）、`Trunk.toml` 代理、`scripts/ui_dist.py` 文档串与 `CSS` 元组、`crates/stage/src/ui.rs` 路径检查。
- [x] 全仓已跟踪引用（文档/ADR/PLAN/README/llms/overlay 注释/源码注释/测试字面量，60 个文件）扫到新名；测试常量 `CORE`/`WIDGET` → `TRAIT`/`COMPONENT`。
- [x] 文档：ADR 0095 中英双语（命名理由、否决 `base.css` / `components.css`）、PLAN 双语。
- [x] 验证：`cargo test --workspace` 全绿（55 个 test result 块，0 失败）；`trunk build --release` 在 dist 里发出 `assets/trait.css` + `assets/component.css`；devtools 不受影响（无 wire 变化）。下游 reflux 与 company-skills 同轮更新。


## 一维 tiles 卡片墙（`min_column`）— 2026-12-24

计划：ADR 0096（中英双语）。**done 2026-12-24。**

- [x] `crates/accrete/src/lib.rs`：`TilesAttr.min_column: Option<String>` 追加在 `rules` 之后；`crates/content/src/lib.rs` `PROTOCOL_VERSION` 12 → 13；重建 `extensions/devtools/acc_decoder.wasm`（`extensions/devtools/build.sh` 与 `node extensions/devtools/test/decoder.test.mjs` 通过）。
- [x] `crates/ui_core/src/components/tiles.rs`：`fields` 缺席且 `min_column` 非空时进入墙模式——自己的词 `wall`，独立 trait `grid`（不发 flex/dir/wrap），内联 `--tile-min-column`；绕过 stage 的直接帧里 `fields` 胜出并记警告，坏的 `dir`/`wrap` 忽略并记警告。
- [x] `assets/component.css`：`.tiles.d1.wall:not(.rot)` 使用 `repeat(auto-fill, minmax(min(var(--tile-min-column, 100%), 100%), 1fr))`；`.rot`（window 大小为 1）保持单格堆叠。
- [x] `crates/stage/src/proto.rs`：`min_column_conflict` 拒绝空的 `min_column`、非空 `fields`、`dir != row`、`wrap != wrap`；单测覆盖合法与冲突形状以及嵌套子节点。
- [x] `examples/yaml/32.tiles-wall.yaml`；`crates/accrete/tests/tiles.rs` 的往返与缺省不上线测试；文档 ADR 0096 中英、`llms.txt`/`llms.zh-CN.md`、`docs/data-areas{,.zh-CN}.md`。
- [x] 验证：`cargo test --workspace` 全绿；Chromium 探针（stage :3133，trunk release dist）得到 `--tiles-- tiles d1 wall _ grid __ gap-xl`、内联 `--tile-min-column: 14rem;`，1100px 框 → 三列各 346.66px（A–C 第一行、D/E 第二行、末格留空），180px 框 → 单轨 160px 无横向溢出，`window: {size: 1}` 保持 `rot` 堆叠。
- [x] `trait.css` 的 `gap` 重新成为容器 trait：flex `.gap` 为 1em，grid `.gap` 为更紧的 0.5em；`gap-*` 步长在两种容器上仍固定不变。浏览器实测：flex `.gap` 20px，`tiles.d1.wall` `.gap` 10px。`llms.txt` / `llms.zh-CN.md` 与 `why-not-tailwind` 已更新；`utilities.rs` 钉住两种容器。

## frame head/body 与 picker 弹层的两轴相对位置 — 2026-12-24

计划：ADR 0097（中英双语）。**accepted，已实现。**

- [x] `crates/accrete/src/lib.rs`：用两轴 `Spot` 取代 `Direction`（`h: left|center|right`、`v: top|center|bottom`）；`FrameAttr.direction: Option<Spot>`；新增 `FrameAttr.head_pos: Option<Spot>`；新增 `PickerAttr.direction: Option<Spot>`；更新注释与 schema。
- [x] `crates/ui_core/src/components/area.rs` + `classify.rs`：把 `Spot` 映射到 `data-pos`/CSS position-area；`place: anchor` 的 body 支持角位，`viewport` 抽屉做贴边校验，`head_pos` 做 inline 边框摆放；`picker.rs`：折叠菜单读 `PickerAttr.direction`（默认左下；向上为 `{h: left, v: top}`），触发箭头翻转。
- [x] `crates/content/src/lib.rs` `PROTOCOL_VERSION` 13 → 14；重建 `extensions/devtools/acc_decoder.wasm`；迁移示例（`12.placeholder.yaml`、`24.compose.yaml`、`28.input-tags.yaml`）并新增 `examples/yaml/33.popup-menu.yaml`。
- [x] 文档：ADR 0097 中英、`docs/frame{,.zh-CN}.md`、`docs/forms{,.zh-CN}.md`、`llms.txt` / `llms.zh-CN.md`，以及 `docs/loom.md` 在 §11 复合输入框案例**之前**新增经典案例。
- [x] 测试/探针：accrete 两轴往返与缺省不上线；UI class/data-pos 测试；Chromium 探针验证 picker 向上弹、frame anchor 角位、inline `head_pos`；然后下游 reflux schema/SDK 与 reSKILL composer 状态迁移。

## 待办 — 模板响应式 trait 与按 URL 加载预定义模板 — 2026-12-24

- [x] 输入框模板的横向/纵向自适应做成 fluxen 的 trait：横向空间够时字段与操作按钮同一行，不够时模板内容在上、按钮组在下。规则放进 fluxen（trait，很多模板都能用），不要每个应用各写一份。操作节点成组与 inline-size 断点契约由 trait 承担。分类见 ADR 0098；普通单层 frame 没有额外 wrapper 时做不了真正的容器查询换轴，所以优先用已有的外层布局盒（如输入框的字段盒），否则保持 wrap 行为。**落地为 ADR 0101：** 输入模板根写 `stack`，操作组写 `stack-actions`；`.input-box:has(> .stack)` 是名为 `input-box` 的 inline-size 容器；`@container input-box (max-width: 24rem)` 让内容堆在操作组上方；规则在 `component.css`，无线上变更。示例 30 和 reSKILL 的 composer 已使用；Chromium 探针在 520px/220px 验证了横排/纵排与操作组右对齐。
- [x] 按 URL 加载预定义模板：页面可以从 URL 加载模板定义，并在首帧前注册。`mount` 接收 `templates` 选项（一个 URL 或列表），在消费页面帧之前注册进 `Ctx`；CSS 仍留在样式表。**落地为 ADR 0102：** `mountFluxen` 接收一个 URL 或 URL 列表，在创建会话前抓取 JSON 定义（`{name, params?, data}`、数组或 `{templates: [...]}`）并交给裸 `mount`；`Boot::resolve` 校验节点模板（坏树 = 挂载错误），`Ctx::register_template` 由 `tmpl` 与预加载共用，`boot` 在 `Ctx::new` 之后、帧消费者之前注册。浏览器探针在 `transport.subscribe` 里同步推帧：URL 定义的 `stamp` 渲染成功，第二个 URL 覆盖第一个，缺失 URL 以 HTTP 404 拒绝挂载。

## 溢出轴与 tiles 模型 — 2026-12-24

计划：ADR 0098（中英双语）。**accepted —— 分类已记，tiles 线上重构由 ADR 0099 实现。**

- [x] 记录溢出分类标准（几何溢出：交叉轴换行 / 主轴扩展 / 换轴旋转；视口/滑动；容量窗口；推进；自动处理；状态显示）以及 frame/tiles 边界。
- [x] 记录当前 `tiles` 模型与重构方向；具体线上字段、命名、迁移与协议升级留给后续 ADR。

## tiles 线上轴：overflow / header side / follow — 2026-12-24

计划：ADR 0099（中英双语）。**已实现。**

- [x] `crates/accrete`：`Wrap`/`TilesAttr.wrap` 改为 `Overflow {wrap, wrap-reverse, grow, stack}` 与 `TilesAttr.overflow`（缺席 = `grow`）；新增 `Header.side: start|end`（`HeaderSide`）与 `TilesAttr.follow: Option<bool>`；注释同步。
- [x] `crates/ui_core/src/components/tiles.rs`：d1/d2 默认值与 overflow 归一；class 词 `stack`、`head-end`、`wall`；显式 `follow`（默认 true，仅无 `window` 时生效）；`grow`/`stack` 不发 wrap trait；d2 默认不再发旧 `wrap` trait。
- [x] `assets/component.css`：d2 表头侧规则从 `wrap-reverse` 改到 `head-end`；`.tiles.d1.stack` 加 `container-type: inline-size` + `@container (max-width: 24rem)` 全宽换行堆叠。
- [x] `crates/stage/src/proto.rs`：`tiles_conflict` 分派表：退役 `attrs.wrap`；d2 只许 `grow`；`stack` 需 row/row-reverse；`min_column` 需 `overflow: wrap` + d1 + row/缺席 `dir`；`rules` 需 fields；`follow` 与 `window` 同现拒绝；原有 header/window/step 检查保留。单测覆盖该表。
- [x] `crates/content` 协议 14 → 15；重建 `extensions/devtools/acc_decoder.wasm`，`decoder.test.mjs` 通过。
- [x] 示例与文档迁移：`22.directions.yaml`（`overflow: grow` / `overflow: wrap-reverse`）、`32.tiles-wall.yaml`（`overflow: wrap` + `min_column`）、`docs/data-areas{,.zh-CN}.md`、`llms.txt` / `llms.zh-CN.md`、`docs/interaction-patterns{,.zh-CN}.md`、ADR 0098 状态 accepted + ADR 0099 中英。
- [x] `cargo test --workspace` 全绿（所有 test result 块通过，无失败）。浏览器探针：600px 宽 stack tiles 三项同一行（y 相同），200px 堆叠（y 不同）；`header.side: end` 表头 `order: 1` 位于各行下方；300px 聊天 tiles 类名不含 `wrap`（`tiles d1 _ flex col __`）。

## tiles 窗口指示器 — 2026-12-24

计划：ADR 0100（中英双语）。**已实现。**

- [x] `crates/accrete`：`TilesAttr.indicator: Option<Indicator>`（`top` / `bottom` / `left` / `right`，渲染器默认 bottom；缺席不上线）；导出 `Indicator`。
- [x] `crates/ui_core/src/components/tiles.rs`：带窗口的 `tiles` 构建响应式 `.tiles-indicator` 细长条（每个条目/位置一条，高亮窗口起点）；无窗口不画，绕过 stage 的直接帧写 indicator 警告；无点击/不写槽。
- [x] `assets/component.css`：`.tiles { position: relative }`；`.tiles-indicator` 按 `data-side` 定位（top/bottom 水平居中，left/right 垂直排列），`pointer-events: none`，空时隐藏；细长条用 flex 比例分长度（`flex:1 1 0`，上限 `--tiles-indicator-length`），激活全不透明/其余 `--tiles-indicator-dim`；`.tiles` 默认：inset 0.5em、gap 0.25em、length 2em、width 0.1875em、color `--primary`、offset 0.5em。
- [x] `crates/stage/src/proto.rs`：分派表拒绝无 `window` 的 `indicator` 和未知词；带窗口的合法 `indicator` 通过。单测已加。
- [x] `crates/content` 协议 15 → 16；重建 DevTools 解码 wasm（`decoder.test.mjs` 通过）；`cargo test --workspace` 全绿。
- [x] 文档/示例：ADR 0100 双语；ADR 0099 修订（indicator 行、协议 16）；`docs/data-areas{,.zh-CN}.md`、`llms.txt`/`llms.zh-CN.md`、`15.tabs.yaml` 注释。
- [x] 浏览器探针：默认 4 条指示器在 `bottom`（20px 根字号下每条 40×3.75、gap 5、inset 10、active 3、透明度 0.5/1）；`left` 竖向条 3.75×31.25；30 条在 40px 上限下等比例缩到 5.83px；在 tiles 根上覆盖 `--tiles-indicator-{length,width,gap,color,inset,dim}` 得到 50×6/gap10/inset20/红/dim0.25；无窗口 tiles 没有 `.tiles-indicator`；定时轮播 active 从 2 移到 3；`pointer-events: none`。

## 生成的 glyph 节点与统一的尾标词表 — 2026-12-25

计划：ADR 0104（中英双语）、ADR 0086 修订。**已实现。**

- [x] `crates/accrete/src/lib.rs`：`Glyph` / `GlyphAttr` 与闭集枚举 `GlyphShape {ring, gear, block}`、`GlyphForm {circle, square}`、`GlyphTooth {square, pointed}`、`GlyphEffect {breathe, blink, spin}`；`GlyphAttr` 字段 `class`、`selector`、`shape`、`size`、`stroke`、`fill`、`gradient`、`form`、`teeth`、`tooth`、`spores`、`spokes`、`effect`；`Accrete::glyph` 追加在最后（id 只追加）；`TextAttr.live: bool` 仅报告流式活跃态；`content::PROTOCOL_VERSION` 17 → 18。
- [x] `crates/ui_core/src/components/glyph.rs`：现场生成内联 SVG（ring/block 用 circle/rect；gear 外轮廓支持方齿/尖齿，填充时用 evenodd 挖孢子/辐条孔，描边时分别画外轮廓、孢子圆与辐条线）；`GearKey → Arc<GearGeom>` 存在 `OnceLock<Mutex<HashMap<…>>>` 缓存；渐变 `<linearGradient>` id 每实例独立、不缓存；`size` 只走 CSS。
- [x] `assets/component.css`：`.glyph` 盒 + `glyph-breathe`（1.6s ease-in-out opacity/scale）、`glyph-blink`（1s steps）、`glyph-spin`（1.4s linear），reduced motion 停动效；文字尾标预设改为 `block`（闪烁）、`gear`（转动）、`ring`（呼吸）；移除 `runner` 与 `tail-run-*`；尾标活跃态改为任意文本变化触发。
- [x] 测试：`crates/accrete/tests/glyph.rs`（往返、闭集词、live 布尔）；glyph 几何缓存测试；`motion_traits.rs` 钉住 glyph 选择器/关键帧；`examples/yaml/36.glyph.yaml`；DevTools 解码 wasm 重建且 `decoder.test.mjs` 通过；`cargo test --workspace` 全绿。
- [x] 文档：ADR 0104 双语；ADR 0086 双语（任意变化活跃、`live` 布尔、圆环）；ADR 0093 双语词表；`llms.txt` / `llms.zh-CN.md` 文本/glyph/类区域。
- [x] Chromium 探针（reflux 渲染页）：7 个 glyph，`size: 3rem` → 60×60px，ring/gear/block 动画分别为 `glyph-breathe`/`glyph-spin`/`glyph-blink`，两个渐变 glyph 得到不同的 `fx-glyph-1`/`fx-glyph-2`，齿轮 path/circle 都存在，控制台零错误。reSKILL 探针头部：`ring/breathe` 与 `gear/spin` glyph 类，`live` 控制动画（`glyph-breathe` 1.6s / `glyph-spin` 1.4s），卡片宽度贴合文字（90.3px / 168.3px）且无箭头；停止后 `live=false`、`animationName=none`、opacity 1 且图标仍可见；`errors=[]`。

## 小尺寸 glyph 调整 — 2026-12-25

- [x] 重新调整 1em 指示器的默认 glyph：描边 2.4 → 1.6；齿轮缺省 8 个深而窄的齿（`ROOT_R` 6.9、`OUTER_R` 10.1；方齿根/顶 0.26/0.20 pitch，尖齿 0.26/0.07）；孢子缺省 5 → 0（Rust logo 式孢子环传 `spores: 5`；孢子环 4.1、半径 1.4）；辐条切口 0.10 → 0.08。`36.glyph.yaml` 保留显式大尺寸变体。
- [x] 文档同步：accrete 字段注释（stroke 1.6、teeth 8、spores 0）、ADR 0104 双语、`llms.txt` / `llms.zh-CN.md`；reflux schema 描述同步（无 wire 变化）。
- [x] 验证：`cargo test --workspace` 全绿（57 个测试块），clippy 干净，trunk release 构建；Chromium stage 探针 11/16/32/64px：默认齿轮一条 path（31 个 `L` 段 = 8 齿）、`stroke-width=1.6`、0 个孢子圆；尖齿变体和圆环正常渲染；控制台零错误。reSKILL 头部 glyph 12.875px；`tools/gate_thinking.py` 13/13。

## loom 默认不增长 — 2026-12-25

计划：ADR 0105（英 + 中）。**已实现；无 wire/schema 变化。**

- [x] 保留 loom 的 `div` wrapper（CSS 标记 `--loom-- case`、DOM 分组/调试把手、rough 层）；ADR 0105 记录了否决移除/合并的权衡：性能没有明显收益，反而损失 CSS 与调试，还撞类语法/多子节点/id 语义。
- [x] `assets/component.css`：`:where(.case) { flex: 0 0 auto; }`，loom 作为父级 flex 子项按内容定宽；其它 `.flex` 容器仍是 `1 0 auto`。
- [x] `assets/trait.css`：在 `nogrow` 之后加 `&.grow, & > ._grow { flex-grow: 1; }` 作为显式开关；内层子元素增长不会向上传递（ADR 0105 §3）。
- [x] `crates/ui_core/tests/loom_layout.rs` 钉住 CSS 规则与顺序；`llms.txt` / `llms.zh-CN.md`、`docs/loom{,.zh-CN}.md` 说明默认值和 `grow`。
- [x] 需要填充横排的示例加上 `attrs.class: [grow]`（`01.default_layout.yaml` 的 history/echo、`00.main.yaml` 的消息、`24.compose.yaml` 的 compose/内层、`01.text.layout.yaml` 的消息、`01.chat_layout.yaml` 的消息）。
- [x] 下游 reSKILL 的 footer 动作 loom 去掉多余的 `nogrow`（actions frame 保留）；reSKILL 测试/gate 跟进。Chromium 探针：loom 默认 `flex-grow: 0`，加 `grow` 为 1；no-grow loom 内 `flex: 1 0 auto` 子元素宽 40px，没有向上撑开。`gate_thinking.py` 20/20 通过；fluxen `cargo test --workspace` 全绿。

## 数据路径表达式与模板构造 — 2026-12-28

计划：ADR 0106（英 + 中）。**已实现；content 协议 19。**

- [x] `crates/accrete`：新增 `path` 模块（表达式解析/求值 + JSON 模板求值；`$`/`$name`、`.ident` / `.'带引号的键'` / 数字下标、`$$` 转义）；`Accrete::get_at` 与新的 `get_at_value` 走它；`Source.path` 改为 JSON 值；删 `Sink.path`、加 `Sink.merge: bool`；`replace_at` / `append_at` / `with_pointer` 为 `patch` 保留 RFC 6901。
- [x] `crates/ui_core`：`hooks::extract` / `value_of`、`area.rs` / `addon.rs` 的 path 类型；`Ctx::emit` 本地半边——`merge` → `merge_local` 根合并（`null` 删成员），否则 `Outflow` 包装；删掉 `write_local_at` / `write_into` / 本地 `pointer_segments`；`loom.source` 在按 tag 分发之前对槽值求值 `Source.path`（tree 的 check 路径改为 `$.source.default`）。
- [x] `crates/stage`：`remote_merge` 在加载时拒绝只有远端 scope 却带 `merge` 的 sink。`crates/content` PROTOCOL_VERSION 18 → 19；DevTools 解码 wasm 重建，`decoder.test.mjs` 通过。
- [x] 示例（`00.main.yaml` merge + `$.sketch`、`14.local_routing.yaml` `$.data.chan`、`15.tabs.yaml` `$.data.page`、`17.controls.yaml` merge）、文档（`README*`、`llms*`、`docs/loom*`、`docs/external-integration*`、`docs/why-not-json-render*`、ADR 0008/0031/0038/0039 修订）与设计笔记 `docs/data-path.*`。工作区全量测试通过；reflux schema + SDK 重新生成（`sync_schema` / `gen_sdk`），reflux 724 例通过；reSKILL `settings` 改 `merge=True`。

## Tab 留在字段里；picker 键盘行与输入框自动补全 — 2026-12-28

计划：ADR 0107（英 + 中）。**已实现；无 wire/schema 变化（协议 19）。**

- [x] `crates/ui_core/src/widgets/autocomplete.rs`：线程本地 `Autocomplete` 单元（输入框侧 `accept` 回调 + driver 槽），RAII 作用域恢复；`input.rs` 在模板渲染期间安装它并处理 Tab/Shift+Tab/Enter（有行 → 交给 picker driver；无行 → 多行插入 `\t`、单行吞掉；Enter 只在有活动行时接受；接受后与键入时清活动行；`insert_text` 从换行推广而来）。
- [x] `picker.rs`：根可聚焦（`tabindex="0"`、`data-picker`）、`.picker-row` + `data-row-index`、活动行信号加 `.active` 类、Tab/Shift+Tab 移动（循环；折叠首次 Tab 打开）、Enter 打开或选择、行 `mousedown` 阻止失焦；模板 picker 注册 driver 并把行的可见标签经输入框变更路径接受（无 loom 字段）；`next_active` 单测；`assets/component.css` 活动行样式。
- [x] 文档：ADR 0107 英/中；`docs/forms{,.zh-CN}.md` 的 picker 键盘与输入模板候选列表；在 reflux 装入的 bundle 上用 Chromium 验证：Tab 把活动行从 alpha 移到 beta，Enter 填入 `beta`，点击填入 `gamma`，焦点留在输入框，零错误；独立折叠 picker 用 Enter 打开，Tab 移到 `y`，Enter 选择并关闭。reSKILL 扩展 gate 18/18 覆盖 composer 模板 picker。
- [x] 下游：reflux vendor 取到 release `v0.9.1`（`ae7b6e8`，3,797,744 B；wire/schema/编解码不变）。

## 组件层下沉：loom 收缩、picker 行态与圆角、文本截断 — 2026-12-28

- [x] loom/字段尺寸：`:where(.case)` 增加 `min-width: 0`；loom 直接字段子节点（`.case > .input > input/textarea`，排除 checkbox/radio/range/color/file/按钮类 input）加 `flex: 1 1 0; width: 0; min-width: 0`；`.case` 直接 `.button` 加 `flex: 0 0 auto`（ADR 0105 已修订）。窄 grid 单元不再溢出或把图标按钮挤成零宽；reSKILL 删掉 channel-row 的 `.case`/input/button 反制规则。
- [x] picker 行状态与圆角：hover 洗色、`.active` 与行圆角现在都落到 `.picker-row` 包装层（不是内部内容节点）；picker 默认活动样式指向 `.picker-row.active`，默认 hover/selected/行子节点圆角走 `--round`（`.picker-row > *` 与 `.selected` 圆角规则下沉到 `component.css`；ADR 0107 已修订）。产品直接给外层行表面上色，不再用 `:has(.active)` 加内部清零；reSKILL 的建议芯片也不再需要内部 hover 清零。
- [x] 文本截断 trait：`.text.truncate` 在外层文本框和 markdown 行盒（`.text-block`、`.text-block > *`）上同时设置 ellipsis/nowrap/min-width 0/max-width 100%；reSKILL 的频道标题与 rank 评论改用 `classes=[..., "truncate"]`，删掉 `.text-block`/`p` 选择器。`type_variants.rs` 钉住该规则。
- [x] 验证：`cargo test -p ui-core`（单测 + CSS 测试）通过；本地 vendor 重建后 reSKILL `tools/gate_extensions.py` 36/36 通过；`docs/PLAN.zh-CN.md` 同步本条目。


## tiles 自动滚动与带 selector 的 entry — 2026-12-29

计划：ADR 0110（英 + 中）；不改线上/ schema（协议保持 20）。

- [x] `assets/component.css`：`tiles` 按自身流向成为滚动视口（`d1 col`/wall → `overflow-y: auto`，`d1 row` → `overflow-x: auto`，`d2` 跟 `dir-*`，覆盖 wrap/stack），并带 `min-width: 0` / `min-height: 0`；`examples/yaml/43.glyph-gallery.yaml` 去掉 `.scrolly`，只靠 `maximize` + `overflow: wrap` 滚动。
- [x] `ui_core::components::entry`：entry 的 `attrs.selector` 渲染为元素上的 `data-selector`；`frame` 不渲染 selector。Chromium 实测：tiles 墙滚动 `scrollHeight=1212`、`clientHeight=653`、`overflow-y: auto`；`#messages` 的 tiles 行是带 `data-selector` user/assistant 的 entry，没有模板壳。
- [x] 文档：ADR 0110 双语；ADR 0099 修订；`docs/data-areas{,.zh-CN}.md` 与 `llms{,.zh-CN}.md` 同步。


## 预置 glyph 与打字光标 — 2026-12-29

计划：ADR 0109（英 + 中）；content 协议保持 20（这版未发布线形同时承载两处改动）。

- [x] `GlyphAttr` 收窄为 `{class, selector, preset: GlyphPreset, size}`，闭集 51 个预置（`tool … done`，加 icons3 的十个应用任务预置 `retry … export`、icons4 的十个连接/系统预置 `reconnect … pairing`、icons5 的九个商业/编辑预置 `pay … delivery` 和 icons6 的八个部署运维/安全/交互预置 `deploy … maintenance`）；删除 `GlyphShape`/`GlyphForm`/`GlyphTooth`/`GlyphEffect`、几何缓存和渐变 defs id。`ui_core::components::glyph` 用 icons1 为每个预置构造静态内联 SVG 子元素；`component.css` 拥有预置动画和 `--glyph-play-state` 暂停钩子。
- [x] `TextAttr.tail` 变成闭集 `TextTailPreset { dot, bar, sparkle, ring, block, dots }`（icons2）；`ui_core::widgets::text` 在最后一个 markdown 块内 / 纯文本后注入 `.text-tail` 标记，`component.css` 拥有六种光标动效、旧的 `live beat-a|beat-b` 周期重启与 reduced-motion 停止。旧 `::after` mask 与 `gear` 删除。
- [x] 示例 `36.glyph.yaml`（全部 51 预置）、`43.glyph-gallery.yaml`（供筛选的卡片墙画廊）与 `42.typing.yaml`（六个光标）；`crates/accrete/tests/glyph.rs` 钉住两套闭集词表；`motion_traits.rs` 钉住新 CSS；DevTools 解码 wasm 重建（`decoder.test.mjs` 通过）；`cargo test --workspace` 全绿；trunk release 重新构建。
- [x] 文档：ADR 0109 双语（新增）；ADR 0104 标记取代；ADR 0086 标记修订；ADR 0093、`llms.txt` / `llms.zh-CN.md` 同步。

## Tag 组件 — 2026-12-29

方案：ADR 0111（英 + 中）；协议 20 → 21（新增节点类型）。

- [x] `accrete`：`Tag` / `TagAttr`，含 `id`、`attrs: {class, selector, placeholder, leaf_only, clearable}`、`source`、`options`、`sink`；新增 `Accrete::tag` 分支；`crates/accrete/tests/tag.rs` 覆盖线形往返、最小形状、patch 和未知键拒绝。
- [x] `ui_core`：原生 `components/tag.rs` 胶囊、清除按钮、惰性级联菜单；在 `sink` 上发 `["add", []]`、`["add", [ids...]]`、`["delete", [ids...]]`，跟随生产方 `source`/`options` 槽；`assets/component.css` 的 `.tag*` 规则；`stage` writer 表加入 `tag`。
- [x] 文档/示例：独立说明 `docs/tag.md` / `tag.zh-CN.md`；ADR 0111 英/中；`docs/decisions/0017` 的边界条款已经覆盖原生节点；`examples/yaml/44.tag.yaml`；可运行后端 handler `examples/tag_backend.py`；`llms.txt` / `llms.zh-CN.md` 同步；`content::PROTOCOL_VERSION` 20 → 21 且重建 DevTools 解码器。


## 原生 Chart 组件（FoF core）— 已实现 2026-12-29

计划：fluxen ADR 0112（英 + 中）、FoF ADR 0113（核心 / 浏览器绑定拆分）。协议 21 → 22（新增 `Accrete::chart` 节点）。

- [x] FoF：把 `crates/fof`（平台无关核心）与共享浏览器层 `fof-web`（Canvas2D 绘制、文字测量、DPR/resize、指针/键盘/滚轮映射、事件 helper）拆开；以当前 `fof-wasm` Addon 行为作为一致性基线，随后退役/删除 `crates/fof-wasm` 及其 JS/Addon 导出；保持独立 gallery/测试在 core/web 上通过。
- [x] fluxen 依赖：直接依赖 `fof` core，`default-features = false`、features `["acc-carrier"]`（浏览器 bundle 不开启 `json`/`schema`/`png`，除非有具体消费方需要），并依赖 `fof-web`；固定到已发布的 FoF 修订/tag；原生组件不依赖 `fof-wasm`。
- [x] `crates/accrete`：新增封闭 `Chart` / `ChartAttr { class, selector }` 节点，字段 `id`、`attrs`、`data: Source`、`updates: Source`、`sink: Sink`；追加 `Accrete::chart`；没有 `url`/`tag`/不透明 `options`；`Accrete` id 只追加；协议 21 → 22；重建 DevTools 解码器和 schema。
- [x] `crates/ui_core`：原生 `components/chart.rs`，类标记 `--chart--`；响应式 `ReaderState`/`WorkspaceState`；槽 `data`/`updates` 直接转 FoF 类型化状态，不经 JS 桥；调用 `fof::build_scene_with`/workspace reducer；复用共享 Canvas2D 绘制/测量/输入层；ResizeObserver/DPR；fluxen 样式 token → `fof::Style`；主题更新。
- [x] 交互：指针 hover/leave/select/activate/brush/zoom/wheel 和键盘焦点在进程内处理；`ctx.emit(sink, id, payload)` 沿用当前 FoF 事件名和载荷形状；原生图表控件/tooltip/图例描述符可供 fluxen DOM 使用；行 id 选择/悬停/焦点和 `tiles` 共享（ADR 0108）；键盘焦点纳入 fluxen 焦点系统。
- [x] 迁移/一致性：把 FoF 示例（`examples/yaml/34.fof.yaml`）和 `walkthrough.py` 的 FoF 图迁到 `chart`；在 Chromium 中对照 Addon 基线验证画布像素、槽更新/增量、事件、resize、hover/select/brush/zoom/键盘；删除 FoF Addon，不再保留给独立/其他宿主。
- [x] 一致后清理：删除 FoF Addon（`assets/modules/fof/`、`crates/ui_leptos/assets/fof/`、Docker FoF 构建/pin、`.dockerignore` 条目、文档/示例引用），但通用 `Addon` 组件/契约对其他模块保持不变（3dbrowser、splatviewer、forcegraph、editor、diagram）；把 `00.radar.yaml`、`08.chart.yaml`、`08.g2chart*.yaml` 迁到 `chart`，并移除 g2chart wrapper、`g2.min.js` Docker 步骤及 `tokens.rs`/`bind_routing.rs` 中相应引用；同步文档/llms/README；测量最终 core wasm 和部署资源大小。


## frame 边缘调整尺寸与 rank picker 度量 — 已实现 2026-12-29

方案：ADR 0113（英 + 中）；可选 `FrameAttr.resize` 字段（向后兼容，不需要协议版本升级）。

- [x] `accrete`：`FrameResize { edge: top|bottom|left|right（默认 top）, min?, max? }` 与 `ResizeEdge`；`FrameAttr.resize` 可选；`crates/accrete/tests/resize.rs` 覆盖往返、默认值和缺省字段不写出。
- [x] `ui_core::components::frame`：`resize` 时渲染不可见 8px 边缘命中区；指针捕获 + pointermove 本地改 width/height（夹在 min/max，默认最小 24px），拖拽过程不发帧也不通知服务端；pointerdown 阻止冒泡，可拖拽 frame 不会从手柄开始 cargo 拖拽；CSS `.frame-resize-handle` 边缘光标与 `.frame:has(> .frame-resize-handle) { position: relative }`。
- [x] `assets/component.css` 的 rank 区间度量：`--notch-size: 13px`、`--notch-value: 8px`；`.notch` 13px 盒/字号；`b` 为 8px 粗体、`var(--bg)` 墨色并带 `var(--tint)` 1px/2px 光晕。`crates/ui_core/tests/frame_resize.rs` 钉住两套 CSS 契约。
- [x] 浏览器 e2e（stage 3116 + headless Chromium）：拖拽上沿向上 80px 后 frame 高度 200 → 280（内联 `height:280px`，max 夹到 360），无 console 错误；rank notch 计算尺寸 13×13、数值 8px/700、颜色 `--bg`、tint 光晕存在。`cargo check -p ui-core --target wasm32-unknown-unknown` 与 trunk release 构建通过。
- [x] 文档：ADR 0113 双语、`llms{,.zh-CN}.md` 同步 frame `resize` 与 picker notch 度量。reSKILL 可在 vendor 跟上本 ADR 后删除 `.rx-task-rank .notch` 本地覆写，并给对话 frame 加 `resize: {edge: top, min: 120}`。

## 二维表格里的树行下钻 — 2026-12-30

设计：ADR 0114（双语）；纯浏览器状态（不抬协议版本）。

- [x] `ui_core::components::tiles`：带子 entry 的行保留自己的字段并显示 `▸` glyph；子行不再缩进画在表内；点击 glyph 把子 entry 作为同形状的合成 `tiles` 下钻（fields/表头/规则/模板沿用，清空 `source` 和 `id`）。每个 tiles 实例持有下钻栈，浮层填满自己的盒子，所有层级保留挂载（仅顶层可见）；Esc / 返回箭头回退，Esc 按焦点判断属于哪个实例（先关最内层）。
- [x] 打开（200ms）和回退（160ms）的 FLIP 缩放过渡，`prefers-reduced-motion` 下跳过；`component.css` 加 `.tiles-row.has-children`、`.tiles-row-drill`、`.tiles-drill`、层级、返回/标题样式；`examples/yaml/45.tree-drill.yaml`；单测 `children_of_a_row_become_a_standalone_grid_of_the_same_shape`。
- [x] 浏览器 e2e（stage 3116 + headless chromium 9335，`examples/yaml/45.tree-drill.yaml`）：1 个下钻 glyph、外层 2 行；点 glyph → 浮层 1 层 2 个子行、标题 `g1`、外层行 visibility hidden；Esc → 浮层消失、外层 visibility 恢复；console 错误 0。
- [x] ADR 0115 设计记录（容器分类、列表森林、tree 并入 tiles、picker options 走 children+槽、items→roles、chips、有形的 loom）：决定已记；实现已随协议 43 与通道/e2e 落地（树合并、roles/role、picker options、有形 loom 含 `dest.remove`、测试/动态/树 e2e）。各项已全部落地，含 `chips`（协议 44）。


## 待查 — 2026-12-30

- [x] 默认值显示：已在浏览器核对——picker `slot.value.default: a` 显示 Alpha，颜色默认 `0.5 0.1 100` 显示 `oklch(0.50 0.10 100)`，数字默认 3 显示 3；报出的“有默认值却画横线”未能复现。没有声明默认值的控件仍显示 `—`（符合预期）。


## tiles 的树模式 — 计划（待做）

顺序：本项 → roles/role 命名清扫 → 有形的 loom → picker 最后。开始任何 picker 工作之前，重新讨论为什么要有
`options`、以及 picker 和 `tiles` 的区别（记在 ADR 0115 §4；不要提前动 picker）。

- [x] 线上形状：`TilesAttr` 加树模式输入（`tree: bool` 显式开关，以及从 `TreeAttr` 带来的 `indent`、`guides`、`draggable`、`deletable`、`check`、`collapsed`），`Tiles` 加 `sink`；协议 22 → 23，devtools 解码器 wasm 已重建、解码器测试通过；`crates/accrete/tests/tiles.rs::tree_mode_attrs_and_sink_round_trip_on_tiles`。
- [x] 渲染：`tiles_` 中 `attrs.tree` 为真时，用同一个 tiles 节点（同样的 children/source/items、树属性、sink）装配树视图并委托现有 tree 渲染；行仍按 id 路径（`a/b`）成层级，展开/勾选/拖拽/删除行为不变。二维网格的 entry 子级层级仍走 ADR 0114 的 glyph + 下钻。示例 `examples/yaml/46.tree-mode.yaml`；浏览器 e2e（stage 3117 + headless chromium 9336）：容器 `#tree-mode.tree`、4 条树行、缩进层级 0/1/1/0、0 错误。
- [x] `Tree` 节点变体保留一个版本作为弃用别名；reSKILL 的 `/jobs` 与技能树帧已改成 `type: tiles` + `attrs.tree: true`（reflux SDK 按新 tiles 属性/sink 重新生成；reSKILL `test_skill_rbac` + `test_team_board` 通过）。
- [x] 退役 `Tree` 变体与 `TreeAttr`（线上拒绝 `type: tree`；只剩渲染侧的 `TreeView`/`TreeViewAttr`）；协议 23 → 24，解码器 wasm 重建且测试通过；reflux SDK 重新生成并去掉 `h.tree`；示例/文档/llms/测试同步；树模式 e2e 前一步已覆盖。

## 有形的 loom — 计划（待确认）

ADR 0115 决策 1：`loom` 是有形容器（盒），字段不再自己扛边框/stack。
- [x] 线上形状：`LoomAttr` 加 `box: bool`（线上键 `box`，Rust 字段 `boxed`）和 `stack: bool`；不加 `head`/`tail` 节点字段。角色挂在子节点已有的 `role` 上：`tail`（只看直接子级）、`removable`（直接子级或下探一层）。协议 26 → 27，解码器 wasm 已重建、解码测试通过。
- [x] 渲染：`.loom.boxed` 画边框/圆角/内边距，`.loom.stacked` 子项竖向排；直接子级 `role: tail` 加 `.loom-tail`（margin-auto 靠尾），`role: removable` 子级（或分组容器里下探一层找到的）套 `.loom-removable` + 悬停 `×` 按钮壳。不带开关/角色时保持原样。**未接**：`×` 点击行为（还没有 sink/op 决定）。
- [x] CSS：`component.css` 新增 `.loom.boxed` / `.loom.stacked` / `.loom-tail` / `.loom-removable` 规则；不写内联 style；现有输入模板 stack trait 不动。
- [x] 测试/示例/llms/ADR 0115 同步：`crates/accrete/tests/tiles.rs::shaped_loom_box_and_stack_round_trip_off_the_wire_when_absent`、`examples/yaml/47.loom-box.yaml`、llms 双语、ADR 0115。浏览器 e2e（stage 3118 + headless chromium 9337）：picker `children` 画出 2 个 `.picker-row`（`Alpha`/`Beta`）；shaped loom 根 `#shaped-form` 带 `boxed stacked`、1 个 `.loom-tail`、1 个 `.loom-removable > .loom-remove`、0 console 错误。CSS 选择器改成 `.case.boxed`/`.case.stacked`（loom 根的 own class 是 `case`，不是 `loom`）。

## Live picker options — 计划（待做，仅设计）

ADR 0116 记录设计；待定项确定前不要开始改代码。
- [x] 线协议：picker 选项平面 ask 走 `dest.query`/`dest.load`/`dest.pick`（ADR 0117 事件键；载荷 `{path, token}`，query 带 `text`、load 带 `levels`、pick 带 `value`）；`PickerAttr.prefetch: u8` 默认 2（0 = 只在展开时加载）。协议 41 → 42、解码器 wasm 重建、schema 经 serde。
- [x] 下行：列表槽 `fill {slot, path?, data, token?}`——原子替换 `path + "/"` 之下的行，切换前校验前缀/重复，旧 token 拒绝；`append`/`remove`/`move` 加可选 `path` 父地址；整槽 `set`/删除时清掉浏览器 loaded/pending/token。
- [x] 渲染：路径 id 树形行（斜杠路径、caret 展开、子级缩进）；展开或 hover 预填充发 `load`；有 `dest.query` 时显示搜索框，退避 250ms 发 query 并填根；行/胶囊选择发 `pick`，值仍走 `source`/loom；`options` 槽不放占位行。示例 49 已加；渲染单测/e2e 待做。
- [x] 测试/示例/e2e：自动补全 query+pick、一次 ask/fill 取两层懒加载树、旧 token 忽略、路径填充保留兄弟、prefetch 0 只展开加载；YAML 示例、浏览器 e2e、llms、reflux SDK 重生成。示例 50（`50.picker-live-tree.yaml`，prefetch 0 树）；llms 双语写入动态键；浏览器 e2e（stage 3121 + headless Chromium + `/cli?codec=json` 对端）：49 打开显示 Alpha/Beta，输入 `ga` 发 `products.search {path: [], text: "ga", token: "1"}`，旧 token fill 被忽略（仍 Alpha/Beta），匹配 fill 换成 Gamma/Delta，点击行发 `products.pick {path: ["q1"], token: "2", value: "q1"}`；50 显示 Docs/Source，点 docs 箭头发 `branches.load {levels: 1, path: ["docs"], token: "1"}`，路径 fill 增加缩进 12px 的 API/Guide 且 Docs/Source 保留，prefetch 0 只发展开请求。

## ADR 0115 遗留项 — 计划（待做，仅设计）

- [x] 有形的 loom `removable` 的 × 点击：按 `dest.remove` 事件接上（ADR 0117 map）——点击悬停 `×` 发 `Outflow {dest, id: loom id, data: {index}}`；没有 `dest.remove` 时壳存在但不发帧。示例 47 加 `dest.remove`，wire 测试 `shaped_loom_removable_event_rides_dest_remove`，llms 双语同步；浏览器 e2e（stage 3120 + headless Chromium，示例 47）悬停点击 × 发出 `Outflow {dest: "form.remove", id: "shaped-form", data: {"index": 3}}`，0 console errors。
- [x] picker 树形候选行的多级菜单：路径 id 选项行和祖先路径菜单已在 live picker 渲染器落地；浏览器 e2e（示例 50）验证点箭头发带路径的 load ask，路径 fill 后子行缩进 12px 且父/兄弟行保留。
- [x] chips 显示值（ADR 0115 §5）：新增 `chips` 节点（`ChipsAttr {class, role, part}`），`slot.value` 是字符串数组（单字符串内部归一成单元素数组，一条路径），画成 `.chips` 分段按钮组，每项一个 `.chip`；`attrs.part` -1/0/1 选最后/全部/第一项（默认 0），不按 `/` 切分；只显示——没有 dest/状态/悬停。删除/添加壳归有形 loom 暂存区：`role: removable` 通过现有 `dest.remove` `{index}` 得到悬停 ×；新增 `dest.add` 画末尾 `.loom-add` +，发 `Outflow {dest, id, data: {}}`；暂存区外的商品卡片图片没有 ×。协议 43 → 44，解码器 wasm 重建，示例 51，accrete wire 测试（往返、part 校验、闭合 attrs），ui_core 单测，浏览器 e2e：5 组 chips 显示 `[rust,wasm,acc]`/`[acc]`/`[rust]`/`[solo]`/`[rust,wasm]`，暂存区 2 个 removable 壳 + 1 个 add，点 × 发 `staged.remove {index: 0}`，点 + 发 `staged.add {}`；llms/ADR 0115 双语同步。

## Slot/dest map — 当前计划（ADR 0117）

所有节点一种通道形状：`slot` 和 `dest` map；`Source`/`Sink` 的目标键改 `name`；未完成任务在新基础上展开。不留别名，一次破坏式协议升级。
- [x] 阶段 A 基础：accrete 里 `SlotBind`/`DestBind` + `SlotMap`/`DestMap` 类型现在包 acc 保序的动态 `Value::Map`（保留插入顺序；JSON 是 object，wire 走 variant map）；`crates/accrete/tests/channel_maps.rs` 通过。节点迁移仍待做。**已落地：** acc ADR-0021 新增 `acc::Map<T>`（插入保序，声明式 map cell 使用 ADR-0012 key 语法，`AccWire` 字段支持）；fluxen 的 `SlotMap`/`DestMap` 已改为包 `acc::Map<SlotBind>`/`acc::Map<DestBind>`，协议因类型化 map wire cell 抬到 43。
- [x] 阶段 A 节点 1（picker）：Picker 改带 `slot: {value, options}` + `dest` map（动态 variant 的 `SlotMap`/`DestMap`）；渲染器读 `value_source()`/`options_source()`；picker 示例和 accrete/stage 测试更新；协议 29、解码器 wasm 重建；workspace 测试通过。其余节点待迁。
- [x] 阶段 A 节点 2（tag）：Tag 改带 `slot: {value, options}` + `dest: {value}`；渲染器用 `value_source()`/`options_source()`/`value_sink()`；`44.tag.yaml` 和 tag 测试更新；协议 30、解码器 wasm 重建；workspace 测试通过。其余节点待迁。
- [x] 阶段 A 节点 3（tiles）：Tiles 改带 `slot: {value, view}` + `dest: {value}`；删掉 `attrs.view`（没写 `scope` 的 view 保持 local 默认）；tree 模式和 `tiles_query` 读 map；示例/测试更新；协议 31、解码器 wasm 重建；workspace 测试通过。其余节点待迁。
- [x] 阶段 A 节点 4（input/upload）：Input/Upload 改带 `slot: {value, placeholder}`；渲染器读 `value_source()`/`placeholder_source()`；示例/测试更新；协议 32、解码器 wasm 重建；workspace 测试通过。其余节点待迁。
- [x] 阶段 A 节点 5（chart/addon）：Chart/Addon 改带 `slot: {data, updates}` + `dest: {value}`；渲染器读 `data_source()`/`updates_source()`/`value_sink()`；示例/测试更新；协议 33、解码器 wasm 重建；workspace 测试通过。其余节点待迁。
- [x] 阶段 A 节点 6（frame/loom）：Frame/Loom 改带 `slot: {value}` + `dest: {value}`；frame/loom 渲染器和 stage 校验读 map；示例/测试更新；协议 34、解码器 wasm 重建；workspace 测试通过。Frame `open` 的 Bound 迁移随 attrs 阶段。其余简单节点待迁。
- [x] 阶段 A 节点 7（svg/path）：Svg/Path 改带 `slot: {value}`；`use_default` 读 `value_source()`；`07.svg.yaml` 更新；协议 35、解码器 wasm 重建；workspace 测试通过。其余简单节点（text/link/image/button）待迁。
- [x] 阶段 A 节点 8（text/link/image/button）：简单节点改带 `slot: {value}`；渲染 hook 读 `value_source()`；路径/查询测试夹具和全部示例 YAML 的通道键统一为 `name`；协议 36、解码器 wasm 重建；workspace 测试通过。剩余：Frame.open Bound 与 attrs 收尾。
- [x] 阶段 A 节点 9（frame.open）：Frame `open` 拆分——Bound 迁到 `slot.open`，Fixed/Toggle 收进 `attrs.open`；渲染器用 `open_state()`；示例更新；wire vocab 测试更新（Source 不再出现在 wire roots）；协议 37、解码器 wasm 重建；workspace 测试通过。剩余：kind/multiline/emit/accept/multiple 的 attrs 收拢与 picker dest 事件。
- [x] 阶段 A 节点 10（attrs 收拢）：`input` 的 kind/multiline/newline/emit、`upload` 的 accept/multiple、`picker` 的 kind/emit 迁入各自 attrs；渲染器改读方法（`kind()`/`multiline()`/`emission()`/`accept()`/`multiple()`）；stage 校验读 `attrs.kind`；示例与测试更新；协议 38、解码器 wasm 重建并重生成 fixture；workspace 测试通过。剩余：addon `tag`→`element`、picker `dest.query`/`load`/`pick` 事件。
- [x] 阶段 A 节点 11（addon element）：Addon 的 DOM 占位元素 `tag` 改名 `element`；渲染器/示例/测试更新；协议 39、解码器 wasm 重建；workspace 测试通过。剩余：picker `dest.query`/`load`/`pick` 事件。
- [x] 阶段 A 节点 12（tree dest 事件）：树手势改发独立 `dest` 键 `move`/`delete`/`check`，载荷只带参数不再含 `op`；TreeView 改带 `slot`/`dest` map；46 示例与 tree 测试更新；协议 40、解码器 wasm 重建；workspace 测试通过。剩余：picker live options 事件（`dest.query`/`load`/`pick`，需实现 ADR 0116）。
- [x] ADR 0116 阶段 1（线协议 + 应用）：新增 `fill` 动作（按 path 子树替换，带 token 校验），`append`/`remove`/`move` 增加 `path`；ctx 实现 path 寻址与浏览器 ask/loaded 状态（`ctx.asks`/`ctx.loaded`），set/remove 清理状态；schema/content 测试与新增 fill 测试通过；协议 41、解码器 wasm 重建并重生成 fixture。剩余：picker `dest.query`/`load`/`pick` 发射与 `prefetch` UI。
- [x] 阶段 A — 其余节点迁移：全部节点已迁（picker/tag/tiles/input/upload/chart/addon/frame/loom/svg/path/text/link/image/button、frame.open Bound、attrs 收拢、addon element、tree dest 键）；协议 43，解码器 wasm 重建，schema 重生成，workspace 测试通过。
- [x] 阶段 B — 运行时：stage 通道校验和 ui_core 按 map 键读 `slot`/`dest`（`value`、`options`、`placeholder`、`updates`、`view`、`open`）；事件走 `dest` 键（`dest.value`、树 `move/delete/check`、picker `query/load/pick`、loom `remove`）；值数据里没有 `op`；reflux profile/SDK 已重生成。
- [x] 阶段 C — 测试/示例/llms/ADR 0115/0116 双语改写；各类通道族的浏览器 e2e。已完成：llms.txt 与 llms.zh-CN.md 全文改写为 slot/dest map（示例、动作含 fill、frame open/attrs、tiles view/tree dest 键、tag/addon/loom/字段/picker/upload、patterns/pitfalls/chart）；测试夹具改为新 wire 形状；修掉 e2e 暴露的迁移通道读取 bug（`area.rs` 绑定 open 载荷、`addon.rs`/`chart.rs` update 行读 `value_source()`、`hooks.rs` value sink）。浏览器 e2e（stage + headless Chromium）：slot.value 具名写入、picker options 槽、input placeholder 槽、frame slot.open 绑定开/清、tree delete/check 的 `dest` 事件、tiles view 默认（2 行，页码 1/2）、addon data 宿主挂载、原生 chart data（3 个 chart 节点）。
- [x] 阶段 D — 有形的 loom `removable` × 点击变成 `dest` 事件（已完成，`dest.remove`）；picker 动态选项用 `slot.options` + `dest.query`/`load`/`pick` + path/token `fill`（已完成）；picker 树形菜单（已完成，e2e 验证）；chips 显示值（已完成，协议 44，e2e 验证）。

## 有形的 loom 支持 stack trait — 2027-01-01

- [x] ADR 0119 中英；`component.css` 的 stack 选择器在 `.input-box` 之外接受 `.loom`（`input-box` 容器、横纵断点、多行折叠）；`crates/ui_core/tests/loom_layout.rs` 钉住合并选择器。无 wire 变更。

## component.css 层尾 — 2027-01-01

- [x] 末尾 `@layer utilities` 之后追加的 `chips`/`tag`/shaped-loom 规则没入层，按层叠顺序盖过产品样式表（reSKILL composer 的 `.loom.rx-composer-field` 圆角/内边距/边框被 `.loom.boxed` 覆盖）。把这段拖尾包回 `@layer components { ... }`；reSKILL 的 round token 圆角和毛玻璃盒覆盖恢复生效。

## 跟随尾部在新挂载时从尾部开始 — 2027-01-01

- [x] `tiles.rs` 的尾部跟随对新挂载视口初始化为 `dataset.atTail = "1"`（不再用 `scrollTop = 0` 测量后标记为离开尾部）；聊天侧栏切换会话后落到底部，已挂载会话里向上滚动仍会停止跟随。无 wire 变更；ADR 0099 中英已修订。
