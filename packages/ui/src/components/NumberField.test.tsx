// SPEC-EDT-010 T-5 and SPEC-EDT-006 T-11: NumberField.
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { NumberField, type NumberFieldProps, STEP_BURST_MS } from "./NumberField";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** A field whose value follows its commits, as the engine's would. */
function Controlled(props: Omit<NumberFieldProps, "value"> & { initial: number | null }) {
  const { initial, onChange, ...rest } = props;
  const [value, setValue] = useState(initial);
  return (
    <NumberField
      {...rest}
      value={value}
      onChange={(next) => {
        setValue(next);
        onChange?.(next);
      }}
    />
  );
}

const field = (name = "Width") => screen.getByRole<HTMLInputElement>("spinbutton", { name });

test("t5 arrow keys step within limits, typed values commit on blur, and steppers are named", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <>
      <NumberField
        label="Width"
        defaultValue={10}
        minValue={0}
        maxValue={12}
        onChange={onChange}
        incrementLabel="Increase width"
        decrementLabel="Decrease width"
      />
      <button type="button">Elsewhere</button>
    </>,
  );
  const input = field();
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
  await user.click(screen.getByRole("button", { name: "Increase width" }));
  expect(onChange).toHaveBeenLastCalledWith(6);
  await user.click(screen.getByRole("button", { name: "Decrease width" }));
  expect(onChange).toHaveBeenLastCalledWith(5);
  await expectNoAxeViolations();
});

test("t5 an invalid number field shows its error message", () => {
  render(
    <NumberField label="Width" value={-1} isInvalid errorMessage="Enter a positive number." />,
  );
  const input = field();
  expect(input.getAttribute("aria-invalid")).toBe("true");
  const message = screen.getByText("Enter a positive number.");
  expect(input.getAttribute("aria-describedby")).toBe(message.id);
});

test("t11 role, name, value, limits and unit", async () => {
  render(
    <NumberField
      label="°"
      accessibleName="Rotation"
      value={45}
      minValue={-360}
      maxValue={360}
      unit="°"
    />,
  );
  const input = field("Rotation");
  expect(input.value).toBe("45°");
  expect(input.getAttribute("aria-valuenow")).toBe("45");
  expect(input.getAttribute("aria-valuemin")).toBe("-360");
  expect(input.getAttribute("aria-valuemax")).toBe("360");
  expect(input.getAttribute("aria-valuetext")).toBe("45°");
  await expectNoAxeViolations();
});

test("t11 Enter and blur commit an expression, clamped and rounded; Escape discards", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <>
      <Controlled
        label="Width"
        initial={100}
        minValue={1}
        maxValue={1000}
        precision={2}
        onChange={onChange}
      />
      <button type="button">Elsewhere</button>
    </>,
  );
  const input = field();
  await user.click(input);
  // Focus selects the text, so typing replaces it.
  await user.keyboard("120+16{Enter}");
  expect(onChange).toHaveBeenLastCalledWith(136);
  expect(input.value).toBe("136");
  expect(document.activeElement).toBe(input);
  expect([input.selectionStart, input.selectionEnd]).toEqual([0, 3]);

  await user.clear(input);
  await user.type(input, "10/3");
  await user.tab();
  expect(onChange).toHaveBeenLastCalledWith(3.33);

  await user.click(input);
  await user.clear(input);
  await user.type(input, "-5{Enter}");
  expect(onChange).toHaveBeenLastCalledWith(1);
  await user.clear(input);
  await user.type(input, "5000{Enter}");
  expect(onChange).toHaveBeenLastCalledWith(1000);

  await user.clear(input);
  await user.type(input, "7{Escape}");
  expect(input.value).toBe("1000");
  await user.tab();
  expect(onChange).toHaveBeenCalledTimes(4);
});

test("t11 an unchanged value commits nothing", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<Controlled label="Width" initial={100} precision={0} onChange={onChange} />);
  const input = field();
  await user.click(input);
  await user.keyboard("100.2{Enter}");
  await user.clear(input);
  await user.type(input, "50+50{Enter}");
  expect(onChange.mock.calls).toEqual([]);
});

test("t11 invalid text restores the value and shows the tied message until the next edit", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const onInvalid = vi.fn();
  render(
    <Controlled
      label="Width"
      initial={100}
      invalidMessage="Enter a number or a calculation such as 120+16."
      onInvalid={onInvalid}
      onChange={onChange}
    />,
  );
  const input = field();
  await user.click(input);
  await user.keyboard("abc{Enter}");
  expect(onChange).not.toHaveBeenCalled();
  expect(onInvalid).toHaveBeenCalledTimes(1);
  expect(input.value).toBe("100");
  const message = screen.getByText("Enter a number or a calculation such as 120+16.");
  expect(input.getAttribute("aria-describedby")).toBe(message.id);
  expect(input.getAttribute("aria-invalid")).toBe("true");

  await user.clear(input);
  await user.type(input, "10/0{Enter}");
  expect(onInvalid).toHaveBeenCalledTimes(2);

  await user.type(input, "1");
  expect(screen.queryByText("Enter a number or a calculation such as 120+16.")).toBeNull();
  expect(input.getAttribute("aria-describedby")).toBeNull();
});

