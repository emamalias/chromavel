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

# Build the Rust workspace.
build:
    cargo build --workspace

# Run every check, as CI runs them (the dependency policy is separate: `just deny`).
check: fmt-check lint test-rust test-web doc-rust deps-check docs-check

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

# Clippy with warnings denied.
lint-rust:
    cargo clippy --workspace --all-targets -- -D warnings

# ESLint and the TypeScript type check.
lint-web:
    pnpm -r lint
    pnpm -r typecheck

# Rust tests.
test-rust:
    cargo test --workspace

# TypeScript tests (Vitest).
test-web:
    pnpm -r test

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
