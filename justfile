# Project commands, used identically locally and in CI.
# Reference: docs/development/development-guidelines.md#commands

# List the available commands.
default:
    @just --list

# Install the pinned Rust toolchain and targets, and the JavaScript dependencies.
setup:
    rustup toolchain install
    pnpm install --frozen-lockfile

# Build the Rust workspace.
build:
    cargo build --workspace

# Run every check, as CI runs them.
check: fmt-check lint test-rust test-web

# Format Rust and TypeScript sources.
fmt:
    cargo fmt --all
    pnpm format

# Verify formatting without changing files.
fmt-check:
    cargo fmt --all -- --check
    pnpm format:check

# Clippy with warnings denied, ESLint and the TypeScript type check.
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    pnpm -r lint
    pnpm -r typecheck

# Rust tests.
test-rust:
    cargo test --workspace

# TypeScript tests (Vitest).
test-web:
    pnpm -r test
