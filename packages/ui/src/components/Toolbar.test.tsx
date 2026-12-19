// SPEC-EDT-010 T-5: Toolbar.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Button } from "./Button";
import { Toolbar } from "./Toolbar";

test("t5 Tab enters the toolbar once; arrow keys move between its buttons", async () => {
  const user = userEvent.setup();
  render(
    <>
      <Toolbar label="Menus">
        <Button variant="quiet">File</Button>
        <Button variant="quiet">View</Button>
        <Button variant="quiet" isDisabled>
          Edit
        </Button>
        <Button variant="quiet">Help</Button>
      </Toolbar>
      <Button>After</Button>
    </>,
  );
  expect(screen.getByRole("toolbar", { name: "Menus" })).toBeDefined();
  const focused = () => document.activeElement?.textContent;
  await user.tab();
  expect(focused()).toBe("File");
  await user.keyboard("{ArrowRight}");
  expect(focused()).toBe("View");
  await user.keyboard("{ArrowRight}");
  expect(focused()).toBe("Help");
  await user.keyboard("{ArrowLeft}");
  expect(focused()).toBe("View");
  await user.tab();
  expect(focused()).toBe("After");
  await expectNoAxeViolations();
});

test("a vertical toolbar moves between its buttons with Up and Down", async () => {
  // The tool rail (SPEC-EDT-003 section 8).
  const user = userEvent.setup();
  render(
    <Toolbar label="Tools" orientation="vertical">
      <Button variant="quiet">Hand</Button>
      <Button variant="quiet">Select</Button>
    </Toolbar>,
  );
  const toolbar = screen.getByRole("toolbar", { name: "Tools" });
  expect(toolbar.getAttribute("aria-orientation")).toBe("vertical");
  await user.tab();
  await user.keyboard("{ArrowDown}");
  expect(document.activeElement?.textContent).toBe("Select");
  await user.keyboard("{ArrowUp}");
  expect(document.activeElement?.textContent).toBe("Hand");
});

test("spec-edt-007 t16 Home and End go to the first and last enabled buttons", async () => {
  const user = userEvent.setup();
  render(
    <Toolbar label="Align">
      <Button variant="quiet">First</Button>
      <Button variant="quiet">Middle</Button>
      <Button variant="quiet">Last</Button>
      <Button variant="quiet" isDisabled>
        Off
      </Button>
    </Toolbar>,
  );
  const focused = () => document.activeElement?.textContent;
  await user.tab();
  await user.keyboard("{End}");
  expect(focused()).toBe("Last");
  await user.keyboard("{Home}");
  expect(focused()).toBe("First");
});
