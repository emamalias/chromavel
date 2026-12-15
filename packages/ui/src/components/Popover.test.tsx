// SPEC-EDT-010 T-5: Popover.
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Dialog as AriaDialog } from "react-aria-components";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button } from "./Button";
import { DialogTrigger } from "./Dialog";
import { Popover } from "./Popover";

test("t5 a popover opens from its trigger, closes with Escape and returns focus", async () => {
  const user = userEvent.setup();
  render(
    <DialogTrigger>
      <Button>Details</Button>
      <Popover>
        <AriaDialog aria-label="Details">
          <Button>Inside</Button>
        </AriaDialog>
      </Popover>
    </DialogTrigger>,
  );
  const trigger = screen.getByRole("button", { name: "Details" });
  await user.tab();
  await user.keyboard("{Enter}");
  const dialog = await screen.findByRole("dialog", { name: "Details" });
  expect(dialog.contains(document.activeElement)).toBe(true);
  await expectNoAxeViolations();

  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(trigger);
  });
});
