// Tests for the WebAssembly size report (T-0020, M1.3).
import { expect, test } from "vitest";

import { brotliSize, formatKiB, sizeReport } from "./wasm-size.ts";

test("brotliSize compresses repetitive input below its raw size", () => {
  const bytes = new Uint8Array(64 * 1024).fill(7);
  const size = brotliSize(bytes);
  expect(size).toBeGreaterThan(0);
  expect(size).toBeLessThan(bytes.length / 100);
});

test("brotliSize does not shrink incompressible input much", () => {
  // A fixed pseudo-random sequence (xorshift), so the test is deterministic.
  const bytes = new Uint8Array(16 * 1024);
  let state = 0x9e3779b9;
  for (let i = 0; i < bytes.length; i++) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    bytes[i] = state & 0xff;
  }
  expect(brotliSize(bytes)).toBeGreaterThan(bytes.length * 0.95);
});

test("formatKiB uses one decimal", () => {
  expect(formatKiB(0)).toBe("0.0 KiB");
  expect(formatKiB(1536)).toBe("1.5 KiB");
});

test("sizeReport names the file and both sizes", () => {
  const bytes = new Uint8Array(2048);
  expect(sizeReport("engine.wasm", bytes)).toMatch(
    /^engine\.wasm: 2\.0 KiB raw, \d+\.\d KiB Brotli$/,
  );
});
