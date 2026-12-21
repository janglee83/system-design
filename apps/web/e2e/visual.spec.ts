import { expect, test, type Locator, type Page } from "@playwright/test";
import { addAt, connectByDrag, importFixture, openLab, paletteItem, runOnce } from "./helpers";

// Visual baselines (Task 36, build-tasks.md): the states listed under each DV task, in light and
// dark at 1440 × 900. Produced only in the dev container (Linux, the pinned Chromium, bundled fonts),
// one set per CPU architecture (playwright.config.ts). Update them on purpose only, with the reason
// in the commit message: ./dev sh -c 'cd apps/web && pnpm exec playwright test e2e/visual.spec.ts --update-snapshots'
// Not baselined: the running top bar. A run lasts a few milliseconds and cannot be held still
// without test-only code in the product.
test.skip(!process.env.SD_E2E_CONTAINER, "visual baselines run only in the dev container");

const WASM = /\/_next\/static\/media\/sim_wasm_bg\.[0-9a-f]+\.wasm$/;
type Theme = "light" | "dark";

async function useTheme(page: Page, theme: Theme) {
  await page.addInitScript((t) => localStorage.setItem("sd-theme", t), theme);
}
/** Masks for text that changes between runs (clock times, durations). */
const masks = (page: Page): Locator[] => [
  page.getByRole("combobox", { name: "Run history" }),
  page.getByText(/finished in/),
  page.getByTestId("save-line"), // "just now" / "2 min ago"
];
async function shot(page: Page, name: string, target?: Locator) {
  // Transient things out of the way: toasts (they fade after 4 s) and the focus ring of the last click.
  for (const close of await page.getByTestId("toast").getByRole("button", { name: /^(Close|Đóng)$/ }).all()) await close.click();
  await expect(page.getByTestId("toast")).toHaveCount(0);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.mouse.move(0, 0);
  if (target) await expect(target).toHaveScreenshot(name, { mask: masks(page) });
  else await expect(page).toHaveScreenshot(name, { mask: masks(page) });
}
async function fiveNode(page: Page) {
  await openLab(page);
  await importFixture(page, "five-node.sdlab.json");
  await page.keyboard.press("Escape");
}
async function challengeRun(page: Page, cpu: number) {
  await page.goto("/en/lab?challenge=c-l0-first-launch");
  await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "ready");
  await addAt(page, "Web server", 150, 470);
  await addAt(page, "PostgreSQL", 600, 470);
  await connectByDrag(page, "users", "web-server-1");
  await connectByDrag(page, "web-server-1", "postgres-1");
  if (cpu !== 1) {
    await page.getByTestId("node-web-server-1").click();
    const field = page.getByRole("complementary", { name: "Inspector" }).getByRole("spinbutton", { name: "vCPUs" });
    await field.fill(String(cpu));
    await field.press("Enter");
  }
  await page.keyboard.press("Escape");
  await runOnce(page);
}

