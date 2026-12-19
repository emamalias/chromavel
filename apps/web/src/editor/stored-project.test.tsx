// @vitest-environment jsdom
// SPEC-EDT-009 T-17, the editor's interface for stored projects: the title's rename with
// `Enter`, `Escape` and a rejected name; "Design not found"; "This design can't be opened"
// for a damaged document and one from a newer version, with the download of the stored data;
// "open in another tab"; the storage banner on a failed save, gone after a successful one;
// the nearly-full warning; the lost-lock dialog; the engine failure dialog's line with and
// without a save time. T-14 in part: file names (FR-49).

import { EngineRequestError } from "@chromavel/engine-client";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { createRef } from "react";
import { expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { EngineFailureDialog } from "../app/EngineFailureDialog";
import { ServicesContext } from "../app/services";
import { testContext, testServices } from "../test/services";
import { DesignTitle } from "./DesignTitle";
import { projectFileName } from "./file-name";
import {
  acquireSession,
  type ProjectSession,
  releaseSession,
  type SessionState,
} from "./project-session";
import { CannotOpenScreen, DesignNotFoundScreen, OpenElsewhereScreen } from "./ProjectScreens";
import { LostLockDialog, StorageNotices } from "./StorageNotices";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ to, children }: { to: string; children: ReactNode }) => <a href={to}>{children}</a>,
}));

function renderTitle(rename: (name: string) => Promise<unknown>, editable = true) {
  const services = testServices();
  const heading = createRef<HTMLHeadingElement>();
  const view = render(
    <ServicesContext value={services}>
      <DesignTitle heading={heading} name="Poster" editable={editable} rename={rename} />
    </ServicesContext>,
  );
  return { services, view };
}

test("the title is the level-1 heading with a Rename design button", () => {
  renderTitle(() => Promise.resolve());
  const heading = screen.getByRole("heading", { level: 1, name: "Poster" });
  const button = screen.getByRole("button", { name: "Rename design" });
  expect(heading.contains(button)).toBe(true);
  expect(button.textContent).toBe("Poster");
});

test("without an editable document the title is text", () => {
  renderTitle(() => Promise.resolve(), false);
  expect(screen.getByRole("heading", { level: 1, name: "Poster" }).textContent).toBe("Poster");
  expect(screen.queryByRole("button")).toBeNull();
});

test("Enter sends the new name; Escape keeps the old one", async () => {
  const user = userEvent.setup();
  const rename = vi.fn(() => Promise.resolve());
  const { services } = renderTitle(rename);
  await user.click(screen.getByRole("button", { name: "Rename design" }));
  const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Design name" });
  expect(document.activeElement).toBe(field);
  // The name is selected, so typing replaces it.
  expect([field.selectionStart, field.selectionEnd]).toEqual([0, "Poster".length]);
  await user.keyboard("Flyer{Enter}");
  expect(rename).toHaveBeenCalledExactlyOnceWith("Flyer");
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(services.ui.getState().action).toMatchObject({ kind: "renamed", name: "Flyer" });

  // `file.rename` opens the field through the ui store.
  services.ui.getState().setRenamingDesign(true);
  await screen.findByRole("textbox", { name: "Design name" });
  await user.keyboard("Other{Escape}");
  expect(rename).toHaveBeenCalledOnce();
  expect(screen.queryByRole("textbox")).toBeNull();
});

test("a rejected name shows its message and keeps the field open", async () => {
  const user = userEvent.setup();
  const rename = vi.fn((name: string) =>
    name.trim() === ""
      ? Promise.reject(
          new EngineRequestError({ code: "document.invalid_name", severity: "warning" }),
        )
      : Promise.resolve(),
  );
  renderTitle(rename);
  await user.click(screen.getByRole("button", { name: "Rename design" }));
  await user.keyboard("{Backspace}{Enter}");
  expect(screen.getByRole("alert").textContent).toBe("Enter a name of up to 200 characters.");
  const field = screen.getByRole("textbox", { name: "Design name" });
  expect(field.getAttribute("aria-invalid")).toBe("true");
  // Leaving the field does not close it while the name is rejected.
  await user.tab();
  expect(screen.getByRole("textbox", { name: "Design name" })).toBeDefined();
  await user.click(field);
  await user.keyboard("Menu{Enter}");
  expect(rename).toHaveBeenLastCalledWith("Menu");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.queryByRole("textbox")).toBeNull();
});

test("Design not found links back to the designs", () => {
  render(<DesignNotFoundScreen />);
  expect(screen.getByRole("heading", { level: 1, name: "Design not found" })).toBeDefined();
  expect(screen.getByRole("link", { name: "Back to your designs" }).getAttribute("href")).toBe("/");
  expect(document.title).toBe("Design not found – Chromavel");
});

test("a damaged design offers the stored data; a missing one does not", async () => {
  const user = userEvent.setup();
  const download = vi.fn();
  const { unmount } = render(
    <CannotOpenScreen problem={{ reason: "damaged" }} download={download} />,
  );
  expect(
    screen.getByRole("heading", { level: 1, name: "This design can't be opened" }),
  ).toBeDefined();
  expect(screen.getByText("Its stored data is damaged.")).toBeDefined();
  await user.click(screen.getByRole("button", { name: "Download the stored data" }));
  expect(download).toHaveBeenCalledOnce();
  expect(screen.getByRole("link", { name: "Back to your designs" })).toBeDefined();
  unmount();

  render(<CannotOpenScreen problem={{ reason: "damaged" }} />);
  expect(screen.queryByRole("button", { name: "Download the stored data" })).toBeNull();
});

