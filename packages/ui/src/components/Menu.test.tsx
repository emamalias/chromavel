// SPEC-EDT-010 T-5: Menu, with sections, shortcuts, selection and a submenu.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button } from "./Button";
import { Menu, MenuItem, MenuSection, MenuSeparator, MenuTrigger, SubmenuTrigger } from "./Menu";

function ViewMenu({
  onAction,
  theme = "system",
}: {
  onAction: (key: unknown) => void;
  theme?: string;
}) {
  return (
    <MenuTrigger>
      <Button>View</Button>
      <Menu aria-label="View" onAction={onAction}>
        <MenuItem id="layers" shortcut="Ctrl+1">
          Layers panel
        </MenuItem>
        <MenuItem id="grid" isDisabled>
          Grid
        </MenuItem>
        <MenuItem id="properties">Properties panel</MenuItem>
        <MenuSeparator />
        <SubmenuTrigger>
          <MenuItem id="theme">Theme</MenuItem>
          <Menu
            isSubmenu
            aria-label="Theme"
            selectionMode="single"
            selectedKeys={[theme]}
            onAction={onAction}
          >
            <MenuSection title="Appearance">
              <MenuItem id="system">System</MenuItem>
              <MenuItem id="light">Light</MenuItem>
              <MenuItem id="dark">Dark</MenuItem>
            </MenuSection>
          </Menu>
        </SubmenuTrigger>
      </Menu>
    </MenuTrigger>
  );
}

test("t5 a menu opens from the keyboard and moves with arrows, Home, End and type-ahead", async () => {
  const user = userEvent.setup();
  render(<ViewMenu onAction={vi.fn()} />);
  await user.tab();
  await user.keyboard("{Enter}");
  const menu = await screen.findByRole("menu", { name: "View" });
  const focused = () => document.activeElement?.textContent;
  expect(focused()).toContain("Layers panel");
  // The disabled item is skipped.
  await user.keyboard("{ArrowDown}");
  expect(focused()).toBe("Properties panel");
  await user.keyboard("{End}");
  expect(focused()).toBe("Theme");
  await user.keyboard("{Home}");
  expect(focused()).toContain("Layers panel");
  await user.keyboard("p");
  expect(focused()).toBe("Properties panel");
  expect(within(menu).getByText("Ctrl+1").tagName).toBe("KBD");
  await expectNoAxeViolations();

  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "View" }));
  });
});

test("t5 choosing an item runs it and closes the menu; disabled items do not run", async () => {
  const user = userEvent.setup();
  const onAction = vi.fn();
  render(<ViewMenu onAction={onAction} />);
  await user.click(screen.getByRole("button", { name: "View" }));
  const grid = await screen.findByRole("menuitem", { name: "Grid" });
  expect(grid.getAttribute("aria-disabled")).toBe("true");
  await user.click(grid);
  expect(onAction).not.toHaveBeenCalled();
  await user.click(screen.getByRole("menuitem", { name: "Properties panel" }));
  expect(onAction.mock.lastCall?.[0]).toBe("properties");
  expect(screen.queryByRole("menu")).toBeNull();
});

test("t5 a submenu opens with the arrow key and shows the selection", async () => {
  const user = userEvent.setup();
  const onAction = vi.fn();
  render(<ViewMenu onAction={onAction} theme="dark" />);
  await user.tab();
  await user.keyboard("{Enter}{End}{ArrowRight}");
  const submenu = await screen.findByRole("menu", { name: "Theme" });
  const dark = within(submenu).getByRole("menuitemradio", { name: "Dark" });
  expect(dark.getAttribute("aria-checked")).toBe("true");
  expect(
    within(submenu).getByRole("menuitemradio", { name: "Light" }).getAttribute("aria-checked"),
  ).toBe("false");
  expect(within(submenu).getByRole("group", { name: "Appearance" })).toBeDefined();
  await expectNoAxeViolations();

  // Focus starts on the selected item.
  expect(document.activeElement).toBe(dark);
  await user.keyboard("{ArrowUp}{Enter}");
  expect(onAction.mock.lastCall?.[0]).toBe("light");
});
