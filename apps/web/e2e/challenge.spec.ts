import { expect, test } from "@playwright/test";
import { addAt, connectByDrag, runOnce, paletteItem } from "./helpers";

test("open c-l0-first-launch from the challenges list, check the locked node, run", async ({ page }) => {
  await page.goto("/en/challenges");
  await page.locator("li", { hasText: "Opening a small online shop" }).getByRole("link", { name: "Open in the Lab" }).click();
  // The challenge's start design opened (the query is dropped once it is in place).
  await expect(page).toHaveURL(/\/en\/lab/);
  await expect(page.getByTestId("node-users")).toBeVisible();
  await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "ready");

  const users = page.getByTestId("node-users");
  await expect(users.getByLabel("Locked by the challenge")).toBeVisible();
  await users.click();
  await page.keyboard.press("Delete");
  await expect(users).toBeVisible();
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(inspector.getByText("The challenge locks this component.")).toBeVisible();
  await expect(inspector.getByRole("spinbutton", { name: "Replicas" })).toBeDisabled();

  await expect(await paletteItem(page, "Load balancer")).toHaveAttribute("aria-disabled", "true");
  // Below the challenge's Users tile (the start design is zoomed to fit).
  await addAt(page, "Web server", 150, 470);
  await addAt(page, "PostgreSQL", 600, 470);
  await connectByDrag(page, "users", "web-server-1");
  await connectByDrag(page, "web-server-1", "postgres-1");
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("problems")).toHaveText("No problems");
  await runOnce(page);
  await expect(page.getByTestId("metric-p95")).toBeVisible();
});

test("a template starts a fresh design", async ({ page }) => {
  await page.goto("/en/lab?template=webDb");
  await expect(page.getByTestId("node-postgres-1")).toBeVisible();
  await expect(page.getByTestId("edge-e2")).toHaveAttribute("data-kind", "db");
});

// QA: the goals were invisible until a run. They are pinned at the top, clear of the design.
test("a challenge shows its goals and mode before any run; the verdict replaces them after", async ({ page }) => {
  await page.goto("/vi/lab?challenge=c-l0-first-launch");
  await expect(page.getByTestId("engine-status")).toHaveAttribute("data-status", "ready");
  const goals = page.getByRole("region", { name: "Mục tiêu" });
  await expect(goals).toBeVisible();
  await expect(goals).toContainText("Chế độ Chuẩn");
  for (const text of ["Độ trễ p95 ≤", "Bị từ chối ≤ 0", "Tỉ lệ trả lời được ≥", "Chi phí mỗi tháng ≤ $300"]) await expect(goals).toContainText(text);
  // It covers no node.
  const strip = (await goals.boundingBox())!;
  for (const node of await page.locator(".react-flow__node").all()) {
    const b = (await node.boundingBox())!;
    expect(b.y >= strip.y + strip.height || b.y + b.height <= strip.y || b.x >= strip.x + strip.width || b.x + b.width <= strip.x).toBe(true);
  }
  await addAt(page, "Máy chủ web", 150, 470);
  await addAt(page, "PostgreSQL", 600, 470);
  await connectByDrag(page, "users", "web-server-1");
  await connectByDrag(page, "web-server-1", "postgres-1");
  await page.keyboard.press("Escape");
  await page.getByTestId("run-bar").getByRole("button", { name: /^Chạy mô phỏng/ }).click();
  await expect(page.getByTestId("verdict")).toBeVisible();
  await expect(goals).toHaveCount(0);
  await page.getByTestId("verdict").getByRole("button", { name: "Đóng kết quả" }).click();
  await expect(goals).toBeVisible();
});
