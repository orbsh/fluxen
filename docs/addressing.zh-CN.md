# 寻址：先指定面，再走指针

说「改这一个值」有两种方式。一种是单一地址空间：一个从文档根往下走的 JSON Pointer。另一种是两层：先命名面，再在面里走。json-render 用第一种，这个渲染器用第二种。「patch 存在」这个决定是 ADR 0005；本文讲的是地址的形状，以及两种形状在哪里并不等价。

## 单一地址空间 —— json-render

json-render 的 spec 是一份扁平文档：

    { root: "main", elements: { "main": {...}, "card-3": {...} } }

生产者发出去的一切都是针对这份文档的 RFC 6902 patch 行，所以每条路径都从根写起，一路念下来：

    /root
    /elements/card-3/props/text
    /elements/list-1/children/0

这适合它的生产者。写 spec 的模型看得见整份文档，文档就是它唯一的坐标系；路径和嵌套一样深，客户端的工作就是把 op 应用到它已经持有的文档上。地址命名的是**位置**：表里的 element id、`children` 里的数组下标。

## 两层 —— 先面，后指针

这里的地址分外层和内层：

    面     布局本身（`slot: ""`）、具名数据槽，或者列表里的一行（slot + id）
    路径   RFC 6901，相对于这个面解析出来的节点

    ctx.root.patch("/children/0/children/1", node)            布局根
    ctx.slot("chat").patch("/children/2", node)               具名槽内部
    ctx.slot("list").patch("/value", v)  带 id="m-7"          某一行内部，按身份

这不是「相对代替绝对」——`ctx.root` 就是 json-render 那种一级形状，生产者真的想绝对寻址时它就是出口。这里的选择是：外层是**页面已经拥有的一个名字**。`frame(source=ctx.slot("chat"))` 画的就是那个槽，`ctx.slot("chat")` 写的就是它。名字在调用处只写一次，所以一次 patch 不必重走一遍布局去找到它指的那棵子树。

    json-render    /elements/card-3/props/text
    布局根         slot:""      + /children/2/children/1/source/default
    具名槽         slot:"chat"  + /children/1/source/default
    一行           slot:"list"  + id:"m-7" + /value/default

## 两种形状哪里不等价

**身份 vs 下标。** 行按 `id` 寻址，不按位置。带 `id` 的 `wire.patch(slot, path)` 无论那行在哪都找得到，所以移动不会让地址失效，两个写不同行的生产者也不会在下标上打架。json-render 的数组是下标：`children/0` 指的是「现在第一个」。位置对一个生产者独占的文档没问题，对多人追加的列表则是个坏地址。

**一个名字，还是一条复述布局的路径。** `slot:"chat"` 是一个词；它的一级写法是 `/children/1/children/0`，页面静态布局一改就得重算。两层的写法在它上方发生改动后依然成立。

**一份文档，还是两张表。** json-render 只有一个存储，指针可以抵达任何地方。这里数据面装节点、值面装值（ADR 0005、ADR 0066），指针只能待在它出发的那个平面里。这是限制——见下文——也正是 patch 不会把一棵树误读成一个值的原因。

## patch 到不了的地方

值面（`vals`）没有远端那一半：它由页面自己的 sink 带 path 写入（`scope: local`），生产者写不了。所以「服务端按路径改一个值」的写法是节点 patch——替换持有那个值的节点，或渲染它的节点——而不是往 `vals` 里写（ADR 0066 §6）。想把一张静态模板填上，生产者说 `ctx.root.patch("/children/…/source/default", "华东")`；想填一棵子树，就从槽里把它画出来、再写那个槽。

## 为什么值得多写一个词

- 生产者和页面共用一套词汇：槽名在布局里和 handler 里是同一个字符串。路径则是布局的第二份平行描述，会悄悄地漂移。
- 身份：行会移动，id 不会。
- 边界：`chat` 里的 patch 哪怕写错也碰不到 `sidebar`，因为先解析的是面名。
- 类型：每个平面都说明自己装什么，所以跟随指针之前就知道它的含义。

第一种形状有、这里没有的东西：模型不必知道任何名字就能发出路径，因为文档本身就是命名。这对生成式生产者是真实的优势，这里也有——`ctx.root` 加完整路径——留给偏好绝对寻址的生产者。

## 流式

json-render 在 spec 还没写完时就流出 patch 行，客户端收到一条应用一条。这里的一条 patch 是同样的形状——一个路径上的一个节点（或一个值）——所以流式生产者在不动线上的前提下就能表达。今天生产者是拿着整条记录的 Python handler；地址形状本身并不依赖这一点。