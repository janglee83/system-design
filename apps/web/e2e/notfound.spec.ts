import { expect, test } from "@playwright/test";

// QA: an unknown address shows our own translated page, rendered per request so its scripts carry
// the CSP nonce: no violations, and the page hydrates.
for (const [locale, heading, link] of [
  ["vi", "Không có trang này", "Mở Lab"],
  ["en", "This page does not exist", "Open the Lab"],
] as const) {
  test(`an unknown ${locale} address gets a translated 404 with no CSP violation`, async ({ page }) => {
    const violations: string[] = [];
    page.on("console", (m) => {
      if (/Content Security Policy|Refused to/i.test(m.text())) violations.push(m.text());
    });
    const res = (await page.goto(`/${locale}/nope`))!;
    expect(res.status()).toBe(404);
    expect(res.headers()["content-security-policy"]).toMatch(/'nonce-[^']+'/);
    await expect(page.getByRole("heading", { level: 1, name: heading })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", locale);
    await expect(page.locator("html")).toHaveAttribute("data-theme", /light|dark/); // the nonced head script ran
    // Hydrated: client-side navigation works.
    await page.getByRole("link", { name: link }).click();
    await expect(page).toHaveURL(new RegExp(`/${locale}/lab$`));
    expect(violations).toEqual([]);
  });
}
