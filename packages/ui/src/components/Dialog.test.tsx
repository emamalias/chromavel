// SPEC-EDT-010 T-5: Modal, Dialog and AlertDialog.
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button } from "./Button";
import { AlertDialog, Dialog, DialogActions, DialogTrigger, Modal } from "./Dialog";

test("t5 a modal dialog traps focus, closes with Escape and restores focus", async () => {
  const user = userEvent.setup();
  render(
    <DialogTrigger>
      <Button>About</Button>
      <Modal>
        <Dialog title="About Chromavel">
          <p>Version 1</p>
          <DialogActions>
            <Button slot="close">Close</Button>
          </DialogActions>
        </Dialog>
      </Modal>
    </DialogTrigger>,
  );
  const trigger = screen.getByRole("button", { name: "About" });
  await user.click(trigger);
  const dialog = await screen.findByRole("dialog", { name: "About Chromavel" });
  const close = screen.getByRole("button", { name: "Close" });
  // Focus moves into the dialog and Tab stays there.
  expect(dialog.contains(document.activeElement)).toBe(true);
  await user.tab();
  expect(document.activeElement).toBe(close);
  await user.tab();
  expect(dialog.contains(document.activeElement)).toBe(true);
  await expectNoAxeViolations();

  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(trigger);
  });

  await user.click(trigger);
  await user.click(await screen.findByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("t5 an alert dialog is announced as such and ignores Escape and outside clicks", async () => {
  const user = userEvent.setup();
  const onReload = vi.fn();
  render(
    <AlertDialog
      isOpen
      title="The engine stopped"
      action={{ label: "Reload", onPress: onReload }}
      secondaryActions={<Button>Copy details</Button>}
    >
      <p>Reload the page.</p>
    </AlertDialog>,
  );
  const dialog = await screen.findByRole("alertdialog", { name: "The engine stopped" });
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Reload" }));
  await expectNoAxeViolations();

  await user.keyboard("{Escape}");
  await user.click(document.body);
  expect(dialog.isConnected).toBe(true);
  await user.click(screen.getByRole("button", { name: "Reload" }));
  expect(onReload).toHaveBeenCalledOnce();
});
