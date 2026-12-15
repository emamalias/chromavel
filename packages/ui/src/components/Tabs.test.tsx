// SPEC-EDT-010 T-5: Tabs.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";

import { expectNoAxeViolations } from "../test/axe";
import { Tab, TabList, TabPanel, Tabs } from "./Tabs";

test("t5 arrow keys, Home and End select tabs; disabled tabs are skipped; Tab enters the panel", async () => {
  const user = userEvent.setup();
  render(
    <Tabs disabledKeys={["templates"]}>
      <TabList label="Left panel">
        <Tab id="layers">Layers</Tab>
        <Tab id="templates">Templates</Tab>
        <Tab id="assets">Assets</Tab>
      </TabList>
      <TabPanel id="layers">Layer list</TabPanel>
      <TabPanel id="templates">Template list</TabPanel>
      <TabPanel id="assets">Asset list</TabPanel>
    </Tabs>,
  );
  expect(screen.getByRole("tablist", { name: "Left panel" })).toBeDefined();
  const selected = () => screen.getByRole("tab", { selected: true }).textContent;
  await user.tab();
  expect(selected()).toBe("Layers");
  await user.keyboard("{ArrowRight}");
  expect(selected()).toBe("Assets");
  expect(screen.getByRole("tabpanel").textContent).toBe("Asset list");
  await user.keyboard("{Home}");
  expect(selected()).toBe("Layers");
  await user.keyboard("{End}");
  expect(selected()).toBe("Assets");
  await expectNoAxeViolations();

  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole("tabpanel"));
});
