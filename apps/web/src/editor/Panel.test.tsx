// @vitest-environment jsdom
// SPEC-EDT-010 TR-5 and section 9: a panel that closes while it holds focus hands focus to
// the canvas host (a button stands in for it here); a panel that closes without focus leaves focus alone.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useRef, useState } from "react";
import { expect, test } from "vitest";

import { Panel } from "./Panel";

function Layout() {
  const [open, setOpen] = useState(true);
  const canvas = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button
        onClick={() => {
          setOpen(!open);
        }}
      >
        Toggle
      </button>
      {open && (
        <Panel
          side="left"
          title="Layers"
          empty="Layers will appear here."
          onFocusLost={() => canvas.current?.focus()}
        />
      )}
      <button ref={canvas}>Canvas</button>
    </>
  );
}

test("closing the focused panel moves focus to the canvas host", async () => {
  render(<Layout />);
  const panel = screen.getByRole("complementary", { name: "Layers" });
  panel.tabIndex = -1;
  panel.focus();
  // Close it without moving focus, as a shortcut would.
  fireEvent.click(screen.getByRole("button", { name: "Toggle" }));
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Canvas" }));
  });
});

test("closing a panel without focus leaves focus where it is", async () => {
  render(<Layout />);
  const toggle = screen.getByRole("button", { name: "Toggle" });
  toggle.focus();
  fireEvent.click(toggle);
  expect(screen.queryByRole("complementary")).toBeNull();
  await new Promise((resolve) => setTimeout(resolve, 10));
  expect(document.activeElement).toBe(toggle);
});
