# 0107 — Tab 留在字段里；picker 行切换与输入框自动补全

状态：**Accepted**（2026-12-28，已实现）。纯客户端行为变化；无 wire / schema 变化（协议 19）。

## 背景

输入框内的候选建议后面缺两块键盘能力：

- `input` 只处理 Enter（loom 的 `enter` 和弦和字段自己的 `newline` 和弦）。Tab 会把 DOM 焦点移出字段。
- 菜单型 `picker` 的行是只有 click 处理器的普通 `div`：不可聚焦、没有活动行、没有键盘选择。折叠 picker 只有点击打开、Escape 关闭。点行还会把焦点从原处移走（textarea 在 `mousedown` 时失焦）。

于是「Tab 不离开聚焦控件」这类行为（输入框上方的候选列表、picker 内的键盘选择）都不存在。

## 决定

1. **Tab 归聚焦的字段控件。** 文本类 input（`input` 的 text/number 或多行 textarea；bool 复选框、slider、colour、datetime、switch 不算）消费 Tab 和 Shift+Tab。没有候选行时，多行字段在光标处插入字面量 tab（走 `setRangeText`，与 `newline` 同一条路径）；单行字段吞掉这个键。两种情况下 Shift+Tab 都吞掉；文本输入框永远不会因 Tab 移动焦点。
2. **菜单 picker 可以键盘导航。** picker 根可聚焦（`tabindex="0"`）、带 `data-picker`，并处理 keydown：
   - Tab / Shift+Tab 在选项行间移动活动行索引（首尾循环；折叠 picker 首次 Tab 打开并落在第一行或最后一行）。
   - Enter 打开关闭的折叠 picker（活动行停在当前选择或第一行）；有活动行时选择它；选择后折叠 picker 关闭。Escape 仍关闭折叠 picker。
   - 活动行在`.picker-row`包装层上加`.active`类（不放在内部内容节点上）；CSS 用 wash 加内嵌 primary 描边标出包装层。行还带`data-row-index`便于查找与样式，行模板因此能直接给外层表面着色。
3. **input 模板里的 picker 就是该输入框的候选列表（自动补全）。** 模板就是 ADR 0082 已有的 `children` 布局模板。输入框渲染模板时装上一个客户端单元；在该作用域里渲染的菜单 picker 注册 driver 并读取单元的 `accept` 回调。这类 picker 没有 loom 字段（`tag` 不打包成员），选中行也不发自己的 `field_changed`，而是接受该行：
   - Tab / Shift+Tab 移动活动行，DOM 焦点始终留在可编辑控件上。
   - 只有存在活动行时 Enter 才接受它（所以普通 Enter 仍提交 loom 或插入换行；接受后以及任何键入都会清掉活动行）。
   - 鼠标点击行同样接受；`mousedown` 调 `preventDefault`，让可编辑控件不失焦。
   - **接受时把行的可见文本**（`.picker-row` 去掉首尾空白后的 textContent）写成输入框的值并替换原值，不走选项 key。它走普通输入变更路径：更新 draft/slot、loom 字段信号，并以 `Emit::IMMEDIATE` 触发 `field_changed`。因此长建议只需短而稳定的 key（如 `s0`），行标签才是完整句子。
4. **接缝在模板内，不是跨节点引用。** 浮在输入框旁边的兄弟面板里的 picker 是普通独立 picker：有自己的键盘导航，但不与输入框的 Enter/Tab 绑定。输入框驱动的候选列表放在 `children` 模板里（调用方可以放一个行包装 picker；CSS 让它占满 `.input-box` flex-wrap 行的整行、出现在字段行上方）。
5. 无 wire、schema、协议变化。渲染器只改行为；同样的节点画法与以前一致。

## 后果

- 文档：`docs/forms.md`（picker 键盘、输入模板 picker / 自动补全）、`docs/loom.md`（Tab 策略与模板候选列表）、`README*` / `llms*` 简短提及。
- 测试：`picker.rs` 的 `next_active` 单测；Chromium 探针驱动真实 `input`（模板 picker）与独立折叠 picker（`Tab` / `Shift+Tab` / `Enter`、焦点留在 textarea、标签填入值、控制台零错误）。
- 暂不做：方向键上下移行（本词表里 Tab 是导航键）、多值自动补全、悬停驱动活动行高亮。
