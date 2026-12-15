// SPEC-EDT-010 T-14 (Chromium): the cumulative layout shift of loading `/` and
// `/edit/<id>` until the engine is ready is 0 (TR-2). Production build.
import { expect, test } from "./fixtures";

for (const path of ["/", "/edit/layout-shift"]) {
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
    await page.goto(path);
    await expect(page.getByRole("status")).toHaveText(/ready$/);
    // Let a frame pass so that any shift caused by the ready state is observed.
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(resolve)));
    const shifts = await page.evaluate(() => (window as unknown as { shifts: number[] }).shifts);
    expect(shifts).toEqual([]);
  });
}
