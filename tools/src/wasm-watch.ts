// Rebuilds the WebAssembly engine when Rust sources change, for `just dev` (T-0095).
// The rebuilt bindings in packages/engine-client/wasm/ make the Vite development
// server reload the page. Builds never overlap: changes made during a build start
// one more build when it finishes.
//
// Usage: node tools/src/wasm-watch.ts

import { spawn } from "node:child_process";
import { watch } from "node:fs";
import { basename, extname } from "node:path";

/** True if a change to `path` (relative to the repository root) affects the engine build. */
export function affectsEngine(path: string): boolean {
  const name = basename(path);
  return (
    extname(name) === ".rs" ||
    name === "Cargo.toml" ||
    name === "Cargo.lock" ||
    name === "rust-toolchain.toml"
  );
}

/**
 * Runs `build` after `request` calls, quietly for `delayMs`, and never two at once;
 * requests during a build start one more build after it.
 */
export function coalescing(build: () => Promise<void>, delayMs: number): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let running = false;
  // Requests seen, and requests covered by a finished build.
  let requested = 0;
  let built = 0;

  async function run(): Promise<void> {
    requested += 1;
    if (running) return;
    running = true;
    while (built < requested) {
      const covered = requested;
      await build();
      built = covered;
    }
    running = false;
  }

  return () => {
    clearTimeout(timer);
    timer = setTimeout(() => void run(), delayMs);
  };
}

function buildEngine(): Promise<void> {
  const started = performance.now();
  return new Promise((resolve) => {
    const child = spawn("just", ["build-wasm"], { stdio: "inherit" });
    child.on("close", (code) => {
      const seconds = ((performance.now() - started) / 1000).toFixed(1);
      console.log(
        code === 0
          ? `wasm-watch: engine rebuilt in ${seconds} s`
          : `wasm-watch: build failed (exit ${String(code)}); waiting for the next change`,
      );
      resolve();
    });
  });
}

if (import.meta.main) {
  const request = coalescing(buildEngine, 100);
  const onChange = (prefix: string) => (_event: string, file: string | null) => {
    if (file !== null && affectsEngine(`${prefix}${file}`)) request();
  };
  watch("crates", { recursive: true }, onChange("crates/"));
  watch(".", onChange(""));
  console.log("wasm-watch: watching crates/ and the Cargo manifests");
}
