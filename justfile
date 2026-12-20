# Project commands, used identically locally and in CI.
# Reference: docs/development/development-guidelines.md#commands

# List the available commands.
default:
    @just --list

# Install the pinned Rust toolchain and targets, the JavaScript dependencies, cargo-deny, wasm-bindgen and Playwright's browsers.
setup:
    rustup toolchain install
    pnpm install --frozen-lockfile
    cargo install cargo-deny --locked --version 0.22.3
    cargo install wasm-bindgen-cli --locked --version 0.2.130
    pnpm --filter @chromavel/web exec playwright install chromium firefox webkit

# The web app on the Vite development server; the engine is rebuilt when Rust sources change.
dev: build-wasm
    #!/usr/bin/env bash
    set -euo pipefail
    node tools/src/wasm-watch.ts &
    watcher=$!
    trap 'kill "$watcher"' EXIT
    pnpm --filter @chromavel/web exec vite

# Build the Rust workspace, the WebAssembly engine and the web app.
build: build-web
    cargo build --workspace

# Production build of apps/web into apps/web/dist/.
build-web: build-wasm
    pnpm --filter @chromavel/web exec vite build

# apps/web against the test-hooks engine, into apps/web/dist-test-hooks/; for end-to-end tests only, never deployed.
build-web-test-hooks: build-wasm-test-hooks
    pnpm --filter @chromavel/web exec vite build --mode test-hooks

# Release WebAssembly engine into packages/engine-client/wasm/, optimized, with a size report (SPEC-ENG-003 TR-8).
build-wasm: (_wasm "" "packages/engine-client/wasm")

# The same engine with the `test-hooks` feature, for browser tests only (SPEC-ENG-003 T-12); never deployed.
build-wasm-test-hooks: (_wasm "test-hooks" "packages/engine-client/wasm-test-hooks")

