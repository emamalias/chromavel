// @vitest-environment jsdom
// SPEC-EDT-011 T-21: the palette on the real registry. Every command of each screen is
// listed except the three of FR-43, and the test fails if a fourth is left out; choosing
// each enabled one calls `runCommand` with its ID after the palette closed and focus
// returned; rows show title, group, shortcut and "On"; disabled rows, their reason and the
// announcement; the keys of FR-49; the result count's announcement; axe.
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import type { CommandContext } from "../../commands/context";
import type { Scope } from "../../commands/registry";
import { t } from "../../i18n/messages";
import { testContext, testServices } from "../../test/services";
import { CommandPalette, COUNT_INTERVAL } from "./CommandPalette";

/** The commands FR-43 leaves out, and no others. */
const LEFT_OUT = ["edit.pasteHere", "help.commandPalette", "view.showOriginal"];

function setup(scope: Scope = "editor") {
  const services = testServices();
  registerAppCommands(services.commands);
  const ctx = testContext(scope, services);
  const realRun = services.commands.runCommand.bind(services.commands);
  const run = vi.fn<(id: string, context: CommandContext) => boolean>(() => true);
  services.commands.runCommand = run;
  render(
    <ServicesContext value={services}>
      <button type="button">Opener</button>
      <CommandPalette />
    </ServicesContext>,
  );
  const opener = screen.getByRole("button", { name: "Opener" });
  const open = () => {
    opener.focus();
    act(() => {
      services.ui.getState().setPalette(ctx);
    });
    return screen.getByRole("dialog", { name: "Command palette" });
  };
  return { services, ctx, run, realRun, opener, open };
}

function options(dialog: HTMLElement): HTMLElement[] {
  return within(dialog).queryAllByRole("option");
}

function find(dialog: HTMLElement, id: string): HTMLElement {
  const found = options(dialog).find((option) => key(option) === id);
  if (found === undefined) throw new Error(`no row ${id}`);
  return found;
}

function field(dialog: HTMLElement): HTMLInputElement {
  const input = within(dialog).getByRole("searchbox");
  if (!(input instanceof HTMLInputElement)) throw new Error("no search field");
  return input;
}

/** The highlighted option, through the field's `aria-activedescendant`. */
function highlighted(dialog: HTMLElement): HTMLElement | null {
  const id = field(dialog).getAttribute("aria-activedescendant");
  return id === null ? null : document.getElementById(id);
}

/** Types into the field as a browser does, with the `beforeinput` event of forward typing
 * that jsdom does not send, on which the list highlights its first row. */
async function typeQuery(dialog: HTMLElement, text: string) {
  const input = field(dialog);
  input.addEventListener(
    "beforeinput",
    (event) => {
      if (!(event instanceof InputEvent) || event.inputType !== "") return;
      event.stopImmediatePropagation();
      input.dispatchEvent(
        new InputEvent("beforeinput", { inputType: "insertText", data: event.data }),
      );
    },
    { capture: true },
  );
  await userEvent.keyboard(text);
  await waitFor(() => {
    expect(highlighted(dialog)).not.toBeNull();
  });
}

function key(option: HTMLElement | null | undefined): string | null {
  return option?.getAttribute("data-key") ?? null;
}

test("t21 every command the screen offers is listed, except exactly three", () => {
  for (const scope of ["editor", "app"] as const) {
    const { services, open } = setup(scope);
    const dialog = open();
    const listed = options(dialog).map(key);
    const offered: string[] = services.commands.getCommands(scope).map((spec) => spec.id);
    const leftOut = offered.filter((id) => !listed.includes(id));
    expect(leftOut.sort()).toEqual(LEFT_OUT.filter((id) => offered.includes(id)).sort());
    expect(listed).toHaveLength(offered.length - leftOut.length);
    if (scope === "app") expect(listed.some((id) => id?.startsWith("arrange."))).toBe(false);
    cleanup();
  }
  // Exactly three specs say so (FR-43).
  const { services } = setup();
  const excluded = services.commands
    .getCommands("editor")
    .filter((spec) => spec.palette === false)
    .map((spec) => spec.id);
  expect(excluded.sort()).toEqual(LEFT_OUT);
});

test("t21 the list without a query is in the groups' order", () => {
  const { open } = setup();
  const groups = options(open()).map((option) => key(option)?.split(".")[0] ?? "");
  const order = ["tool", "edit", "arrange", "view", "file", "help"];
  const ranks = groups.map((group) => order.indexOf(group));
  expect(ranks).toEqual([...ranks].sort((a, b) => a - b));
  expect(new Set(groups).size).toBeGreaterThan(3);
});

test("t21 rows show title, group, the first shortcut and On", () => {
  const { open } = setup();
  const dialog = open();
  const shortcuts = find(dialog, "help.shortcuts");
  expect(shortcuts.textContent).toContain(t("command.help.shortcuts"));
  expect(shortcuts.textContent).toContain("Help");
  expect(shortcuts.querySelector("kbd [aria-hidden]")?.textContent).toBe("Ctrl+/");
  // The theme follows the system by default: that member of the choice is on.
  expect(find(dialog, "view.theme.system").textContent).toContain("On");
  expect(find(dialog, "view.theme.dark").textContent).not.toContain("On");
});

