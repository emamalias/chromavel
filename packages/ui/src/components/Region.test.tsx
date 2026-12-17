// SPEC-EDT-010 T-5 and FR-12: regions are labeled landmarks; F6 and Shift+F6 move between
// them in document order, wrapping, landing on the first focusable element or the region
// itself, and returning to where focus last was.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button } from "./Button";
import { Region } from "./Region";

function Layout() {
  const [aside, setAside] = useState(true);
  return (
    <>
      <Region role="banner" label="Menu bar">
        <Button
          onPress={() => {
            setAside(!aside);
          }}
        >
          Toggle
        </Button>
        <Button>Second</Button>
      </Region>
      {aside && (
        <Region role="complementary" label="Layers">
          <p>Layers will appear here.</p>
        </Region>
      )}
      <Region role="main" label="Canvas" tabIndex={0} />
      <Region role="contentinfo" label="Status bar">
        <p>Ready</p>
      </Region>
    </>
  );
}

test("t5 F6 and Shift+F6 cycle the regions; collapsed regions are skipped", async () => {
  const user = userEvent.setup();
  render(<Layout />);
  expect(screen.getByRole("banner", { name: "Menu bar" })).toBeDefined();
  expect(screen.getByRole("complementary", { name: "Layers" })).toBeDefined();
  expect(screen.getByRole("main", { name: "Canvas" })).toBeDefined();
  expect(screen.getByRole("contentinfo", { name: "Status bar" })).toBeDefined();
  await expectNoAxeViolations();

  const focused = () => document.activeElement;
  await user.tab();
  expect(focused()).toBe(screen.getByRole("button", { name: "Toggle" }));
  await user.keyboard("{F6}");
  expect(focused()).toBe(screen.getByRole("complementary"));
  await user.keyboard("{F6}");
  expect(focused()).toBe(screen.getByRole("main"));
  await user.keyboard("{F6}");
  expect(focused()).toBe(screen.getByRole("contentinfo"));
  await user.keyboard("{F6}");
  expect(focused()).toBe(screen.getByRole("button", { name: "Toggle" }));
  await user.keyboard("{Shift>}{F6}{/Shift}");
  expect(focused()).toBe(screen.getByRole("contentinfo"));

  // Focus returns to where it last was in a region.
  await user.keyboard("{F6}");
  await user.keyboard("{Tab}");
  expect(focused()).toBe(screen.getByRole("button", { name: "Second" }));
  await user.keyboard("{F6}{Shift>}{F6}{/Shift}");
  expect(focused()).toBe(screen.getByRole("button", { name: "Second" }));

  await user.click(screen.getByRole("button", { name: "Toggle" }));
  expect(screen.queryByRole("complementary")).toBeNull();
  await user.keyboard("{F6}");
  expect(focused()).toBe(screen.getByRole("main"));
});

test("a region with the dark scheme carries it for the tokens", () => {
  render(
    <Region role="banner" label="Menu bar" scheme="dark">
      <p>Title</p>
    </Region>,
  );
  expect(screen.getByRole("banner", { name: "Menu bar" }).dataset.scheme).toBe("dark");
});
