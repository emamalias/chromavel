// SPEC-EDT-010 T-5: TextField.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { TextField } from "./TextField";

test("t5 a text field is named by its label, shown or hidden, and reports typing", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <>
      <TextField label="Name" onChange={onChange} />
      <TextField label="Zoom" hideLabel compact defaultValue="100%" />
    </>,
  );
  await user.type(screen.getByRole("textbox", { name: "Name" }), "Poster");
  expect(onChange).toHaveBeenLastCalledWith("Poster");
  expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Zoom" }).value).toBe("100%");
  await expectNoAxeViolations();
});

test("t5 a disabled text field cannot be edited", () => {
  render(<TextField label="Zoom" isDisabled defaultValue="100%" />);
  expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Zoom" }).disabled).toBe(true);
});
