# 0080 — 二进制线上格式是 schema 驱动的私有编码；文本形态是 JSON

状态：**Accepted**（2026-12-19）。2026-12-19 落地：格式 `acc`，crate `crates/acc`。格式现在是独立项目（`github.com/orbsh/acc`，acc ADR-0001）；fluxen 自 2026-12-21 从该仓库钉 `acc` 和 `acc_derive`（acc v0.6.0，wire `VERSION` 8），仓内 `crates/acc` 副本已删除。

## 背景

现在的线上格式是同一组闭合类型（`Content<T>`，9 个动作 kind；`Accrete`，18 个节点 kind）上挂的两种 serde 编码：文本 JSON，和经 `ciborium` 的 CBOR（bincode 已在 fluxora ADR 001 否决——内部标签枚举需要 `deserialize_any`）。在 43 个示例帧上实测（`stage tojson` → `serde_json` / `ciborium`）：JSON 52 910 B，CBOR 41 361 B，CBOR 省 21.8%，而其中 11 827 B（28.6%）是字段名加它们的 1 字节键头。四个布局型帧里名字占比 41–59%（00.main CBOR 1 941 B，名字+键头 900 B；00.radar 7 834 / 3 226；05.form 591 / 346；06.table 1 726 / 1 016）。

用户裁决：这种协议经年累月使用，传输和存储都受影响，字节值得优化；wire 命名契约（schema、JSON Pointer、llms.txt、示例）可以随之改。词表是闭合的、编译进产物的，这正是 schema 驱动二进制可行之处——20 个闭合枚举、78 个变体（动作 8、`PatchKind` 2、节点 kind 18、`InputKind` 6、`PickerKind` 2、`PickerBare` 2、`PickerStated` 4、`Scope` 3、`PosH` 2、`PosV` 2、`Direction` 4、`PanelPlace` 3、`SubmitMode` 3、`SubmitSet` 2、`Emit` 2、`ResetMode` 3、`Step` 2、`Dir` 4、`Wrap` 3、`Align` 3）；其中 15 个变体数 ≤4，2 位就装下。

postcard 对真实类型做过探针，不改类型模型就用不了：00.main 编码失败 `The length of a sequence must be known`（serde `flatten` / 未知长度 map），四个帧解码全部失败 `This is a feature that PostCard will never implement`（`deserialize_any`；内部标签枚举、`untagged` 枚举、`flatten`、`serde_json::Value` 字段全需要它）。CBOR 的整数键在 CBOR 本身合法（map key 可以是任意 data item），但 serde derive 永远把 struct 字段名写成文本键；要发整数键就得手写编解码，而 CBOR 仍然给每个值包一层 major type 字节。

## 决定

**只留两种编码：文本 = JSON（不变），二进制 = 私有的 schema 驱动编码。CBOR 退役。**

