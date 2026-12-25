# fluxen dev image: stage serve (mirror + UI + console REPL) with trunk-built dist.
# Run interactively — the console REPL is part of the product:
#   docker run -it --rm -p 3002:3002 ghcr.io/orbsh/fluxen
# amd64 only — trunk/wasm tooling runs natively; cross-arch would need QEMU.

FROM rust:1.98-slim AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add wasm32-unknown-unknown

# Prebuilt trunk (pinned to the version used in dev).
ENV TRUNK_VERSION=v0.21.14
RUN curl -fsSL \
      "https://github.com/trunk-rs/trunk/releases/download/${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
      | tar -xz -C /usr/local/bin

# Prebuilt wasm-bindgen CLI, pinned to the module's wasm-bindgen dependency
# (assets/modules/3dbrowser/Cargo.lock): the JS glue and the wasm it is
# generated for must come from the same version.
ENV WASM_BINDGEN_VERSION=0.2.131
RUN curl -fsSL \
      "https://github.com/rustwasm/wasm-bindgen/releases/download/${WASM_BINDGEN_VERSION}/wasm-bindgen-${WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
      | tar -xz --strip-components=1 -C /usr/local/bin \
          "wasm-bindgen-${WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl/wasm-bindgen"

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY assets ./assets

# `crates/` carries the workspace members, the boot (`ui_leptos`) and the transport (`transport-ws`)
# among them; cargo refuses to load the workspace if a member's directory is absent, and the boot's
# sources are what `trunk build` compiles below. Their deployed media is excluded by `.dockerignore`
# and refetched by the steps that follow.

# Eight build inputs the repo does not carry — all gitignored (media addresses in
# assets/modules/*/README.md, module recipes in the Cargo.toml / module headers):
#
#  * the glTF models the examples point at (`/assets/3dbrowser/*.glb`), taken
#    from the Khronos sample set at a pinned commit and sha256-checked, so a
#    moved upstream file fails the build instead of shipping silently;
#  * the 3dbrowser module (wasm + bindgen glue + index.js), built here rather
#    than shipped as an artifact;
#  * the g2chart module's deployed copy plus its runtime library g2.min.js;
#  * the editor module's deployed copy plus Monaco's AMD subset (npm tarball,
#    version + sha1 pinned);
#  * the truck splat scene, served from this repo's own `assets` release — the
#    scene's upstream home is a 590 MB zip, so the 29 MB file is mirrored there;
#  * mermaid, for the diagram module (unpkg tarball, version + sha256 pinned). It
#    used to be a tracked 2.6 MB blob: the bytes were already upstream's, and a
#    hash pins them as well as git did, without 2.6 MB in every clone.
#
# `trunk build` then copies crates/ui_leptos/assets/** into the served dist
# (index.html: `<link data-trunk rel="copy-dir" href="/assets">`), so all of them
# must land before that step. The second splat scene (bonsai) is NOT fetched: a
# container serves the mesh, chart, editor and truck demos and leaves
# /assets/splatviewer/bonsai.ksplat absent.
ARG GLTF_SAMPLE_ASSETS_COMMIT=edc7c9e67c639d230715049ee31f9a96a6babbbe
# The mkdir is load-bearing: assets/3dbrowser/ is gitignored as a whole
# directory, so a clean checkout (CI's actions/checkout) does not contain it and
# `curl -o` dies with "curl: (23) client returned ERROR on write" — a write
# failure, which is not the same as a failed download.
RUN set -eu; \
    mkdir -p crates/ui_leptos/assets/3dbrowser; \
    base="https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/${GLTF_SAMPLE_ASSETS_COMMIT}/Models"; \
    curl -fsSL "$base/MaterialsVariantsShoe/glTF-Binary/MaterialsVariantsShoe.glb" \
      -o crates/ui_leptos/assets/3dbrowser/MaterialsVariantsShoe.glb; \
    curl -fsSL "$base/ToyCar/glTF-Binary/ToyCar.glb" \
      -o crates/ui_leptos/assets/3dbrowser/ToyCar.glb; \
    echo "e1d7cb190382111e5a5b37b51e9a7f007f7eb2ab1b6185e0188e8d0a0d1265a7  crates/ui_leptos/assets/3dbrowser/MaterialsVariantsShoe.glb" | sha256sum -c -; \
    echo "01a60862de55cd4b9f3acfab0b0def86451800f9c42467fcd61052c16cb9838c  crates/ui_leptos/assets/3dbrowser/ToyCar.glb" | sha256sum -c -

RUN cd assets/modules/3dbrowser \
    && cargo build --release --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --out-dir pkg \
         target/wasm32-unknown-unknown/release/browser3d.wasm \
    && cp pkg/browser3d.js pkg/browser3d_bg.wasm index.js mesh.js render-worker.js \
         /app/crates/ui_leptos/assets/3dbrowser/

