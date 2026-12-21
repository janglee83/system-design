import { expect, test } from "@playwright/test";
import { importFixture, openLab } from "./helpers";

// Performance budgets (spec §7, R30). The numbers are recorded in docs/perf/lab.md.
// A missed budget is profiled and fixed, never raised.

test("Lab first load is under 2.5 s (navigation → engine ready)", async ({ page }) => {
  await page.goto("/en/lab"); // warm the server's route cache once
  await page.goto("/en/lab", { waitUntil: "commit" });
  await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "ready");
  const ms = await page.evaluate(() => performance.getEntriesByName("sd-engine-ready")[0]!.startTime);
  console.log(`PERF first-load-ms ${ms.toFixed(0)}`);
  expect(ms).toBeLessThan(2500);
});

test("a 30-node run takes under 50 ms in the worker (median of 5)", async ({ page }) => {
  await openLab(page);
  await importFixture(page, "thirty-nodes.sdlab.json");
  const bar = page.getByTestId("run-bar");
  const times: number[] = [];
  for (let i = 0; i < 5; i++) {
    const before = await bar.getAttribute("data-run-id");
    await bar.getByRole("button", { name: /^Run simulation/ }).click();
    await expect(bar).not.toHaveAttribute("data-run-id", before ?? "");
    await expect(bar).toHaveAttribute("data-status", "idle");
    times.push(Number(await bar.getAttribute("data-elapsed-ms")));
  }
  times.sort((a, b) => a - b);
  console.log(`PERF run-ms ${times.join(",")}`);
  expect(times[2]!).toBeLessThan(50);
});

// The 60 fps budget (spec §7) is defined for a mid-range laptop: it is asserted in local dev-container
// runs. A GitHub-hosted runner (shared 2-vCPU VM, no GPU) drives requestAnimationFrame at 60 or
// 30 fps from run to run, so CI asserts a regression floor instead: a median frame of at most
// 34 ms, which catches a drop below about 30 fps there (owner ruling, PR #5). The numbers are always
// logged and recorded in docs/perf/lab.md.
const FRAME_BUDGET_MS = process.env.SD_E2E_CONTAINER && !process.env.CI ? 17.5 : 34;

test(`playback with 30 nodes holds its frame budget (median frame ≤ ${FRAME_BUDGET_MS} ms)`, async ({ page }) => {
  await openLab(page);
  await importFixture(page, "thirty-nodes.sdlab.json");
  const bar = page.getByTestId("run-bar");
  await page.locator("body").press("Control+Enter");
  await expect(bar).toHaveAttribute("data-run-id", /\d+/);
  await expect(bar).toHaveAttribute("data-status", "idle");
  await page.getByTestId("playback-bar").getByRole("button", { name: "Play" }).click();
  const intervals = await page.evaluate(
    () =>
      new Promise<number[]>((resolve) => {
        const out: number[] = [];
        let last = performance.now();
        const f = (now: number) => {
          out.push(now - last);
          last = now;
          if (out.length < 180) requestAnimationFrame(f);
          else resolve(out);
        };
        requestAnimationFrame(f);
      }),
  );
  intervals.sort((a, b) => a - b);
  const median = intervals[90]!;
  console.log(`PERF frame-median-ms ${median.toFixed(2)} p95 ${intervals[171]!.toFixed(2)} budget ${FRAME_BUDGET_MS}`);
  expect(median).toBeLessThanOrEqual(FRAME_BUDGET_MS);
});
