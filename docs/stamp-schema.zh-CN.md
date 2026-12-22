# stamp schema 描述符

`stamp`（fluxen ADR 0083）可以带一个 `schema` 字段：行 struct 的 acc `Spec::to_value` JSON 描述符。省略时编码器从第一行推断 schema（字段顺序、字符串/布尔/整数/浮点类型，null 或复合值推断为 `variant`）；给出时覆盖推断，可声明 `optional` 字段，并对每一行执行声明的类型。schema 随帧的编码头走，解码出的动作列表不会回显它。

```json
{
  "action": "stamp",
  "name": "price",
  "schema": {
    "struct": [
      {"name": "slot", "type": "str"},
      {"name": "price", "type": "str"},
      {"name": "active", "type": "bool", "optional": true},
      {"name": "tags", "type": {"list": "str"}},
      {"name": "meta", "type": {"map": "variant"}}
    ]
  },
  "data": [
    {"slot": "p0", "price": "1.00", "active": true, "tags": ["sale"], "meta": {"currency": "CNY"}},
    {"slot": "p1", "price": "2.00", "tags": [], "meta": {}}
  ]
}
```

标量是字符串（`"str"`、`"bool"`、`"i64"`、`"u64"`、`"f64"`、`"uuid4"` 等）；`"list"`、`"map"` 和嵌套 `"struct"` 接另一个描述符；`"variant"` 无 schema；`"optional": true` 标记可缺席字段。完整描述符语法——全部标量 kind、`fixed_bytes`、包装 kind、别名和限制——见 acc 的 [docs/schema-descriptor.zh-CN.md](https://github.com/orbsh/acc/blob/main/docs/schema-descriptor.zh-CN.md)。Python 里把同一个 dict 传给 `wire.stamp(name, data, schema=descriptor)`。
