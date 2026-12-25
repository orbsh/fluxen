# 0101 — 输入模板的 `stack` trait：宽时一行，窄时操作组在下

状态：**Accepted**（2026-12-24）。落地 ADR 0098 待办里的输入模板响应式 trait。

## 背景

输入模板（ADR 0082）把盒内内容排成一行：洞/字段加操作按钮。字段盒变窄时这一行会溢出或不可预测地折行；各个应用此前各自写临时修法。ADR 0098 已把这件事归为换轴行为 `stack`，并指出普通单层 frame 不能查询自身：必须使用已有的外层布局盒（输入框的 `.input-box`）作为尺寸容器。

## 决定

1. **两个 trait class，一个契约。**

   - `.stack` 放在输入模板的根 frame（`.input-box` 里面的那块）。
   - `.stack-actions` 放在把操作控件（按钮 / loom 外壳）成组的嵌套 frame 上。模板根预期一个子项是内容（洞或内容组），另一个子项是操作组。

   trait 不自动发现或重排任意兄弟节点：操作节点显式成组，操作组保持一条不换行的横排（`flex-direction: row; flex-wrap: nowrap`）。

2. **字段盒是被测量的容器。** `:where(.input-box):has(> .stack)` 获得 `container-type: inline-size` 和 `container-name: input-box`。没有 `stack` 模板的普通 `.input-box` 不变。模板根默认是横向 flex（`flex: 1 1 auto; flex-direction: row; align-items: flex-end`）；除 `.stack-actions` 外的直接内容子项共享空间（`flex: 1 1 auto; min-width: 0`）；`.stack-actions` 不收缩（`flex: 0 0 auto`），其子控件固定（`> * { flex: 0 0 auto }`）。

3. **断点归 trait 管。** `@container input-box (max-width: 24rem)` 把模板根切成 `flex-direction: column; align-items: stretch`（模板内容在上、操作组在下），操作组改为 `align-self: flex-end`；列方向下直接挂在根上的 `.input-inner` 字段占满宽度并 `flex: 0 0 auto`。`24rem` 与 `tiles` 的 `stack` 断点相同；容器查询条件不能读取自定义属性，所以只在这里写一次并作为契约记录。

4. **多行内容驱动的换轴。** 输入组件在 `<textarea>` 实测高度超过一行时给它标 `data-multiline="true"`（在 `input` 事件和值写入时检查，回到一行后清除）。模板里存在这样的 textarea 时，同一套 `.stack` 规则在任意视口宽度下切到列形：操作组落到内容下方并靠右，不再贴在不断长高的段落右侧。CSS 断点仍然只管宽度；行数是内容，组件用这一个测量属性把它交给布局。

5. **位置与归属。** 规则放在 `component.css` 里紧邻 `.input-box`，因为选择器需要输入框组件的外层盒；但它们仍是一个 trait 契约（页面只在 `attrs.class` 里写 `stack` / `stack-actions`，不需要各写容器查询）。这个 trait 不新增线上字段、不升协议版本；CSS 留在样式表里，符合 ADR 0098 的要求。

6. **示例与第一个消费方。** `examples/yaml/30.input-template.yaml` 使用该 trait；reSKILL 的 composer 把发送/停止操作组放进 `.stack-actions`，外层模板根标 `.stack`。

### 否决的方案

- **在普通 `frame` 上做通用 trait。** 单层 frame 没有外层盒可测量；给每个 frame 加 wrapper 已被 ADR 0098 否决。trait 直接点名它的外层盒（`.input-box`），不假装 frame 能查询自己。
- **按标签/类或 `:last-child` 自动识别操作节点。** 按钮和 loom 是节点，不是独立角色；显式 `.stack-actions` 成组让契约可见，也避免猜哪些子项是操作。
- **为宽度断点单独加 JS resize observer。** 宽度换轴仍由 CSS 容器查询负责，和其他 fluxen 布局 trait 一致；只有行数需要测量，由输入组件从自己的 textarea 事件和值写入里取，而不是应用级 observer。
- **为断点新增线上/协议字段。** 这是外观/布局策略，不是数据或协议轴；确实需要不同盒宽度的页面可以自己覆盖容器规则。

## 后果

- 输入模板只要写 `stack` + `stack-actions`，就能在任何 fluxen 页面获得响应式一行/列布局，不需要每个应用各写 CSS；多行字段换行超过一行后操作组落到内容下方，内容回到一行时重新排回一行。
- 没有这些 class 的旧输入模板不变；有 `.stack` 但没有直接 `.stack-actions` 组的模板仍会换轴，但子项不会被自动成组。
- reSKILL composer 不再为操作组保留页面本地的横排/对齐兜底；textarea 的折行修正保留，因为 `field-sizing: content` 是另一件事。
- 协议改名说明：ADR 0099 的换轴值改叫 `stack`（原叫 `rotate`）；那次线上/协议升级由 ADR 0099/0100 跟踪，不由这个 trait 触发。
