// @vitest-environment jsdom
// SPEC-EDT-002 T-11 (announcements): the count with up to three names and plural forms, an
// empty selection, and changes within the delay announced once with the final state; the
// announcements after keyboard transforms (section 8) and the readout's text (FR-31).
import type { NodeId, SelectionState } from "@chromavel/engine-client";
import { emptySelection } from "@chromavel/engine-client";
import { afterEach, expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { type ActionKind, createUiStore } from "../stores/ui";
import { readoutText } from "./CanvasHost";
import {
  actionMessage,
  ANNOUNCE_DELAY,
  connectAnnouncer,
  selectionMessage,
} from "./selection-announcer";

const names: Record<string, string> = {
  a: "Rectangle 1",
  b: "Ellipse 2",
  c: "Title",
  d: "Logo",
  e: "Photo",
};
const nameOf = (id: NodeId) => names[id];

afterEach(() => {
  vi.useRealTimers();
});

test("t11 the message counts and names up to three nodes", () => {
  expect(selectionMessage([], nameOf)).toBe("Selection cleared");
  expect(selectionMessage(["a"], nameOf)).toBe("1 selected: Rectangle 1");
  expect(selectionMessage(["a", "b", "c"], nameOf)).toBe(
    "3 selected: Rectangle 1, Ellipse 2, Title",
  );
  expect(selectionMessage(["a", "b", "c", "d", "e"], nameOf)).toBe(
    "5 selected: Rectangle 1, Ellipse 2, Title and 2 more",
  );
  expect(selectionMessage(["z"], nameOf)).toBe("1 selected: z");
});

test("t11 changes within the delay are announced once, with the final state", () => {
  vi.useFakeTimers();
  const store = createStore<{ revision: number; state: SelectionState }>(() => ({
    revision: 0,
    state: { ...emptySelection([]), bounds: null },
  }));
  const region = document.createElement("div");
  const stop = connectAnnouncer(region, store, nameOf);
  const select = (ids: NodeId[]) => {
    store.setState({
      revision: store.getState().revision + 1,
      state: { ...emptySelection(ids), bounds: null },
    });
  };
  select(["a"]);
  select(["a", "b"]);
  vi.advanceTimersByTime(ANNOUNCE_DELAY - 1);
  expect(region.textContent).toBe("");
  vi.advanceTimersByTime(1);
  expect(region.textContent).toBe("2 selected: Rectangle 1, Ellipse 2");
  // The same selection again (a new revision) says nothing new.
  region.textContent = "";
  select(["a", "b"]);
  vi.advanceTimersByTime(ANNOUNCE_DELAY);
  expect(region.textContent).toBe("");
  select([]);
  vi.advanceTimersByTime(ANNOUNCE_DELAY);
  expect(region.textContent).toBe("Selection cleared");
  stop();
  select(["c"]);
  vi.advanceTimersByTime(ANNOUNCE_DELAY);
  expect(region.textContent).toBe("Selection cleared");
});

test("keyboard transforms are announced: the new position after nudges, or the command", () => {
  vi.useFakeTimers();
  const store = createStore<{ revision: number; state: SelectionState }>(() => ({
    revision: 0,
    state: { ...emptySelection(["a"]), bounds: { x: 10, y: 20, width: 5, height: 5 } },
  }));
  const ui = createUiStore();
  const region = document.createElement("div");
  const stop = connectAnnouncer(region, store, nameOf, ui);
  // Three nudges, then the engine's new bounds: announced once, after the last.
  ui.getState().announce("moved");
  ui.getState().announce("moved");
  ui.getState().announce("moved");
  store.setState({
    revision: 1,
    state: { ...emptySelection(["a"]), bounds: { x: 13.25, y: 20, width: 5, height: 5 } },
  });
  vi.advanceTimersByTime(ANNOUNCE_DELAY);
  expect(region.textContent).toBe("Moved to 13.3, 20");
  ui.getState().announce("flipHorizontal");
  vi.advanceTimersByTime(ANNOUNCE_DELAY);
  expect(region.textContent).toBe("Flipped horizontally");
  stop();
  const action = (kind: ActionKind, count = 1, name?: string) =>
    actionMessage(
      { kind, count, serial: 1, ...(name === undefined ? {} : { name }) },
      store.getState().state,
    );
  expect(action("rotateClockwise")).toBe("Rotated 90° clockwise");
  expect(
    actionMessage({ kind: "moved", count: 1, serial: 1 }, { ...emptySelection([]), bounds: null }),
  ).toBeNull();
  // SPEC-EDT-005 FR-33: layer actions, with the count where it is not one.
  expect(action("duplicated", 2)).toBe("Duplicated 2 layers");
  expect(action("deleted")).toBe("Deleted layer");
  expect(action("grouped", 3)).toBe("Grouped 3 layers");
  expect(action("ungrouped", 2)).toBe("Ungrouped");
  expect(action("hidden")).toBe("Hidden");
  expect(action("shown", 2)).toBe("2 layers shown");
  expect(action("locked")).toBe("Locked");
  expect(action("unlocked")).toBe("Unlocked");
  expect(action("broughtToFront")).toBe("Brought to front");
  expect(action("broughtForward")).toBe("Brought forward");
  expect(action("sentBackward")).toBe("Sent backward");
  expect(action("sentToBack", 2)).toBe("Sent 2 layers to back");
  expect(action("renamed", 1, "Title")).toBe("Renamed to Title");
});

test("the readout shows the delta, the size or the angle", () => {
  expect(readoutText({ kind: "move", value: [30, -2.25], at: [0, 0] })).toBe("30, -2.3");
  expect(readoutText({ kind: "size", value: [150, 120], at: [0, 0] })).toBe("150 × 120");
  expect(readoutText({ kind: "guide", value: [120.456, 0], at: [0, 0] })).toBe("120.46 px");
  // SPEC-EDT-011 FR-29: in the ruler's unit; 96 / 25.4 page units are one millimeter.
  expect(
    readoutText({ kind: "guide", value: [96, 0], at: [0, 0] }, { unit: "mm", unitSize: 96 / 25.4 }),
  ).toBe("25.4 mm");
  expect(readoutText({ kind: "angle", value: [-45, 0], at: [0, 0] })).toBe("-45°");
  expect(readoutText({ kind: "length", value: [120, 45], at: [0, 0] })).toBe("120 · 45°");
});
