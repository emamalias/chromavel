# Project commands, used identically locally and in CI.
# Reference: docs/development/development-guidelines.md#commands

# List the available commands.
default:
    @just --list

# Install the pinned Rust toolchain and targets, the JavaScript dependencies and cargo-deny.
setup:
    rustup toolchain install
    pnpm install --frozen-lockfile
    cargo install cargo-deny --locked --version 0.22.3
    cargo install wasm-bindgen-cli --locked --version 0.2.130

# Build the Rust workspace and the WebAssembly engine.
build: build-wasm
    cargo build --workspace

# Release WebAssembly engine into packages/engine-client/wasm/, optimized, with a size report (SPEC-ENG-003 TR-8).
build-wasm:
    CHROMAVEL_BUILD_HASH="$(git rev-parse --short=12 HEAD 2>/dev/null || echo unknown)" \
        cargo build -p chromavel-wasm --target wasm32-unknown-unknown --profile wasm-release --locked
    wasm-bindgen --target web --out-dir packages/engine-client/wasm --out-name chromavel_engine \
        target/wasm32-unknown-unknown/wasm-release/chromavel_wasm.wasm
    pnpm exec wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals --enable-reference-types --enable-multivalue \
        packages/engine-client/wasm/chromavel_engine_bg.wasm -o packages/engine-client/wasm/chromavel_engine_bg.wasm
    node tools/src/wasm-size.ts packages/engine-client/wasm/chromavel_engine_bg.wasm

# Run every check, as CI runs them (the dependency policy is separate: `just deny`).
check: fmt-check lint test-rust test-wasm test-web doc-rust gen-types-check deps-check docs-check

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

# Clippy with warnings denied, natively with and without optional features, and for WebAssembly.
lint-rust:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo clippy -p chromavel-wasm --all-targets --all-features --target wasm32-unknown-unknown -- -D warnings

# ESLint and the TypeScript type check.
lint-web:
    pnpm -r lint
    pnpm -r typecheck

# Rust tests, natively with and without optional features.
test-rust:
    cargo test --workspace
    cargo test --workspace --all-features

# The WebAssembly adapter's tests, compiled to WebAssembly and run in Node (wasm-bindgen-test).
test-wasm:
    cargo test -p chromavel-wasm --target wasm32-unknown-unknown

# TypeScript tests (Vitest).
test-web:
    pnpm -r test

# Regenerate the TypeScript bridge types from Rust (ADR-022) and format them.
gen-types:
    cargo test -p chromavel-engine --features test-hooks --lib -- --ignored --exact protocol::typescript::write_typescript_bindings
    pnpm exec prettier --write --log-level warn packages/engine-client/src/generated/protocol.ts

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
