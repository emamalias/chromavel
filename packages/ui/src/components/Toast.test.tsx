// SPEC-EDT-010 T-5: Toast.
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { type ToastContentValue, ToastQueue, ToastRegion } from "./Toast";

afterEach(() => {
  vi.useRealTimers();
});

test("t5 a toast appears in a labeled region, can be closed, and expires", async () => {
  const user = userEvent.setup();
  const queue = new ToastQueue<ToastContentValue>();
  render(<ToastRegion label="Notifications" closeLabel="Close" queue={queue} />);
  expect(screen.queryByRole("region")).toBeNull();

  act(() => {
    queue.add({ title: "Details copied" });
  });
  const region = screen.getByRole("region", { name: "Notifications" });
  expect(region.textContent).toContain("Details copied");
  expect(screen.getByRole("alertdialog")).toBeDefined();
  await expectNoAxeViolations();

  await user.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByText("Details copied")).toBeNull();

  vi.useFakeTimers();
  act(() => {
    queue.add({ title: "Saved", description: "All changes are stored." }, { timeout: 5000 });
  });
  expect(screen.getByText("All changes are stored.")).toBeDefined();
  act(() => {
    vi.advanceTimersByTime(5000);
  });
  expect(screen.queryByText("Saved")).toBeNull();
});
