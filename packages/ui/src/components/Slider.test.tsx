// SPEC-EDT-010 T-5: Slider.
import { fireEvent, render, screen } from "@testing-library/react";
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

// SPEC-IMG-001 T-25: the larger step, the reset value, the double-click, cancelling and the
// value text.

test.each([
  // min, max, step, start, [ArrowRight, Shift+ArrowRight, PageUp, PageDown, Shift+ArrowLeft, End]
  [-100, 100, 1, 0, [1, 21, 41, 21, 1, 100]],
  [-5, 5, 0.01, 0, [0.01, 1.01, 2.01, 1.01, 0.01, 5]],
  [0, 100, 1, 50, [51, 61, 71, 61, 51, 100]],
] as const)("t25 steps of a %d … %d slider by %d", async (min, max, step, start, expected) => {
  const user = userEvent.setup();
  const values: number[] = [];
  render(
    <Slider
      label="Amount"
      defaultValue={start}
      minValue={min}
      maxValue={max}
      step={step}
      onChange={(value) => values.push(value)}
    />,
  );
  await user.tab();
  for (const keys of [
    "{ArrowRight}",
    "{Shift>}{ArrowRight}{/Shift}",
    "{PageUp}",
    "{PageDown}",
    "{Shift>}{ArrowLeft}{/Shift}",
    "{End}",
  ]) {
    await user.keyboard(keys);
  }
  expect(values.map((value) => Math.round(value * 100) / 100)).toEqual(expected);
});

test("t25 Home goes to the reset value when one is given, and to the minimum otherwise", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const { unmount } = render(
    <Slider
      label="Amount"
      defaultValue={40}
      minValue={-100}
      maxValue={100}
      resetValue={0}
      onChange={onChange}
    />,
  );
  await user.tab();
  await user.keyboard("{Home}");
  expect(onChange).toHaveBeenLastCalledWith(0);
  unmount();
  const onReset = vi.fn();
  const { unmount: second } = render(
    <Slider
      label="Amount"
      value={40}
      minValue={-100}
      maxValue={100}
      resetValue={0}
      onReset={onReset}
      onChange={onChange}
    />,
  );
  onChange.mockClear();
  await user.tab();
  await user.keyboard("{Home}");
  expect(onReset).toHaveBeenCalledTimes(1);
  expect(onChange).not.toHaveBeenCalled();
  second();
  render(<Slider label="Amount" defaultValue={40} minValue={-100} onChange={onChange} />);
  await user.tab();
  await user.keyboard("{Home}");
  expect(onChange).toHaveBeenLastCalledWith(-100);
});

function thumbOf(slider: HTMLElement): HTMLElement {
  const thumb = slider.closest("[class*='thumb']");
  if (!(thumb instanceof HTMLElement)) throw new Error("no thumb");
  return thumb;
}

test("t25 a double-click on the thumb resets once; a press and release changes nothing", async () => {
  const user = userEvent.setup();
  const onReset = vi.fn();
  const onChange = vi.fn();
  const onChangeEnd = vi.fn();
  render(
    <Slider
      label="Amount"
      value={40}
      minValue={-100}
      maxValue={100}
      resetValue={0}
      onReset={onReset}
      onChange={onChange}
      onChangeEnd={onChangeEnd}
    />,
  );
  const thumb = thumbOf(screen.getByRole("slider", { name: "Amount" }));
  await user.pointer({ keys: "[MouseLeft]", target: thumb });
  expect(onReset).not.toHaveBeenCalled();
  expect(onChange).not.toHaveBeenCalled();
  await user.dblClick(thumb);
  expect(onReset).toHaveBeenCalledTimes(1);
  expect(onChange).not.toHaveBeenCalled();
});

test("t25 Escape during a pointer drag cancels it, and the rest of the press changes nothing", () => {
  const onChange = vi.fn();
  const onChangeEnd = vi.fn();
  const onCancel = vi.fn();
  render(
    <Slider
      label="Amount"
      value={0}
      minValue={-100}
      maxValue={100}
      onChange={onChange}
      onChangeEnd={onChangeEnd}
      onCancel={onCancel}
    />,
  );
  const thumb = thumbOf(screen.getByRole("slider", { name: "Amount" }));
  fireEvent.pointerDown(thumb, { pointerId: 1, pointerType: "mouse", button: 0, clientX: 0 });
  fireEvent.pointerMove(window, { pointerId: 1, pointerType: "mouse", clientX: 10 });
  expect(onChange).toHaveBeenCalled();
  onChange.mockClear();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(onCancel).toHaveBeenCalledTimes(1);
  fireEvent.pointerMove(window, { pointerId: 1, pointerType: "mouse", clientX: 30 });
  fireEvent.pointerUp(window, { pointerId: 1, pointerType: "mouse", button: 0, clientX: 30 });
  expect(onChange).not.toHaveBeenCalled();
  expect(onChangeEnd).not.toHaveBeenCalled();
  expect(onCancel).toHaveBeenCalledTimes(1);
});

test("t25 a key step ends as a keyboard change; Escape on the thumb cancels", async () => {
  const user = userEvent.setup();
  const onChangeEnd = vi.fn();
  const onCancel = vi.fn();
  render(
    <Slider
      label="Amount"
      defaultValue={0}
      minValue={-100}
      maxValue={100}
      onChangeEnd={onChangeEnd}
      onCancel={onCancel}
    />,
  );
  await user.tab();
  await user.keyboard("{ArrowRight}");
  expect(onChangeEnd).toHaveBeenLastCalledWith(1, "keyboard");
  await user.keyboard("{Escape}");
  expect(onCancel).toHaveBeenCalledTimes(1);
});

test("t25 the value text and the description reach the slider", () => {
  render(
    <>
      <p id="changed">Changed from default</p>
      <Slider
        label="Exposure"
        value={0.4}
        minValue={-5}
        maxValue={5}
        step={0.01}
        valueText="plus 0.4 stops"
        describedBy="changed"
      />
    </>,
  );
  const slider = screen.getByRole("slider", { name: "Exposure" });
  expect(slider.getAttribute("aria-valuetext")).toBe("plus 0.4 stops");
  expect(slider.getAttribute("aria-describedby")).toContain("changed");
});
