# The stamp schema descriptor

`stamp` (fluxen ADR 0083) may carry a `schema` field: an acc `Spec::to_value` JSON descriptor for the row struct. Omitting it lets the encoder infer the schema from the first row (field order, string/boolean/integer/float types, `variant` for null or compound values); supplying it overrides inference, lets a field be `optional`, and enforces the declared types on every row. The schema travels in the frame's encoding header; the decoded action list does not echo it.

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

Scalars are strings (`"str"`, `"bool"`, `"i64"`, `"u64"`, `"f64"`, `"uuid4"`, …); `"list"`, `"map"` and nested `"struct"` take another descriptor; `"variant"` is schema-less; `"optional": true` marks a field that may be absent. The full descriptor grammar — all scalar kinds, `fixed_bytes`, wrapper kinds, aliases and limits — is in acc's [docs/schema-descriptor.md](https://github.com/orbsh/acc/blob/main/docs/schema-descriptor.md). In Python, pass the same dict as `wire.stamp(name, data, schema=descriptor)`.
