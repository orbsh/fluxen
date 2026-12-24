# 0095 — 两张表按归属命名：`trait.css` 与 `component.css`

Status: **Accepted**（2026-12-24，已实现）。

## 背景

ADR 0093 把原来的一张样式表按归属拆成两张：公共 trait 表与组件专属规则表。首次命名是 `core.css` 与 `widget.css`。这两个名字说的是文件所处的位置，而不是它拥有什么：

- `core.css` 过于通用——任何基础样式表都可以叫 core，而且它没有说出这次拆分立下的性质（选择器不含组件词；页面可以直接写的脱离框架的 trait 词表）。这张表还承载语义令牌、`@property` 注册与 reset 层，但它们是这些 trait 读取的基底，不是第二套词表。
- `widget.css` 比它的内容窄。本仓里 `widgets/` 指字段控件（`input`、`picker`、`text` 等）；这张表装的是所有组件的规则，包括不属于 widget 的容器（`frame`、`tiles`、`tree`、`loom`）。
- 三个名字连起来读，`core` / `widget` / `overlay` 像层叠位置，不像归属。

## 决定

两张表按各自的归属命名：

    assets/trait.css      —— 公共 trait 词表（ADR 0093：不含组件选择器）
    assets/component.css  —— 组件专属结构与皮肤
    assets/overlay.css    —— fluxen 自己的皮肤覆盖镜像

`crates/ui_leptos/assets/` 下的符号链接、`index.html` 的顺序（trait → component → overlay）、`Trunk.toml` 代理、`scripts/ui_dist.py` 的 `CSS` 元组、发布清单、测试与文档都改用新名。不保留别名文件：资源路径是发布包的契约，改名随一次发布落地，下游的钉一起移动（reflux 的 `tools/vendor.py` `CORE` 元组与页面链接、company-skills 的 overlay 引用）。

## 为什么不

- **`base.css`** —— CSS 圈子把 base 读作 reset/normalize；reset 在这里只是四层之一（`semantic / reset / components / utilities`），而且「semantic base」已经是令牌段自己的名字。它命名的也是层叠位置，而不是归属边界。
- **`components.css`** —— 复数，与另外两张表的单数形容词-名词形式（`trait.css`、`overlay.css`）不一致，而且它会对着 `@layer components` 这个层名——trait.css 也写进这一层——而不是对着归属规则。
- **保留 `widget.css`** —— 刚在 ADR 0093 里把哪些规则该放哪定下来，名字却又比实际范围窄（容器也算在内），自相矛盾。

## 后果

- 从这个版本起的发布包携带 `assets/trait.css` 与 `assets/component.css`；旧版本及其钉住的消费方继续用 `assets/core.css` 与 `assets/widget.css`。下游仓库要在同一轮更新 vendored 文件清单与页面链接。
- 没有 wire、协议或 schema 变化；`PROTOCOL_VERSION` 保持 12。devtools 不受影响。
- ADR 0093 的措辞与所有提到这两张表的文档/注释都改成新名；旧拼写只留在本记录里。