test("t11 the invalid message leaves after 5 seconds", () => {
  vi.useFakeTimers();
  render(<Controlled label="Width" initial={100} invalidMessage="Not a number." />);
  const input = field();
  fireEvent.change(input, { target: { value: "x" } });
  fireEvent.keyDown(input, { key: "Enter" });
  expect(screen.getByText("Not a number.")).toBeDefined();
  act(() => {
    vi.advanceTimersByTime(5000);
  });
  expect(screen.queryByText("Not a number.")).toBeNull();
});

test("t11 each stepping key and modifier is one burst of start, changes and end", () => {
  vi.useFakeTimers();
  const onEditStart = vi.fn();
  const onEditChange = vi.fn();
  const onEditEnd = vi.fn();
  const onChange = vi.fn();
  render(
    <NumberField
      label="Width"
      value={10}
      precision={2}
      onChange={onChange}
      onEditStart={onEditStart}
      onEditChange={onEditChange}
      onEditEnd={onEditEnd}
    />,
  );
  const input = field();
  fireEvent.keyDown(input, { key: "ArrowUp" });
  expect(onEditStart).toHaveBeenCalledTimes(1);
  expect(onEditChange).toHaveBeenLastCalledWith(11);
  expect(input.value).toBe("11");
  fireEvent.keyDown(input, { key: "ArrowUp", shiftKey: true });
  expect(onEditChange).toHaveBeenLastCalledWith(21);
  fireEvent.keyDown(input, { key: "ArrowDown", altKey: true });
  expect(onEditChange).toHaveBeenLastCalledWith(20.9);
  fireEvent.keyDown(input, { key: "PageUp" });
  expect(onEditChange).toHaveBeenLastCalledWith(30.9);
  fireEvent.keyDown(input, { key: "PageDown" });
  expect(onEditChange).toHaveBeenLastCalledWith(20.9);
  fireEvent.keyDown(input, { key: "ArrowDown" });
  expect(onEditChange).toHaveBeenLastCalledWith(19.9);
  act(() => {
    vi.advanceTimersByTime(STEP_BURST_MS - 1);
  });
  expect(onEditEnd).not.toHaveBeenCalled();
  act(() => {
    vi.advanceTimersByTime(1);
  });
  expect(onEditStart).toHaveBeenCalledTimes(1);
  expect(onEditEnd).toHaveBeenCalledTimes(1);
  expect(onEditEnd).toHaveBeenLastCalledWith(false);
  expect(onChange).not.toHaveBeenCalled();
  // The field shows the value it is given again.
  expect(input.value).toBe("10");

  // Enter and blur end a burst at once.
  fireEvent.keyDown(input, { key: "ArrowUp" });
  fireEvent.keyDown(input, { key: "Enter" });
  expect(onEditEnd).toHaveBeenCalledTimes(2);
  fireEvent.keyDown(input, { key: "ArrowUp" });
  fireEvent.blur(input);
  expect(onEditEnd).toHaveBeenCalledTimes(3);
  expect(onEditStart).toHaveBeenCalledTimes(3);
});

test("t11 a step within limits, and Alt not below the precision", () => {
  const onEditChange = vi.fn();
  render(
    <NumberField
      label="Sides"
      value={64}
      minValue={3}
      maxValue={64}
      precision={0}
      onEditStart={vi.fn()}
      onEditChange={onEditChange}
    />,
  );
  const input = field("Sides");
  fireEvent.keyDown(input, { key: "ArrowUp" });
  expect(onEditChange).toHaveBeenLastCalledWith(64);
  fireEvent.keyDown(input, { key: "ArrowDown", altKey: true });
  expect(onEditChange).toHaveBeenLastCalledWith(63);
});

test("t11 a step first commits a typed draft", () => {
  const onChange = vi.fn();
  const onEditChange = vi.fn();
  render(
    <NumberField
      label="Width"
      value={10}
      onChange={onChange}
      onEditStart={vi.fn()}
      onEditChange={onEditChange}
    />,
  );
  const input = field();
  fireEvent.change(input, { target: { value: "30" } });
  fireEvent.keyDown(input, { key: "ArrowUp" });
  expect(onChange).toHaveBeenLastCalledWith(30);
  expect(onEditChange).toHaveBeenLastCalledWith(31);
});

function stubFrames() {
  const frames: FrameRequestCallback[] = [];
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    frames.push(callback);
    return frames.length;
  });
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
  return () => {
    act(() => {
      frames.splice(0).forEach((callback) => {
        callback(0);
      });
    });
  };
}

