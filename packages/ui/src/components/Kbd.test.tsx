// @vitest-environment jsdom
// Kbd (SPEC-EDT-008 FR-41): one `kbd` element; the label as shown is hidden from assistive
// technology, which reads the spoken words instead.
import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Kbd } from "./Kbd";

test("a key shows its label and is read as words", async () => {
  const { container } = render(<Kbd label="⇧⌘V" spoken="Shift plus Command plus V" />);
  const kbd = container.querySelector("kbd");
  expect(kbd).not.toBeNull();
  expect(kbd?.querySelector('[aria-hidden="true"]')?.textContent).toBe("⇧⌘V");
  const spoken = Array.from(kbd?.children ?? []).filter(
    (child) => child.getAttribute("aria-hidden") !== "true",
  );
  expect(spoken.map((child) => child.textContent)).toEqual(["Shift plus Command plus V"]);
  await expectNoAxeViolations(container);
});
