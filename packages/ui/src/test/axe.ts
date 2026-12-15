// Runs axe-core on rendered components (SPEC-EDT-010 T-5). jsdom does no layout, so color
// contrast is left to the browser tests (T-11); a component rendered alone is not inside a
// landmark, so the page-level `region` rule is off too.
import axe from "axe-core";
import { expect } from "vitest";

export async function expectNoAxeViolations(context: Element = document.body): Promise<void> {
  const results = await axe.run(context, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(
    results.violations.map(({ id, help, nodes }) => `${id}: ${help} (${String(nodes.length)})`),
  ).toEqual([]);
}
