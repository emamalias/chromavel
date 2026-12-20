// The canvas keys of the shortcuts reference (SPEC-EDT-008 FR-39, the third table of
// section 3): keys and gestures the engine's tools handle on the focused canvas and in a
// text being edited. They are not commands, so they are listed here; what they do is
// defined by the specifications named in that table and is not changed here.

import type { Shortcut } from "../../commands/registry";
import type { MessageId } from "../../i18n/messages";

export interface CanvasKey {
  group: "canvas" | "text";
  /** Alternatives; each is one or more parts pressed together, such as Space and a drag.
   * Gestures are named keys of the catalog (`key.Drag`, `key.Scroll`). */
  keys: Shortcut[][];
  titleKey: MessageId;
}

const one = (shortcut: Shortcut): Shortcut[] => [shortcut];

export const canvasKeys: CanvasKey[] = [
  {
    group: "canvas",
    keys: [[{ key: "Space" }, { key: "Drag" }], one({ key: "MiddleDrag" })],
    titleKey: "shortcuts.canvas.pan",
  },
  {
    group: "canvas",
    keys: [one({ key: "Scroll" }), one({ key: "Scroll", shift: true })],
    titleKey: "shortcuts.canvas.scroll",
  },
  {
    group: "canvas",
    keys: [one({ key: "Scroll", mod: true }), one({ key: "Pinch" })],
    titleKey: "shortcuts.canvas.zoom",
  },
  {
    group: "canvas",
    keys: [one({ key: "Arrows" }), one({ key: "Arrows", shift: true })],
    titleKey: "shortcuts.canvas.arrows",
  },
  {
    group: "canvas",
    keys: [
      one({ key: "PageUp" }),
      one({ key: "PageDown" }),
      one({ key: "PageUp", shift: true }),
      one({ key: "PageDown", shift: true }),
    ],
    titleKey: "shortcuts.canvas.page",
  },
  {
    group: "canvas",
    keys: [one({ key: "Tab" }), one({ key: "Tab", shift: true })],
    titleKey: "shortcuts.canvas.tab",
  },
  {
    group: "canvas",
    keys: [one({ key: "Enter" }), one({ key: "Enter", shift: true })],
    titleKey: "shortcuts.canvas.enter",
  },
  { group: "canvas", keys: [one({ key: "Escape" })], titleKey: "shortcuts.canvas.escape" },
  {
    group: "canvas",
    keys: [
      one({ key: "Click", shift: true }),
      one({ key: "Click", mod: true }),
      one({ key: "DoubleClick" }),
    ],
    titleKey: "shortcuts.canvas.click",
  },
  {
    group: "canvas",
    keys: [one({ key: "Drag", shift: true }), one({ key: "Drag", alt: true })],
    titleKey: "shortcuts.canvas.drag",
  },
  // SPEC-EDT-011 FR-55.
  { group: "canvas", keys: [one({ key: "Drag", mod: true })], titleKey: "shortcuts.canvas.noSnap" },
  { group: "canvas", keys: [one({ key: "RulerDrag" })], titleKey: "shortcuts.canvas.rulerDrag" },
  {
    group: "canvas",
    keys: [one({ key: "F10", shift: true }), one({ key: "ContextMenu" })],
    titleKey: "shortcuts.canvas.contextMenu",
  },
  { group: "text", keys: [one({ key: "Escape" })], titleKey: "shortcuts.text.finish" },
  { group: "text", keys: [one({ key: "a", mod: true })], titleKey: "shortcuts.text.selectAll" },
  {
    group: "text",
    keys: [
      one({ key: "c", mod: true }),
      one({ key: "x", mod: true }),
      one({ key: "v", mod: true }),
    ],
    titleKey: "shortcuts.text.clipboard",
  },
  {
    group: "text",
    keys: [one({ key: "z", mod: true }), one({ key: "z", mod: true, shift: true })],
    titleKey: "shortcuts.text.undo",
  },
];
