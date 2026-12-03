/**
 * Playwright Browser E2E Specification (Deterministic Fixtures)
 * Run with: npx playwright test tests/browser/playwright.spec.ts
 * Requires Chromium installed via `npx playwright install chromium`.
 */
import { test, expect } from "@playwright/test";
import path from "node:path";

const FIXTURES_DIR = path.resolve(process.cwd(), "tests/fixtures");

test.describe("SessionMesh Browser Fixtures (Deterministic)", () => {
  test("Claude, Gemini, and ChatGPT fixture pages expose expected DOM landmarks", async ({ page }) => {
    await page.goto(`file://${path.join(FIXTURES_DIR, "claude.html")}`);
    await expect(page.locator("[data-testid='user-message']")).toContainText("SQLite WAL");
    await expect(page.locator("[data-testid='assistant-message']")).toContainText("idempotency keys");

    await page.goto(`file://${path.join(FIXTURES_DIR, "gemini.html")}`);
    await expect(page.locator("user-query")).toContainText("echo loops");
    await expect(page.locator("model-response")).toContainText("origin_id");

    await page.goto(`file://${path.join(FIXTURES_DIR, "chatgpt.html")}`);
    await expect(page.locator("article[data-message-author-role='user']")).toContainText("Summarize");
    await expect(page.locator("#prompt-textarea")).toBeVisible();
  });
});
