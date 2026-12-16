# 0072 — 展平的 loom 把子 loom 的键拉到自己的作用域

状态：**Accepted**（2026-12-16）。

## 问题

嵌套 loom 在父对象里贡献一个键——它自己的 `tag`（ADR 0032 §4），这正是嵌套携带结构的方式。内部 loom 是有自己身份的可复用分组时这形状是对的，但当内部 loom 只是为了另一种行为而存在（例如自动补全的 `submit: [change]` 内层 loom 套在消息的 `submit: [enter, button]` 外层 loom 里），外层对象仍然变成 `{q: {q: "…", pick: …}}`，而远端想要的是一条平记录 `{q, pick}`。想得到平对象只能不嵌套，于是丢掉拥有内层时机的那个额外 loom。

## 决定

1. **`attrs.flatten` 把直接子 loom 的键拉进打包 loom 自己的作用域。** `flatten: true` 时，直接子 loom 直接贡献它自己作用域的键，而不是在它的 `tag` 下面贡献一个键；该子 loom 的 `tag` 在这个对象里不再是键。缺席/`false` 保持现有嵌套形状，并且不上线。
2. **只有一层。** `flatten` 拉的是直接子 loom 打包出的作用域。子 loom 内部的嵌套 loom 仍然是子作用域里的一个键，除非子 loom 自己也是 `flatten: true`；跨层展平是每一层各自拉自己的子级。
3. **一个键空间；碰撞是错误。** 展平作用域里的键必须唯一——两个被拉入的字段、被拉入字段与自有字段、被拉入键与嵌套 loom 的 tag 相撞，都在加载时拒绝（`stage/proto.rs`，和其他不可能帧的检查放在一起）并说出相撞的键名。绕过加载检查到达渲染器的帧，渲染器也记录 `loom flatten: duplicate key …` 并保留第一个键。
4. **字段是共享的，不是复制的。** 被拉入的子 loom 采用父 loom 里对应键的字段条目：同一个信号持有值，所以在子里输入写的就是父打包的值，父的 `reset` 只作用到字段一次，父的 `loom.source` 对象按字段自己的 tag 填这些键（而不是经由子 loom 的 `tag`）。被拉入的子 loom 若声明了自己的 `source`，仍然读自己的地址；父对象跳过它的键（ADR 0064）。
5. **子 loom 自己的打包不变。** 被拉入的 loom 若有自己的 `sink`，仍然打包自己的作用域对象并自己发送；`flatten` 只改变展平它的父 loom 打包出的对象。

## 后果

- 带嵌套行为的平表单是一个对象：`loom(attrs.flatten)` 套着 `loom(tag: mention)`，里面有 `input(tag: q)` 与 `picker(tag: pick)`，打包 `{q, pick}`，同时内层 loom 保留自己的 `submit: [change]` 出口。
- 现有帧和打包形状不动：`flatten` 缺席就是嵌套形状，`false` 从不上线。
- 不写 `flatten` 的嵌套仍然是有名子对象的做法（一个人和几个地址）。
- schema 自动获得 `LoomAttr.flatten`（schema 由 serde 派生）。
