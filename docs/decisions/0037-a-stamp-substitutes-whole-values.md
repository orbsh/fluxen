# 0037 — A stamp substitutes whole values

Status: **Accepted** (2026-11-19).

A `stamp` instantiates a registered definition. The definition used to be a JSON *string* with
`{{key}}` holes, spliced textually and re-parsed on every instantiation (ADR 0006). Three
complaints, all of them one complaint: a string is not a definition.

- A value that contains a quote breaks the body. The splice did not escape (it could not — it
  did not know whether the hole sat inside a string), so the producer had to know which holes
  were quoted and which were not, and getting it wrong was a parse error at runtime.
- Nothing was checkable at registration. The body is only a tree *after* a value has been
  spliced into it, so a typo in a hole's name, a typo in a node's type, and a missing brace all
  surfaced the same way: a half-rendered string that fails to parse, per instance.
- Every instance paid a text parse, and text is the one form the model cannot inspect.

## The decision

A definition is an Accrete node tree, parsed and checked once at registration. A variable is a
value that is **exactly** the string `"$name"` — the quotes are JSON's syntax, the whole value is
the variable. Substitution is whole-value, so there is no surrounding text to break.

```yaml
action: tmpl
name: label
params: [q]
data:
  type: text
  source: { default: "$q" }     # the whole value: whatever the caller supplies, as it is
```

A variable standing where children belong may take a list of nodes — `children: "$items"` is one
hole, and the list that lands there is the whole list. `params` grows by that one name.

`{"source": {"default": "共 $q 件"}}` is a **literal**, not a variable: a variable must be the
entire value. `"$$name"` is the escape for a literal that genuinely starts with `$` — one
branch, no nesting: `"$$q"` renders `$q`, and `"共 $q 件"` needs no escape at all because it is
not a variable in the first place.

## What is checked, and what is not

Registration validates everything static: every `$name` in the tree is declared in `params`,
every declared param is used, and — with the holes taken out — what remains is still a node tree
(node types, attribute vocabulary, required fields). Defining a node type as a variable is
therefore impossible, and a mistyped node fails at registration rather than at first use.

No runtime shape or type checking of the supplied value: it is dropped in as-is. A caller that
puts a node where a string was meant gets a node, and only the frame's own decode still has an
opinion. The one loud error is a **missing name**: instantiation fails and names the key it
wanted. A hole with no value has no honest default, and inventing an empty one would hide the
caller's mistake behind a blank cell.

## The rejected alternative

Keeping `{{…}}` and escaping properly — the shortest thing to write, and it stays the only
definition form that is not a tree. Quoting would become the substitute layer's business (it
would have to know JSON string contexts), every instance would still re-parse the text, and
registration would still have nothing to validate. That would fix the quoting bug and leave the
two costs that matter: a definition that cannot be checked, and a parse per instance.


## Amendment 2026-12-21 — op-level templates (`stamp` as an action)

The definition side stays what it is; instantiation gains a second site. The node `stamp`
expands inside a node tree: one parameter map → one node. The frame's action list gets the same
thing at its own level — a `stamp` **action** `{action: stamp, name, data}` whose `data` is
`one_or_many` (the same wire shape `append`'s `data` uses): one parameter map expands to one
action, a list of maps expands to a batch, spliced in wire order at the stamp's position. The
expansion is syntactic: the expanded entries are actions (`set` / `append` / …), so the array the
frame already is simply grows — no node position or table is consulted, and nothing about what
the action means is looked at.

- **One registration action, two body kinds.** `tmpl` registers both, told apart by the body's
  tag: a body with `type` is a node tree (the node table, `accrete::template`), a body with
  `action` is an op template (the op table, `ui_core::op_tmpl`). `params` ↔ holes is one-to-one
  for both. The op body is validated by standing every hole as an empty string and parsing the
  result as one action (`Content<Accrete>`), so a hole fills a position a string can stand in for
  (`slot`, a node's `source.default`, a patch value) and a whole node or rows stays written out
  in the body.
- **Runtime rules.** The op table is per connection like the node table; registrations apply in
  frame order (a `tmpl` earlier in the same frame is visible to a later `stamp`); nesting is
  capped (`MAX_STAMP_DEPTH = 16`); a refused instance (unregistered name, a node template name
  used as an action, a missing parameter, a body that no longer parses) warns and drops that
  instance while the rest of the frame applies. `data: []` expands to no action.
- **Why not a batch of nodes in the node table.** Expanding a `stamp` node to several nodes
  would make the expansion depend on where the stamp sits (container `children` spliced, a
  `set` payload turning from a node into rows, and so on) — a rule per node position, i.e. the
  expansion consulting semantics. The action list is the one shape the wire already takes as a
  list of entries, so the batch lives there.
- **Wire.** The action header's kind widened from 3 bits to 4 (ids 0..7 were all in use) and the
  presence flags moved above them; the batch's parameter maps travel as one struct array
  (`acc::Records`: field names once, then a value list per row — rows naming different fields are
  refused). `acc::VERSION` is 8 (acc v0.6.0: transparent bytes, ordered maps, out-of-band schema rows). See ADR 0080.
- **Typed records evaluated, not adopted.** `acc::TypedRecords` would drop the per-cell type tag:
  for the 87-row two-string-field batch it is 2 346 B against `Records`' 2 516 B (170 B, ~6.8 %
  with the v6 compact schema; 2 388 B, ~5 % with the v4 generic-map schema).
  The row types would have to be inferred from the values (op template `params` carry names, not
  types; a mixed column degrades to `dynamic` and saves nothing while growing the schema header),
  and the bytes are not compatible with `Records`, so it would cost a wire version bump for a
  rounding error on most batches. The rows stay `Records` until a format change is needed anyway
  or template parameters declare types and the schema becomes a declaration.
