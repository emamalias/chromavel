// SPEC-EDT-005 T-7, the component: a context menu opened at a point or at an element, focused
// on its first item, with the menu's keys; Escape, a click outside and an item's action close it.
// Where focus goes afterwards is the caller's choice (the layers panel's test covers its own).
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { ContextMenu, type ContextMenuAnchor } from "./ContextMenu";
import { MenuItem } from "./Menu";

function Harness({ onAction }: { onAction: (key: unknown) => void }) {
  const [anchor, setAnchor] = useState<ContextMenuAnchor | null>(null);
  return (
    <>
      <button
        onContextMenu={(event) => {
          event.preventDefault();
          setAnchor({ x: event.clientX, y: event.clientY });
        }}
        onKeyDown={(event) => {
          if (event.key === "F10" && event.shiftKey) setAnchor(event.currentTarget);
        }}
      >
        Target
      </button>
      <ContextMenu
        anchor={anchor}
        onClose={() => {
          setAnchor(null);
        }}
        onAction={onAction}
        aria-label="Actions"
      >
        <MenuItem id="copy">Copy</MenuItem>
        <MenuItem id="paste" isDisabled>
          Paste
        </MenuItem>
        <MenuItem id="delete">Delete</MenuItem>
      </ContextMenu>
    </>
  );
}

test("t7 opens at a point, focuses its first item and runs an item", async () => {
  const user = userEvent.setup();
  const onAction = vi.fn<(key: unknown) => void>();
  render(<Harness onAction={onAction} />);
  expect(screen.queryByRole("menu")).toBeNull();
  await user.pointer({ keys: "[MouseRight]", target: screen.getByRole("button") });
  const menu = screen.getByRole("menu", { name: "Actions" });
  expect(document.activeElement).toBe(screen.getByRole("menuitem", { name: "Copy" }));
  // Disabled items are skipped by the arrow keys.
  await user.keyboard("{ArrowDown}");
  expect(document.activeElement).toBe(screen.getByRole("menuitem", { name: "Delete" }));
  await expectNoAxeViolations(menu);
  await user.keyboard("{Enter}");
  expect(onAction.mock.calls.map(([key]) => key)).toEqual(["delete"]);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("t7 opens at an element; Escape and a click outside close it", async () => {
  const user = userEvent.setup();
  const onAction = vi.fn<(key: unknown) => void>();
  render(<Harness onAction={onAction} />);
  const target = screen.getByRole("button");
  target.focus();
  await user.keyboard("{Shift>}{F10}{/Shift}");
  expect(screen.getByRole("menu", { name: "Actions" })).toBeTruthy();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();

  await user.pointer({ keys: "[MouseRight]", target });
  expect(screen.getByRole("menu")).toBeTruthy();
  await user.click(document.body);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(onAction).not.toHaveBeenCalled();
});
