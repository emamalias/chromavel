// SPEC-EDT-010 T-5: Select.
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Select, SelectItem } from "./Select";

function Units({ onChange }: { onChange: (key: unknown) => void }) {
  return (
    <Select label="Units" placeholder="Choose units" onChange={onChange} disabledKeys={["cm"]}>
      <SelectItem id="px">Pixels</SelectItem>
      <SelectItem id="cm">Centimeters</SelectItem>
      <SelectItem id="in">Inches</SelectItem>
      <SelectItem id="pt">Points</SelectItem>
    </Select>
  );
}

test("t5 a select opens from the keyboard, moves, type-ahead finds, and Enter chooses", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<Units onChange={onChange} />);
  const button = screen.getByRole("button", { name: /Units/ });
  expect(button.textContent).toContain("Choose units");
  await user.tab();
  await user.keyboard("{ArrowDown}");
  const listbox = await screen.findByRole("listbox");
  expect(listbox).toBeDefined();
  const focused = () => document.activeElement?.textContent;
  expect(focused()).toBe("Pixels");
  await user.keyboard("{ArrowDown}");
  expect(focused()).toBe("Inches");
  await user.keyboard("{End}");
  expect(focused()).toBe("Points");
  await user.keyboard("{Home}");
  await user.keyboard("i");
  expect(focused()).toBe("Inches");
  await expectNoAxeViolations();

  await user.keyboard("{Enter}");
  expect(onChange).toHaveBeenLastCalledWith("in");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(button.textContent).toContain("Inches");
  await waitFor(() => {
    expect(document.activeElement).toBe(button);
  });
});

test("t5 Escape closes a select without changing it", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<Units onChange={onChange} />);
  await user.tab();
  await user.keyboard("{ArrowDown}");
  await screen.findByRole("listbox");
  await user.keyboard("{ArrowDown}{Escape}");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(onChange).not.toHaveBeenCalled();
});
