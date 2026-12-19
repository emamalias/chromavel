// @vitest-environment jsdom
// SPEC-EDT-006 T-17, its handle part: pointer drag, the arrow keys, `Home`, `End`, the
// limits, the canvas minimum, reset by double-click, `Enter` and the command, the handle's
// role, name and value, and its absence while the panels overlay (FR-36 – FR-40).
import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { expect, test } from "vitest";

import { registerAppCommands } from "../commands/app-commands";
import { createPreferencesStore, DEFAULT_PREFERENCES, PANEL_LIMITS } from "../stores/preferences";
import { testContext } from "../test/services";
import { CANVAS_MIN, panelLayout, RESIZE_STEP } from "./panel-layout";
import { ResizeHandle } from "./ResizeHandle";

function Harness({ side, max = 480 }: { side: "left" | "right"; max?: number }) {
  const [width, setWidth] = useState<number | null>(null);
  return (
    <ResizeHandle
      side={side}
      label={side === "left" ? "Resize Layers panel" : "Resize Properties panel"}
      value={width ?? 280}
      min={PANEL_LIMITS[side].min}
      max={max}
      onChange={setWidth}
      onReset={() => {
        setWidth(null);
      }}
    />
  );
}

const LEFT = "Resize Layers panel";
const RIGHT = "Resize Properties panel";
const handle = (name: string) => screen.getByRole("separator", { name });
const value = (name: string) => Number(handle(name).getAttribute("aria-valuenow"));

test("t17 the handle is a focusable vertical separator named for its panel, valued by its width", () => {
  render(<Harness side="left" />);
  const separator = handle(LEFT);
  expect(separator.getAttribute("aria-orientation")).toBe("vertical");
  expect(separator.tabIndex).toBe(0);
  expect(separator.getAttribute("aria-valuenow")).toBe("280");
  expect(separator.getAttribute("aria-valuemin")).toBe("224");
  expect(separator.getAttribute("aria-valuemax")).toBe("480");
});

test("t17 the arrow key toward the canvas widens by 16 px; Home and End go to the limits", () => {
  render(
    <>
      <Harness side="left" />
      <Harness side="right" max={400} />
    </>,
  );
  fireEvent.keyDown(handle(LEFT), { key: "ArrowRight" });
  expect(value(LEFT)).toBe(280 + RESIZE_STEP);
  fireEvent.keyDown(handle(LEFT), { key: "ArrowLeft" });
  fireEvent.keyDown(handle(LEFT), { key: "ArrowLeft" });
  expect(value(LEFT)).toBe(280 - RESIZE_STEP);
  fireEvent.keyDown(handle(LEFT), { key: "Home" });
  expect(value(LEFT)).toBe(224);
  fireEvent.keyDown(handle(LEFT), { key: "ArrowLeft" });
  expect(value(LEFT)).toBe(224);
  fireEvent.keyDown(handle(LEFT), { key: "End" });
  expect(value(LEFT)).toBe(480);
  fireEvent.keyDown(handle(LEFT), { key: "ArrowRight" });
  expect(value(LEFT)).toBe(480);
  // The right panel's canvas is on its left; its maximum is the one that leaves the canvas
  // its minimum.
  fireEvent.keyDown(handle(RIGHT), { key: "ArrowLeft" });
  expect(value(RIGHT)).toBe(280 + RESIZE_STEP);
  fireEvent.keyDown(handle(RIGHT), { key: "End" });
  expect(value(RIGHT)).toBe(400);
  fireEvent.keyDown(handle(RIGHT), { key: "Home" });
  expect(value(RIGHT)).toBe(240);
});

