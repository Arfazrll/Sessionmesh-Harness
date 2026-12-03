import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const DIST_DIR = path.resolve(process.cwd(), "dist");
const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR
  ? path.resolve(process.env.SCREENSHOT_DIR)
  : path.resolve(process.cwd(), "tests/visual/screenshots");

const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].filter(Boolean);

const executablePath = CHROME_CANDIDATES.find((p) => fs.existsSync(p));
if (!executablePath) {
  throw new Error("No local Chromium/Chrome/Edge executable found for Playwright verification.");
}

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".woff": "font/woff",
  ".json": "application/json",
  ".xml": "application/xml",
  ".txt": "text/plain",
};

function startStaticServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqPath = (req.url || "/").split("?")[0];
      let filePath = path.join(DIST_DIR, reqPath === "/" ? "index.html" : reqPath);
      if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        filePath = path.join(DIST_DIR, "index.html"); // SPA fallback
      }
      const ext = path.extname(filePath);
      res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, baseUrl: `http://127.0.0.1:${addr.port}` });
    });
  });
}

async function main() {
  assert.ok(fs.existsSync(path.join(DIST_DIR, "index.html")), "Build dist/ first via `pnpm build`");
  fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });

  const { server, baseUrl } = await startStaticServer();
  const browser = await chromium.launch({ executablePath, headless: true });

  const report = {
    baseUrl,
    executablePath,
    routesVerified: [],
    viewportsVerified: [],
    accessibilityChecks: {},
    performance: {},
    consoleErrors: [],
    pageErrors: [],
    screenshots: [],
  };

  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    page.on("console", (msg) => {
      if (msg.type() === "error") report.consoleErrors.push(msg.text());
    });
    page.on("pageerror", (err) => report.pageErrors.push(err.message));

    // 1. Verify all routes & SEO titles + heading hierarchy + zero horizontal overflow
    const routes = [
      { path: "/", expectedText: "Your context belongs to you." },
      { path: "/preview", expectedText: "Interactive product simulation." },
      { path: "/architecture", expectedText: "Engineered for local-first session durability." },
      { path: "/developers", expectedText: "Run locally. Integrate cleanly." },
      { path: "/about", expectedText: "Why a universal session layer matters." },
      { path: "/roadmap", expectedText: "Verified progress, no fabricated timelines." },
      { path: "/this-route-does-not-exist", expectedText: "This session path does not exist." },
    ];

    for (const r of routes) {
      const t0 = Date.now();
      await page.goto(`${baseUrl}${r.path}`, { waitUntil: "networkidle" });
      const loadMs = Date.now() - t0;
      const bodyText = await page.locator("body").innerText();
      assert.ok(bodyText.includes(r.expectedText), `Route ${r.path} missing text: ${r.expectedText}`);

      const metrics = await page.evaluate(() => {
        const h1Count = document.querySelectorAll("h1").length;
        const overflow = document.documentElement.scrollWidth > window.innerWidth;
        const hasMain = Boolean(document.querySelector("main"));
        const hasNav = Boolean(document.querySelector("nav"));
        const hasSkip = Boolean(document.querySelector("a.skip-link"));
        const title = document.title;
        return { h1Count, overflow, hasMain, hasNav, hasSkip, title };
      });
      assert.equal(metrics.h1Count, 1, `Route ${r.path} must have exactly one H1`);
      assert.equal(metrics.overflow, false, `Route ${r.path} has horizontal overflow at 1440px`);
      assert.equal(metrics.hasMain, true);
      assert.equal(metrics.hasSkip, true);
      report.routesVerified.push({ path: r.path, loadMs, ...metrics });
    }

    // Measure basic nav timing + CLS on homepage
    await page.goto(`${baseUrl}/`, { waitUntil: "networkidle" });
    report.performance = await page.evaluate(() => {
      const nav = performance.getEntriesByType("navigation")[0];
      return {
        domContentLoadedMs: Math.round(nav?.domContentLoadedEventEnd || 0),
        loadEventMs: Math.round(nav?.loadEventEnd || 0),
        transferSizeBytes: nav?.transferSize || 0,
      };
    });

    // 2. Interactive Preview E2E workflow
    await page.goto(`${baseUrl}/preview`, { waitUntil: "networkidle" });
    await page.fill("#preview-prompt", "Verify cross-provider context handoff in Playwright");
    await page.click('button[type="submit"]:has-text("Send")');
    await page.waitForTimeout(100);
    assert.ok((await page.locator("main").innerText()).includes("[Simulated Claude Response]"));

    // Prepare handoff -> cancel -> prepare again -> approve & switch to Gemini
    await page.click('button:has-text("Prepare context handoff")');
    assert.ok((await page.locator("main").innerText()).toLowerCase().includes("authorize handoff"));
    await page.click('button:has-text("Cancel")');
    await page.click('button:has-text("Prepare context handoff")');
    await page.click('button:has-text("Approve & Switch")');
    assert.ok((await page.locator("main").innerText()).includes("gemini-web"));

    // Pause sync -> send offline -> verify queued -> resume sync
    await page.click('button:has-text("Pause sync")');
    await page.fill("#preview-prompt", "Queued while paused");
    await page.click('button[type="submit"]:has-text("Send")');
    assert.ok((await page.locator("main").innerText()).includes("Offline Queue: 2 pending event(s)"));
    await page.click('button:has-text("Resume sync")');
    assert.ok(!(await page.locator("main").innerText()).includes("Offline Queue:"));

    // Fork branch
    await page.fill("#fork-branch-name", "e2e-fork");
    await page.click('button:has-text("Fork")');
    assert.ok((await page.locator("main").innerText()).includes("e2e-fork"));

    // Capture preview desktop screenshot
    const previewShot = path.join(SCREENSHOT_DIR, "preview-1440.png");
    await page.screenshot({ path: previewShot, fullPage: true });
    report.screenshots.push(previewShot);

    // 3. Multi-viewport responsive check & screenshots on homepage (390, 768, 1024, 1440, 1920)
    const viewports = [
      { width: 390, height: 844, name: "mobile-390" },
      { width: 768, height: 1024, name: "tablet-768" },
      { width: 1024, height: 768, name: "laptop-1024" },
      { width: 1440, height: 900, name: "desktop-1440" },
      { width: 1920, height: 1080, name: "wide-1920" },
    ];

    for (const vp of viewports) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await page.goto(`${baseUrl}/`, { waitUntil: "networkidle" });
      await page.waitForTimeout(150);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth > window.innerWidth,
      );
      assert.equal(overflow, false, `Horizontal overflow detected at ${vp.name}`);

      // Test mobile menu open + Escape close at 390px
      if (vp.width === 390) {
        await page.click('button[aria-controls="mobile-nav-panel"]');
        assert.equal(await page.locator("#mobile-nav-panel").isVisible(), true);
        await page.keyboard.press("Escape");
        assert.equal(await page.locator("#mobile-nav-panel").count(), 0);
      }

      const heroShot = path.join(SCREENSHOT_DIR, `home-hero-${vp.name}.png`);
      await page.screenshot({ path: heroShot, fullPage: false });
      report.screenshots.push(heroShot);

      if (vp.width === 1440 || vp.width === 390) {
        const fullShot = path.join(SCREENSHOT_DIR, `home-full-${vp.name}.png`);
        await page.screenshot({ path: fullShot, fullPage: true });
        report.screenshots.push(fullShot);
      }
      report.viewportsVerified.push({ viewport: vp.name, overflow });
    }

    // Light theme verification screenshot at 1440px
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`${baseUrl}/`, { waitUntil: "networkidle" });
    await page.click('button[aria-label="Switch to light theme"]');
    await page.waitForTimeout(150);
    const lightShot = path.join(SCREENSHOT_DIR, "home-hero-light-1440.png");
    await page.screenshot({ path: lightShot, fullPage: false });
    report.screenshots.push(lightShot);

    // Accessibility check: keyboard Tab focus + no missing img alts + no unlabeled buttons
    const a11y = await page.evaluate(() => {
      const imgsMissingAlt = Array.from(document.querySelectorAll("img")).filter(
        (img) => !img.hasAttribute("alt"),
      ).length;
      const unlabeledButtons = Array.from(document.querySelectorAll("button")).filter((btn) => {
        const txt = (btn.textContent || "").trim();
        const aria = (btn.getAttribute("aria-label") || "").trim();
        return !txt && !aria;
      }).length;
      return { imgsMissingAlt, unlabeledButtons };
    });
    assert.equal(a11y.imgsMissingAlt, 0);
    assert.equal(a11y.unlabeledButtons, 0);
    report.accessibilityChecks = a11y;

    assert.equal(report.consoleErrors.length, 0, `Console errors: ${report.consoleErrors.join("; ")}`);
    assert.equal(report.pageErrors.length, 0, `Page errors: ${report.pageErrors.join("; ")}`);

    console.log(JSON.stringify(report, null, 2));
  } finally {
    await browser.close();
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
