// SPEC-EDT-006 T-12: ColorField with its picker, and Switch.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import type { Rgba } from "./color";
import { ColorField, type ColorFieldProps } from "./ColorField";
import { STEP_BURST_MS } from "./NumberField";
import { Switch } from "./Switch";

const labels = {
  hex: "Fill color hex code",
  area: "Saturation and brightness",
  hue: "Hue",
  alpha: "Opacity",
  recent: "Recent colors",
};

const GREY: Rgba = [0xd9 / 255, 0xd9 / 255, 0xd9 / 255, 1];

function renderField(props: Partial<ColorFieldProps> = {}) {
  return render(
    <ColorField
      label="Fill"
      accessibleName="Fill color"
      labels={labels}
      value={GREY}
      mixedLabel="Mixed"
      invalidMessage="Enter a hex color such as #D9D9D9."
      {...props}
    />,
  );
}

/** The field's own hex input; the picker has another. */
const hexField = () => {
  const [input] = screen.getAllByRole<HTMLInputElement>("textbox", { name: labels.hex });
  if (input === undefined) {
    throw new Error("no hex field");
  }
  return input;
};

beforeEach(() => {
  // jsdom does no layout: give the picker's area and tracks a size.
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    x: 0,
    y: 0,
    top: 0,
    left: 0,
    right: 100,
    bottom: 100,
    width: 100,
    height: 100,
    toJSON: () => ({}),
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("t12 the swatch and hex code of a color, with and without alpha", async () => {
  const { rerender } = renderField();
  expect(screen.getByRole("button", { name: "Fill color, #D9D9D9" })).toBeDefined();
  expect(hexField().value).toBe("#D9D9D9");
  await expectNoAxeViolations();
  rerender(
    <ColorField
      label="Fill"
      accessibleName="Fill color"
      labels={labels}
      value={[1, 0, 0, 0.5]}
      allowAlpha
    />,
  );
  expect(screen.getByRole("button", { name: "Fill color, #FF000080" })).toBeDefined();
  expect(hexField().value).toBe("#FF000080");
});

test("t12 hex codes of 3, 4, 6 and 8 digits; an invalid code", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const onInvalid = vi.fn();
  renderField({ onChange, onInvalid, allowAlpha: true });
  const input = hexField();
  for (const [text, color] of [
    ["#f00", [1, 0, 0, 1]],
    ["0f08", [0, 1, 0, 0x88 / 255]],
    ["#0000FF", [0, 0, 1, 1]],
    ["000000cc", [0, 0, 0, 0xcc / 255]],
  ] as const) {
    await user.clear(input);
    await user.type(input, `${text}{Enter}`);
    expect(onChange).toHaveBeenLastCalledWith(color);
  }
  // The same color commits nothing.
  await user.clear(input);
  await user.type(input, "d9d9d9{Enter}");
  expect(onChange).toHaveBeenCalledTimes(4);

  await user.clear(input);
  await user.type(input, "#12{Enter}");
  expect(onInvalid).toHaveBeenCalledTimes(1);
  expect(input.value).toBe("#D9D9D9");
  const message = screen.getByText("Enter a hex color such as #D9D9D9.");
  expect(input.getAttribute("aria-describedby")).toBe(message.id);
  await user.type(input, "a");
  expect(screen.queryByText("Enter a hex color such as #D9D9D9.")).toBeNull();
  await user.keyboard("{Escape}");
  expect(input.value).toBe("#D9D9D9");
});

test("t12 a transparent code is invalid where transparency is not allowed", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const onInvalid = vi.fn();
  renderField({ onChange, onInvalid });
  const input = hexField();
  await user.clear(input);
  await user.type(input, "#f008{Enter}");
  expect(onChange).not.toHaveBeenCalled();
  expect(onInvalid).toHaveBeenCalledTimes(1);
  await user.clear(input);
  await user.type(input, "#f00f{Enter}");
  expect(onChange).toHaveBeenLastCalledWith([1, 0, 0, 1]);
});

