// Pictures of the interface with sample data, framed for the README.
// From here: node shots.mjs   (needs Google Chrome; writes ../docs/screens)
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";

const out = new URL("../docs/screens/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });
const url = "http://localhost:1420";
const vite = spawn("node_modules/.bin/vite", ["--config", "vite.config.mts"], { stdio: "ignore" });
const uri = (buffer, type = "png") => `data:image/${type};base64,${buffer.toString("base64")}`;
const gum = uri(readFileSync(new URL("../app/src/assets/brand/gum.webp", import.meta.url)), "webp");
const LEVELS = [0.35, 0.6, 0.95, 0.7, 0.9, 0.55, 0.8, 0.45, 0.25, 0, 0, 0, 0, 0, 0, 0];

const CSS = `
  * { margin: 0; box-sizing: border-box }
  body { width: 1600px; height: var(--h); position: relative; overflow: hidden; font-family: "Helvetica Neue", sans-serif; color: #2a0d1c;
    background:
      radial-gradient(60% 75% at 82% 30%, #ff6fb0 0%, #ff8cc099 42%, transparent 75%),
      radial-gradient(45% 55% at 98% 100%, #ffb39a 0%, transparent 75%),
      radial-gradient(55% 60% at 22% 0%, #d9ccff 0%, transparent 75%),
      #fbe6ef }
  body.night { color: #fff; background:
      radial-gradient(55% 70% at 85% 25%, #d8488b 0%, #a3306a66 45%, transparent 75%),
      radial-gradient(50% 60% at 10% 100%, #5b3a8c 0%, transparent 75%), #17111a }
  h1 { font-weight: 300; font-size: 104px; letter-spacing: -.045em; line-height: 1 }
  h2 { font-weight: 300; font-size: 72px; letter-spacing: -.04em; line-height: 1.04 }
  p { font-size: 27px; line-height: 1.42; margin-top: 22px; opacity: .82 }
  .at { position: absolute }
  .win { position: absolute; border-radius: 20px; overflow: hidden; box-shadow: 0 50px 100px -30px #5a0f3580, 0 0 0 1px #0000001a }
  .night .win { box-shadow: 0 50px 100px -30px #000, 0 0 0 1px #ffffff26 }
  .win img { display: block; width: 100% }
  .win::before { content: ""; position: absolute; left: 18px; top: 17px; width: 12px; height: 12px; border-radius: 50%; background: #ff5f57; box-shadow: 20px 0 #febc2e, 40px 0 #28c840 }
  .live { position: absolute; filter: drop-shadow(0 30px 40px #5a0f3566) }
`;

try {
  for (let i = 0; i < 80; i++) {
    if (await fetch(url).then((r) => r.ok, () => false)) break;
    await new Promise((r) => setTimeout(r, 250));
  }
  const browser = await chromium.launch({ channel: "chrome" });
  const open = async (path, scheme, viewport) => {
    const page = await browser.newPage({ viewport, deviceScaleFactor: 2, colorScheme: scheme, reducedMotion: "reduce" });
    await page.goto(url + path, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    return page;
  };
  const app = async (theme) => {
    const page = await open(`/?theme=${theme}&english&ready&style=gen_z`, theme, { width: 1180, height: 820 });
    const shots = {};
    for (const name of ["Home", "Notes", "History", "Dictionary", "Smart Edit"]) {
      await page.locator(`.gum-rail button[aria-label="${name}"]`).click();
      if (name === "Notes") await page.locator(".gum-notes-list li button").first().click();
      await page.mouse.move(0, 0);
      await page.waitForTimeout(700);
      shots[name] = uri(await page.screenshot());
    }
    await page.locator('.gum-rail button[aria-label="Settings"]').click();
    await page.getByRole("tab", { name: "Translate" }).click();
    await page.waitForTimeout(500);
    shots.Translate = uri(await page.screenshot());
    await page.close();
    return shots;
  };
  // The panel that follows your words, cut out of its see-through window.
  const live = async (committed, tentative) => {
    const page = await open("/src/overlay/index.html", "dark", { width: 460, height: 230 });
    await page.evaluate(async ([text, levels]) => {
      const wait = (ms) => new Promise((r) => setTimeout(r, ms));
      window.__emit("show-overlay", "streaming");
      await wait(300);
      window.__emit("recording-ready", null);
      for (let i = 0; i < 12; i++) window.__emit("mic-level", levels);
      window.__emit(Object.keys(window.__events).find((e) => /stream-?text/i.test(e)), text);
      await wait(3300);
    }, [{ committed, tentative }, LEVELS]);
    const top = await page.evaluate(() => Math.min(...[...document.querySelectorAll("#root *")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 200 && r.width < 440).map((r) => r.top)));
    const png = await page.screenshot({ omitBackground: true, clip: { x: 20, y: Math.max(0, top - 4), width: 420, height: 230 - Math.max(0, top - 4) } });
    await page.close();
    return uri(png);
  };
  const frame = async (name, height, body, night = false) => {
    const page = await browser.newPage({ viewport: { width: 1600, height }, deviceScaleFactor: 1.5 });
    await page.setContent(`<style>${CSS}</style><body class="${night ? "night" : ""}" style="--h:${height}px">${body}</body>`);
    await page.evaluate(() => Promise.all([...document.images].map((i) => i.decode())));
    await page.screenshot({ path: `${out}${name}.jpg`, type: "jpeg", quality: 90 });
    await page.close();
  };
  const [light, dark, persian, english] = await Promise.all([
    app("light"), app("dark"),
    live("سلام، فایل نهایی رو فرستادم. ", "لطفاً تا فردا یه نگاه بهش بنداز"),
    live("Let's ship it on Thursday, ", "and keep Friday free"),
  ]);
  const win = (src, style) => `<div class="win" style="${style}"><img src="${src}"></div>`;
  await Promise.all([
    frame("hero", 1140, `
      <div class="at" style="left:110px;top:92px"><h1>Bubblegum</h1><p>Say it, don't type it. In Persian and English.</p></div>
      <img class="at" src="${gum}" style="right:120px;top:26px;width:250px">
      ${win(light.Home, "left:210px;top:330px;width:1180px")}
      <img class="live" src="${persian}" style="left:530px;top:985px;width:540px">`),
    frame("live", 760, `
      <div class="at" style="left:110px;top:200px;width:620px"><h2>See your words as you say them</h2><p>A small panel follows along while you talk. Let go of the shortcut and the text lands where your cursor is.</p></div>
      <img class="live" src="${persian}" style="left:830px;top:140px;width:660px">
      <img class="live" src="${english}" style="left:830px;top:420px;width:660px">`),
    frame("dark", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Light or dark</h2><p>Words today, your pace against typing, and the time you got back.</p></div>
      ${win(light.Home, "left:760px;top:330px;width:1010px")}
      ${win(dark.Home, "left:110px;top:400px;width:1010px")}`, true),
    frame("dictionary", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Your words, your shortcuts</h2><p>Teach it names it should know. Say “my email” and get the whole address.</p></div>
      ${win(light.Dictionary, "left:210px;top:320px;width:1180px")}`),
    frame("translate", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Say it in Persian, type it in English</h2><p>Press Space once more, and it's typed in your style.</p></div>
      ${win(light.Translate, "left:210px;top:320px;width:1180px")}`),
    frame("notes", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Notes that take themselves</h2><p>Every word of the meeting, written down on your own computer.</p></div>
      ${win(light.Notes, "left:210px;top:320px;width:1180px")}`),
    frame("smart-edit", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Edit by voice</h2><p>Select some text, hold the shortcut and say “make it shorter”.</p></div>
      ${win(dark["Smart Edit"], "left:210px;top:320px;width:1180px")}`, true),
    frame("history", 940, `
      <div class="at" style="left:110px;top:84px"><h2>Go back to anything you said</h2><p>Play it back, copy it, star it, or transcribe an audio file.</p></div>
      ${win(light.History, "left:210px;top:320px;width:1180px")}`),
  ]);
  await browser.close();
} finally {
  vite.kill();
}
