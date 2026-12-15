// License policy for npm packages (T-0015). The allow-list is the one in
// deny.toml, so Rust and npm dependencies follow one policy
// (docs/development/development-guidelines.md#adding-a-dependency).
//
// Usage: node tools/src/npm-licenses.ts   (runs `pnpm licenses list --json` in the current directory)

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { exit } from "node:process";

/**
 * Packages allowed under a license outside the allow-list. Each names one package and one
 * license, with the reason; add entries only in a reviewed change.
 */
export const EXCEPTIONS: readonly { name: string; license: string; reason: string }[] = [
  {
    name: "argparse",
    license: "Python-2.0",
    reason: "Permissive; development tooling only (ESLint), not shipped",
  },
  {
    name: "caniuse-lite",
    license: "CC-BY-4.0",
    reason: "Browser support data; development tooling only, not shipped",
  },
  {
    name: "minimatch",
    license: "BlueOak-1.0.0",
    reason: "Permissive; development tooling only, not shipped",
  },
  {
    name: "@isaacs/nonrecursive-glob-match",
    license: "BlueOak-1.0.0",
    reason: "Permissive; development tooling only, not shipped",
  },
  {
    name: "lru-cache",
    license: "BlueOak-1.0.0",
    reason: "Permissive; development tooling only (jsdom for component tests), not shipped",
  },
  {
    name: "language-subtag-registry",
    license: "CC0-1.0",
    reason: "Public-domain data; development tooling only (eslint-plugin-jsx-a11y)",
  },
];

/** Reads the `[licenses] allow` list from deny.toml. */
export function allowListFromDenyToml(toml: string): string[] {
  const section = /^\[licenses\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(toml)?.[1] ?? "";
  const list = /^allow\s*=\s*\[([\s\S]*?)\]/m.exec(section)?.[1];
  if (list === undefined) {
    throw new Error("deny.toml has no [licenses] allow list");
  }
  return [...list.matchAll(/"([^"]+)"/g)].map((m) => m[1] ?? "");
}

/** Evaluates an SPDX license expression (`OR`, `AND`, parentheses) against the allowed licenses. */
export function satisfies(expression: string, allowed: (license: string) => boolean): boolean {
  const tokens = expression.replace(/[()]/g, " $& ").trim().split(/\s+/);
  let at = 0;
  const peek = (): string | undefined => tokens[at];
  const primary = (): boolean => {
    const token = tokens[at++];
    if (token === "(") {
      const value = or();
      at++; // ")"
      return value;
    }
    let license = token ?? "";
    if (peek() === "WITH") {
      license = `${license} WITH ${tokens[at + 1] ?? ""}`;
      at += 2;
    }
    return allowed(license);
  };
  const and = (): boolean => {
    let value = primary();
    while (peek() === "AND") {
      at++;
      value = primary() && value;
    }
    return value;
  };
  const or = (): boolean => {
    let value = and();
    while (peek() === "OR") {
      at++;
      value = and() || value;
    }
    return value;
  };
  return or();
}

/** `pnpm licenses list --json` output: packages grouped by license expression. */
export type LicenseReport = Record<string, { name: string; versions: string[] }[]>;

/** Returns one message per package whose license is not allowed. */
export function checkNpmLicenses(report: LicenseReport, allowList: readonly string[]): string[] {
  const errors: string[] = [];
  for (const [expression, packages] of Object.entries(report)) {
    for (const pkg of packages) {
      const allowed = (license: string): boolean =>
        allowList.includes(license) ||
        EXCEPTIONS.some((e) => e.name === pkg.name && e.license === license);
      if (!satisfies(expression, allowed)) {
        errors.push(
          `${pkg.name}@${pkg.versions.join(",")}: license "${expression}" is not allowed`,
        );
      }
    }
  }
  return errors.sort();
}

if (import.meta.main) {
  const allowList = allowListFromDenyToml(readFileSync("deny.toml", "utf8"));
  const output = execFileSync("pnpm", ["licenses", "list", "--json"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const errors = checkNpmLicenses(JSON.parse(output) as LicenseReport, allowList);
  for (const error of errors) {
    console.error(error);
  }
  console.error(`npm license policy: ${String(errors.length)} violations.`);
  exit(errors.length === 0 ? 0 : 1);
}