test("t12 the popover's roles and names; Escape without a drag closes it", async () => {
  const user = userEvent.setup();
  renderField({ allowAlpha: true });
  const swatch = screen.getByRole("button", { name: "Fill color, #D9D9D9" });
  await user.click(swatch);
  const dialog = screen.getByRole("dialog", { name: "Fill color" });
  // The area is one two-dimensional slider, named for saturation and brightness.
  const area = within(dialog).getByRole("slider", { name: new RegExp(labels.area) });
  expect(area.getAttribute("aria-roledescription")).toBe("2D slider");
  expect(within(dialog).getByRole("slider", { name: labels.hue })).toBeDefined();
  expect(within(dialog).getByRole("slider", { name: labels.alpha })).toBeDefined();
  expect(within(dialog).getByRole("textbox", { name: labels.hex })).toBeDefined();
  // No recent colors, no list.
  expect(within(dialog).queryByRole("list")).toBeNull();
  await expectNoAxeViolations(dialog);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(swatch);
  });
});

test("t12 the hue slider by keyboard: a run of steps is one edit", async () => {
  const user = userEvent.setup();
  const onEditStart = vi.fn();
  const onEditChange = vi.fn();
  const onEditEnd = vi.fn();
  const onChange = vi.fn();
  renderField({ value: [1, 0, 0, 1], onEditStart, onEditChange, onEditEnd, onChange });
  await user.click(screen.getByRole("button", { name: /Fill color/ }));
  const hue = screen.getByRole("slider", { name: labels.hue });
  vi.useFakeTimers();
  act(() => {
    hue.focus();
  });
  fireEvent.keyDown(hue, { key: "ArrowRight" });
  fireEvent.keyUp(hue, { key: "ArrowRight" });
  fireEvent.keyDown(hue, { key: "ArrowRight" });
  fireEvent.keyUp(hue, { key: "ArrowRight" });
  expect(onEditStart).toHaveBeenCalledTimes(1);
  expect(onEditChange).toHaveBeenCalledTimes(2);
  const [r, g, b, a] = onEditChange.mock.lastCall?.[0] as Rgba;
  expect(r).toBe(1);
  expect(g).toBeGreaterThan(0);
  expect(b).toBe(0);
  expect(a).toBe(1);
  act(() => {
    vi.advanceTimersByTime(STEP_BURST_MS - 1);
  });
  expect(onEditEnd).not.toHaveBeenCalled();
  act(() => {
    vi.advanceTimersByTime(1);
  });
  expect(onEditEnd).toHaveBeenCalledWith(false);
  expect(onEditEnd).toHaveBeenCalledTimes(1);
  expect(onChange).not.toHaveBeenCalled();
});

function areaOf(dialog: HTMLElement): HTMLElement {
  const area = dialog.querySelector<HTMLElement>("[class*=colorArea]");
  if (area === null) {
    throw new Error("no area");
  }
  return area;
}

test("t12 the area by pointer: a drag is one edit, committed on release", async () => {
  const user = userEvent.setup();
  const onEditStart = vi.fn();
  const onEditChange = vi.fn();
  const onEditEnd = vi.fn();
  renderField({ value: [1, 0, 0, 1], onEditStart, onEditChange, onEditEnd });
  await user.click(screen.getByRole("button", { name: /Fill color/ }));
  const area = areaOf(screen.getByRole("dialog"));
  fireEvent.pointerDown(area, {
    pointerId: 1,
    pointerType: "mouse",
    button: 0,
    clientX: 100,
    clientY: 0,
    pageX: 100,
    pageY: 0,
  });
  fireEvent.pointerMove(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 50,
    clientY: 50,
    pageX: 50,
    pageY: 50,
  });
  fireEvent.pointerMove(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 100,
    clientY: 50,
    pageX: 100,
    pageY: 50,
  });
  expect(onEditStart).toHaveBeenCalledTimes(1);
  expect(onEditChange.mock.calls.length).toBeGreaterThanOrEqual(2);
  expect(onEditEnd).not.toHaveBeenCalled();
  fireEvent.pointerUp(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 100,
    clientY: 50,
    pageX: 100,
    pageY: 50,
  });
  expect(onEditEnd).toHaveBeenCalledTimes(1);
  expect(onEditEnd).toHaveBeenLastCalledWith(false);
  // Half brightness, full saturation: a dark red.
  const [r, g, b] = onEditChange.mock.lastCall?.[0] as Rgba;
  expect(r).toBeCloseTo(0.5, 1);
  expect(g).toBe(0);
  expect(b).toBe(0);
});