for (const theme of ["light", "dark"] as const) {
  test.describe(`${theme}`, () => {
    test.beforeEach(async ({ page }) => useTheme(page, theme));

    test("top bar: editing and Run disabled (DV-1)", async ({ page }) => {
      await openLab(page); // empty: Run is disabled with its reason
      await shot(page, `topbar-disabled-${theme}.png`, page.getByTestId("top-bar"));
      await importFixture(page, "five-node.sdlab.json");
      await shot(page, `topbar-editing-${theme}.png`, page.getByTestId("top-bar"));
    });

    test("the 5-node design, editing (DV-2)", async ({ page }) => {
      await fiveNode(page);
      await shot(page, `lab-editing-${theme}.png`);
    });

    test("palette: the drawer on Lối vào, search results, the hover card (DV-3)", async ({ page }) => {
      await page.goto("/vi/lab");
      await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "ready");
      await shot(page, `palette-drawer-${theme}.png`, page.getByTestId("palette"));
      await page.getByRole("searchbox", { name: "Tìm thành phần" }).fill("web");
      await shot(page, `palette-search-${theme}.png`, page.getByTestId("palette"));
      await page.getByRole("searchbox", { name: "Tìm thành phần" }).fill("");
      const item = await paletteItem(page, "Người dùng");
      await item.hover();
      const card = page.locator("[data-radix-popper-content-wrapper]").filter({ hasText: "Nơi yêu cầu xuất phát" });
      await expect(card).toBeVisible();
      await expect(card).toHaveScreenshot(`palette-hovercard-${theme}.png`);
    });

    test("inspector: design, node and edge (DV-4)", async ({ page }) => {
      await fiveNode(page);
      const inspector = page.getByRole("complementary", { name: "Inspector" });
      await shot(page, `inspector-design-${theme}.png`, inspector);
      await page.getByTestId("node-web-server-1").click();
      await shot(page, `inspector-node-${theme}.png`, inspector);
      await page.keyboard.press("Escape");
      const path = (await page.locator('.react-flow__edge[data-id="e4"] path').first().boundingBox())!;
      await page.mouse.click(path.x + path.width / 2, path.y + path.height / 2);
      await expect(page.getByTestId("edge-popover")).toBeVisible();
      await shot(page, `inspector-edge-${theme}.png`, inspector);
    });

    test("connections: dragging a connection, the selected edge, the legend (DV-5)", async ({ page }) => {
      await fiveNode(page);
      const canvas = page.getByTestId("lab-canvas");
      const port = (await page.getByTestId("handle-out-client-1").boundingBox())!;
      await page.mouse.move(port.x + port.width / 2, port.y + port.height / 2);
      await page.mouse.down();
      await page.mouse.move(port.x + 140, port.y + 60, { steps: 6 });
      await expect(canvas).toHaveScreenshot(`connect-dragging-${theme}.png`);
      await page.mouse.up();
      const path = (await page.locator('.react-flow__edge[data-id="e4"] path').first().boundingBox())!;
      await page.mouse.click(path.x + path.width / 2, path.y + path.height / 2);
      await expect(page.getByTestId("edge-popover")).toBeVisible();
      await shot(page, `edge-selected-${theme}.png`, canvas);
      await page.keyboard.press("Escape");
      await page.getByTestId("canvas-controls").getByRole("button", { name: "Legend" }).click();
      await shot(page, `legend-open-${theme}.png`, canvas);
    });

    test("verdict: failing with its callout, and passing (DV-6)", async ({ page }) => {
      await challengeRun(page, 8); // 8 vCPUs: over the 300 $ budget
      const verdict = page.getByTestId("verdict");
      await expect(verdict).toHaveAttribute("data-outcome", "over");
      await shot(page, `verdict-failing-${theme}.png`);
      await verdict.getByRole("button", { name: "Where did it break?" }).click();
      await expect(page.getByTestId("why-callout")).toBeVisible();
      await page.waitForTimeout(400); // the focus pan settles
      await shot(page, `verdict-callout-${theme}.png`);
    });

    test("verdict: passing (DV-6)", async ({ page }) => {
      await challengeRun(page, 1);
      await expect(page.getByTestId("verdict")).toHaveAttribute("data-outcome", "ok");
      await shot(page, `verdict-passing-${theme}.png`);
    });

    test("Lab state: empty (DV-7)", async ({ page }) => {
      await openLab(page);
      await shot(page, `lab-empty-${theme}.png`);
    });

    test("Lab state: loading, held on the engine download (DV-7)", async ({ page }) => {
      let release!: () => void;
      const held = new Promise<void>((r) => (release = r));
      await page.route(WASM, async (route) => {
        await held;
        await route.abort();
      });
      await page.goto("/en/lab");
      await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "loading");
      await shot(page, `lab-loading-${theme}.png`);
      release();
    });

    test("Lab state: error, the engine did not load (DV-7)", async ({ page }) => {
      await page.route(WASM, (route) => route.abort());
      await page.goto("/en/lab");
      await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "error");
      await shot(page, `lab-error-${theme}.png`);
    });

    test("playback at 4.2 s, and following a request (DV-8)", async ({ page }) => {
      await fiveNode(page);
      await runOnce(page);
      await page.getByTestId("verdict").getByRole("button", { name: "Close the result" }).click();
      const scrub = page.getByRole("slider", { name: "Playback time" });
      await scrub.focus();
      for (let i = 0; i < 42; i++) await page.keyboard.press("ArrowRight");
      await expect(scrub).toHaveAttribute("aria-valuetext", /^4\.2 /);
      await shot(page, `playback-4s2-${theme}.png`);
      await page.getByRole("tab", { name: "Logs" }).click();
      await page.getByTestId("trace-row").first().click();
      await expect(page.getByTestId("trace-card")).toBeVisible();
      await shot(page, `follow-request-${theme}.png`);
    });

    test("bottom panel: Metrics and Logs (DV-9)", async ({ page }) => {
      await fiveNode(page);
      await runOnce(page);
      await page.getByTestId("verdict").getByRole("button", { name: "Close the result" }).click();
      await page.getByRole("tab", { name: "Metrics" }).click();
      await shot(page, `panel-metrics-${theme}.png`, page.getByTestId("bottom-panel"));
      await page.getByRole("tab", { name: "Logs" }).click();
      await shot(page, `panel-logs-${theme}.png`, page.getByTestId("bottom-panel"));
    });

    test("Learn and Challenges (DV-11)", async ({ page }) => {
      await page.goto("/en/learn");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await shot(page, `learn-${theme}.png`);
      await page.goto("/en/challenges");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await shot(page, `challenges-${theme}.png`);
    });
  });
}
