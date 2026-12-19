// The canvas's context menus (SPEC-EDT-008 FR-43, FR-48): registry `MenuSpec`s, shown by
// the `ContextMenu` of `packages/ui`. "Selection" when the context click leaves a selection,
// "Canvas" when it leaves none.

import { alignMenu } from "./arrange-commands";
import type { MenuSpec } from "./registry";

export const canvasSelectionMenu: MenuSpec = {
  id: "canvas.context.selection",
  titleKey: "canvas.menu.selection",
  items: [
    "edit.cut",
    "edit.copy",
    "edit.pasteHere",
    "edit.pasteInPlace",
    "edit.duplicate",
    "edit.delete",
    "separator",
    "edit.rename",
    "separator",
    "arrange.group",
    "arrange.ungroup",
    "separator",
    "arrange.bringToFront",
    "arrange.bringForward",
    "arrange.sendBackward",
    "arrange.sendToBack",
    "separator",
    "arrange.toggleVisible",
    "arrange.toggleLocked",
    "separator",
    { submenu: alignMenu },
  ],
};

export const canvasMenu: MenuSpec = {
  id: "canvas.context.canvas",
  titleKey: "canvas.menu.canvas",
  items: [
    "edit.pasteHere",
    "edit.pasteInPlace",
    "separator",
    "edit.selectAll",
    "separator",
    "view.fitAll",
    "view.zoomTo100",
    "separator",
    "file.placeImage",
  ],
};
