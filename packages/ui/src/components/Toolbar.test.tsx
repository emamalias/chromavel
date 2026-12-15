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