# Builds in target/wasm-staging/ and then moves the finished files into `out`, so the
# development server never reloads a half-written engine (T-0095); the glue code moves last.
_wasm features out:
    CHROMAVEL_BUILD_HASH="$(git rev-parse --short=12 HEAD 2>/dev/null || echo unknown)" \
        cargo build -p chromavel-wasm --target wasm32-unknown-unknown --profile wasm-release --locked \
        {{ if features == "" { "" } else { "--features " + features } }}
    rm -rf target/wasm-staging/{{ file_name(out) }}
    wasm-bindgen --target web --out-dir target/wasm-staging/{{ file_name(out) }} --out-name chromavel_engine \
        target/wasm32-unknown-unknown/wasm-release/chromavel_wasm.wasm
    pnpm exec wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals --enable-reference-types --enable-multivalue --enable-simd \
        target/wasm-staging/{{ file_name(out) }}/chromavel_engine_bg.wasm \
        -o target/wasm-staging/{{ file_name(out) }}/chromavel_engine_bg.wasm
    mkdir -p {{ out }}
    mv target/wasm-staging/{{ file_name(out) }}/*.wasm target/wasm-staging/{{ file_name(out) }}/*.d.ts {{ out }}/
    mv target/wasm-staging/{{ file_name(out) }}/chromavel_engine.js {{ out }}/
    node tools/src/wasm-size.ts {{ out }}/chromavel_engine_bg.wasm

# The TypeScript type check needs the engine's bindings, so the engine is built first.
# Run every check, as CI runs them (the dependency policy is separate: `just deny`; browser tests: `just test-e2e`).
check: fmt-check build-wasm lint test-rust test-wasm test-web doc-rust gen-types-check deps-check docs-check

# Format Rust and TypeScript sources.
fmt:
    cargo fmt --all
    pnpm format

# Verify formatting without changing files.
fmt-check: fmt-check-rust fmt-check-web

# Verify Rust formatting.
fmt-check-rust:
    cargo fmt --all -- --check

# Verify TypeScript, JSON and YAML formatting.
fmt-check-web:
    pnpm format:check

# Clippy with warnings denied, ESLint and the TypeScript type check.
lint: lint-rust lint-web

# Clippy with warnings denied, natively with and without optional features, and for WebAssembly
# (the adapter, and the document model on its own: SPEC-ENG-001 T-8).
lint-rust:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo clippy -p chromavel-wasm --all-targets --all-features --target wasm32-unknown-unknown -- -D warnings
    cargo clippy -p chromavel-core --target wasm32-unknown-unknown -- -D warnings

# ESLint and the TypeScript type check; the type check needs `just build-wasm` first.
lint-web:
    pnpm -r lint
    pnpm -r typecheck

# Rust tests, natively with and without optional features; then chromavel-core in release, with
# the performance tests (ignored in debug builds; SPEC-ENG-001 T-7, SPEC-ENG-002 T-11) and the
# SPEC-ENG-002 property tests at 10,000 cases; the decoder fuzz test; the import time and memory
# tests (SPEC-AST-001 T-10, T-11); the paste fuzz test (SPEC-EDT-008 T-9); the project jobs fuzz
# test (SPEC-EDT-009 T-4).
test-rust:
    cargo test --workspace
    cargo test --workspace --all-features
    CHROMAVEL_PROPTEST_CASES=10000 cargo test -p chromavel-core --release -- --include-ignored
    CHROMAVEL_PROPTEST_CASES=20000 cargo test -p chromavel-text --release --lib -- --include-ignored typesetter::
    CHROMAVEL_PROPTEST_CASES=20000 cargo test -p chromavel-imaging --release --test fuzz
    CHROMAVEL_PROPTEST_CASES=20000 cargo test -p chromavel-io --release --test fuzz
    CHROMAVEL_PROPTEST_CASES=20000 cargo test -p chromavel-engine --release --test fuzz t9_
    CHROMAVEL_PROPTEST_CASES=20000 cargo test -p chromavel-engine --release --test fuzz t4_project
    CHROMAVEL_PROPTEST_CASES=10000 cargo test -p chromavel-render --release --lib adjust::basic_tests::t11
    cargo test -p chromavel-io --release --test perf
    cargo test -p chromavel-engine --release --test imports -- --ignored --test-threads 1
    cargo test -p chromavel-engine --release --test input_perf -- --ignored
    cargo test -p chromavel-engine --release --lib -- --ignored session::params::tests::t8

# The WebAssembly adapter's tests, compiled to WebAssembly and run in Node (wasm-bindgen-test), with and without test hooks.
test-wasm:
    cargo test -p chromavel-wasm --target wasm32-unknown-unknown
    cargo test -p chromavel-wasm --target wasm32-unknown-unknown --features test-hooks

# The same in headless Chrome and Firefox; needs both browsers and chromedriver and geckodriver (on PATH, or paths in CHROMEDRIVER and GECKODRIVER).
test-wasm-browsers:
    env -u GECKODRIVER WASM_BINDGEN_USE_BROWSER=1 CHROMEDRIVER="${CHROMEDRIVER:-chromedriver}" \
        cargo test -p chromavel-wasm --target wasm32-unknown-unknown --features test-hooks
    env -u CHROMEDRIVER WASM_BINDGEN_USE_BROWSER=1 GECKODRIVER="${GECKODRIVER:-geckodriver}" \
        cargo test -p chromavel-wasm --target wasm32-unknown-unknown --features test-hooks

# The OQ-02 rasterizer benchmark (T-0048, ADR-024): speed and quality natively and in WebAssembly
# (without SIMD, then with it as the engine builds), and each candidate's Brotli size over a baseline probe.
raster-bench:
    cargo run --release -p chromavel-render --features raster-spike --example raster_bench
    RUSTFLAGS="-C target-feature=-simd128" cargo build --target wasm32-unknown-unknown --profile wasm-release -p chromavel-render --features raster-spike --example raster_bench_wasm
    node crates/chromavel-render/examples/raster_bench_wasm.mjs target/wasm32-unknown-unknown/wasm-release/examples/raster_bench_wasm.wasm
    cargo build --target wasm32-unknown-unknown --profile wasm-release -p chromavel-render --features raster-spike --example raster_bench_wasm
    node crates/chromavel-render/examples/raster_bench_wasm.mjs target/wasm32-unknown-unknown/wasm-release/examples/raster_bench_wasm.wasm
    cargo build --target wasm32-unknown-unknown --profile wasm-release -p chromavel-render --features raster-spike --example raster_size_none --example raster_size_tiny_skia --example raster_size_vello_cpu
    for probe in none tiny_skia vello_cpu; do \
        pnpm exec wasm-opt -Oz --all-features target/wasm32-unknown-unknown/wasm-release/examples/raster_size_$probe.wasm -o target/raster_size_$probe.wasm; \
        node -e "const b = require('fs').readFileSync('target/raster_size_$probe.wasm'); console.log('$probe', b.length, 'bytes,', require('zlib').brotliCompressSync(b).length, 'Brotli')"; \
    done

# The OQ-03 text-stack benchmark (T-0050, ADR-010): layout time natively and in WebAssembly, corpus
# correctness, glyph-position hashes to compare between the builds, and each candidate's Brotli size.
text-bench:
    cargo run --release -p chromavel-text --features text-spike --example text_bench
    cargo build --target wasm32-unknown-unknown --profile wasm-release -p chromavel-text --features text-spike --example text_bench_wasm
    node crates/chromavel-text/examples/text_bench_wasm.mjs target/wasm32-unknown-unknown/wasm-release/examples/text_bench_wasm.wasm assets/fonts
    cargo build --target wasm32-unknown-unknown --profile wasm-release -p chromavel-text --features text-spike --example text_size_none --example text_size_parley --example text_size_cosmic_text
    for probe in none parley cosmic_text; do \
        pnpm exec wasm-opt -Oz --all-features target/wasm32-unknown-unknown/wasm-release/examples/text_size_$probe.wasm -o target/text_size_$probe.wasm; \
        node -e "const b = require('fs').readFileSync('target/text_size_$probe.wasm'); console.log('$probe', b.length, 'bytes,', require('zlib').brotliCompressSync(b).length, 'Brotli')"; \
    done

# SIZE_BASELINE may name the report of main, for the change column; the report goes to target/size-report/.
# Brotli sizes of the production build against the NFR-10 and NFR-11 budgets; fails when over (SPEC-ENG-003 T-13).
size-check: build-web
    node tools/src/size-budget.ts apps/web/dist --out target/size-report ${SIZE_BASELINE:+--baseline "$SIZE_BASELINE"}

# TypeScript tests (Vitest).
test-web:
    pnpm -r test

# Browser tests (Playwright: Chromium, Firefox, WebKit) against the production and test-hooks builds of apps/web; the CLI compares the golden scenes drawn in browsers with their references.
test-e2e: build-web build-web-test-hooks
    cargo build -p chromavel-cli
    pnpm --filter @chromavel/web exec playwright test

# Golden-image tests and the renderer's GPU tests on the software adapter (Lavapipe); on failure the images are in target/golden/<name>/.
test-golden:
    cargo test -p chromavel-cli --features test-hooks --test golden -- --ignored --test-threads 1
    cargo test -p chromavel-render --lib -- --ignored --test-threads 1 gpu_tests image_tests vector_tests
    cargo test -p chromavel-render --lib --release -- --ignored --test-threads 1 --nocapture vector_tests::perf_ adjust::gpu_tests::perf_
    cargo test -p chromavel-cli --test render -- --ignored --test-threads 1
    cargo test -p chromavel-cli --test project -- --ignored --test-threads 1
    cargo test -p chromavel-cli --test export -- --ignored --test-threads 1
    cargo test -p chromavel-cli --test format_fixtures -- --ignored --test-threads 1 t5_
    cargo test -p chromavel-engine --lib --features test-hooks -- --ignored --test-threads 1 rendering_tests export_tests
    cargo test -p chromavel-engine --release --test export_memory -- --ignored --test-threads 1
    cargo test -p chromavel-engine --release --test export_time -- --ignored --test-threads 1 --nocapture

# Rewrite the named golden references (comma-separated) on this machine's software adapter; say why in the pull request.
golden-update names:
    CHROMAVEL_GOLDEN_UPDATE="{{ names }}" cargo test -p chromavel-cli --features test-hooks --test golden -- --ignored --test-threads 1

# Regenerate the TypeScript bridge types from Rust (ADR-022) and format them.
gen-types:
    cargo test -p chromavel-engine --features test-hooks --lib -- --ignored --exact protocol::typescript::write_typescript_bindings
    pnpm exec prettier --write --log-level warn packages/engine-client/src/generated/protocol.ts

# Regenerate the JSON Schema of document.json from the core types (SPEC-ENG-004); `just test-rust` fails while it is stale.
gen-schema:
    CHROMAVEL_SCHEMA_UPDATE=1 cargo test -p chromavel-io --test schema the_committed_schema_is_current

# The committed TypeScript bridge types match the Rust definitions (SPEC-ENG-003 T-8).
gen-types-check: gen-types
    git diff --exit-code -- packages/engine-client/src/generated/
    test -z "$(git ls-files --others --exclude-standard -- packages/engine-client/src/generated/)" || (echo "Untracked generated files: add them." && exit 1)

# Rust API documentation builds without warnings.
doc-rust:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# Crate dependency-direction rules (docs/architecture/system-overview.md#crate-dependency-rules).
deps-check:
    node tools/src/crate-deps.ts

# Relative links and heading anchors in the documentation resolve.
docs-check:
    node tools/src/doc-links.ts docs README.md CLAUDE.md

# Dependency policy: Rust licenses, advisories, bans and sources; npm advisories and licenses.
deny:
    cargo deny check
    pnpm audit
    node tools/src/npm-licenses.ts

# Every non-merge commit in a range is signed off by its author (DCO, ADR-021).
sign-off-check range:
    node tools/src/sign-off.ts {{ range }}
