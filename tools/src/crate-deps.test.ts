// Tests for the crate dependency-direction check (T-0016, M1.2).
import { expect, test } from "vitest";

import { checkCrateDeps, type Metadata } from "./crate-deps.ts";

type Kind = string | null;

/** Builds metadata from `crate: [[dependency, kind], ...]`; names starting with `chromavel-` are workspace members. */
function metadata(graph: Record<string, [string, Kind][]>): Metadata {
  const names = new Set([
    ...Object.keys(graph),
    ...Object.values(graph).flatMap((deps) => deps.map(([dep]) => dep)),
  ]);
  return {
    packages: [...names].map((name) => ({ id: `id:${name}`, name })),
    workspace_members: [...names]
      .filter((name) => name.startsWith("chromavel-"))
      .map((name) => `id:${name}`),
    resolve: {
      nodes: [...names].map((name) => ({
        id: `id:${name}`,
        deps: (graph[name] ?? []).map(([dep, kind]) => ({
          pkg: `id:${dep}`,
          dep_kinds: [{ kind }],
        })),
      })),
    },
  };
}

test("the planned graph passes", () => {
  expect(
    checkCrateDeps(
      metadata({
        "chromavel-wasm": [
          ["chromavel-engine", null],
          ["wasm-bindgen", null],
        ],
        "chromavel-engine": [
          ["chromavel-render", null],
          ["chromavel-io", null],
          ["chromavel-core", null],
        ],
        "chromavel-render": [
          ["chromavel-core", null],
          ["wgpu", null],
        ],
        "chromavel-io": [["chromavel-core", null]],
        "chromavel-core": [["serde", null]],
      }),
    ),
  ).toEqual([]);
});

test("an upward dependency fails", () => {
  expect(checkCrateDeps(metadata({ "chromavel-core": [["chromavel-engine", null]] }))).toEqual([
    "chromavel-core -> chromavel-engine: dependency not allowed by the crate dependency rules",
  ]);
});

test("a build dependency counts; a dev-dependency does not", () => {
  expect(
    checkCrateDeps(metadata({ "chromavel-core": [["chromavel-render", "build"]] })),
  ).toHaveLength(1);
  expect(checkCrateDeps(metadata({ "chromavel-core": [["chromavel-render", "dev"]] }))).toEqual([]);
});

test("a crate missing from the rules fails", () => {
  expect(checkCrateDeps(metadata({ "chromavel-extra": [] }))).toEqual([
    "chromavel-extra: not in the crate dependency rules; adding a crate needs an ADR and an update to the rules",
  ]);
});

test("web bindings outside chromavel-wasm fail, except as dev-dependencies", () => {
  expect(checkCrateDeps(metadata({ "chromavel-engine": [["web-sys", null]] }))).toEqual([
    "chromavel-engine -> web-sys: only chromavel-wasm may depend on web bindings",
  ]);
  expect(checkCrateDeps(metadata({ "chromavel-engine": [["wasm-bindgen-test", "dev"]] }))).toEqual(
    [],
  );
});

test("chromavel-core may not reach a forbidden crate transitively", () => {
  expect(
    checkCrateDeps(
      metadata({
        "chromavel-core": [["helper", null]],
        helper: [["getrandom", null]],
      }),
    ),
  ).toEqual([
    "chromavel-core reaches getrandom: the core has no GPU, codec, platform, clock or randomness dependencies",
  ]);
});
