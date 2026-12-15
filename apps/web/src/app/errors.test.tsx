// @vitest-environment jsdom
// SPEC-EDT-010 T-7: a throwing region shows "Try again" and recovers while the other
// regions stay; a throwing screen shows the recovery screen; "Copy details" confirms
// success and failure with a toast.
import { ToastRegion } from "@chromavel/ui";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { copyDetails } from "./copyDetails";
import { ErrorBoundary } from "./ErrorBoundary";
import { RegionBoundary } from "./RegionBoundary";
import { RecoveryScreen } from "./screens/RecoveryScreen";

let broken = true;

function Fragile({ name }: { name: string }) {
  if (broken) throw new Error(`${name} failed`);
  return <p>{name} works</p>;
}

beforeEach(() => {
  broken = true;
  // React reports caught render errors on the console; the tests expect them.
  vi.spyOn(console, "error").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

test("t7 a throwing region shows Try again and recovers; the others keep working", async () => {
  const user = userEvent.setup();
  render(
    <>
      <RegionBoundary>
        <Fragile name="Layers" />
      </RegionBoundary>
      <RegionBoundary>
        <p>Canvas works</p>
      </RegionBoundary>
    </>,
  );
  expect(screen.getByText("This part of the window ran into a problem.")).toBeDefined();
  expect(screen.getByText("Canvas works")).toBeDefined();

  // Failing again shows the message again, without a loop.
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(screen.getByRole("button", { name: "Try again" })).toBeDefined();

  broken = false;
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(screen.getByText("Layers works")).toBeDefined();
});

test("t7 a throwing screen shows the recovery screen with Reload focused and the details", () => {
  render(
    <ErrorBoundary fallback={(error) => <RecoveryScreen error={error} />}>
      <Fragile name="Editor" />
    </ErrorBoundary>,
  );
  expect(screen.getByRole("heading", { level: 1, name: "Something went wrong" })).toBeDefined();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Reload" }));
  expect(screen.getByText(/Editor failed/)).toBeDefined();
  expect(document.title).toBe("Something went wrong – Chromavel");
});

test("t7 Copy details writes the clipboard and confirms; a refusal says so", async () => {
  render(<ToastRegion label="Notifications" closeLabel="Close" />);
  const writeText = vi.fn(() => Promise.resolve());
  await copyDetails("engine.panic\nboom", { writeText });
  expect(writeText).toHaveBeenCalledWith("engine.panic\nboom");
  await waitFor(() => {
    expect(screen.getByText("Details copied")).toBeDefined();
  });

  await copyDetails("details", { writeText: () => Promise.reject(new Error("denied")) });
  await waitFor(() => {
    expect(
      screen.getByText("Couldn't copy the details. Select the text to copy it."),
    ).toBeDefined();
  });
});

test("t7 without a clipboard, Copy details says so", async () => {
  render(<ToastRegion label="Notifications" closeLabel="Close" />);
  await copyDetails("details", undefined);
  await waitFor(() => {
    expect(
      screen.getAllByText("Couldn't copy the details. Select the text to copy it.").length,
    ).toBeGreaterThan(0);
  });
});
