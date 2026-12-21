import { defineConfig, devices } from "@playwright/test";

const PORT = 3100;

export default defineConfig({
  testDir: "./e2e",
  timeout: 60_000,
  expect: { timeout: 10_000, toHaveScreenshot: { maxDiffPixelRatio: 0.002, animations: "disabled" } },
  fullyParallel: false,
  workers: 2,
  retries: 0,
  forbidOnly: !!process.env.CI,
  // The screenshot sweep (Task 35a) runs only on demand: playwright test --grep @sweep.
  grepInvert: process.env.SWEEP ? undefined : /@sweep/,
  reporter: [["list"], ["html", { open: "never", outputFolder: "playwright-report" }]],
  // One baseline set per CPU architecture: Chromium draws text slightly differently on arm64 (a Mac's
  // dev container) and x64 (CI), more than the pixel tolerance allows.
  snapshotPathTemplate: `{testDir}/__screenshots__/${process.arch}/{testFilePath}/{arg}{ext}`,
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    trace: "retain-on-failure",
    viewport: { width: 1440, height: 900 },
    locale: "en-US",
    colorScheme: "light",
    // The first-run checklist starts hidden so it does not sit under drag targets; help.spec.ts opts back in.
    storageState: {
      cookies: [],
      origins: [{ origin: `http://127.0.0.1:${PORT}`, localStorage: [{ name: "sd-onboarding", value: JSON.stringify({ hidden: true, done: [] }) }] }],
    },
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } }],
  // Runs the production build; `pnpm build` must have run first (root script test:web does).
  webServer: {
    command: `pnpm start -p ${PORT} -H 127.0.0.1`,
    url: `http://127.0.0.1:${PORT}/`,
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
});
