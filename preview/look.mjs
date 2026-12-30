// Quick look at pages with sample data: node look.mjs <folder>
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
const out = process.argv[2];
const url = "http://localhost:1420";
const vite = spawn("node_modules/.bin/vite", ["--config", "vite.config.mts"], { stdio: "ignore" });
try {
  for (let i = 0; i < 80; i++) {
    if (await fetch(url).then((r) => r.ok, () => false)) break;
    await new Promise((r) => setTimeout(r, 250));
  }
  const browser = await chromium.launch({ channel: "chrome" });
  const shot = async (name, query, steps, width = 1180, height = 820) => {
    const page = await browser.newPage({ viewport: { width, height }, reducedMotion: "reduce", colorScheme: query.includes("dark") ? "dark" : "light" });
    page.on("pageerror", (e) => console.log(name, "ERROR", e.message));
    page.on("console", (m) => m.type() === "error" && console.log(name, m.text().slice(0, 300)));
    await page.goto(`${url}/?english&${query}`, { waitUntil: "networkidle" });
    await steps?.(page);
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${out}/${name}.png` });
    await page.close();
  };
  const note = (title) => (p) => p.locator(".gum-notes-list li button", { hasText: title }).click();
  const live = async () => {
    const page = await browser.newPage({ viewport: { width: 460, height: 230 }, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.log("live", "ERROR", e.message));
    await page.goto(`${url}/src/overlay/index.html`, { waitUntil: "networkidle" });
    await page.evaluate(async () => {
      const wait = (ms) => new Promise((r) => setTimeout(r, ms));
      window.__emit("show-overlay", "streaming");
      window.__emit("translate-ready", true);
      await wait(300);
      window.__emit("recording-ready", null);
      window.__emit(Object.keys(window.__events).find((e) => /stream-?text/i.test(e)), { committed: "سلام، فایل نهایی رو فرستادم. ", tentative: "لطفاً تا فردا" });
      await wait(1200);
    });
    await page.screenshot({ path: `${out}/live.png` });
    await page.evaluate(async () => {
      window.__emit("overlay-notice", { code: "WhatsNew", level: "info", source: "Dictation", detail: "Say it in Persian, type it in English" });
      window.__emit("show-overlay", "live_notice");
      await new Promise((r) => setTimeout(r, 900));
    });
    await page.screenshot({ path: `${out}/live-news.png` });
    await page.close();
  };
  await Promise.all([
    ...["Dictation", "Translate", "Typing", "Sound", "App"].map((tab, i) => shot(`settings-${tab}`, i % 2 ? "theme=dark" : "theme=light&ready&update", async (p) => { await p.locator('.gum-rail button[aria-label="Settings"]').click(); await p.getByRole("tab", { name: tab }).click(); })),
    shot("onboarding", "theme=light&onboarding", async (p) => { await p.evaluate(() => localStorage.setItem("bubblegum.onboarding", JSON.stringify({ step: "translate", languages: ["fa", "en"] }))); await p.reload({ waitUntil: "networkidle" }); }, 900, 680),
    live(),
    shot("news", "theme=light&news", undefined, 960, 720),
    shot("news-dark", "theme=dark&news&style=gen_z&ready", undefined, 780, 640),
  ]);
  await browser.close();
} finally {
  vite.kill();
}