test("t21 choosing each enabled command closes the palette, returns focus, then runs it", async () => {
  const { services, run, opener, open } = setup();
  const enabled = options(open())
    .filter((option) => option.getAttribute("aria-disabled") !== "true")
    .map(key);
  expect(enabled.length).toBeGreaterThan(3);
  act(() => {
    services.ui.getState().setPalette(null);
  });
  for (const id of enabled) {
    if (id === null) continue;
    const seen: { closed: boolean; focus: Element | null }[] = [];
    run.mockImplementation(() => {
      seen.push({ closed: services.ui.getState().palette === null, focus: document.activeElement });
      return true;
    });
    const dialog = open();
    await userEvent.click(find(dialog, id));
    expect(run).toHaveBeenLastCalledWith(id, expect.anything());
    expect(seen).toEqual([{ closed: true, focus: opener }]);
    run.mockClear();
  }
});

test("t21 a disabled command stays listed, does not run, and says why", async () => {
  const { run, open } = setup();
  const dialog = open();
  // With no engine, Undo is disabled.
  const undo = find(dialog, "edit.undo");
  expect(undo.getAttribute("aria-disabled")).toBe("true");
  await userEvent.click(undo);
  expect(run).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "Command palette" })).toBeTruthy();
  expect(within(dialog).getByRole("status").textContent).toBe("Not available now");
});

test("t21 the reason a row cannot run is not replaced by a count still due", async () => {
  const { run, open } = setup();
  const dialog = open();
  await typeQuery(dialog, "undo");
  // Chosen before the count of the typed query is announced.
  await userEvent.keyboard("{Enter}");
  expect(run).not.toHaveBeenCalled();
  const status = within(dialog).getByRole("status");
  expect(status.textContent).toBe("Not available now");
  await new Promise((resolve) => setTimeout(resolve, COUNT_INTERVAL + 100));
  expect(status.textContent).toBe("Not available now");
});

test("t21 the keys: arrows wrap, Home, End, pages, Escape and Mod+K", async () => {
  const { services, open, opener } = setup();
  const dialog = open();
  expect(document.activeElement).toBe(field(dialog));
  const all = options(dialog);
  await userEvent.keyboard("{ArrowDown}");
  expect(key(highlighted(dialog))).toBe(key(all[0]));
  await userEvent.keyboard("{ArrowDown}");
  expect(key(highlighted(dialog))).toBe(key(all[1]));
  await userEvent.keyboard("{ArrowUp}{ArrowUp}");
  expect(key(highlighted(dialog))).toBe(key(all.at(-1)));
  await userEvent.keyboard("{ArrowDown}");
  expect(key(highlighted(dialog))).toBe(key(all[0]));
  await userEvent.keyboard("{End}");
  expect(key(highlighted(dialog))).toBe(key(all.at(-1)));
  await userEvent.keyboard("{Home}");
  expect(key(highlighted(dialog))).toBe(key(all[0]));
  await userEvent.keyboard("{PageDown}");
  expect(key(highlighted(dialog))).not.toBe(key(all[0]));
  // Typing highlights the first row; "rul" puts Rulers first.
  await typeQuery(dialog, "rul");
  expect(key(options(dialog)[0])).toBe("view.toggleRulers");
  expect(key(highlighted(dialog))).toBe("view.toggleRulers");
  // Escape clears the query, then closes.
  await userEvent.keyboard("{Escape}");
  expect(field(dialog).value).toBe("");
  expect(services.ui.getState().palette).not.toBeNull();
  await userEvent.keyboard("{Escape}");
  await waitFor(() => {
    expect(services.ui.getState().palette).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(opener);
  });
  // Mod+K closes it too.
  open();
  await userEvent.keyboard("{Control>}k{/Control}");
  expect(services.ui.getState().palette).toBeNull();
});

test("t21 Enter runs the highlighted command", async () => {
  const { run, open } = setup();
  const dialog = open();
  await typeQuery(dialog, "keyb");
  expect(key(highlighted(dialog))).toBe("help.shortcuts");
  await userEvent.keyboard("{Enter}");
  expect(run).toHaveBeenCalledWith("help.shortcuts", expect.anything());
});

test("t21 the number of results is announced, and an empty list says so", async () => {
  const { open } = setup();
  const dialog = open();
  const status = within(dialog).getByRole("status");
  expect(status.textContent).toBe("");
  await userEvent.keyboard("zzzq");
  expect(within(dialog).getByText("No matching commands", { selector: ".empty, p" })).toBeTruthy();
  await waitFor(
    () => {
      expect(status.textContent).toBe("No matching commands");
    },
    { timeout: 1500 },
  );
  await userEvent.keyboard("{Escape}rulers");
  await waitFor(
    () => {
      expect(status.textContent).toBe("1 command");
    },
    { timeout: 1500 },
  );
});

test("t21 the palette opens from the registry's command on every screen", () => {
  for (const scope of ["editor", "app"] as const) {
    const { services, ctx, realRun } = setup(scope);
    act(() => {
      expect(realRun("help.commandPalette", ctx)).toBe(true);
    });
    expect(services.ui.getState().palette).toBe(ctx);
    expect(screen.getByRole("dialog", { name: "Command palette" })).toBeTruthy();
    cleanup();
  }
});

test("t21 axe", async () => {
  const { open } = setup();
  const dialog = open();
  await userEvent.keyboard("{ArrowDown}");
  const results = await axe.run(dialog, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(results.violations.map(({ id, help }) => `${id}: ${help}`)).toEqual([]);
});
