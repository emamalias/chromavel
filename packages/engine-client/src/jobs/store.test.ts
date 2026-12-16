// SPEC-AST-001 T-12 in TypeScript: the conformance cases pass on the in-memory store and
// name the first case a faulty store fails. The OPFS store runs them in browsers.
import { expect, test } from "vitest";

import { type AssetStore, isAssetHash, MemoryAssetStore, storeConformance } from "./store";

test("t12 the in-memory store conforms", async () => {
  expect(await storeConformance(new MemoryAssetStore())).toBeNull();
});

test("t12 a store that keeps two copies fails by name", async () => {
  const copies: [string, Uint8Array][] = [];
  const store: AssetStore = {
    put: (hash, bytes) => {
      copies.push([hash, bytes]);
      return Promise.resolve();
    },
    get: (hash) => Promise.resolve(copies.find(([key]) => key === hash)?.[1] ?? null),
    contains: (hash) => Promise.resolve(copies.some(([key]) => key === hash)),
    delete: () => Promise.resolve(),
    list: () => Promise.resolve(copies.map(([key]) => key)),
  };
  expect(await storeConformance(store)).toBe("put twice stores one copy");
});

test("asset hashes are 64 lowercase hexadecimal characters", () => {
  expect(isAssetHash("a".repeat(64))).toBe(true);
  expect(isAssetHash("A".repeat(64))).toBe(false);
  expect(isAssetHash(`${"a".repeat(64)}.partial`)).toBe(false);
});
