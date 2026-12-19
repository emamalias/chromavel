// SPEC-EDT-010 T-14 (Chromium): the cumulative layout shift of loading `/` and
// `/edit/<id>` until the engine is ready is 0 (TR-2). Production build.
import { expect, test } from "./fixtures";
import { newDesign } from "./shell";

for (const path of ["/", "/edit/<id>"]) {
  test(`t14 no layout shift loading ${path}`, async ({ page, browserName }) => {
    test.skip(browserName !== "chromium", "The Layout Instability API is Chromium's");
    await page.addInitScript(() => {
      const shifts: number[] = [];
      (window as unknown as { shifts: number[] }).shifts = shifts;
      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          shifts.push((entry as unknown as { value: number }).value);
        }
      }).observe({ type: "layout-shift", buffered: true });
    });
    // The editor opens a stored design (SPEC-EDT-009 FR-20), so one is made first.
    await page.goto(path === "/" ? path : await newDesign(page));
    await expect(page.getByRole("status")).toHaveText(/ready$/);
    if (path !== "/") await expect(page.getByTestId("save-status")).not.toBeEmpty();
    // Let a frame pass so that any shift caused by the ready state is observed.
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(resolve)));
    const shifts = await page.evaluate(() => (window as unknown as { shifts: number[] }).shifts);
    expect(shifts).toEqual([]);
  });
}