test("t17 a pointer drag changes the width live within the limits", () => {
  render(
    <>
      <Harness side="left" />
      <Harness side="right" />
    </>,
  );
  const left = handle(LEFT);
  fireEvent.pointerDown(left, { pointerId: 1, button: 0, clientX: 300 });
  fireEvent.pointerMove(left, { pointerId: 1, clientX: 340 });
  expect(value(LEFT)).toBe(320);
  expect(left.hasAttribute("data-dragging")).toBe(true);
  fireEvent.pointerMove(left, { pointerId: 1, clientX: 900 });
  expect(value(LEFT)).toBe(480);
  fireEvent.pointerMove(left, { pointerId: 1, clientX: 0 });
  expect(value(LEFT)).toBe(224);
  fireEvent.pointerUp(left, { pointerId: 1, clientX: 0 });
  expect(left.hasAttribute("data-dragging")).toBe(false);
  // Once the drag ends, moves change nothing.
  fireEvent.pointerMove(left, { pointerId: 1, clientX: 400 });
  expect(value(LEFT)).toBe(224);
  // Dragging the right panel's handle toward the canvas, to the left, widens it.
  const right = handle(RIGHT);
  fireEvent.pointerDown(right, { pointerId: 2, button: 0, clientX: 700 });
  fireEvent.pointerMove(right, { pointerId: 2, clientX: 660 });
  expect(value(RIGHT)).toBe(320);
  fireEvent.pointerCancel(right, { pointerId: 2 });
  expect(right.hasAttribute("data-dragging")).toBe(false);
});

test("t17 a double-click or Enter returns the panel to its default width", () => {
  render(<Harness side="left" />);
  fireEvent.keyDown(handle(LEFT), { key: "End" });
  fireEvent.doubleClick(handle(LEFT));
  expect(value(LEFT)).toBe(280);
  fireEvent.keyDown(handle(LEFT), { key: "Home" });
  fireEvent.keyDown(handle(LEFT), { key: "Enter" });
  expect(value(LEFT)).toBe(280);
});

test("t17 'Reset panel sizes' returns both panels to their default widths", () => {
  const ctx = testContext("editor");
  registerAppCommands(ctx.services.commands);
  const preferences = ctx.services.preferences.getState();
  preferences.setPanelWidth("left", 400);
  preferences.setPanelWidth("right", 300);
  preferences.togglePanel("right");
  expect(ctx.services.commands.runCommand("view.resetPanels", ctx)).toBe(true);
  expect(ctx.services.preferences.getState().panels).toEqual({
    left: { open: true, width: null },
    right: { open: false, width: null },
  });
});

const metrics = (row: number, left = 280, right = 260) => ({
  row,
  fixed: 72 + 16,
  drawn: { left, right },
});

test("t17 a stored width keeps the canvas its minimum: shown smaller and kept", () => {
  const panels = { left: { open: true, width: 480 }, right: { open: true, width: 480 } };
  // 1,200 px of row: 1,200 − 88 − 320 = 792 px for both panels, the right one shrinks.
  const layout = panelLayout(panels, metrics(1200, 480, 480));
  expect(layout.docked).toBe(true);
  expect(layout.widths).toEqual({ left: 480, right: 312 });
  expect(layout.values.left + layout.values.right).toBe(1200 - 88 - CANVAS_MIN);
  // The widest each may be dragged to leaves the canvas its minimum.
  expect(layout.max).toEqual({ left: 480, right: 312 });
  // The stored width is kept, and a wider window shows it again.
  expect(panels.right.width).toBe(480);
  expect(panelLayout(panels, metrics(1600, 480, 312)).widths).toEqual({ left: 480, right: 480 });
  // Never below the limits.
  expect(panelLayout(panels, metrics(820, 480, 480)).widths).toEqual({ left: 224, right: 240 });
});

test("t17 a panel never resized keeps its default width; a closed panel takes no space", () => {
  const layout = panelLayout(DEFAULT_PREFERENCES.panels, metrics(1200));
  expect(layout.widths).toEqual({ left: null, right: null });
  expect(layout.values).toEqual({ left: 280, right: 260 });
  const closed = panelLayout(
    { left: { open: true, width: 480 }, right: { open: false, width: 480 } },
    metrics(900, 480, 0),
  );
  expect(closed.widths).toEqual({ left: 480, right: null });
  expect(closed.max.left).toBe(480);
});

test("t17 while the panels overlay they are not resizable and keep their stored widths", () => {
  const store = createPreferencesStore(null);
  store.getState().setPanelWidth("left", 400);
  store.getState().setPanelWidth("right", 400);
  const layout = panelLayout(store.getState().panels, metrics(799));
  expect(layout.docked).toBe(false);
  expect(layout.widths).toEqual({ left: null, right: null });
  expect(store.getState().panels.left.width).toBe(400);
  expect(panelLayout(store.getState().panels, metrics(800)).docked).toBe(true);
});
