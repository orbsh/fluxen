# 0116 — 动态 picker 选项：ask、预填充与路径填充

- 状态：已实现（请求按 ADR 0117 的 dest map 形状；测试/e2e 进度见 PLAN）
- 日期：2026-12-30

## 背景

picker 的候选行已经有统一的数据形状（ADR 0115 §4）：`children` 是默认选项行，`options` 列表槽在写入后承载实时行，`roles` 是行模板。生产者可以整表推送，但还有三件事没解决：自动补全要把查询发给服务端，并且让服务端知道选了什么；树形菜单要在展开分支时按需取下一层；服务端响应要能把行写进精确的一棵子树，而不动兄弟节点。

## 决策

1. **选项只有一条数据平面；数据里不放请求占位。** `options` 槽里只放真实选项行。已加载标记、待处理 ask、请求 token 都是浏览器态，绝不变成数据里的行（不放 `{pending: true}` 这类标记）。服务端下发的树用路径 id：行的完整 id 就是路径（`a/b`），列表是森林没有合成根，节点 `a` 的子行就是 id 以 `a/` 开头的行（ADR 0115 §2–§3）。`children` 默认保持静态；槽第一次被写入后让位（一槽一主，ADR 0067）。
2. **选项 ask 是 picker 上独立的上行通道。** picker 为每种 ask 声明一个 `dest` 键（`dest.query` / `dest.load` / `dest.pick`，ADR 0117）；事件是带 picker 可选 `id` 的普通 Outflow，`data` 带 `path`（key 段数组，空 = 根）、`token`（每个 picker 目标客户端单调递增），query 带 `text`，load 带 `levels`，pick 带 `value`。这不是字段值的出口：字段选中的值仍照旧走 `source` 和外层 loom；ask 只驱动候选平面。
3. **三种 reason。** `query` 在可搜索菜单文本变化时发出，退避规则同字段 `emit`（默认 250 ms），回答填根列表。`load` 在未加载分支首次展开时发出；开启预填充时也由 hover/focus 意图触发，回答填该分支路径。`pick` 在做出选择时立刻发出，带上选中的 key（或 key 列表），这样即使 picker 不在一个 `change` 提交的 loom 里，服务端也能知道选中了什么；`source` 的值写入不变。
4. **预填充层级是请求，不是承诺。** `PickerAttr.prefetch: u8`（树形菜单默认 2；`0` 关闭 hover/focus 预填充，只在显式展开时加载）决定 `load` ask 的 `levels`。一次 ask 向服务端要 `path` 以下 N 层，服务端应一次 `fill` 返回，这样鼠标滑到下一层时子节点已经在。服务端可以少返回；没覆盖到的分支展开时再 ask。预填充过的分支 hover 时不再发第二次 ask。
5. **下行数据精确填到指定路径。** 新增列表槽动作 `fill`，参数为 `slot`、可选 `path`（父节点的完整 id 路径；缺省或空 = 根）、`data`（行）、可选 `token`。它原子替换父前缀（`path + "/"`）之下的行：`path` 这一行本身和兄弟节点不动；根填充替换整个根列表。所有来的行 id 必须在该前缀下，重复 id 拒绝；先校验再切换，被拒的 fill 不改树。带 `token` 时，只有匹配该 slot+path 最新待处理 ask 的 token 才生效；过期或乱序的回答忽略。
6. **树的路径寻址对列表槽是通用的。** `fill` 是子树替换；`append`、`remove`、`move` 也接受同样的可选 `path` 父地址（缺省 = 根，保持今天顶层行为），行 id 仍是完整路径键。改变后代路径 id 的移动/改父不在本文范围，属于独立的 move/rename 规则。
7. **请求生命周期。** 每个 `(slot, path)` 目标同时只有一个待处理 ask；新 ask 顶掉旧 token。匹配最新 token 的 fill 清掉 pending 并标记该子树已加载；ask 失败保留原来的行，不造合成行。用 `set` 整槽替换或删除行时，清掉该 slot（或前缀）的浏览器 loaded/pending/token 状态，下次打开重新 ask。
8. **兼容性。** 没有 `ask` 的 picker 维持今天静态行为（`children` 默认 + `options` 槽）；没有 `ask` 时忽略 `prefetch`。ADR 0115 §4 的候选形状继续成立，本文补上动态那一半。

## 影响

- 实现会改线协议（picker 的 `ask`、picker 的 `prefetch`、列表槽的 `fill` 和列表操作的可选 `path`），因此要抬 `content::PROTOCOL_VERSION`，重建解码器 wasm 并同步 schema/SDK。
- 加载由协议驱动而不是数据驱动：`options` 槽里不放占位行、不放请求标记，数据平面保持确定，过期响应靠 token 拒绝。
- 实现时已定：`fill` 是独立动作（不是带路径的 `set`）；分支用路径键行 id（`a/b`）表示有子节点，不另加布尔字段。
