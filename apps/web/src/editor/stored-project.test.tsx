// @vitest-environment jsdom
// SPEC-EDT-009 T-17, the editor's interface for stored projects: the title's rename with
// `Enter`, `Escape` and a rejected name; "Design not found"; "This design can't be opened"
// for a damaged document and one from a newer version, with the download of the stored data.

import { EngineRequestError } from "@chromavel/engine-client";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { createRef } from "react";
import { expect, test, vi } from "vitest";

import { ServicesContext } from "../app/services";
import { testServices } from "../test/services";
import { DesignTitle } from "./DesignTitle";
import { CannotOpenScreen, DesignNotFoundScreen } from "./ProjectScreens";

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