- `CodecType` 保留 `Json` 与二进制格式；JSON 继续是可读/调试形态和外部生产者的兼容形态。默认是二进制。`decode_auto` 仍按帧首字节自适应：`[` 是 JSON 动作数组；二进制以自身的格式/版本字节开头（绝不会是空白或 `[`）。WebSocket 帧类型随编码走，不变（JSON → Text，二进制 → Binary）。
- **静态词表，编译期。** 只给闭合枚举分配 id：节点 kind、动作 kind 和上面列出的每个小枚举（untagged 联合在二进制里给显式 id）。字段名完全没有 id——字段在变体内按 schema 声明顺序位置化。id append-only。导出（`stage vocab`）是从线上根类型（`Accrete`、`Content`、`Outflow`）出发的可达性遍历：每个类型的描述符链向它的嵌套类型（字段与新类型载荷），新节点 kind 或新字段在 derive 产出它的那一刻就在导出里——没有一份会落后的手写类型表。
- **`set` 载荷也是封闭的（v2）。** `SetData<T>` 是 `Node(T) | Rows(Vec<T>)`，缺席是第三种头形状（动作头备用位里 0 无、1 节点、2 行）；`set` 里的节点树因此走带类型的 `Accrete` 编码——类型 id 头、位置字段、presence 位图、`children` 计数——绝不走 `Value` map。v1 把 `SetOp.data` 误写成 `Option<Value>`，导致 reflux 的结构帧（`set routes <树>`）经通用值层把字段名（`children`、`source`、`default`、`scope`、`type`、`id`）和枚举名带进了载荷；v2 修正这条路径。真正是运行时数据的开放值继续用 `Value`：`PatchOp.value`、`Outflow.data`、`InfluxTmpl.data` 以及动态 attrs 包/映射（`FrameAttr.grid`、`style`、`AddonAttrs`、`Addon.options`）。
- **头字节把 kind 与 presence 拼在一起。** 节点头 = 5 位 kind + 3 位 presence bitmap；变体可选字段超过 3 个时，第二个头字节装剩余的位。动作头 = 4 位动作 kind + 4 位可选字段标志（有 `PatchKind` 的地方含它）。单独占一字节时浪费的位花在位图上。
- **必选字段位置化，可选字段走 presence bitmap。** `Accrete` 每个变体的必选字段只有 `type`，它就是 kind id 本身；变体级必选字段只在少数几处（`Addon.url`、`Field.key`、`LinkAttr.href`、`Stamp.{data,name}`、`Window.size`、`Debounce.debounce`、`Throttle.throttle`、`Header.selector`）。可选字段（每变体最多 8 个）在 `ceil(m/8)` 字节位图里占一位；置位字段的值按声明顺序紧随其后，缺省字段取 JSON 省略规则给出的同一默认值。编码器遵循与 JSON 相同的跳过规则，保证一个值只有一种规范字节。
- **声明字段不带类型字节，也不带单独的帧长度。** 类型来自 schema。变长值自带长度或个数前缀（String/Bytes = varint 长度 + 字节；数组 = varint 个数 + 元素），定宽值（bool、枚举 id、f64）不带；整数用无符号 varint，有符号整数用 zigzag varint（−64..63 占 1 字节；长度 127 以内 1 字节），由连续位自定界；嵌套 struct 由它自己的位图和字段顺序定界。从不存在 TLV 那种套在字段外的 `[len][bytes]` 包装：词表闭合，解码器从 schema 知道字段类型，所以线上出现的长度只是值类型自己读出来所需要的（读者不按长度跳过任何东西——它是把值走完）。拒绝 overlong varint。
- **通用值层**（任意 `Value`：动态 `attrs` 包如 CSS grid 键、`patch` 的值、`payload`、chart spec、模块 payload）：1 字节类型标签，沿用 CBOR major type 的思路，然后 varint 长度/个数；map 的键是字符串（长度 + UTF-8）。类型标签：0 null、1 false、2 true、3 int（zigzag varint）、4 uint（varint）、5 f64 LE、6 string、7 bytes（保留）、8 array、9 map（键是长度前缀 UTF-8，不带标签）。这一层就是 JS 模块解码的部分，各模块的 `acc.js` 替换原来的最小 `cbor.js`。
- **同字段的记录列表是 struct array（`Records`，v4）。** 通用值层逐行写一个 map 数组的地方——每行都重复自己的字段名、自己的字段数和每个格子的类型标签——`Records` 把字段名写一次（`keys`），然后每行一个值列表按那个顺序。这是这一层里唯一按形状自适应的叶子：名字是形状，不是数据。它就是 `StampOp.data` 的线上形态（`stamp` 动作的参数 map：一批实例化一张模板，所以它的行是一个参数 struct，点名不同字段的行被拒收）。行保持行式、每格带标签；列式类型化只省每格的标签字节（~7%），代价是行不连续加一个列游标。字段名留在线上而不是由模板的 `params` 隐含：解码无状态（模板表是运行期状态），名字只要约 13 B。
- **为什么用 presence bitmap 而不是逐字段 id 标签（nV）。** 在 43 个示例帧的 443 个节点上实测：平均每节点 2.02 个存在可选字段（直方图 0: 12、1: 98、2: 231、3: 82、4: 16、6: 4）。presence bitmap 总计 443 B；每个存在可选字段一个 id 字节总计 894 B。逐字段标签只在 0–1 个存在可选字段的 110 个节点上胜出，且最多省 1 字节。所以闭合 struct 用位置/偏移形态，id 标签（nV）只留给运行期键的 map。
- **nV 与 nTLV，一次说清。** nV（id + 值，无 T 无 L）只在 schema 固定字段类型、且值能定界时可行——靠类型本身定界（定宽标量、varint 整数），或靠值自带的前缀定界（字符串的长度、数组的个数）；nV 的「无 L」指的是没有帧级的长度，不是没有任何长度前缀。读方面对运行期类型时（开放 map、OKM 的动态段），T + L 必须保留：不知道某类型的读者仍要能跳过它的字节。
- **小型枚举值不做位打包。** 小枚举字段（变体数 ≤4 的都只要 2 位）在 43 个示例帧里总共出现 50 次；打包整个语料最多省 37 B，代价是 bit 游标和难读的 hex。值保持字节对齐，只有每个对象的头字节做打包。
- **通用值层的 per-frame 键串表：记录，不作要求。** 00.radar 实测：动态键出现 399 次、唯一键 29 个；内联名字 2 012 B，每帧一张表（29 个键 228 B）加 1 字节引用约 627 B——该帧省约 1.4 KB。以后可以在值层里加，不碰 schema 驱动的部分。
- **实现形态。** serde 表达不了位置字段和 presence bitmap——卡住 postcard 的那些 serde 特性（内部标签、untagged、flatten、Value）正是一个 serde 编解码器要穿过的路径。所以二进制编解码由 `acc_derive` 生成（`#[derive(AccWire)]`：Encode/Decode/Fields/Schema，和 serde derive 同一份声明）；JSON 继续走 serde。自 2026-12-21 起格式在独立仓库（`github.com/orbsh/acc`，acc ADR-0001）；fluxen 从该仓库钉 `acc` 和 `acc_derive`，`content` 手写它的九个动作；帧头版本字节为 `0x0b`（v11：`stamp` 行以 `TypedRecords` 自带 schema、op 模板注册不校验（ADR 0083）；v10：storage-first 值模型、variant 头带 payload 长度、payload_len 定界无 count 容器、按条 key 的 map、直接 Rust typed 编码器；v8：透明 bytes、保序 map、带外 schema 行；v7：schema 经调用方拥有的 schema 词表引用；v6：schema tag 0 加自己的紧凑语法，通用值 tag 顺移一位；v5：词表键 map tag `TAG_MAP_VOCAB`；v4：`stamp` 的 data 做成 struct array `Records`；v3：`stamp` 动作、kind 扩到 4 位；v2：带类型的 `SetData`；v1 是 `0x01`）；`stage vocab` 导出词表，`stage decode` 把 `.acc` 帧转回 JSON。
- **调试有两个查看器、只有一份解码器。** JSON 继续是可读形态，`decode_auto` 逐帧自适应，所以把 mount 翻成 `codec: 'json'` 是快捷查看器；`stage decode` 把 hex/base64 帧离线转成 JSON 动作数组。浏览器里则是 `extensions/devtools/` 的 Chrome DevTools 面板，它留在 fluxen，因为它解的是 fluxen 的闭合词表（`Vec<Content<Accrete>>`、`Outflow`，acc ADR-0005）：hook 按类型记录文本帧与二进制帧，解码器检查唯一的版本字节（`0x0b`），然后依次尝试下行动作列表根与上行 Outflow 根，用的是同一份 Rust 编解码器编成的 wasm（`acc_decoder.wasm`，`acc` 从其仓库钉版本）。不需要魔数，也不需要词表文件——wasm 本身就是带类型的解码器。acc 自描述层（通用值、`TypedRecords`）的通用解码器在 acc 仓库的 `crates/acc-wasm`。第二份 JS 实现是 ADR 0040 在 boot 上已经否决过的漂移风险。
- **版本。** 帧头携带格式版本字节；词表 id 只追加；旧解码器遇到未知版本大声拒绝（闭合词表纪律，绝不跳过）。加字段会改变变体的位置布局，所以也走版本升级；JSON 仍是兼容形态。v2 改了 `set` 载荷编码（带类型的 `SetData`）；v3 加了 `stamp` 动作、动作 kind 扩到 4 位（3 位 id 0..7 全占满）；v4 把 `stamp` 的参数行写成 struct array（`Records`——字段名一次，行是值列表）；v5 加了词表键 map tag（`TAG_MAP_VOCAB`，acc ADR-0003）；v6 把 schema tag 放到值 tag 空间最前（0）并给它自己的紧凑 schema 语法，通用值 tag 顺移一位（acc ADR-0006）；v7 加了经调用方拥有的 schema 词表的 schema 引用（acc ADR-0007）。旧缓存/set 帧会被新解码器拒绝，必须重新物化。