# The forcegraph Addon (ADR 0061): the graph logic stays in
# `crates/forcegraph`; this independent wasm module only exposes the Addon
# contract. It is built here rather than shipped as an artifact, like the 3D
# browser module above; the wasm-bindgen version is the one pinned at the top of
# this file (the module's Cargo.lock pins the crate side to the same version).
RUN cd assets/modules/forcegraph \
    && cargo build --release --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --out-dir pkg \
         target/wasm32-unknown-unknown/release/forcegraph_module.wasm \
    && mkdir -p /app/crates/ui_leptos/assets/forcegraph \
    && cp pkg/forcegraph_module.js pkg/forcegraph_module_bg.wasm index.js \
         /app/crates/ui_leptos/assets/forcegraph/

# The FoF Addon module (ADR 0034 in FoF): built from the published FoF repo at a pinned
# commit rather than shipped as an artifact. FoF pins its wasm-bindgen crate to 0.2.130
# while this image's shared CLI above is 0.2.131, so the matching CLI is fetched beside it;
# the commit tarball is sha256-checked like every other upstream input here.
ARG FOF_COMMIT=6603244b50b558f6494f0981ed6a5ca1a5ae0a4c
ENV FOF_WASM_BINDGEN_VERSION=0.2.130
ENV FOF_TARBALL_SHA256=16ceafae2e1d13b6ef5305a610e7d649235b334f7d27e65ebdaced5f5ad19919
RUN mkdir -p /tmp/fof /opt/fof-wasm-bindgen \
    && curl -fsSL \
      "https://github.com/rustwasm/wasm-bindgen/releases/download/${FOF_WASM_BINDGEN_VERSION}/wasm-bindgen-${FOF_WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
      | tar -xz --strip-components=1 -C /opt/fof-wasm-bindgen \
          "wasm-bindgen-${FOF_WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl/wasm-bindgen" \
    && curl -fsSL "https://github.com/orbsh/fof/archive/${FOF_COMMIT}.tar.gz" \
         -o /tmp/fof.tar.gz \
    && echo "${FOF_TARBALL_SHA256}  /tmp/fof.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/fof.tar.gz -C /tmp/fof --strip-components=1 \
    && (cd /tmp/fof \
        && cargo build --release --target wasm32-unknown-unknown --locked -p fof-wasm \
        && /opt/fof-wasm-bindgen/wasm-bindgen --target web --out-dir pkg \
             target/wasm32-unknown-unknown/release/fof_wasm.wasm) \
    && mkdir -p crates/ui_leptos/assets/fof \
    && cp assets/modules/fof/index.js /tmp/fof/pkg/fof_wasm.js \
          /tmp/fof/pkg/fof_wasm_bg.wasm crates/ui_leptos/assets/fof/ \
    && rm -rf /tmp/fof /tmp/fof.tar.gz

# The chart module's runtime (ADR 0009): G2 is UMD, loaded by a <script> tag the
# wrapper injects, so it ships beside the wrapper. The wrapper itself is tracked
# source (assets/modules/g2chart/) — only its deployed copy is
# gitignored. The pinned version is recorded in that module header; it was
# recovered from the local file's sha256 (the repo had not recorded it).
ENV G2_VERSION=5.4.8
RUN mkdir -p crates/ui_leptos/assets/g2chart \
    && cp assets/modules/g2chart/index.js \
          crates/ui_leptos/assets/g2chart/ \
    && curl -fsSL "https://unpkg.com/@antv/g2@${G2_VERSION}/dist/g2.min.js" \
         -o crates/ui_leptos/assets/g2chart/g2.min.js \
    && echo "7e7d346cab68c002a889dc6145bfc1f9ae1391be82ce8d514fb106ef3a6e6412  crates/ui_leptos/assets/g2chart/g2.min.js" | sha256sum -c -

# The diagram module's runtime (ADR 0025): the wrapper is tracked source
# (assets/modules/diagram/) and mermaid is fetched here — 11.6.0 still ships a UMD
# dist build, which the wrapper injects as a <script> and reads off `window`.
# Pinned by version AND sha256 (the file's own, recovered from the copy the repo
# used to carry): a moved upstream file fails the build instead of shipping
# silently, the same contract as the glTFs and G2 above.
ENV MERMAID_VERSION=11.6.0
RUN mkdir -p crates/ui_leptos/assets/diagram \
    && cp assets/modules/diagram/index.js \
          crates/ui_leptos/assets/diagram/ \
    && curl -fsSL "https://unpkg.com/mermaid@${MERMAID_VERSION}/dist/mermaid.min.js" \
         -o crates/ui_leptos/assets/mermaid.min.js \
    && echo "3a93016a73dc82ba890d919f9bbb176f3da9d98341650c0b517f2595cc68fef8  crates/ui_leptos/assets/mermaid.min.js" | sha256sum -c -

