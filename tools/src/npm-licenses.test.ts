// Tests for the npm license policy (T-0015, M1.2).
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { allowListFromDenyToml, checkNpmLicenses, satisfies } from "./npm-licenses.ts";

const allow = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception"];
const isAllowed = (license: string) => allow.includes(license);

test.each([
  ["MIT", true],
  ["GPL-3.0-only", false],
  ["(MIT OR GPL-3.0-only)", true],
  ["MIT AND GPL-3.0-only", false],
  ["MIT AND (Apache-2.0 OR GPL-2.0)", true],
  ["Apache-2.0 WITH LLVM-exception", true],
  ["Unknown", false],
])("SPDX expression %s allowed: %s", (expression, expected) => {
  expect(satisfies(expression, isAllowed)).toBe(expected);
});

test("a package with a disallowed license fails; exceptions apply only to the named package", () => {
  const report = {
    MIT: [{ name: "ok", versions: ["1.0.0"] }],
    "GPL-3.0-only": [{ name: "copyleft", versions: ["2.0.0"] }],
    "CC-BY-4.0": [
      { name: "caniuse-lite", versions: ["1.0.0"] },
      { name: "other-data", versions: ["1.0.0"] },
    ],
  };
  expect(checkNpmLicenses(report, allow)).toEqual([
    'copyleft@2.0.0: license "GPL-3.0-only" is not allowed',
    'other-data@1.0.0: license "CC-BY-4.0" is not allowed',
  ]);
});

test("the allow-list is read from the repository's deny.toml", () => {
  const list = allowListFromDenyToml(
    readFileSync(new URL("../../deny.toml", import.meta.url), "utf8"),
  );
  expect(list).toContain("MIT");
  expect(list).toContain("MPL-2.0");
  expect(list.some((license) => license.includes("GPL"))).toBe(false);
});
