// Crate dependency-direction check (T-0016). Encodes the rules in
// docs/architecture/system-overview.md#crate-dependency-rules; a change to these
// rules is an architecture change and needs an ADR first.
//
// Dev-dependencies are exempt: tests may use harnesses (such as wasm-bindgen-test)
// that shipped code must not.
//
// Usage: node tools/src/crate-deps.ts   (runs `cargo metadata` in the current directory)

import { execFileSync } from "node:child_process";
import { exit } from "node:process";

/** Workspace crates each workspace crate may depend on directly. A crate missing here is an error. */
export const ALLOWED_INTERNAL: Readonly<Record<string, readonly string[]>> = {
  "chromavel-core": [],
  "chromavel-imaging": ["chromavel-core"],
  "chromavel-text": ["chromavel-core"],
  "chromavel-io": ["chromavel-core", "chromavel-imaging"],
  "chromavel-render": ["chromavel-core", "chromavel-text", "chromavel-imaging"],
  "chromavel-engine": ["chromavel-render", "chromavel-io", "chromavel-imaging", "chromavel-core"],
  "chromavel-wasm": ["chromavel-engine"],
  "chromavel-cli": ["chromavel-engine"],
  "chromavel-server": ["chromavel-engine"],
};

/** Web platform bindings: only `chromavel-wasm` may depend on them directly. */
export const WEB_BINDINGS: readonly string[] = [
  "wasm-bindgen",
  "wasm-bindgen-futures",
  "web-sys",
  "js-sys",
];

/** Crates `chromavel-core` must not reach even transitively: GPU, codecs, platform, clock and randomness. */
export const CORE_FORBIDDEN: readonly string[] = [
  ...WEB_BINDINGS,
  "wgpu",
  "wgpu-core",
  "wgpu-hal",
  "image",
  "png",
  "getrandom",
  "rand",
  "tokio",
];

/** The parts of `cargo metadata --format-version 1` output this check reads. */
export interface Metadata {
  packages: { id: string; name: string }[];
  workspace_members: string[];
  resolve: {
    nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[];
  } | null;
}

/** Checks the dependency graph and returns one message per violation. */
export function checkCrateDeps(metadata: Metadata): string[] {
  const nameOf = new Map(metadata.packages.map((p) => [p.id, p.name]));
  const name = (id: string): string => nameOf.get(id) ?? id;
  const members = new Set(metadata.workspace_members);
  // Direct dependencies that are not dev-only, per package id.
  const shipped = new Map<string, string[]>();
  const normal = new Map<string, string[]>();
  for (const node of metadata.resolve?.nodes ?? []) {
    shipped.set(
      node.id,
      node.deps.filter((d) => d.dep_kinds.some((k) => k.kind !== "dev")).map((d) => d.pkg),
    );
    normal.set(
      node.id,
      node.deps.filter((d) => d.dep_kinds.some((k) => k.kind === null)).map((d) => d.pkg),
    );
  }

  const errors: string[] = [];
  for (const member of metadata.workspace_members) {
    const crate = name(member);
    const allowed = ALLOWED_INTERNAL[crate];
    if (allowed === undefined) {
      errors.push(
        `${crate}: not in the crate dependency rules; adding a crate needs an ADR and an update to the rules`,
      );
      continue;
    }
    for (const dep of shipped.get(member) ?? []) {
      const depName = name(dep);
      if (members.has(dep) && !allowed.includes(depName)) {
        errors.push(`${crate} -> ${depName}: dependency not allowed by the crate dependency rules`);
      }
      if (crate !== "chromavel-wasm" && WEB_BINDINGS.includes(depName)) {
        errors.push(`${crate} -> ${depName}: only chromavel-wasm may depend on web bindings`);
      }
    }
  }

  const core = metadata.workspace_members.find((id) => name(id) === "chromavel-core");
  if (core !== undefined) {
    const reached = new Set<string>();
    const stack = [...(normal.get(core) ?? [])];
    for (let id = stack.pop(); id !== undefined; id = stack.pop()) {
      if (!reached.has(id)) {
        reached.add(id);
        stack.push(...(normal.get(id) ?? []));
      }
    }
    for (const id of reached) {
      if (CORE_FORBIDDEN.includes(name(id))) {
        errors.push(
          `chromavel-core reaches ${name(id)}: the core has no GPU, codec, platform, clock or randomness dependencies`,
        );
      }
    }
  }
  return errors.sort();
}

if (import.meta.main) {
  const output = execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  const errors = checkCrateDeps(JSON.parse(output) as Metadata);
  for (const error of errors) {
    console.error(error);
  }
  console.error(`Crate dependency rules: ${String(errors.length)} violations.`);
  exit(errors.length === 0 ? 0 : 1);
}
