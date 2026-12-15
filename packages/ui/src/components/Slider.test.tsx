// SPEC-EDT-010 T-5: Slider.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Slider } from "./Slider";

test("t5 arrow keys step, Home and End reach the limits, and the value is shown", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <Slider
      label="Opacity"
      defaultValue={50}
      minValue={0}
      maxValue={100}
      step={5}
      formatOptions={{ style: "unit", unit: "percent" }}
      onChange={onChange}
    />,
  );
  const slider = screen.getByRole("slider", { name: "Opacity" });
  await user.tab();
  expect(document.activeElement).toBe(slider);
  await user.keyboard("{ArrowRight}");
  expect(onChange).toHaveBeenLastCalledWith(55);
  await user.keyboard("{ArrowLeft}{ArrowLeft}");
  expect(onChange).toHaveBeenLastCalledWith(45);
  await user.keyboard("{End}");
  expect(onChange).toHaveBeenLastCalledWith(100);
  await user.keyboard("{Home}");
  expect(onChange).toHaveBeenLastCalledWith(0);
  expect(screen.getByText("0%")).toBeDefined();
  await expectNoAxeViolations();
});

test("t5 a disabled slider does not change", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<Slider label="Opacity" defaultValue={50} isDisabled onChange={onChange} />);
  await user.tab();
  await user.keyboard("{ArrowRight}");
  expect(onChange).not.toHaveBeenCalled();
  expect(screen.getByRole("slider", { name: "Opacity" }).hasAttribute("disabled")).toBe(true);
});
