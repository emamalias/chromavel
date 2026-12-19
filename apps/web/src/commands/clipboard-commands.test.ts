// @vitest-environment jsdom
// SPEC-EDT-008 T-17, the clipboard part: the four commands' shortcuts, `edit.paste`'s native
// shortcut left to the browser by the shortcut handler, their suspension in text fields, the
// enabled rules of FR-33 (read-only and a text being edited included), the Edit menu's order
// (FR-34), and their titles and announcements in the catalog (TR-12).
import { createViewModelStores, emptySelection, type EngineClient } from "@chromavel/engine-client";
import { afterEach, expect, test, vi } from "vitest";

import { catalog, t } from "../i18n/messages";
import { testContext, testServices } from "../test/services";
import { appMenus, registerAppCommands } from "./app-commands";
import { clipboardCommands } from "./clipboard-commands";
import type { CommandId } from "./registry";
import { handleShortcut } from "./shortcuts";

afterEach(() => {
  document.body.replaceChildren();
});

function setup(options: { readOnly?: boolean; selection?: string[]; editing?: boolean } = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({
    revision: 1,
    state: { id: "doc", readOnly: options.readOnly ?? false } as never,
  });
  stores.selection.setState({
    revision: 1,
    state: { ...emptySelection(options.selection ?? []), bounds: null },
  });
  if (options.editing === true) {
    stores.tool.setState({
      revision: 1,
      state: {
        ...stores.tool.getState().state,
        textInput: {
          node: "t",
          name: "Text",
          content: "ab",
          anchor: 0,
          focus: 1,
          caret: [0, 0, 1, 10],
        },
      },
    });
  }
  const query = vi.fn(() => new Promise(() => undefined));
  const dispatch = vi.fn(() => new Promise(() => undefined));
  const client = {
    status: "ready",
    viewModels: stores,
    query,
    dispatch,
    renderSelection: vi.fn(() => Promise.resolve(null)),
    sendInput: vi.fn(),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const enabled = (id: CommandId) => services.commands.getCommand(id)?.isEnabled(ctx) ?? false;
  return { stores, services, ctx, enabled, query, dispatch };
}

const IDS: CommandId[] = ["edit.cut", "edit.copy", "edit.paste", "edit.pasteInPlace"];

function key(init: KeyboardEventInit): KeyboardEvent {
  return new KeyboardEvent("keydown", { cancelable: true, ...init });
}

test("t17 the shortcuts of the map, suspended in text fields", () => {
  const shortcuts = Object.fromEntries(
    clipboardCommands.map((spec) => [spec.id, spec.defaultShortcut]),
  );
  expect(shortcuts).toEqual({
    "edit.cut": [{ key: "x", mod: true }],
    "edit.copy": [{ key: "c", mod: true }],
    "edit.paste": [{ key: "v", mod: true, native: true }],
    "edit.pasteInPlace": [{ key: "v", mod: true, shift: true }],
    "edit.pasteHere": undefined,
  });
  for (const spec of clipboardCommands.filter((command) => command.defaultShortcut)) {
    expect(spec.scope).toBe("editor");
    expect(spec.suspendInTextFields).toBe(true);
  }
});

test("t17 Mod+V is left to the browser's paste event; the others run", () => {
  const { services, ctx, query, dispatch } = setup({ selection: ["a"] });
  const paste = key({ key: "v", ctrlKey: true });
  expect(handleShortcut(paste, services.commands, ctx, false, document)).toBe(false);
  expect(paste.defaultPrevented).toBe(false);
  expect(dispatch).not.toHaveBeenCalled();

  const copy = key({ key: "c", ctrlKey: true });
  expect(handleShortcut(copy, services.commands, ctx, false, document)).toBe(true);
  expect(copy.defaultPrevented).toBe(true);
  expect(query).toHaveBeenCalledWith({ type: "SerializeSelection" });

  // On Apple platforms Cmd is the modifier.
  const appleCopy = key({ key: "c", metaKey: true });
  expect(handleShortcut(appleCopy, services.commands, ctx, true, document)).toBe(true);

  // In a text field the keys copy the field's text.
  const input = document.createElement("input");
  document.body.append(input);
  input.focus();
  const typing = key({ key: "c", ctrlKey: true });
  expect(handleShortcut(typing, services.commands, ctx, false, document)).toBe(false);
  expect(typing.defaultPrevented).toBe(false);
});

test("t17 the enabled rules of FR-33", () => {
  const selected = setup({ selection: ["a"] });
  expect(IDS.map(selected.enabled)).toEqual([true, true, true, true]);

  const empty = setup();
  expect(IDS.map(empty.enabled)).toEqual([false, false, true, true]);

  // Copying changes nothing: it is enabled in read-only sessions; the rest are not.
  const readOnly = setup({ readOnly: true, selection: ["a"] });
  expect(IDS.map(readOnly.enabled)).toEqual([false, true, false, false]);

  // While a text is edited, cut, copy and paste act on the text; paste in place is disabled.
  const editing = setup({ editing: true });
  expect(IDS.map(editing.enabled)).toEqual([true, true, true, false]);

  const noDocument = setup({ selection: ["a"] });
  noDocument.stores.documentInfo.setState({ revision: 2, state: null });
  expect(IDS.map(noDocument.enabled)).toEqual([false, false, false, false]);
});

test("t17 the Edit menu's order (FR-34)", () => {
  expect(appMenus.find((menu) => menu.id === "edit")?.items).toEqual([
    "edit.undo",
    "edit.redo",
    "separator",
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "edit.pasteInPlace",
    "edit.duplicate",
    "edit.delete",
    "separator",
    "edit.selectAll",
    "edit.deselectAll",
    "separator",
    "edit.rename",
  ]);
});

test("t17 titles, announcements and messages are in the catalog", () => {
  expect(clipboardCommands.map((spec) => t(spec.titleKey))).toEqual([
    "Cut",
    "Copy",
    "Paste",
    "Paste in place",
    "Paste here",
  ]);
  for (const id of [
    "editor.action.copied",
    "editor.action.cut",
    "editor.action.pasted",
    "editor.action.pastedText",
    "clipboard.tabOnly",
    "clipboard.nothing",
    "clipboard.pressToPaste",
    "clipboard.imagesLeftOut",
    "command.paste",
    "error.clipboard.unreadable",
    "error.clipboard.too_new",
    "error.clipboard.too_large",
    "error.clipboard.empty",
    "error.clipboard.assets_missing",
  ]) {
    expect(Object.hasOwn(catalog.source, id), id).toBe(true);
  }
});
