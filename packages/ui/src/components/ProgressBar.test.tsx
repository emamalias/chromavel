// @vitest-environment jsdom
// ProgressBar (SPEC-EXP-001 TR-12): a labeled progress bar whose value text is what
// assistive technology reads, determinate or indeterminate.
import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { ProgressBar } from "./ProgressBar";

test("a determinate bar exposes its value and value text", async () => {
  const { container } = render(
    <ProgressBar label="Export progress" valueText="Rendering… 40%" value={40} />,
  );
  const bar = screen.getByRole("progressbar", { name: "Export progress" });
  expect(bar.getAttribute("aria-valuenow")).toBe("40");
  expect(bar.getAttribute("aria-valuetext")).toBe("Rendering… 40%");
  expect(screen.getByText("Rendering… 40%")).toBeTruthy();
  await expectNoAxeViolations(container);
});

test("an indeterminate bar has no value, and its value text is read and shown", async () => {
  const { container } = render(
    <ProgressBar label="Export progress" valueText="Encoding…" isIndeterminate />,
  );
  const bar = screen.getByRole("progressbar", { name: "Export progress" });
  expect(bar.hasAttribute("aria-valuenow")).toBe(false);
  expect(bar.getAttribute("aria-valuetext")).toBe("Encoding…");
  expect(screen.getByText("Encoding…")).toBeTruthy();
  await expectNoAxeViolations(container);
});
