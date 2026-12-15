// Tests for the engine rebuild watcher of `just dev` (T-0095).
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { affectsEngine, coalescing } from "./wasm-watch.ts";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("Rust sources and Cargo manifests affect the engine; other files do not", () => {
  expect(affectsEngine("crates/chromavel-engine/src/protocol/bridge.rs")).toBe(true);
  expect(affectsEngine("crates/chromavel-wasm/Cargo.toml")).toBe(true);
  expect(affectsEngine("Cargo.lock")).toBe(true);
  expect(affectsEngine("rust-toolchain.toml")).toBe(true);
  expect(affectsEngine("crates/chromavel-engine/README.md")).toBe(false);
  expect(affectsEngine("package.json")).toBe(false);
  expect(affectsEngine("crates/chromavel-engine/src/protocol/bridge.rs~")).toBe(false);
});

test("a burst of changes starts one build after the quiet delay", async () => {
  const build = vi.fn(() => Promise.resolve());
  const request = coalescing(build, 100);
  request();
  await vi.advanceTimersByTimeAsync(50);
  request();
  request();
  await vi.advanceTimersByTimeAsync(99);
  expect(build).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(build).toHaveBeenCalledTimes(1);
});

test("changes during a build start exactly one more build after it, never two at once", async () => {
  let finish: () => void = () => undefined;
  let running = 0;
  let overlapped = false;
  const build = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        running += 1;
        overlapped ||= running > 1;
        finish = () => {
          running -= 1;
          resolve();
        };
      }),
  );
  const request = coalescing(build, 10);
  request();
  await vi.advanceTimersByTimeAsync(10);
  expect(build).toHaveBeenCalledTimes(1);

  request();
  await vi.advanceTimersByTimeAsync(10);
  request();
  await vi.advanceTimersByTimeAsync(10);
  expect(build).toHaveBeenCalledTimes(1);

  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(build).toHaveBeenCalledTimes(2);
  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(build).toHaveBeenCalledTimes(2);
  expect(overlapped).toBe(false);
});
