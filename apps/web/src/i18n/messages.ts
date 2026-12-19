// The application's message catalog (SPEC-EDT-010 FR-24): English source messages in ICU
// message syntax. Translations are added to `translations` as `{ "<locale>": { … } }`.
// Development routes keep their messages in `src/dev/messages.ts`.

import type { EngineError, Label } from "@chromavel/engine-client";

import { type Catalog, catalogLocales, createTranslator, type MessageParams } from "./catalog";

const en = {
  "app.title": "Chromavel",
  "app.documentTitle": "{screen} – Chromavel",
  "start.empty.title": "No designs yet",
  "start.empty.body": "Your designs will appear here. Start one to open the editor.",
  "start.newDesign": "New design",
  "editor.untitled": "Untitled design",
  "editor.newDesign.page": "Page 1",
  "editor.newDesign.artboard": "Artboard",
  "editor.text.proxy": "Text of {name}",
  "editor.canvas.description":
    "The design canvas. Pan with the arrow keys; select and inspect layers in the Layers panel.",
  "editor.zoom.label": "Zoom",
  "editor.zoom.options": "Zoom options",
  "region.menuBar": "Menu bar",
  "region.statusBar": "Status bar",
  "region.start": "Designs",
  "region.notFound": "Page not found",
  "editor.region.tools": "Tools",
  "editor.tools.label": "Tools",
  "editor.tools.tooltip": "{name} ({shortcut})",
  "tool.select": "Select",
  "tool.hand": "Hand",
  "tool.rectangle": "Rectangle",
  "tool.ellipse": "Ellipse",
  "tool.line": "Line",
  "tool.polygon": "Polygon",
  "tool.star": "Star",
  "tool.text": "Text",
  "editor.tools.image": "Image",
  "editor.tools.lock": "Keep tool active",
  "editor.tools.lockCaption": "Keep",
  "editor.region.layers": "Layers",
  "editor.region.properties": "Properties",
  "editor.region.canvas": "Canvas",
  "editor.resize.left": "Resize Layers panel",
  "editor.resize.right": "Resize Properties panel",
  "editor.layers.empty": "This design has no layers yet.",
  "layers.tree": "Layers",
  "layers.row":
    "{name}, {kind, select, artboard {artboard} group {group} shape {shape} image {image} text {text} other {layer}}{hidden, select, true {, hidden} other {}}{locked, select, true {, locked} other {}}",
  "layers.hide": "Hide {name}",
  "layers.show": "Show {name}",
  "layers.lock": "Lock {name}",
  "layers.unlock": "Unlock {name}",
  "layers.rename": "Layer name",
  "layers.menu": "Layer actions",
  "layers.groupName": "Group",
  "layers.dragCount": "{count, plural, one {# layer} other {# layers}}",
  "editor.properties.empty": "Select a layer to see its properties.",
  "notFound.title": "Page not found",
  "notFound.body": "There is nothing at this address.",
  "notFound.home": "Go to the start screen",
  "menu.bar": "Menus",
  "menu.file": "File",
  "menu.edit": "Edit",
  "menu.arrange": "Arrange",
  "menu.arrange.align": "Align and distribute",
  "menu.view": "View",
  "menu.view.theme": "Theme",
  "menu.view.zoom": "Zoom",
  "menu.help": "Help",
  "command.file.newDesign": "New design",
  "command.file.placeImage": "Place image…",
  "place.busy": "Placing images…",
  "place.failed.unsupported": "{name} could not be placed: it is not a supported image type.",
  "place.failed.tooLarge": "{name} could not be placed: it is too large.",
  "place.failed.damaged": "{name} could not be placed: the file is damaged.",
  "place.failed.storage": "{name} could not be placed: it could not be stored.",
  "place.failed.other": "{name} could not be placed.",
  "place.downscaled":
    "An image of {width, number} × {height, number} pixels is shown at {workingWidth, number} × {workingHeight, number}; the original is kept.",
  "command.view.toggleLayersPanel": "Layers panel",
  "command.view.togglePropertiesPanel": "Properties panel",
  "command.view.resetPanels": "Reset panel sizes",
  "command.view.nextRegion": "Next region",
  "command.view.previousRegion": "Previous region",
  "command.view.theme.system": "System",
  "command.view.theme.light": "Light",
  "command.view.theme.dark": "Dark",
  "command.view.zoomIn": "Zoom in",
  "command.view.zoomOut": "Zoom out",
  "command.view.zoomTo100": "Zoom to 100%",
  "command.edit.selectAll": "Select all",
  "command.edit.deselectAll": "Deselect all",
  "command.edit.duplicate": "Duplicate",
  "command.edit.delete": "Delete",
  "command.edit.rename": "Rename",
  "command.arrange.bringToFront": "Bring to front",
  "command.arrange.bringForward": "Bring forward",
  "command.arrange.sendBackward": "Send backward",
  "command.arrange.sendToBack": "Send to back",
  "command.arrange.group": "Group",
  "command.arrange.ungroup": "Ungroup",
  "command.arrange.toggleVisible": "Show/Hide",
  "command.arrange.toggleLocked": "Lock/Unlock",
  "command.arrange.alignLeft": "Align left",
  "command.arrange.alignHorizontalCenter": "Align horizontal centers",
  "command.arrange.alignRight": "Align right",
  "command.arrange.alignTop": "Align top",
  "command.arrange.alignVerticalMiddle": "Align vertical centers",
  "command.arrange.alignBottom": "Align bottom",
  "command.arrange.distributeHorizontal": "Distribute horizontal spacing",
  "command.arrange.distributeVertical": "Distribute vertical spacing",
  "editor.arrange.toolbar": "Align and distribute",
  "command.arrange.flipHorizontal": "Flip horizontal",
  "command.arrange.flipVertical": "Flip vertical",
  "command.arrange.rotateClockwise": "Rotate 90° clockwise",
  "command.arrange.rotateCounterClockwise": "Rotate 90° counter-clockwise",
  "editor.transform.moved": "Moved to {x, number, ::.#}, {y, number, ::.#}",
  "editor.transform.flipHorizontal": "Flipped horizontally",
  "editor.transform.flipVertical": "Flipped vertically",
  "editor.transform.rotateClockwise": "Rotated 90° clockwise",
  "editor.transform.rotateCounterClockwise": "Rotated 90° counter-clockwise",
  "editor.action.duplicated": "{count, plural, one {Duplicated layer} other {Duplicated # layers}}",
  "editor.action.deleted": "{count, plural, one {Deleted layer} other {Deleted # layers}}",
  "editor.action.grouped": "{count, plural, one {Grouped layer} other {Grouped # layers}}",
  "editor.action.ungrouped": "Ungrouped",
  "editor.action.hidden": "{count, plural, one {Hidden} other {# layers hidden}}",
  "editor.action.shown": "{count, plural, one {Shown} other {# layers shown}}",
  "editor.action.locked": "{count, plural, one {Locked} other {# layers locked}}",
  "editor.action.unlocked": "{count, plural, one {Unlocked} other {# layers unlocked}}",
  "editor.action.broughtToFront":
    "{count, plural, one {Brought to front} other {Brought # layers to front}}",
  "editor.action.broughtForward":
    "{count, plural, one {Brought forward} other {Brought # layers forward}}",
  "editor.action.sentBackward":
    "{count, plural, one {Sent backward} other {Sent # layers backward}}",
  "editor.action.sentToBack": "{count, plural, one {Sent to back} other {Sent # layers to back}}",
  "editor.action.renamed": "Renamed to {name}",
  "editor.action.alignedLeft": "Aligned left",
  "editor.action.alignedHorizontalCenter": "Aligned to horizontal center",
  "editor.action.alignedRight": "Aligned right",
  "editor.action.alignedTop": "Aligned top",
  "editor.action.alignedVerticalMiddle": "Aligned to vertical middle",
  "editor.action.alignedBottom": "Aligned bottom",
  "editor.action.distributedHorizontal": "Distributed horizontally",
  "editor.action.distributedVertical": "Distributed vertically",
  "editor.action.invalidValue": "{name}: not accepted",
  "editor.action.movedLayers": "{count, plural, one {Moved layer} other {Moved # layers}}",
  "editor.readout.move": "{x, number, ::.#}, {y, number, ::.#}",
  "editor.readout.size": "{width, number, ::.#} × {height, number, ::.#}",
  "editor.readout.angle": "{angle, number, ::.#}°",
  "editor.readout.length": "{length, number, ::.#} · {angle, number, ::.#}°",
  "editor.selection.cleared": "Selection cleared",
  "editor.selection.named":
    "{count, plural, one {# selected: {names}} other {# selected: {names}}}",
  "editor.selection.more":
    "{count, plural, one {# selected: {names} and {rest} more} other {# selected: {names} and {rest} more}}",
  "command.view.fitAll": "Fit all",
  "command.view.fitSelection": "Fit selection",
  "command.view.fitArtboard": "Fit artboard",
  "command.help.about": "About Chromavel",
  "command.tool.select": "Select tool",
  "command.tool.hand": "Hand tool",
  "command.tool.rectangle": "Rectangle tool",
  "command.tool.ellipse": "Ellipse tool",
  "command.tool.line": "Line tool",
  "command.tool.polygon": "Polygon tool",
  "command.tool.star": "Star tool",
  "command.tool.text": "Text tool",
  "command.insert_node": "Insert layer",
  "command.delete_nodes": "{count, plural, one {Delete layer} other {Delete # layers}}",
  "command.set_props": "{count, plural, one {Change layer} other {Change # layers}}",
  "command.reorder": "{count, plural, one {Move layer} other {Move # layers}}",
  "command.group": "Group layers",
  "command.ungroup": "{count, plural, one {Ungroup} other {Ungroup # groups}}",
  "command.duplicate": "{count, plural, one {Duplicate layer} other {Duplicate # layers}}",
  "command.import_image": "Import image",
  "command.edit_text": "Edit text",
  "command.move": "{count, plural, one {Move layer} other {Move # layers}}",
  "command.resize": "{count, plural, one {Resize layer} other {Resize # layers}}",
  "command.rotate": "{count, plural, one {Rotate layer} other {Rotate # layers}}",
  "command.flip": "{count, plural, one {Flip layer} other {Flip # layers}}",
  "command.align": "{count, plural, one {Align layer} other {Align # layers}}",
  "command.distribute": "{count, plural, one {Distribute layer} other {Distribute # layers}}",
  "command.paste": "{count, plural, one {Paste layer} other {Paste # layers}}",
  "shortcut.ctrl": "Ctrl",
  "shortcut.alt": "Alt",
  "shortcut.shift": "Shift",
  "about.title": "About Chromavel",
  "about.description": "Chromavel is an open-source design and photo editor.",
  "about.license": "Released under the MIT License.",
  "about.engine.version": "Engine version",
  "about.engine.build": "Build",
  "about.engine.protocol": "Protocol",
  "about.engine.protocolValue": "{protocol, number}",
  "about.engine.graphicsBackend": "Graphics backend",
  "about.engine.graphicsBackendValue":
    "{backend, select, webgpu {WebGPU} webgl2 {WebGL 2} software {Software} other {None}}",
  "about.engine.unavailable": "Not available",
  "about.close": "Close",
  "recovery.title": "Something went wrong",
  "recovery.body":
    "Chromavel hit a problem it could not recover from. Reload the page to continue.",
  "recovery.reload": "Reload",
  "recovery.copy": "Copy details",
  "recovery.details": "Details",
  "copy.done": "Details copied",
  "copy.failed": "Couldn't copy the details. Select the text to copy it.",
  "region.error": "This part of the window ran into a problem.",
  "region.retry": "Try again",
  "unsupported.title": "This browser can't run Chromavel",
  "unsupported.intro": "It lacks what Chromavel needs:",
  "unsupported.worker": "Background processing (Web Workers) is not available.",
  "unsupported.webassembly": "WebAssembly is turned off or not available.",
  "unsupported.offscreenCanvas": "Drawing in the background (OffscreenCanvas) is not available.",
  "unsupported.graphics":
    "Graphics acceleration (WebGPU or WebGL 2) is turned off or not available.",
  "unsupported.browsers":
    "Chromavel runs in current versions of Chrome, Edge, Firefox and Safari on a desktop or laptop.",
  "toast.region": "Notifications",
  "toast.close": "Close",
  "engine.starting": "Starting the engine…",
  "engine.ready": "Engine {version} ready",
  "engine.failed": "The engine stopped.",
  "engine.failed.title": "The engine stopped",
  "engine.failed.details": "Details",
  "engine.disposed": "The engine was shut down.",
  "error.bridge.load_failed":
    "The engine could not be loaded. Check your connection and reload the page.",
  "error.bridge.protocol_mismatch":
    "This page and its engine are from different versions (engine {engine}, page {client}). Reload the page.",
  "error.bridge.session_poisoned": "The engine is no longer available. Reload the page.",
  "error.engine.panic": "The engine hit an internal error. Reload the page to continue.",
  "error.command.mixed_pages": "Layers on different pages cannot be grouped.",
  "error.command.not_a_group": "Only groups can be ungrouped.",
  "error.generic": "Something went wrong ({code}).",
  "error.history.nothing_to_undo": "There is nothing to undo.",
  "error.history.nothing_to_redo": "There is nothing to redo.",
  "error.session.no_document": "Open or create a design first.",
  "error.session.no_interaction": "That change has already ended.",
  "error.session.nothing_selected": "Select a layer first.",
  "error.session.read_only": "This design is open for viewing only.",
  "error.selection.empty": "Select a layer first.",
  "error.selection.locked": "Locked or hidden layers cannot be moved or resized.",
  "error.selection.invalid": "Enter a finite number; sizes must be greater than zero.",
  "error.selection.no_artboard": "Select two or more layers, or a layer on an artboard, to align.",
  "error.selection.too_few": "Select three or more layers to distribute them.",
  "error.selection.mixed_pages": "Layers on different pages cannot be aligned or distributed.",
  "error.clipboard.unreadable": "The copied content could not be read.",
  "error.clipboard.too_new": "The copied content comes from a newer version of Chromavel.",
  "error.clipboard.too_large": "The selection is too large to copy.",
  "error.clipboard.empty": "Nothing to paste.",
  "error.clipboard.assets_missing":
    "The copied images are not in this browser, so nothing was pasted.",
  "properties.mixed": "Mixed",
  "properties.invalid.number": "Enter a number or a calculation such as 120+16.",
  "properties.invalid.color": "Enter a hex color such as #D9D9D9.",
  "properties.color.swatch": "{name}, {hex}",
  "properties.color.hex": "{name} hex code",
  "properties.color.area": "Saturation and brightness",
  "properties.color.hue": "Hue",
  "properties.color.alpha": "Opacity",
  "properties.color.recent": "Recent colors",
  "properties.increase": "Increase {name}",
  "properties.decrease": "Decrease {name}",
  "properties.section.layout": "Layout",
  "properties.section.appearance": "Appearance",
  "properties.section.rectangle": "Rectangle",
  "properties.section.polygon": "Polygon",
  "properties.section.star": "Star",
  "properties.section.text": "Text",
  "properties.section.fill": "Fill",
  "properties.section.stroke": "Stroke",
  "properties.param.layout.x": "X",
  "properties.param.layout.x.name": "X position",
  "properties.param.layout.y": "Y",
  "properties.param.layout.y.name": "Y position",
  "properties.param.layout.width": "W",
  "properties.param.layout.width.name": "Width",
  "properties.param.layout.height": "H",
  "properties.param.layout.height.name": "Height",
  "properties.param.layout.rotation": "R",
  "properties.param.layout.rotation.name": "Rotation",
  "properties.param.appearance.opacity": "Opacity",
  "properties.param.rectangle.cornerRadius": "Radius",
  "properties.param.rectangle.cornerRadius.name": "Corner radius",
  "properties.param.polygon.sides": "Sides",
  "properties.param.star.points": "Points",
  "properties.param.star.innerRatio": "Ratio",
  "properties.param.star.innerRatio.name": "Inner radius ratio",
  "properties.param.text.family": "Font",
  "properties.param.text.family.name": "Font family",
  "properties.param.text.weight": "Weight",
  "properties.param.text.weight.name": "Font weight",
  "properties.param.text.size": "Size",
  "properties.param.text.size.name": "Font size",
  "properties.param.text.italic": "Italic",
  "properties.param.text.align": "Align",
  "properties.param.text.align.name": "Alignment",
  "properties.param.text.color": "Color",
  "properties.param.text.color.name": "Text color",
  "properties.param.fill.enabled": "Fill",
  "properties.param.fill.color": "Color",
  "properties.param.fill.color.name": "Fill color",
  "properties.param.stroke.enabled": "Stroke",
  "properties.param.stroke.color": "Color",
  "properties.param.stroke.color.name": "Stroke color",
  "properties.param.stroke.width": "Width",
  "properties.param.stroke.width.name": "Stroke width",
  "properties.param.stroke.cap": "Cap",
  "properties.param.stroke.cap.name": "Stroke cap",
  "properties.param.stroke.join": "Join",
  "properties.param.stroke.join.name": "Stroke join",
  "properties.choice.text.weight.100": "Thin",
  "properties.choice.text.weight.200": "Extra light",
  "properties.choice.text.weight.300": "Light",
  "properties.choice.text.weight.400": "Regular",
  "properties.choice.text.weight.500": "Medium",
  "properties.choice.text.weight.600": "Semibold",
  "properties.choice.text.weight.700": "Bold",
  "properties.choice.text.weight.800": "Extra bold",
  "properties.choice.text.weight.900": "Black",
  "properties.choice.text.align.start": "Start",
  "properties.choice.text.align.center": "Center",
  "properties.choice.text.align.end": "End",
  "properties.choice.text.align.justify": "Justify",
  "properties.choice.stroke.cap.butt": "Butt",
  "properties.choice.stroke.cap.round": "Round",
  "properties.choice.stroke.cap.square": "Square",
  "properties.choice.stroke.join.miter": "Miter",
  "properties.choice.stroke.join.round": "Round",
  "properties.choice.stroke.join.bevel": "Bevel",
  "font.substituted": "Missing font. Shown in {family}.",
  "error.param.unknown": "That property does not exist in this version.",
  "error.param.invalid": "That value is not allowed for this property.",
  "error.param.not_applicable": "That property does not apply to the selected layers.",
  "error.param.duplicate": "A property set with that name is already registered.",
  "error.gpu.error": "The graphics device reported an error. Reload the page to continue.",
  "error.gpu.device_lost": "The graphics device was lost and could not be recovered.",
} as const;

