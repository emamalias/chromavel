// SPEC-EDT-010 T-3: the lint rule against hard-coded user-visible strings.
import { Linter } from "eslint";
import tseslint from "typescript-eslint";
import { expect, test } from "vitest";

import { noHardCodedStrings, TEXT_ATTRIBUTES } from "./no-hard-coded-strings.ts";

function violations(code: string): number {
  const linter = new Linter({ configType: "flat" });
  return linter.verify(
    code,
    [
      {
        files: ["**/*.tsx"],
        languageOptions: {
          parser: tseslint.parser,
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        rules: noHardCodedStrings,
      },
    ],
    "fixture.tsx",
  ).length;
}

test("t3 text between tags is rejected", () => {
  expect(violations(`const a = <p>Hello</p>;`)).toBe(1);
  expect(violations(`const a = <>Hello</>;`)).toBe(1);
  expect(violations(`const a = <p>{t("a")} ·</p>;`)).toBe(1);
});

test("t3 string literals as children are rejected", () => {
  expect(violations(`const a = <p>{"Hello"}</p>;`)).toBe(1);
  expect(violations(`const a = <p>{\`Hello \${name}\`}</p>;`)).toBe(1);
});

test.each(TEXT_ATTRIBUTES)("t3 a string literal in %s is rejected", (name) => {
  expect(violations(`const a = <x ${name}="Hello" />;`)).toBe(1);
  expect(violations(`const a = <x ${name}={"Hello"} />;`)).toBe(1);
});

test("t3 messages, whitespace and non-text attributes pass", () => {
  expect(
    violations(`const a = (
      <p className="x" id="y" data-testid="z" aria-labelledby="w">
        {t("a")}{" "}
        <span title={t("b")}>{count}</span>
      </p>
    );`),
  ).toBe(0);
});
