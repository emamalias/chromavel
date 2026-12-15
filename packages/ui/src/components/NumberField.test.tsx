// SPEC-EDT-010 T-5: NumberField.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { NumberField } from "./NumberField";

test("t5 arrow keys step within limits, typed values commit on blur, and steppers are named", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <>
      <NumberField label="Width" defaultValue={10} minValue={0} maxValue={12} onChange={onChange} />
      <button type="button">Elsewhere</button>
    </>,
  );
  const input = screen.getByRole("textbox", { name: "Width" });
  await user.tab();
  expect(document.activeElement).toBe(input);
  await user.keyboard("{ArrowUp}");
  expect(onChange).toHaveBeenLastCalledWith(11);
  await user.keyboard("{ArrowUp}{ArrowUp}");
  expect(onChange).toHaveBeenLastCalledWith(12);
  await user.keyboard("{ArrowDown}");
  expect(onChange).toHaveBeenLastCalledWith(11);
  await user.clear(input);
  await user.type(input, "5");
  await user.tab();
  expect(onChange).toHaveBeenLastCalledWith(5);
  // React Aria names the stepper buttons in the active locale (open question 6).
  expect(screen.getAllByRole("button", { name: /Increase|Decrease/ })).toHaveLength(2);
  await expectNoAxeViolations();
});

test("t5 an invalid number field shows its error message", () => {
  render(
    <NumberField label="Width" value={-1} isInvalid errorMessage="Enter a positive number." />,
  );
  expect(screen.getByRole("textbox", { name: "Width" }).getAttribute("aria-invalid")).toBe("true");
  expect(screen.getByText("Enter a positive number.")).toBeDefined();
});
