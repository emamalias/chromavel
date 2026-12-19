// SPEC-EDT-010 T-5: ToggleButton.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { PanelLeft } from "lucide-react";
import { expect, test, vi } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { ToggleButton, ToggleButtonGroup } from "./ToggleButton";

test("t5 a toggle button reports its state and toggles with Space and Enter", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<ToggleButton label="Snap to grid" onChange={onChange} />);
  const button = screen.getByRole("button", { name: "Snap to grid" });
  expect(button.getAttribute("aria-pressed")).toBe("false");
  await user.tab();
  await user.keyboard(" ");
  expect(button.getAttribute("aria-pressed")).toBe("true");
  await user.keyboard("{Enter}");
  expect(button.getAttribute("aria-pressed")).toBe("false");
  expect(onChange.mock.calls).toEqual([[true], [false]]);
  await expectNoAxeViolations();
});

test("t5 an icon toggle button is named by its label, with a tooltip, and can be disabled", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  const { rerender } = render(
    <ToggleButton label="Layers panel" icon={PanelLeft} isSelected onChange={onChange} />,
  );
  const button = screen.getByRole("button", { name: "Layers panel" });
  expect(button.getAttribute("aria-pressed")).toBe("true");
  await user.tab();
  expect((await screen.findByRole("tooltip")).textContent).toBe("Layers panel");
  await expectNoAxeViolations();

  rerender(<ToggleButton label="Layers panel" icon={PanelLeft} isDisabled onChange={onChange} />);
  await user.click(button);
  expect(onChange).not.toHaveBeenCalled();
});

test("t5 a rail toggle button shows its caption under the icon, named by its label", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(
    <ToggleButton label="Layers panel" caption="Layers" icon={PanelLeft} onChange={onChange} />,
  );
  const button = screen.getByRole("button", { name: "Layers panel" });
  expect(button.textContent).toBe("Layers");
  await user.click(button);
  expect(button.getAttribute("aria-pressed")).toBe("true");
  expect(screen.queryByRole("tooltip")).toBeNull();
  await expectNoAxeViolations();
});

test("a rail toggle button can have a tooltip that adds to its name", async () => {
  // The tool rail (SPEC-EDT-003 section 8): "Hand (H)" for the item captioned "Hand".
  const user = userEvent.setup();
  render(<ToggleButton label="Hand" caption="Hand" tooltip="Hand (H)" icon={PanelLeft} />);
  screen.getByRole("button", { name: "Hand" });
  await user.tab();
  expect((await screen.findByRole("tooltip")).textContent).toBe("Hand (H)");
  await expectNoAxeViolations();
});

test("a toggle button group is one tab stop with one pressed button, moved by the arrow keys", async () => {
  // SPEC-EXP-001 section 8: the scale presets.
  const user = userEvent.setup();
  const onChange = vi.fn();
  const { rerender } = render(
    <ToggleButtonGroup label="Scale" selectedKey="1" onChange={onChange}>
      <ToggleButton id="1" label="1×" />
      <ToggleButton id="2" label="2×" />
    </ToggleButtonGroup>,
  );
  expect(screen.getByRole("radiogroup", { name: "Scale" })).toBeTruthy();
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole("radio", { name: "1×" }));
  await user.keyboard("{ArrowRight}");
  expect(document.activeElement).toBe(screen.getByRole("radio", { name: "2×" }));
  await user.keyboard(" ");
  expect(onChange).toHaveBeenLastCalledWith("2");
  rerender(
    <ToggleButtonGroup label="Scale" selectedKey={null} onChange={onChange}>
      <ToggleButton id="1" label="1×" />
      <ToggleButton id="2" label="2×" />
    </ToggleButtonGroup>,
  );
  expect(screen.getAllByRole("radio").map((radio) => radio.getAttribute("aria-checked"))).toEqual([
    "false",
    "false",
  ]);
  await expectNoAxeViolations();
});
