import { expect, test, type Page } from "@playwright/test";
import { addAt, openLab } from "./helpers";

/**
 * Every CSP report, as DevTools would show it: browser log entries and exceptions over the DevTools
 * protocol, console lines, and violation events (even for swallowed throws). The e2e server is a
 * production build (`next start`), like the preview.
 */
async function watchCsp(page: Page): Promise<() => Promise<string[]>> {
  const console: string[] = [];
  const csp = /Content Security Policy|Refused to|unsafe-eval|EvalError/i;
  page.on("console", (m) => {
    if (csp.test(m.text())) console.push(m.text());
  });
  const cdp = await page.context().newCDPSession(page);
  cdp.on("Log.entryAdded", (e) => {
    if (csp.test(e.entry.text)) console.push(`log: ${e.entry.text}`);
  });
  cdp.on("Runtime.exceptionThrown", (e) => {
    const text = e.exceptionDetails.exception?.description ?? e.exceptionDetails.text;
    if (csp.test(text)) console.push(`exception: ${text}`);
  });
  await cdp.send("Log.enable");
  await cdp.send("Runtime.enable");
  await page.addInitScript(() => {
    const w = window as unknown as { __csp: string[] };
    w.__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => w.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
  });
  return async () => [...console, ...(await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp))];
}

// QA: zod's `new Function("")` probe was reported as a CSP violation on every page.
test("the main pages, and a Lab that reads back its draft, report no CSP violation", async ({ page }) => {
  const reports = await watchCsp(page);
  await openLab(page);
  await addAt(page, "Users", 300, 200); // autosaves a draft
  await page.waitForTimeout(1500);
  await page.reload(); // the draft is validated with the design schema
  await expect(page.getByTestId("node-client-1")).toBeVisible();
  expect(await reports()).toEqual([]);
  for (const path of ["/vi/learn", "/vi/challenges", "/en/lab"]) {
    await page.goto(path);
    await page.waitForLoadState("networkidle");
    expect(await reports(), path).toEqual([]);
  }
});

test("the engine worker's bundle carries no eval probe (its CSP has no unsafe-eval either)", async ({ page }) => {
  const urls: string[] = [];
  page.on("worker", (w) => urls.push(w.url()));
  await openLab(page);
  await expect.poll(() => urls.length).toBeGreaterThan(0);
  for (const url of urls) {
    const body = await (await page.request.get(url)).text();
    expect(body, url).not.toMatch(/Function\(""\)|new [A-Za-z_$]+\(""\)/);
  }
});
