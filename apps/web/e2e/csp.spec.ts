import { expect, test, type Page } from "@playwright/test";
import { addAt, openLab } from "./helpers";

/** Every CSP report on the page: violation events (even for swallowed throws) and console lines. */
async function watchCsp(page: Page): Promise<() => Promise<string[]>> {
  const console: string[] = [];
  page.on("console", (m) => {
    if (/Content Security Policy|Refused to|unsafe-eval/i.test(m.text())) console.push(m.text());
  });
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