export type MessageId = keyof typeof en;

export const catalog: Catalog<MessageId> = { source: en };

/** The locales the application has messages for. */
export const locales = catalogLocales(catalog);

/** Formats an application message in the active locale. */
export const t = createTranslator(catalog);

/**
 * The localized message for an engine error: `error.<code>` with the error's parameters.
 * Unknown codes, and messages whose parameters the error lacks, get the generic message.
 */
export function errorMessage(error: EngineError): string {
  const id = `error.${error.code}`;
  if (isMessageId(id)) {
    try {
      return t(id, error.params);
    } catch {
      // A missing parameter; the code alone still identifies the error.
    }
  }
  return t("error.generic", { code: error.code });
}

/** The localized history label of an undo or redo step (SPEC-ENG-003 section 7). */
export function labelMessage(label: Label): string {
  const params: Record<string, boolean | number | string> = {};
  for (const [key, value] of Object.entries(label.params ?? {})) {
    if (typeof value === "string" || typeof value === "number" || typeof value === "boolean") {
      params[key] = value;
    }
  }
  if (isMessageId(label.code)) {
    try {
      return t(label.code, params satisfies MessageParams);
    } catch {
      // A missing parameter; fall through to the code.
    }
  }
  return label.code;
}

/** The message `id` if the catalog has it, else `fallback` (TR-11: IDs without a message). */
export function messageOr(id: string, fallback: string, params?: MessageParams): string {
  return isMessageId(id) ? t(id, params) : fallback;
}

function isMessageId(id: string): id is MessageId {
  return Object.hasOwn(en, id);
}