## 后果

- 落地后在 43 帧语料上实测：JSON 52 910 B、`acc` 28 187 B（JSON 的 53.3%，比退役的 CBOR 41 361 B 再小 31.8%）。布局型帧是 JSON 的 0.2–0.4（00.main 1 239 B，JSON 2 593 / CBOR 1 941）；payload 重的帧接近 JSON（00.radar 8 099 B = JSON 的 0.83，08.diagram 0.92），因为动态浮点是固定 8 字节（常比 JSON 的短小数更长），chart 的键也仍是名字，除非加上键串表。语料以 create/append 为主，没有覆盖 v1 的 `set` 缺口；v2 的回归测试钉住 `set` 的节点/行帧不带任何 schema 字段名。
- 所有二进制说话者一起改：渲染器 wasm、Rust 宿主（stage、prism、reflux），以及模块 payload 边界（g2chart/diagram/editor/splatviewer 用 JS 值层解码器 `acc.js`；forcegraph 与 3dbrowser 是 Rust wasm，走同一个 crate）。3dbrowser 只保留一处 `ciborium`——worker → 主线程传输解好的 `three_d_asset::Model`——那不是宿主线。
- `external-integration`（§2）、`data-areas`、`why-not-json-render`、README 与 `llms.txt` 里关于 CBOR 的陈述随落地同步更新；Dockerfile 拷贝各模块的 `acc.js`。
- 否决：postcard/bincode（serde 模型不兼容，已实测）；CBOR 整数键（serde derive 发不出，且 CBOR 的每值头还在）；全字段 nTLV/nV（位图在本语料实测更省）；缺省字段用 null 占位（每缺一字段 1 字节 vs 1 位）；小型枚举位打包（50 次出现，约 37 B）。
