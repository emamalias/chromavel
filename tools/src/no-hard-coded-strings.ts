// ESLint rule configuration that rejects user-visible strings written directly in JSX
// (SPEC-EDT-010 TR-9, NFR-94): text between tags, string literals as children, and string
// literals in attributes that carry visible or accessible text. Every such string comes
// from a message catalog instead. Used by eslint.config.js for `.tsx` files outside tests.

import type { Linter } from "eslint";

/** Attributes whose value is shown to users or read by assistive technology. */
export const TEXT_ATTRIBUTES = [
  "aria-label",
  "aria-description",
  "title",
  "placeholder",
  "alt",
  "label",
] as const;

const message = 'User-visible strings come from the message catalog (NFR-94): use t("…") instead.';
const attribute = `JSXAttribute[name.name=/^(${TEXT_ATTRIBUTES.join("|")})$/]`;
const stringLiteral = ":matches(Literal[value=/\\S/], TemplateLiteral)";

export const noHardCodedStrings: Linter.RulesRecord = {
  "no-restricted-syntax": [
    "error",
    { selector: "JSXText[value=/\\S/]", message },
    {
      selector: `:matches(JSXElement, JSXFragment) > JSXExpressionContainer > ${stringLiteral}`,
      message,
    },
    { selector: `${attribute} > Literal`, message },
    { selector: `${attribute} > JSXExpressionContainer > ${stringLiteral}`, message },
  ],
};
