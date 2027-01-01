// Exact frames without a clock: node web/still.cjs <folder> <piece>:<ms>[:<w>x<h>] ...
// The performance is computed up to the moment, then one frame is drawn from it.
const { chromium } = require("playwright");
const path = require("node:path");
(async () => {
  const [folder, ...wanted] = process.argv.slice(2);
  const browser = await chromium.launch({
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
  });
  for (const w of wanted) {
    const [name, ms, size = "1280x720"] = w.split(":");
    const [width, height] = size.split("x").map(Number);
    const page = await browser.newPage({ viewport: { width, height } });
    page.on("pageerror", (e) => console.log(w, e.message));
    await page.goto("file://" + path.resolve(__dirname, "../dist/strada.html"));
    await page.evaluate(
      async ([name, ms]) => {
        window.requestAnimationFrame = () => 0;
        await new Promise((r) => setTimeout(r, 200));
        mode = name === "title" ? "title" : name;
        show("title", name === "title");
        show("bar", name !== "title");
        show("acts", name === "circle");
        show("gameBar", name === "game");
        const e = engine(unpack(instrument));
        const piece = { title: 2, circle: 0, lab: 2, comma: 3 }[name] ?? 0;
        const from = Math.max(0, ms - 11000);
        e.start(piece, 7, from);
        const a = new Float32Array(48);
        let look;
        water.reset();
        for (let i = 0; i < ms - from; i++) {
          e.render(a, a, 0);
          if (i % 10) continue;
          look = e.look();
          water.remember(i / 1000, look);
          compose(look, i, innerWidth / innerHeight);
        }
        sound.looks.push({ at: 0, look });
        hudAt = -1e9;
        hud(look);
        water.size(innerWidth, innerHeight);
        water.draw((ms - from) / 1000 - 0.02, compose(look, ms, innerWidth / innerHeight));
      },
      [name, +ms || 11000],
    );
    await page.screenshot({ path: path.join(folder, `${name}-${ms || 0}-${width}.png`) });
    await page.close();
  }
  await browser.close();
})();