test("t12 Escape during a drag cancels it and keeps the popover open", async () => {
  const user = userEvent.setup();
  const onEditStart = vi.fn();
  const onEditChange = vi.fn();
  const onEditEnd = vi.fn();
  renderField({ value: [1, 0, 0, 1], onEditStart, onEditChange, onEditEnd });
  await user.click(screen.getByRole("button", { name: /Fill color/ }));
  const dialog = screen.getByRole("dialog");
  const area = areaOf(dialog);
  fireEvent.pointerDown(area, {
    pointerId: 1,
    pointerType: "mouse",
    button: 0,
    clientX: 50,
    clientY: 50,
    pageX: 50,
    pageY: 50,
  });
  fireEvent.pointerMove(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 60,
    clientY: 60,
    pageX: 60,
    pageY: 60,
  });
  fireEvent.keyDown(document.activeElement ?? window, { key: "Escape" });
  expect(onEditEnd).toHaveBeenCalledWith(true);
  const changes = onEditChange.mock.calls.length;
  fireEvent.pointerMove(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 70,
    clientY: 70,
    pageX: 70,
    pageY: 70,
  });
  fireEvent.pointerUp(window, {
    pointerId: 1,
    pointerType: "mouse",
    clientX: 70,
    clientY: 70,
    pageX: 70,
    pageY: 70,
  });
  expect(onEditChange).toHaveBeenCalledTimes(changes);
  expect(onEditEnd).toHaveBeenCalledTimes(1);
  expect(screen.getByRole("dialog")).toBeDefined();
  expect(hexField().value).toBe("#FF0000");
});

test("t12 mixed: a divided swatch, the word, and a typed code gives every target the color", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  renderField({ value: null, isMixed: true, onChange });
  const swatch = screen.getByRole("button", { name: "Fill color, Mixed" });
  expect(swatch.querySelector("[class*=swatchMixed]")).not.toBeNull();
  const input = hexField();
  expect(input.value).toBe("");
  expect(input.placeholder).toBe("Mixed");
  // An empty mixed field committed stays mixed.
  await user.click(input);
  await user.tab();
  expect(onChange).not.toHaveBeenCalled();
  await user.click(input);
  await user.keyboard("#D9D9D9{Enter}");
  expect(onChange).toHaveBeenCalledWith(GREY);
});

test("t12 no value: the field is disabled", () => {
  renderField({ value: null });
  expect(hexField().disabled).toBe(true);
  // Named for its parameter alone: no color, and not mixed.
  expect(screen.getByRole("button", { name: "Fill color" }).hasAttribute("disabled")).toBe(true);
});

test("t12 recent swatches are shown and pressed", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  renderField({
    onChange,
    recentColors: [
      [1, 0, 0, 1],
      [0, 0, 1, 0.5],
    ],
  });
  await user.click(screen.getByRole("button", { name: /Fill color/ }));
  const list = screen.getByRole("list", { name: labels.recent });
  const buttons = within(list).getAllByRole("button");
  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
    "#FF0000",
    "#0000FF80",
  ]);
  await user.click(within(list).getByRole("button", { name: "#FF0000" }));
  expect(onChange).toHaveBeenCalledWith([1, 0, 0, 1]);
});

test("t12 Switch: on, off and indeterminate", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const { rerender } = render(
    <Switch label="Fill" labelHidden isSelected={false} onChange={onChange} />,
  );
  const input = screen.getByRole<HTMLInputElement>("checkbox", { name: "Fill" });
  expect(input.checked).toBe(false);
  await user.click(input);
  expect(onChange).toHaveBeenLastCalledWith(true);
  rerender(<Switch label="Fill" labelHidden isSelected onChange={onChange} />);
  expect(input.checked).toBe(true);
  await user.click(input);
  expect(onChange).toHaveBeenLastCalledWith(false);
  // Mixed: indeterminate, and pressing turns it on.
  rerender(<Switch label="Fill" labelHidden isSelected isIndeterminate onChange={onChange} />);
  expect(input.indeterminate).toBe(true);
  await user.click(input);
  expect(onChange).toHaveBeenLastCalledWith(true);
  await expectNoAxeViolations();
  rerender(<Switch label="Stroke" isDisabled />);
  const stroke = screen.getByRole<HTMLInputElement>("checkbox", { name: "Stroke" });
  expect(stroke.disabled).toBe(true);
  expect(screen.getByText("Stroke")).toBeDefined();
});