test("a design from a newer version names both versions", () => {
  render(
    <CannotOpenScreen
      problem={{ reason: "tooNew", fileVersion: 3, supportedVersion: 1 }}
      download={() => undefined}
    />,
  );
  expect(
    screen.getByText(
      "It was saved by a newer version of Chromavel (format version 3); this version opens up to format version 1.",
    ),
  ).toBeDefined();
});

/** A session whose state the test sets. */
function stubSession(state: Partial<SessionState> = {}) {
  const store = createStore<SessionState>(() => ({
    view: { phase: "open", record: {} as never },
    save: "saved",
    failure: null,
    lost: false,
    lastSaved: null,
    nearlyFull: false,
    ...state,
  }));
  const retry = vi.fn();
  const copy = vi.fn(() => Promise.resolve({ file: new Uint8Array([1]), missing: 2 }));
  const session = {
    id: "00000000-0000-4000-8000-000000000001",
    store,
    retry,
    copy,
    holders: 0,
    left: false,
    open: () => Promise.resolve(),
    leave: () => Promise.resolve(),
  } as unknown as ProjectSession;
  return { session, store, retry, copy };
}

function withServices(node: ReactNode, services = testServices()) {
  return render(<ServicesContext value={services}>{node}</ServicesContext>);
}

test("open in another tab offers Open here", async () => {
  const user = userEvent.setup();
  const openHere = vi.fn();
  render(<OpenElsewhereScreen openHere={openHere} />);
  expect(
    screen.getByRole("heading", { level: 1, name: "This design is open in another tab" }),
  ).toBeDefined();
  await user.click(screen.getByRole("button", { name: "Open here" }));
  expect(openHere).toHaveBeenCalledOnce();
  expect(screen.getByRole("link", { name: "Back to your designs" })).toBeDefined();
});

test("the storage banner shows on a failed save and goes after a successful one", async () => {
  const user = userEvent.setup();
  URL.createObjectURL = vi.fn(() => "blob:copy");
  URL.revokeObjectURL = vi.fn();
  const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
  const { session, store, retry, copy } = stubSession();
  withServices(<StorageNotices session={session} name="Poster: draft" />);
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toBe("");

  act(() => {
    store.setState({ save: "failed", failure: "project.quota_exceeded" });
  });
  expect(alert.textContent).toContain("Your changes can't be saved in this browser.");
  expect(alert.textContent).toContain("The browser's storage for this site is full.");
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(retry).toHaveBeenCalledOnce();
  await user.click(screen.getByRole("button", { name: "Download a copy" }));
  expect(copy).toHaveBeenCalledOnce();
  expect(click).toHaveBeenCalledOnce();
  expect((click.mock.contexts[0] as HTMLAnchorElement).download).toBe("Poster- draft.chromavel");

  act(() => {
    store.setState({ save: "saved", failure: null });
  });
  expect(screen.getByRole("alert").textContent).toBe("");
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  click.mockRestore();
});

test("the nearly-full warning is dismissed for the tab", async () => {
  const user = userEvent.setup();
  const services = testServices();
  const { session } = stubSession({ nearlyFull: true });
  const { unmount } = withServices(<StorageNotices session={session} name="Poster" />, services);
  expect(screen.getByRole("status").textContent).toContain("Browser storage is almost full.");
  await user.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByRole("status")).toBeNull();
  unmount();
  withServices(<StorageNotices session={session} name="Poster" />, services);
  expect(screen.queryByRole("status")).toBeNull();
});

test("the lost-lock dialog cannot be dismissed and leads home", async () => {
  const user = userEvent.setup();
  const services = testServices();
  const goHome = vi.fn();
  const ctx = { ...testContext("editor", services), goHome };
  const { session, store } = stubSession();
  withServices(<LostLockDialog session={session} name="Poster" ctx={ctx} />, services);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  act(() => {
    store.setState({ lost: true, save: "failed" });
  });
  const dialog = screen.getByRole("alertdialog", { name: "This design was opened in another tab" });
  expect(dialog.textContent).toContain("Changes made here are no longer saved.");
  await user.keyboard("{Escape}");
  expect(screen.getByRole("alertdialog")).toBeDefined();
  await user.click(screen.getByRole("button", { name: "Back to your designs" }));
  expect(goHome).toHaveBeenCalledOnce();
});

test("the engine failure dialog says when the open design was last saved", () => {
  const services = testServices();
  services.engine.setState({
    status: "failed",
    failure: { code: "engine.panic", severity: "fatal" },
  });
  const saved = new Date();
  saved.setHours(9, 41, 0, 0);
  const { session, store } = stubSession({ lastSaved: saved.getTime() });
  const current = acquireSession(session.id, () => session);
  const time = new Intl.DateTimeFormat("en", { timeStyle: "short" }).format(saved);
  withServices(<EngineFailureDialog />, services);
  expect(
    screen.getByText(`Your design was last saved at ${time}. Reloading opens that version.`),
  ).toBeDefined();
  act(() => {
    store.setState({ lastSaved: null });
  });
  expect(screen.getByText("Your design was never saved.")).toBeDefined();
  releaseSession(current);
});

test("t14 file names replace refused characters and keep 100 characters", () => {
  expect(projectFileName("Poster", "Untitled design")).toBe("Poster.chromavel");
  expect(projectFileName('a/b\\c:d*e?f"g<h>i|j\u0007k', "Untitled design")).toBe(
    "a-b-c-d-e-f-g-h-i-j-k.chromavel",
  );
  expect(projectFileName("   ", "Untitled design")).toBe("Untitled design.chromavel");
  expect(projectFileName("x".repeat(150), "Untitled design")).toBe(`${"x".repeat(100)}.chromavel`);
  // Characters, not code units: an emoji counts once.
  expect(projectFileName("👩‍🎨".repeat(101), "Untitled design")).toBe(
    `${"👩‍🎨".repeat(100)}.chromavel`,
  );
});
