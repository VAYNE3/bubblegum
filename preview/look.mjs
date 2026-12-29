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
    await page.locator('.gum-rail button[aria-label="Notes"]').click();
    await steps?.(page);
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${out}/${name}.png` });
    await page.close();
  };
  const note = (title) => (p) => p.locator(".gum-notes-list li button", { hasText: title }).click();
  await Promise.all([
    shot("start", "theme=light"),
    shot("empty-dark", "theme=dark&empty"),
    shot("summary", "theme=light", note("Site launch")),
    shot("persian", "theme=dark", note("هفتگی")),
    shot("recording", "theme=light&recording", async (p) => { await note("Site launch")(p); await p.getByRole("tab", { name: "Transcript" }).click(); }),
    shot("small", "theme=light&recording", note("Site launch"), 760, 560),
    shot("settings", "theme=light&update", async (p) => { await p.locator('.gum-rail button[aria-label="General"]').click(); await p.getByText("Update automatically").scrollIntoViewIfNeeded(); }),
  ]);
  await browser.close();
} finally {
  vite.kill();
}