test("t11 a scrub by the label: threshold, modifiers, one change per frame, release", () => {
  const runFrames = stubFrames();
  const onEditStart = vi.fn();
  const onEditChange = vi.fn();
  const onEditEnd = vi.fn();
  render(
    <NumberField
      label="W"
      accessibleName="Width"
      value={100}
      minValue={1}
      maxValue={1000}
      precision={2}
      scrub
      onEditStart={onEditStart}
      onEditChange={onEditChange}
      onEditEnd={onEditEnd}
    />,
  );
  const label = screen.getByText("W");
  fireEvent.pointerDown(label, { button: 0, pointerId: 1, clientX: 50 });
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 52 });
  expect(onEditStart).not.toHaveBeenCalled();
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 55 });
  expect(onEditStart).toHaveBeenCalledTimes(1);
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 60 });
  // Nothing is sent before the frame, and the frame sends the latest value only.
  expect(onEditChange).not.toHaveBeenCalled();
  runFrames();
  expect(onEditChange).toHaveBeenCalledTimes(1);
  expect(onEditChange).toHaveBeenLastCalledWith(110);
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 60, shiftKey: true });
  runFrames();
  expect(onEditChange).toHaveBeenLastCalledWith(200);
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 60, altKey: true });
  runFrames();
  expect(onEditChange).toHaveBeenLastCalledWith(101);
  fireEvent.pointerMove(label, { pointerId: 1, clientX: -5000 });
  runFrames();
  expect(onEditChange).toHaveBeenLastCalledWith(1);
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 40 });
  fireEvent.pointerUp(label, { pointerId: 1, clientX: 40 });
  // The last move is not lost to the frame: release sends it.
  expect(onEditChange).toHaveBeenLastCalledWith(90);
  expect(onEditEnd).toHaveBeenCalledWith(false);
  expect(onEditEnd).toHaveBeenCalledTimes(1);
  expect(label.className).toMatch(/scrub/);
});

test("t11 Escape and a cancelled pointer cancel a scrub; a click without a drag does nothing", () => {
  const runFrames = stubFrames();
  const onEditStart = vi.fn();
  const onEditEnd = vi.fn();
  render(
    <NumberField
      label="W"
      value={100}
      scrub
      onEditStart={onEditStart}
      onEditChange={vi.fn()}
      onEditEnd={onEditEnd}
    />,
  );
  const label = screen.getByText("W");
  fireEvent.pointerDown(label, { button: 0, pointerId: 1, clientX: 0 });
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 20 });
  runFrames();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(onEditEnd).toHaveBeenLastCalledWith(true);
  expect(field("W").value).toBe("100");
  fireEvent.pointerUp(label, { pointerId: 1 });
  expect(onEditEnd).toHaveBeenCalledTimes(1);

  fireEvent.pointerDown(label, { button: 0, pointerId: 2, clientX: 0 });
  fireEvent.pointerMove(label, { pointerId: 2, clientX: 20 });
  fireEvent.pointerCancel(label, { pointerId: 2 });
  expect(onEditEnd).toHaveBeenLastCalledWith(true);
  expect(onEditEnd).toHaveBeenCalledTimes(2);

  fireEvent.pointerDown(label, { button: 0, pointerId: 3, clientX: 0 });
  fireEvent.pointerUp(label, { pointerId: 3, clientX: 1 });
  expect(onEditStart).toHaveBeenCalledTimes(2);
  expect(onEditEnd).toHaveBeenCalledTimes(2);
});

test("t11 mixed: the placeholder, typing commits, no stepping and no scrubbing", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const onEditStart = vi.fn();
  render(
    <NumberField
      label="W"
      accessibleName="Width"
      value={null}
      isMixed
      mixedLabel="Mixed"
      scrub
      onChange={onChange}
      onEditStart={onEditStart}
    />,
  );
  const input = field();
  expect(input.value).toBe("");
  expect(input.placeholder).toBe("Mixed");
  expect(input.getAttribute("aria-valuetext")).toBe("Mixed");
  expect(input.getAttribute("aria-valuenow")).toBeNull();
  fireEvent.keyDown(input, { key: "ArrowUp" });
  const label = screen.getByText("W");
  fireEvent.pointerDown(label, { button: 0, pointerId: 1, clientX: 0 });
  fireEvent.pointerMove(label, { pointerId: 1, clientX: 30 });
  fireEvent.pointerUp(label, { pointerId: 1, clientX: 30 });
  expect(onEditStart).not.toHaveBeenCalled();
  expect(label.className).not.toMatch(/scrub/);
  // An empty mixed field committed stays mixed, without a message.
  await user.click(input);
  await user.tab();
  expect(onChange).not.toHaveBeenCalled();
  await user.click(input);
  await user.keyboard("40{Enter}");
  expect(onChange).toHaveBeenCalledWith(40);
});

test("t11 disabled", () => {
  const onEditStart = vi.fn();
  render(<NumberField label="W" value={null} isDisabled scrub onEditStart={onEditStart} />);
  const input = field("W");
  expect(input.disabled).toBe(true);
  fireEvent.keyDown(input, { key: "ArrowUp" });
  expect(onEditStart).not.toHaveBeenCalled();
});
