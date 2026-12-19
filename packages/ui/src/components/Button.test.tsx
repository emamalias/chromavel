// SPEC-EDT-010 T-5: Button, IconButton and their tooltip.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Trash } from "lucide-react";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button, IconButton } from "./Button";

test("t5 a button runs on click, Enter and Space, and not when disabled", async () => {
  const user = userEvent.setup();
  const onPress = vi.fn();
  const { rerender } = render(<Button onPress={onPress}>Save</Button>);
  const button = screen.getByRole("button", { name: "Save" });
  await user.click(button);
  expect(document.activeElement).toBe(button);
  await user.keyboard("{Enter}");
  await user.keyboard(" ");
  expect(onPress).toHaveBeenCalledTimes(3);

  rerender(
    <Button onPress={onPress} isDisabled>
      Save
    </Button>,
  );
  await user.click(button);
  expect(onPress).toHaveBeenCalledTimes(3);
  expect(button.getAttribute("disabled")).not.toBeNull();
  await expectNoAxeViolations();
});

test("t5 an icon button is named by its label and shows it as a tooltip on keyboard focus", async () => {
  const user = userEvent.setup();
  const onPress = vi.fn();
  render(<IconButton label="Delete layer" icon={Trash} onPress={onPress} />);
  const button = screen.getByRole("button", { name: "Delete layer" });
  expect(button.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");

  await user.tab();
  const tooltip = await screen.findByRole("tooltip");
  expect(tooltip.textContent).toBe("Delete layer");
  await expectNoAxeViolations();

  await user.keyboard("{Escape}");
  expect(screen.queryByRole("tooltip")).toBeNull();
  await user.keyboard("{Enter}");
  expect(onPress).toHaveBeenCalledOnce();
});

test("spec-edt-007 t15 an unavailable icon button stays focusable and gives its reason", async () => {
  const user = userEvent.setup();
  const onPress = vi.fn();
  const onUnavailablePress = vi.fn();
  const reason = "Select three or more layers to distribute them.";
  const { rerender } = render(
    <IconButton
      label="Distribute"
      icon={Trash}
      shortcut="Alt+Shift+H"
      unavailableReason={reason}
      onPress={onPress}
      onUnavailablePress={onUnavailablePress}
    />,
  );
  const button = screen.getByRole("button", { name: "Distribute" });
  expect(button.getAttribute("aria-disabled")).toBe("true");
  expect(button.getAttribute("disabled")).toBeNull();
  const describedBy = button.getAttribute("aria-describedby") ?? "";
  expect(document.getElementById(describedBy)?.textContent).toBe(reason);

  await user.tab();
  expect(document.activeElement).toBe(button);
  const tooltip = await screen.findByRole("tooltip");
  expect(tooltip.textContent).toBe(`Distribute (Alt+Shift+H)\n${reason}`);
  await expectNoAxeViolations();

  await user.keyboard("{Enter}");
  await user.keyboard(" ");
  await user.click(button);
  expect(onPress).not.toHaveBeenCalled();
  expect(onUnavailablePress).toHaveBeenCalledTimes(3);

  rerender(
    <IconButton
      label="Distribute"
      icon={Trash}
      onPress={onPress}
      onUnavailablePress={onUnavailablePress}
    />,
  );
  expect(button.getAttribute("aria-disabled")).toBeNull();
  expect(button.getAttribute("aria-describedby")).toBeNull();
  await user.click(button);
  expect(onPress).toHaveBeenCalledOnce();
});
