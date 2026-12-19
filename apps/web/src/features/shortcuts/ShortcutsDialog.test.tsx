// @vitest-environment jsdom
// SPEC-EDT-008 T-19: the shortcuts reference. One row per registry command with a shortcut
// on the platform, with its title and all its shortcuts, and one per canvas key; a command
// registered by the test appears; the groups and their order; no row for a command without
// a shortcut; on a screen of scope `app`, no editor commands and no canvas keys; keys are
// `kbd` elements read as words; focus moves in and returns; `Escape` and "Close"; axe.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { act } from "react";
import { expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import { type Scope, shortcutsFor } from "../../commands/registry";
import { formatShortcut } from "../../commands/shortcuts";
import { type MessageId, t } from "../../i18n/messages";
import { testServices } from "../../test/services";
import { canvasKeys } from "./canvas-keys";
import { ShortcutsDialog } from "./ShortcutsDialog";

/** A title for the test's own command; any catalog message does. */
const TEST_TITLE: MessageId = "command.view.resetPanels";

function setup(scope: Scope, apple = false) {
  const services = { ...testServices(), applePlatform: apple };
  registerAppCommands(services.commands);
  services.commands.registerCommand({
    id: "edit.testOnly",
    titleKey: TEST_TITLE,
    scope: "editor",
    defaultShortcut: [{ key: "F9" }, { key: "F9", shift: true }],
    isEnabled: () => true,
    run: vi.fn(),
  });
  render(
    <ServicesContext value={services}>
      <button type="button">Opener</button>
      <ShortcutsDialog />
    </ServicesContext>,
  );
  const opener = screen.getByRole("button", { name: "Opener" });
  opener.focus();
  act(() => {
    services.ui.getState().setShortcutsOpen(scope);
  });
  return { services, opener, dialog: screen.getByRole("dialog", { name: "Keyboard shortcuts" }) };
}

/** The table rows of the dialog, as [group, action, shortcuts shown]. */
function rows(dialog: HTMLElement): [string, string, string][] {
  return within(dialog)
    .getAllByRole("table")
    .flatMap((table) => {
      const heading =
        document.getElementById(table.getAttribute("aria-labelledby") ?? "")?.textContent ?? "";
      return within(table)
        .getAllByRole("row")
        .slice(1)
        .map((row): [string, string, string] => {
          const [action, keys] = within(row).getAllByRole("cell");
          const shown = Array.from(keys?.querySelectorAll("kbd") ?? []).map(
            (kbd) => kbd.querySelector('[aria-hidden="true"]')?.textContent ?? "",
          );
          return [heading, action?.textContent ?? "", shown.join(" | ")];
        });
    });
}

function headings(dialog: HTMLElement): string[] {
  return within(dialog)
    .getAllByRole("heading", { level: 3 })
    .map((heading) => heading.textContent);
}

test("t19 every command with a shortcut, and every canvas key, has one row", () => {
  const { services, dialog } = setup("editor");
  const listed = rows(dialog);
  const commands = services.commands
    .getCommands("editor")
    .filter((spec) => shortcutsFor(spec, false).length > 0);
  for (const spec of commands) {
    const shown = shortcutsFor(spec, false)
      .map((shortcut) => formatShortcut(shortcut, false))
      .join(" | ");
    const matching = listed.filter(
      ([, action, keys]) => action === t(spec.titleKey) && keys === shown,
    );
    expect(matching, spec.id).toHaveLength(1);
  }
  // The test's own command, with both its shortcuts, without a change to the dialog.
  expect(listed).toContainEqual(["Edit", t(TEST_TITLE), "F9 | Shift+F9"]);
  // A command without a shortcut has no row.
  expect(listed.some(([, action]) => action === t("command.edit.deselectAll"))).toBe(false);
  const canvasRows = listed.filter(
    ([group]) => group === "On the canvas" || group === "While editing text",
  );
  expect(canvasRows).toHaveLength(canvasKeys.length);
  expect(listed).toHaveLength(commands.length + canvasKeys.length);
});

test("t19 the groups and their order; the columns", () => {
  const { dialog } = setup("editor");
  expect(headings(dialog)).toEqual([
    "Tools",
    "Edit",
    "Arrange",
    "View",
    "File",
    "Help",
    "On the canvas",
    "While editing text",
  ]);
  const columns = within(dialog)
    .getAllByRole("columnheader")
    .slice(0, 2)
    .map((header) => header.textContent);
  expect(columns).toEqual(["Action", "Shortcut"]);
});

test("t19 on a screen of scope app: no editor commands and no canvas keys", () => {
  const { dialog } = setup("app");
  expect(headings(dialog)).toEqual(["View", "File", "Help"]);
  const actions = rows(dialog).map(([, action]) => action);
  expect(actions).not.toContain(t("command.edit.undo"));
  // "Open file…" is on the home screen too (SPEC-EDT-009 section 3); "Save to file…" is not.
  expect(actions).toContain(t("command.file.openFile"));
  expect(actions).not.toContain(t("command.file.saveToFile"));
  expect(actions).toContain("Keyboard shortcuts");
});

test("t19 keys are kbd elements read as words", () => {
  const { dialog } = setup("editor");
  const row = within(dialog)
    .getAllByRole("row")
    .find((candidate) => candidate.textContent.startsWith("Paste in place"));
  const kbd = row?.querySelector("kbd");
  expect(kbd?.querySelector('[aria-hidden="true"]')?.textContent).toBe("Ctrl+Shift+V");
  expect(kbd?.textContent).toContain("Control plus Shift plus V");
});

test("t19 on Apple platforms the keys are symbols with spoken names", () => {
  const { dialog } = setup("editor", true);
  const row = within(dialog)
    .getAllByRole("row")
    .find((candidate) => candidate.textContent.startsWith("Paste in place"));
  const kbd = row?.querySelector("kbd");
  expect(kbd?.querySelector('[aria-hidden="true"]')?.textContent).toBe("⇧⌘V");
  expect(kbd?.textContent).toContain("Command plus Shift plus V");
});

test("t19 focus moves in, Escape and Close close it, and focus returns", async () => {
  const user = userEvent.setup();
  const { services, opener, dialog } = setup("editor");
  await waitFor(() => {
    expect(dialog.contains(document.activeElement)).toBe(true);
  });
  await user.keyboard("{Escape}");
  await waitFor(() => {
    expect(services.ui.getState().shortcutsOpen).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(opener);
  });

  act(() => {
    services.ui.getState().setShortcutsOpen("editor");
  });
  await user.click(screen.getByRole("button", { name: "Close" }));
  await waitFor(() => {
    expect(services.ui.getState().shortcutsOpen).toBeNull();
  });
});

test("t19 axe", async () => {
  const { dialog } = setup("editor");
  const results = await axe.run(dialog, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(results.violations.map(({ id, help }) => `${id}: ${help}`)).toEqual([]);
});