# The editor module's runtime (ADR 0016): the wrapper is tracked source
# (assets/modules/editor/) — only its deployed copy is gitignored —
# and Monaco's AMD subset is unpacked from the pinned npm tarball, sha1-checked
# like every other upstream input here. min/vs is copied VERBATIM: editor.main.js
# and the *Mode chunks hard-code the worker files' content-hashed names
# (assets/editor.worker-<hash>.js etc.), so renaming or re-hashing anything
# breaks worker resolution at runtime. Same recipe as the module header's.
# The four language-service workers (css/html/json/ts = 9.12 MB of the 15.7 MB)
# are then deleted per ADR 0016 decision 5 — they are only fetched for
# IntelliSense in those four languages, the review surface needs the tokenizer
# highlight (basic-languages, no worker), and this prune is what keeps the image
# at ≈6.3 MB; editor.worker stays. The prune is asserted (exactly one worker file
# left) so a glob that stops matching — a monaco bump renaming the hashes —
# fails the build instead of silently shipping the 9 MB again.
ENV MONACO_VERSION=0.55.1
ENV MONACO_SHA1=e74c6fe5a6bf985b817d2de3eb88d56afc494a1b
RUN mkdir -p crates/ui_leptos/assets/editor crates/ui_leptos/assets/monaco \
    && cp assets/modules/editor/index.js \
          crates/ui_leptos/assets/editor/ \
    && curl -fsSL \
         "https://registry.npmjs.org/monaco-editor/-/monaco-editor-${MONACO_VERSION}.tgz" \
         -o /tmp/monaco.tgz \
    && echo "${MONACO_SHA1}  /tmp/monaco.tgz" | sha1sum -c - \
    && tar -xzf /tmp/monaco.tgz -C /tmp \
    && cp -r /tmp/package/min/vs crates/ui_leptos/assets/monaco/vs \
    && rm -f crates/ui_leptos/assets/monaco/vs/assets/css.worker-*.js \
             crates/ui_leptos/assets/monaco/vs/assets/html.worker-*.js \
             crates/ui_leptos/assets/monaco/vs/assets/json.worker-*.js \
             crates/ui_leptos/assets/monaco/vs/assets/ts.worker-*.js \
    && test "$(ls crates/ui_leptos/assets/monaco/vs/assets/*.worker-*.js | wc -l)" = 1 \
    && rm -rf /tmp/monaco.tgz /tmp/package

# The truck scene, mirrored in this repo's own `assets` release (why: the scene's
# upstream home is a 590 MB multi-scene zip — see assets/modules/splatviewer/README.md).
#
# Both the mkdir and the cp are load-bearing, for the two reasons the 3dbrowser step states:
# `crates/ui_leptos/assets/` is gitignored as a whole, so a clean checkout has no `splatviewer/`
# directory at all — and `curl -o` into a missing directory dies with `(23) client returned ERROR on
# write`, a WRITE failure that reads like a failed download (it is what the image build has been dying
# on since the wholesale ignore landed). And the module's `index.js` is tracked under `assets/modules/splatviewer/`,
# not in the deployed tree, so without the copy the image serves the scene and 404s the module the
# example points at (`/assets/splatviewer/index.js`).
ARG FLUXEN_ASSETS_RELEASE=assets
RUN mkdir -p crates/ui_leptos/assets/splatviewer \
    && cp assets/modules/splatviewer/index.js \
         crates/ui_leptos/assets/splatviewer/ \
    && curl -fsSL \
      "https://github.com/orbsh/fluxen/releases/download/${FLUXEN_ASSETS_RELEASE}/truck.ksplat" \
      -o crates/ui_leptos/assets/splatviewer/truck.ksplat \
    && echo "e8ed0a5cc03fe7d91c5cea7a53c72e0f3a8bdd805157bee24def1ab059b23654  crates/ui_leptos/assets/splatviewer/truck.ksplat" | sha256sum -c -

# Dev gateway binary.
RUN cargo build --release -p stage

# WASM UI (trunk release build -> crates/ui_leptos/dist).
RUN cd crates/ui_leptos && trunk build --release

FROM debian:bookworm-slim AS runtime

COPY --from=builder /app/target/release/stage /usr/local/bin/stage
COPY --from=builder /app/crates/ui_leptos/dist /app/dist

EXPOSE 3002

# -it expected: serve drops into the interactive console (frame monitor + /send).
ENTRYPOINT ["/usr/local/bin/stage", "serve", "--dist", "/app/dist"]
