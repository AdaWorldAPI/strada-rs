// Exact frames without a clock: node web/still.cjs <folder> <piece>:<ms>[:<w>x<h>] ...
// The performance is computed up to the moment, then one frame is drawn from it.
// <piece>@<view 0..5> picks the water; music.wav@2:8000 hears a stereo file instead.
const { chromium } = require("playwright");
const path = require("node:path");
const fs = require("node:fs");
(async () => {
  const [folder, ...wanted] = process.argv.slice(2);
  const browser = await chromium.launch({
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
  });
  for (const w of wanted) {
    const [what, ms, size = "1280x720"] = w.split(":");
    const [name, view = "0"] = what.split("@");
    const tape = /\.wav$/.test(name) ? fs.readFileSync(name).toString("base64") : null;
    const [width, height] = size.split("x").map(Number);
    const page = await browser.newPage({ viewport: { width, height } });
    page.on("pageerror", (e) => console.log(w, e.message));
    await page.goto("file://" + path.resolve(__dirname, "../dist/strada.html"));
    await page.evaluate(
      async ([name, ms, view, tape]) => {
        window.requestAnimationFrame = () => 0;
        await new Promise((r) => setTimeout(r, 200));
        mode = name === "title" ? "title" : name;
        show("title", name === "title");
        show("bar", name !== "title");
        show("acts", name === "circle");
        show("gameBar", name === "game");
        show0 = view;
        $("water").value = view;
        water.size(innerWidth, innerHeight);
        // views with a memory want the frames before, too
        const draw = (t, l) => {
          water.seen = compose(l, t * 1000, innerWidth / innerHeight);
          water.draw(t, water.seen);
        };
        if (tape) {
          const w = new WebAssembly.Instance(new WebAssembly.Module(unpack(instrument))).exports;
          const pcm = new Int16Array(unpack(tape).buffer.slice(44));
          desk = { into: w.tune_in(), hop: 0, look: new Float32Array(75) };
          water.reset();
          for (; desk.hop < ms / 10; desk.hop++) {
            const to = new Float32Array(w.memory.buffer, desk.into, 960);
            for (let i = 0; i < 960; i++) to[i] = pcm[desk.hop * 960 + i] / 32768;
            desk.look.set(new Float32Array(w.memory.buffer, w.overhear(), 75));
            water.overhear(desk.hop / 100, desk.look);
            const l = deskLook();
            if ((view === 3 || view === 4) && desk.hop > ms / 10 - 300 && desk.hop % 4 === 0) draw(desk.hop / 100, l);
            else compose(l, desk.hop * 10, innerWidth / innerHeight);
          }
          return draw(ms / 1000 - 0.02, deskLook());
        }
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
          if ((view === 3 || view === 4) && i > ms - from - 3000 && i % 40 === 0) draw(i / 1000 - 0.02, look);
          else compose(look, i, innerWidth / innerHeight);
        }
        sound.looks.push({ at: 0, look });
        hudAt = -1e9;
        hud(look);
        water.size(innerWidth, innerHeight);
        water.draw((ms - from) / 1000 - 0.02, compose(look, ms, innerWidth / innerHeight));
      },
      [tape ? "music" : name, +ms || 11000, +view, tape],
    );
    await page.screenshot({ path: path.join(folder, `${path.basename(name)}-${view}-${ms || 0}-${width}.png`) });
    await page.close();
  }
  await browser.close();
})();
