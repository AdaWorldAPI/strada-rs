// The packaged file in a real browser: node web/test.cjs
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const path = require("node:path");

const url = "file://" + path.resolve(__dirname, "../dist/strada.html");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const fiddler = async () => {
  // a fiddler who does not exist: eight notes over a held fifth, as a WAV file
  const line = [440, 494, 523, 659, 587, 440, 392, 330],
    n = 48000 * 10,
    v = new DataView(new ArrayBuffer(44 + 4 * n));
  const word = (at, s) => [...s].forEach((c, i) => v.setUint8(at + i, c.charCodeAt(0)));
  word(0, "RIFF"), v.setUint32(4, 36 + 4 * n, true), word(8, "WAVEfmt ");
  [16, 0x20001, 48000, 192000, 0x100004].forEach((x, i) => v.setUint32(16 + 4 * i, x, true));
  word(36, "data"), v.setUint32(40, 4 * n, true);
  for (let i = 0; i < n; i++) {
    const t = i / 48000,
      u = t % 0.6,
      f = line[((t / 0.6) | 0) % 8];
    let x = 0;
    for (let h = 1; h < 8; h++) x += Math.sin(2 * Math.PI * f * h * t) / h;
    x *= Math.min(1, u / 0.03, (0.6 - u) / 0.05);
    const pad = Math.sin(2 * Math.PI * 110 * t) + Math.sin(2 * Math.PI * 165 * t);
    v.setInt16(44 + 4 * i, 5000 * x + 1500 * pad, true);
    v.setInt16(46 + 4 * i, 5000 * x - 1500 * pad, true);
  }
  self.line = line;
  await listen(new File([v], "nobody.wav", { type: "audio/wav" }));};

const tests = {
  async "a piece starts, keeps time and follows the listener"(page) {
    await page.click("#title .first");
    await page.waitForFunction(() => sound.looks.length > 60, null, { timeout: 20000 });
    assert.equal(await page.evaluate(() => sound.kind), "worklet");
    const clock = () => page.evaluate(() => [sound.looks.at(-1).look[0], sound.looks.at(-1).at]);
    const [a, t] = await clock();
    // by the clock of the sound: on a busy machine it may stand still for a while
    await page.waitForFunction((t) => sound.looks.at(-1).at > t + 1, t, { timeout: 30000 });
    const [b, u] = await clock();
    assert(b > a + 0.5 && Math.abs(b - a - (u - t)) < 0.03, `${b - a} s of music in ${u - t} s`);
    await page.setViewportSize({ width: 900, height: 700 });
    await wait(200);
    const box = page.viewportSize();
    await page.mouse.move(box.width * 0.7, box.height * 0.6);
    await page.mouse.down();
    await page
      .waitForFunction(() => sound.looks.at(-1).look[6] > 0.3, null, { timeout: 20000 })
      .catch(async () => assert.fail("the listener did not move: " + (await page.evaluate(() => sound.looks.at(-1).look.slice(6, 8).join()))));
    await page.mouse.up();
    // on a slow machine the controls have gone by now; a hand that moves brings them back
    await page.evaluate(() => document.body.classList.add("idle"));
    await page.mouse.move(box.width * 0.5, box.height * 0.5);
    await page.click("#pause");
    await page.waitForFunction(() => sound.ctx.state === "suspended");
    await wait(200); // the last report may still be on its way
    const still = await clock();
    await wait(300);
    assert.deepEqual(await clock(), still);
  },

  async "a take is the same take again, actions included"(page) {
    const sums = await page.evaluate(async () => {
      await play("lab");
      const until = (is) => new Promise((r) => { const i = setInterval(() => is() && (clearInterval(i), r()), 20); });
      // the stage says when an action took place; play on for a while after that
      const act = async (n, ...a) => {
        sound.act(...a);
        await until(() => sound.deeds.length === n);
        const at = sound.deeds.at(-1)[0];
        await until(() => sound.ms() > at + 600);
      };
      await until(() => sound.ms() > 700);
      await act(1, DO.openings, 1, 0, 0);
      await act(2, DO.touch, 1.6, 1, -0.02);
      await pause(true);
      await new Promise((r) => setTimeout(r, 200)); // the last report
      const sum = async () => {
        const file = await sound.again(() => {});
        const b = new Int16Array((await file.arrayBuffer()).slice(44));
        return [b.length, b.reduce((h, v) => (Math.imul(h, 31) + v) | 0, 7), b.some((v) => Math.abs(v) > 500)];
      };
      const one = await sum(), two = await sum();
      sound.deeds.pop();
      return { one, two, without: await sum(), deeds: sound.deeds.length };
    });
    assert.equal(sums.deeds, 1);
    assert(sums.one[0] > 96 * 1700 && sums.one[2]);
    assert.deepEqual(sums.one, sums.two);
    assert.notEqual(sums.one[1], sums.without[1]);
  },

  async "without a worklet a worker plays on"(page) {
    await page.evaluate(() => ((sound.forceWorker = true), play("lab")));
    await page.waitForFunction(() => sound.ms() > 1800 && sound.looks.length > 120, null, { timeout: 30000 });
    assert.equal(await page.evaluate(() => sound.kind), "worker");
    const steps = await page.evaluate(() => sound.looks.slice(-60).map((l, i, a) => (i ? l.look[0] - a[i - 1].look[0] : 0.01)));
    assert(steps.every((s) => Math.abs(s - 0.01) < 1e-3), "looks are missing");
  },

  async "what is said is sung, each time differently"(page) {
    await page.evaluate(() => play("band"));
    await page.waitForFunction(() => sound.looks.length > 30, null, { timeout: 20000 });
    // somebody who does not exist says two vowels, at 150 to 190 Hz
    const r = await page.evaluate(async () => {
      const n = 48000 * 1.6,
        pcm = new Int16Array(n);
      for (let i = 0, a = 0; i < n; i++) {
        const t = i / 48000,
          u = t % 0.8;
        a += (2 * Math.PI * (190 - 40 * (t / 1.6))) / 48000;
        for (let h = 1; h < 20; h++) pcm[i] += (4000 * Math.sin(h * a) * Math.min(1, u / 0.05, Math.max(0, 0.7 - u) / 0.05)) / (h * (1 + Math.abs(h - (t < 0.8 ? 4 : 2))));
      }
      saying.said = { rate: 48000, pcm };
      const song = async (n) => (await saying.sing(n), [...saying.sung]);
      const [a, c] = [await song(1), await song(1)];
      // whoever wants another one gets another one, every time
      const more = [c.join()];
      for (let i = 0; i < 4; i++) more.push((await saying.sing(), saying.sung.join()));
      $("sayHum").value = 0;
      const alone = await song(1);
      // what she feels decides the chords, and is read again from them
      const feel = async (...v) => (v.forEach((v, i) => (document.querySelector(`[data-felt="${i}"]`).value = v)), await saying.sing(5), [$("sayRead").textContent, saying.read[1][0]]);
      const [glad, sad] = [await feel(7, 0, -5, 5, 5), await feel(-7, 0, -4, 5, 0)];
      // and the piece on the stand, if she has heard it
      band.concert(5);
      $("sayHeard").value = "stand";
      const [with_it] = await feel(-7, 0, -4, 5, 0);
      return { long: a.length / 24000, same: a.join() === c.join(), other: more.every((m, i) => !i || m !== more[i - 1]), loud: Math.max(...a.map(Math.abs)), hums: a.length - alone.length, hushed: sound.out.gain.value, again: !$("sayAgain").hidden, glad, sad, with_it };
    });
    assert(r.long > 2.5 && r.long < 5 && r.hums > 5000 && r.same && r.other && r.loud > 0.5 && r.again, JSON.stringify(r));
    assert(r.glad[1] > r.sad[1] && / – I\./.test(r.glad[0]) && / – i\./.test(r.sad[0]) && r.with_it.includes("She had heard") && !r.sad[0].includes("She had"), JSON.stringify(r));
    await page.waitForFunction(() => sound.out.gain.value < 0.05, null, { timeout: 20000 });
    await page.waitForFunction(() => !saying.source && sound.out.gain.value > 0.5, null, { timeout: 20000 });
    // without a microphone it says so
    await page.evaluate(() => (navigator.mediaDevices ? (navigator.mediaDevices.getUserMedia = () => Promise.reject(Error("no"))) : 0));
    await page.click("#say");
    await page.waitForFunction(() => $("saySays").textContent.includes("no microphone"), null, { timeout: 20000 });
  },

  async "music that is played for her is heard, and is in her next song"(page) {
    await page.evaluate(() => play("band"));
    await page.waitForFunction(() => sound.looks.length > 30, null, { timeout: 20000 });
    const r = await page.evaluate(async () => {
      // a file as anybody would have it: chords of four partials, in E flat, 1.2 s each
      const wav = (bars) => {
        const long = 1.2 * 24000,
          v = new DataView(new ArrayBuffer(44 + 2 * long * bars.length));
        [0x52494646, v.byteLength - 8, 0x57415645, 0x666d7420, 16, 0x10001, 24000, 48000, 0x100002, 0x64617461, 2 * long * bars.length].forEach((x, i) => v.setUint32(4 * i, x, ![0, 2, 3, 9].includes(i)));
        bars.flatMap((keys) => Array.from({ length: long }, (_, i) => keys.reduce((s, k) => s + [1, 2, 3, 4].reduce((s, h) => s + Math.sin((2 * Math.PI * 440 * 2 ** ((k - 66) / 12) * h * i) / 24000) / h, 0), 0) * 2500 * Math.min(1, i / 240, (long - i) / 1200))).forEach((x, i) => v.setInt16(44 + 2 * i, x, true));
        return v.buffer;
      };
      const heard = async (...bars) => (await saying.hear(wav(bars), "play"), $("sayRead").textContent);
      const glad = await heard([48, 60, 64, 67], [53, 60, 65, 69], [43, 59, 62, 67], [48, 60, 64, 67]);
      const before = [$("sayHeard").value, saying.played[0]];
      const sad = await heard([48, 60, 63, 67], [53, 60, 65, 68], [43, 59, 62, 67], [48, 60, 63, 67]);
      const line = await heard([60], [62], [64], [60]);
      const nothing = (await heard([]), $("saySays").textContent);
      // and who has heard it sings after it
      const pcm = Int16Array.from({ length: 48000 }, (_, i) => 8000 * Math.sin((2 * Math.PI * 170 * i) / 24000) * (i % 24000 < 20000));
      saying.said = { rate: 24000, pcm };
      await heard([48, 60, 64, 67], [43, 59, 62, 67], [48, 60, 64, 67]);
      await saying.sing(3);
      return { glad, sad, line, nothing, before, song: $("sayRead").textContent };
    });
    assert(r.glad.includes("E♭: I – IV – V – I.") && r.sad.includes("E♭: i – iv – V – i.") && r.before[0] === "played" && r.before[1] > 2, JSON.stringify(r));
    assert(r.line.startsWith("One line alone") && r.nothing === "I heard nothing." && r.song.includes("She had heard"), JSON.stringify(r));
    await page.evaluate(() => (navigator.mediaDevices ? (navigator.mediaDevices.getUserMedia = () => Promise.reject(Error("no"))) : 0));
    await page.click("#sayPlay");
    await page.waitForFunction(() => $("saySays").textContent.includes("no microphone"), null, { timeout: 20000 });
  },

  async "the band plays what stands on its page"(page) {
    await page.evaluate(() => play("band"));
    const seen = () => page.evaluate(() => [...(sound.looks.at(-1)?.look.slice(8, 12) || [])]);
    await page.waitForFunction(() => band.step > 3, null, { timeout: 20000 });
    assert((await seen())[0] > 0, "silence");
    assert.equal(await page.$eval("#concert", (s) => s.options.length), 15);
    // the eye sees the page that is played
    await page.click("#bandTabs [data-part=tracker]");
    await page.waitForFunction(() => band.middle === band.step && band.step > 5, null, { timeout: 20000 });
    // a long piece can be entered anywhere, and its stops and place are those of the score
    await page.selectOption("#concert", "2");
    await page.evaluate(() => (($("bandStrip").value = 490), $("bandStrip").oninput()));
    await page.waitForFunction(() => band.step > 6700 && band.step < 7400 && band.heard === (1 << 12) + (1 << 14) && band.state().steps === 13728, null, { timeout: 20000 });
    // it can say why: the bars in which everybody plays the same line, and what comes next
    await page.click("#bandTabs [data-part=why]");
    await page.waitForFunction(() => band.reasons?.moments.length > 50 && $("nowIs").textContent.includes("D minor") && $("moments").textContent.includes(" beats: "), null, { timeout: 20000 });
    const why = await page.evaluate(() => band.reasons);
    assert(why.beats.length === 572 && why.beats.filter((b) => b.goal).length > 500 && why.tally[1] > 2 * why.tally[2], JSON.stringify(why.tally));
    await page.click("#bandTabs [data-part=organ]");
    await page.click("#tutti");
    await page.waitForFunction(() => band.heard === TUTTI && document.querySelectorAll("#stops [aria-pressed=true]").length === 13, null, { timeout: 20000 });
    await page.click("#bandTabs [data-part=tracker]");
    // the choir can be led by its mouth, and follows the music again when it is let go
    await page.click("#bandTabs [data-part=players]");
    await page.selectOption("#concert", "11");
    await page.waitForFunction(() => !$("lead").hidden && $("lipsSay").textContent.length > 1, null, { timeout: 20000 });
    assert.deepEqual(await page.$$eval("[data-level]", (all) => all.map((e) => +e.value)), [0, 0, 0, 0, 0, 0, 100]);
    await page.evaluate(() => $("lips").scrollIntoView({ block: "center" }));
    const lips = await (await page.$("#lips")).boundingBox();
    await page.mouse.move(lips.x + lips.width / 2, lips.y + lips.height / 2);
    await page.mouse.down();
    await page.mouse.move(lips.x + lips.width - 3, lips.y + 6);
    await page.mouse.up();
    await page.waitForFunction(() => $("lipsSay").textContent === "ee", null, { timeout: 20000 });
    await page.click("#lipsFree");
    await page.waitForFunction(() => $("lipsFree").hidden && $("lipsSay").textContent !== "ee", null, { timeout: 20000 });
    // strings that swing both ways: the ball is dragged, and who has to decide goes to a pole
    await page.selectOption("#concert", "9");
    await page.waitForFunction(() => !$("swing").hidden && $("lead").hidden && $("ballSay").textContent.startsWith("Both"), null, { timeout: 20000 });
    await page.evaluate(() => $("ball").scrollIntoView({ block: "center" }));
    const ball = await (await page.$("#ball")).boundingBox();
    await page.mouse.move(ball.x + 75, ball.y + 75);
    await page.mouse.down();
    await page.mouse.move(ball.x + 90, ball.y + 140);
    await page.mouse.up();
    await page.waitForFunction(() => $("ballSay").textContent.startsWith("Along") && sound.looks.at(-1).look.at(-2) < -0.5, null, { timeout: 20000 });
    await page.click("#decide");
    // the guitars make up a solo, and can be told what to do with their hands
    await page.selectOption("#concert", "-2");
    const lick = () => page.evaluate(() => band.page().slice(0, 192).join());
    const first = await lick();
    await page.waitForFunction(() => !$("hands").hidden && band.step > 8 && band.step < 192 && sound.looks.at(-1).look[16] > 200, null, { timeout: 20000 });
    await page.click("#solo");
    assert.notEqual(await lick(), first);
    await page.click("#ways [data-way='5']");
    assert.equal(await page.$$eval("#ways [aria-pressed=true]", (b) => b.map((x) => x.textContent).join()), "Pinch");
    await page.click("#ways [data-way='-1']");
    await page.selectOption("#concert", "11");
    await page.waitForFunction(() => $("swing").hidden && !$("lead").hidden, null, { timeout: 20000 });
    // it can make something up: another piece each time, and the same again for the same number and mood
    const song = () => page.evaluate(() => [band.song, band.page().slice(0, 128).join()]);
    await page.click("#newSong");
    const [one, notes] = await song();
    await page.click("#newSong");
    assert.notEqual((await song())[1], notes);
    await page.evaluate((n) => band.impromptu(n), one);
    assert.equal((await song())[1], notes);
    await page.waitForFunction(() => band.step > 8 && band.step < 128 && $("concert").value === "-1" && sound.looks.at(-1).look[16] > 200, null, { timeout: 20000 });
    await page.click("#bandTabs [data-part=tracker]");
    // a tone typed into an empty page is heard, and the page goes round
    await page.selectOption("#concert", "0");
    await page.focus("#tracker");
    for (const k of ["z", "Enter", "ArrowDown", "q"]) await page.keyboard.press(k);
    assert.deepEqual(await page.evaluate(() => [...band.page().slice(0, 5)]), [60, 1, 0, 72, 0]);
    await page.waitForFunction(() => Math.abs(sound.looks.at(-1).look[16] - 523.25) < 0.1, null, { timeout: 20000 });
    // a file of one's own, and one that is none
    const midi = (body) => ({ name: "mine.mid", mimeType: "audio/midi", buffer: Buffer.from([77, 84, 104, 100, 0, 0, 0, 6, 0, 0, 0, 1, 0, 96, 77, 84, 114, 107, 0, 0, 0, body.length, ...body]) });
    await page.setInputFiles("#midi", midi([0, 0x90, 69, 90, 96, 69, 0, 0, 0x90, 45, 90, 96, 45, 0]));
    await page.waitForFunction(() => band.page()[0] === 69);
    await page.waitForFunction(() => Math.abs(sound.looks.at(-1).look[16] - 440) < 0.1, null, { timeout: 20000 });
    await page.setInputFiles("#midi", { name: "no.mid", mimeType: "audio/midi", buffer: Buffer.from("RIFF") });
    await page.waitForFunction(() => $("trouble").textContent.includes("no MIDI file") && !$("trouble").hidden);
    // files and edits are part of the performance
    const r = await page.evaluate(async () => {
      await pause(true);
      await new Promise((r) => setTimeout(r, 200));
      const sum = async () => new Int16Array((await (await sound.again(() => {})).arrayBuffer()).slice(44)).reduce((h, v) => (Math.imul(h, 31) + v) | 0, 7);
      const all = [await sum(), await sum()];
      const at = sound.deeds.findIndex((d) => d[1] instanceof Uint8Array);
      const [file] = sound.deeds.splice(at, 1);
      return { all, without: await sum(), file: file[1].length };
    });
    assert(r.all[0] === r.all[1] && r.all[0] !== r.without && r.file > 30, JSON.stringify(r));
  },

  async "the guest does not notice how it is shown"(page) {
    const result = await page.evaluate(() => {
      // one pilot for both machines: to the nearest prism, and the shield now and then
      const pilot = (r, f) => {
        let near = 500, at = 0;
        for (let i = 1; i <= 6; i += 2) {
          const dx = r[64 + i] + 256 * r[72 + i] - r[64];
          if (r[80 + i] && dx > -12 && dx < near) [near, at] = [dx, r[80 + i]];
        }
        return (at ? (at > r[80] + 2 ? 2 : at < r[80] - 2 ? 1 : 0) : 0) | (f % 170 === 169 ? 16 : 0);
      };
      const ours = new World();
      ours.launch();
      const alone = lifted.machine(ours.prg, rows, labels);
      [0, 16, 0].forEach((j) => alone.tick(j));
      const notes = new Set();
      let writes = 0;
      for (let f = 0; f < 700; f++) {
        const joy = pilot(alone.ram, f);
        alone.tick(joy);
        const { tell, deeds } = ours.tick(joy);
        writes += tell.length / 3;
        deeds.forEach((d) => notes.add(d[0]));
        ours.things();
        if (f % 25 === 0) vic.draw(ours.r, true, f);
        for (let i = 0; i < 65536; i++) if (alone.ram[i] !== ours.r[i]) return { differs: [f, i] };
      }
      return { writes, notes: notes.size, prisms: ours.r[3] };
    });
    assert.equal(result.differs, undefined);
    assert(result.writes > 500 && result.notes >= 5 && result.prisms > 3, JSON.stringify(result));
  },

  async "the game plays the violin"(page) {
    await page.click('#title [data-go="game"]');
    await page.evaluate(() => (($("machine").value = 100), $("machine").oninput()));
    await page.waitForFunction(() => sound.ms() > 2500, null, { timeout: 90000 });
    // the clock runs on while a busy page stands still; its notes come when it is back
    await page.waitForFunction(() => sound.looks.some((l) => l.look[21] > 0.01) && sound.looks.at(-1).look[20] > 200, null, { timeout: 20000 }).catch(() => {});
    const r = await page.evaluate(() => ({ slips: sound.looks.at(-1).look[20], loud: Math.max(...sound.looks.map((l) => l.look[21])) }));
    assert(r.slips > 200 && r.loud > 0.01, JSON.stringify(r));
    // the second violin invents: its bow moves although voice 1 of the game is nobody's solo
    const invents = async (on) => {
      await page.evaluate((on) => (($("invent").checked = on), $("invent").onchange()), on);
      await page.waitForFunction((n) => sound.looks.at(-1).look[0] > n + 2, await page.evaluate(() => sound.looks.at(-1).look[0]), { timeout: 60000 });
      return page.evaluate(() => sound.looks.slice(-150).map((l) => Math.round(12 * Math.log2(l.look[36] / 440))).join());
    };
    assert.notEqual(await invents(true), await invents(false));
    // notes arrive in time, on a slow machine after it has learned to start earlier
    await page.evaluate(() => (self.leads = []));
    await page
      .waitForFunction(() => (leads.push(Math.round(world.frames * 19.95 - sound.ms())), leads.length > 40 && leads.slice(-40).every((l) => l > 31)), null, { timeout: 60000, polling: 50 })
      .catch(async () => assert.fail(await page.evaluate(() => `slack ${sound.slack}, leads ${leads.slice(-40)}`)));
  },

  async "a recording is followed and played along in time"(page) {
    await page.evaluate(fiddler);
    await page.waitForFunction(() => desk.lanes, null, { timeout: 60000 });
    await page.evaluate(() => (($("split").checked = true), $("split").onchange(), desk.cue(1)));
    await page.waitForFunction(() => desk.place() > 5, null, { timeout: 30000 });
    const r = await page.evaluate(() => {
      const near = (a, b) => Math.abs(1200 * Math.log2(a / b)) < 60;
      const truth = (k) => ((k / 100) % 0.6 > 0.1 && (k / 100) % 0.6 < 0.5 ? line[((k / 60) | 0) % 8] : 0);
      const heard = [...Array(desk.n).keys()].filter((k) => truth(k));
      const played = desk.played.filter((p) => p[0] > 180 && truth(p[0]) && p[5] > 0.004);
      return {
        heard: heard.filter((k) => near(desk.lanes[4 * k], truth(k))).length / heard.length,
        played: played.filter((p) => near(p[1], truth(p[0]))).length / played.length,
        sounding: played.length,
        pans: [desk.leftPan.pan.value, sound.pan.pan.value],
        water: desk.hop / 100 - desk.place(),
      };
    });
    assert(r.heard > 0.9 && r.played > 0.9 && r.sounding > 100, JSON.stringify(r));
    assert(r.pans[0] < -0.9 && r.pans[1] > 0.9 && r.water < 0.1 && r.water > -1, JSON.stringify(r));
    // practice: the stretch loops, and what was learned goes into the part in order
    await page.evaluate(() => desk.practise(300, 600));
    await page.waitForFunction(() => desk.passes.length >= 3, null, { timeout: 90000 });
    const p = await page.evaluate(() => {
      const w = desk.writes;
      let sorted = true;
      for (let i = 3; i < w.length; i += 3) sorted &&= w[i] >= w[i - 3];
      return { sorted, loop: desk.loop, place: desk.place(), notes: desk.learned[0].knots.length / 6,
        // the stretch has all facets now, the rest those of the recording
        facets: [1, desk.rowAt(450)].map((r) => [...Array(32).keys()].filter((f) => desk.rows[512 * r + 16 * f + 1]).length), all: desk.passes.every((d) => d > 0 && d < 2), other: desk.better !== desk.plain };
    });
    assert(p.sorted && p.all && p.other && p.notes >= 5 && p.place * 100 < p.loop[1] + 120, JSON.stringify(p));
    assert(p.facets[1] >= p.facets[0] + 14 && p.facets[0] >= 15, JSON.stringify(p));
    await page.evaluate(() => desk.rest());
    await page.setViewportSize({ width: 360, height: 740 });
    await wait(200);
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    // back to a piece: the recording is off and she stands in the middle again
    await page.evaluate(() => play("lab"));
    await wait(400);
    assert(await page.evaluate(() => !desk.node && Math.abs(sound.pan.pan.value) < 0.1 && $("desk").hidden));
  },

  async "she keeps the way through the keys, and what her arm has felt"(page) {
    await page.evaluate(async () => {
      // a melody over chords nobody wrote: D Dorian for 16 seconds, then G Ionian
      const parts = [[146.83, [[0, 15, 24], [5, 21, 24], [0, 19, 21], [10, 14, 17], [0, 15, 19]]], [196, [[0, 16, 19], [5, 17, 21], [7, 14, 23], [0, 16, 24]]]];
      const n = 48000 * 32, ctx = new OfflineAudioContext(1, n, 48000), b = ctx.createBuffer(1, n, 48000), x = b.getChannelData(0);
      for (let i = 0; i < n; i++) {
        const t = i / 48000, second = t | 0, [home, chords] = parts[second < 16 ? 0 : 1];
        chords[second % chords.length].forEach((s, v) => {
          for (let h = 1; h < 5; h++) x[i] += ((v === 2 ? 0.16 : 0.05) * Math.sin(2 * Math.PI * home * 2 ** (s / 12) * h * t)) / h;
        });
        x[i] *= Math.min(1, (t % 1) / 0.03, (1 - (t % 1)) / 0.03);
      }
      await onDesk((d) => d.put(b, "Nobody's chords"));
    });
    await page.waitForFunction(() => desk.lanes, null, { timeout: 90000 });
    const way = () => page.evaluate(() => desk.harmony.map((s) => [Math.round(s.from / 100), KEYS[s.home], MODES[s.mode], s.bass.slice(0, 4).map((b) => STEPS_OF[b]).join(" ")]));
    const first = await way();
    assert.deepEqual(first.map((s) => s.slice(1, 3)), [["D", "Dorian"], ["G", "Ionian"]], JSON.stringify(first));
    assert(Math.abs(first[1][0] - 16) <= 3 && first[0][3] === "1 4 1 \u266d7", JSON.stringify(first));
    // what practice has proved to the arm stays when the piece begins again, and goes into the file
    // (the first four notes she plays nearly as well without it, so there is nothing to prove)
    await page.evaluate(() => desk.practise(401, 801));
    await page.waitForFunction(() => desk.hand.some((h) => h), null, { timeout: 60000 });
    assert(await page.evaluate(() => (desk.rest(), desk.cue(1), desk.hand.some((h) => h))));
    const [file] = await Promise.all([page.waitForEvent("download"), page.evaluate(() => desk.save())]);
    const rows = require("fs").readFileSync(await file.path());
    await page.reload();
    await page.evaluate(() => (quality = 0.25));
    await page.setInputFiles("#file", { name: "chords.noderows", mimeType: "application/octet-stream", buffer: rows });
    await page.waitForFunction(() => desk?.kept && desk.harmony?.length, null, { timeout: 30000 });
    assert.deepEqual(await way(), first);
    assert(await page.evaluate(() => desk.hand.some((h) => h)), "the arm has forgotten");
    await page.waitForFunction(() => /^0:\d\d D Dorian/.test($("sections").textContent) && /Bass 1 4/.test($("stands").textContent), null, { timeout: 10000 });
  },

  async "the whole piece is practised, and every stretch stays better"(page) {
    await page.evaluate(fiddler);
    await page.waitForFunction(() => desk.lanes, null, { timeout: 60000 });
    // one stretch first, then everything in short ones
    await page.evaluate(() => desk.practise(0, 250));
    await page.waitForFunction(() => desk.passes.length >= 2, null, { timeout: 60000 });
    const alone = await page.evaluate(() => desk.better.length && desk.learned.length);
    assert.equal(alone, 1);
    await page.evaluate(() => $("all").onclick());
    await page.waitForFunction(() => desk.whole?.done === desk.whole?.of, null, { timeout: 110000 });
    const r = await page.evaluate(() => {
      const spans = desk.learned.map((l) => [l.from, l.to]).sort((a, b) => a[0] - b[0]);
      const w = desk.writes;
      let sorted = true;
      for (let i = 3; i < w.length; i += 3) sorted &&= w[i] >= w[i - 3];
      const practised = [...Array(desk.rows.length / 512 - 1).keys()].filter((i) => desk.rows[512 * (i + 1) + 16 * 31 + 1]).length;
      return { spans, n: desk.n, sorted, practised, notes: desk.rows.length / 512 - 1, whole: desk.whole, text: $("progress").textContent };
    });
    assert(r.sorted && r.spans[0][0] === 0 && r.spans.at(-1)[1] === r.n && r.practised >= r.notes - 1 && r.whole.best <= r.whole.first && !r.coach, JSON.stringify(r));
  },

  async "the part she plays can be faded alone"(page) {
    await page.evaluate(fiddler);
    await page.waitForFunction(() => desk.part, null, { timeout: 90000 });
    const r = await page.evaluate(() => {
      // how much of a tone is left in the middle of the first note, A4, and of the fifth below it
      const [x, v] = [desk.tape, desk.part].map((b) => b.getChannelData(0).subarray(9600, 21600));
      const at = (f, y) => {
        let [c, s] = [0, 0];
        y.forEach((a, i) => ((c += a * Math.cos((2 * Math.PI * f * i) / 48000)), (s += a * Math.sin((2 * Math.PI * f * i) / 48000))));
        return Math.hypot(c, s);
      };
      const rest = x.map((a, i) => a - v[i]);
      $("only").checked = true;
      $("only").onchange();
      const mix = (f) => (($("fade").value = f), $("fade").oninput(), desk.share.map((s) => +(s / desk.trim).toFixed(2)));
      return { lead: at(440, rest) / at(440, x), low: [110, 165].map((f) => at(f, rest) / at(f, x)), song: mix(0), strada: mix(100) };
    });
    assert(r.lead < 0.15 && r.low.every((l) => l > 0.85 && l < 1.15), JSON.stringify(r));
    // one end: the song as it is. The other: the song without that part, and Strada
    assert(r.song[2] === 0 && r.strada[0] === r.song[0] && r.strada[2] === r.strada[0], JSON.stringify(r));
  },

  async "the recording goes, the page is started again, and she still knows it"(page) {
    await page.evaluate(fiddler);
    await page.waitForFunction(() => desk.lanes && !desk.student, null, { timeout: 60000 });
    const [file] = await Promise.all([page.waitForEvent("download"), page.evaluate(() => desk.save())]);
    const path = await file.path();
    const rows = require("fs").readFileSync(path);
    assert.equal(rows.length % 512, 0);
    await page.reload();
    await page.evaluate(() => (quality = 0.25));
    const open = (buffer, name) => page.setInputFiles("#file", { name, mimeType: "application/octet-stream", buffer });
    // something else is refused, in words, and nothing starts
    await open(Buffer.alloc(1024, 7), "else.noderows");
    await page.waitForFunction(() => /not notes of Strada/.test($("trouble").textContent));
    await open(rows, "nobody.noderows");
    await page.waitForFunction(() => desk?.kept && desk.place() > 4, null, { timeout: 30000 });
    // four seconds of what she played, not of a clock that ran on while the page stood still
    await page.waitForFunction(() => desk.played.filter((p) => p[0] > 60 && p[6] > 0).length > 200 && desk.look[72] + desk.look[73] > 0.005, null, { timeout: 20000 }).catch(() => {});
    const r = await page.evaluate(() => {
      const near = (a, b) => Math.abs(1200 * Math.log2(a / b)) < 60;
      const line = [440, 494, 523, 659, 587, 440, 392, 330];
      const truth = (k) => ((k / 100) % 0.6 > 0.15 && (k / 100) % 0.6 < 0.5 ? line[((k / 60) | 0) % 8] : 0);
      const played = desk.played.filter((p) => p[0] > 60 && truth(p[0]) && p[6] > 0);
      return { n: played.length, near: played.filter((p) => near(p[6], truth(p[0]))).length / played.length, node: !desk.node.buffer, water: desk.look[72] + desk.look[73], sound: [...desk.blocks.values()].some((b) => b[0].some((x) => Math.abs(x) > 0.01)) };
    });
    assert(r.n > 60 && r.near > 0.9 && r.node && r.sound && r.water > 0.005, JSON.stringify(r));
    // played differently it takes longer, and the kept notes stay as they are
    const other = await page.evaluate(() => {
      const [n, kept] = [desk.n, desk.kept.join()];
      desk.feel(0.5, 1, 0.5, 1, 0.09);
      return [n, desk.n, kept === desk.kept.join()];
    });
    assert(other[1] > other[0] && other[2], String(other));
    // and another tune in this manner
    await page.evaluate(() => $("carry").click());
    await page.waitForFunction(() => desk.rows.length === 129 * 512 && /^Starwake/.test($("name").textContent));
  },

  async "a concerto at the end, with those who played beforehand"(page) {
    await page.evaluate(() => play("circle"));
    await page.waitForFunction(() => sound.taped?.tape, null, { timeout: 120000 });
    await page.evaluate(() => $("acts").lastElementChild.onclick?.() ?? $("acts").lastElementChild.click());
    await page.waitForFunction(() => sound.looks.at(-1)?.look[0] > 156, null, { timeout: 60000 });
    const r = await page.evaluate(() => {
      const end = sound.looks.slice(-300).map((l) => l.look);
      return { name: $("name").textContent, chip: Math.max(...end.map((l) => l[9])), bow: Math.max(...end.map((l) => l[21])), clipped: end.at(-1)[12] };
    });
    assert(r.name === "Concerto" && r.chip > 0.2 && r.bow > 0.01 && !r.clipped, JSON.stringify(r));
  },
  async "a state is a piece, and a feeling to play in"(page) {
    await page.evaluate(() => (($("state219").value = 3), $("state219").onchange()));
    await page.waitForFunction(() => sound.looks.at(-1)?.look[0] > 2 && sound.length > 30000, null, { timeout: 60000 });
    const r = await page.evaluate(() => ({ name: $("name").textContent, loud: Math.max(...sound.looks.map((l) => l.look[21])), third: Math.max(...sound.looks.map((l) => l.look[61])), options: $("state219").options.length }));
    assert(/slow burn/.test(r.name) && r.loud > 0.01 && r.third > 0.005 && r.options === 11, JSON.stringify(r));
    // somebody listens and says what it resembles
    await page.waitForFunction(() => /home on .+ Near: .+ · .+/.test($("hears").textContent), null, { timeout: 90000 });
    await page.evaluate(() => $("varied").onclick());
    await page.waitForFunction(() => sound.looks.at(-1)?.look[0] < 2 && sound.seed === 8, null, { timeout: 60000 });
    // the same states for what she plays from memory: dials that can be seen and moved
    const dials = await page.evaluate(() => {
      self.desk = null;
      const before = document.querySelectorAll("[data-feel]");
      before[0].onchange = () => {};
      $("feelState").value = 11;
      $("feelState").onchange();
      return [...before].map((d) => +d.value);
    });
    assert(dials[0] > 50 && dials[4] === 0, String(dials));
  },

  async "every water can be drawn"(page) {
    await page.evaluate(() => play("lab"));
    for (let n = 1; n <= 6; n++) {
      await page.evaluate((n) => turnTo(n % VIEWS.length), n);
      await page.waitForFunction((n) => show0 === n % VIEWS.length && !turnover, n, { timeout: 30000 });
      assert.equal(await page.evaluate(() => water.gl.getError()), 0);
    }
  },

  async "a tab can teach her, and its sound is only in memory"(page) {
    await page.evaluate(async () => {
      // a share of a tab in which somebody plays four notes again and again
      navigator.mediaDevices.getDisplayMedia = async () => {
        const c = sound.ctx,
          o = new OscillatorNode(c, { type: "sawtooth", frequency: 440 }),
          g = new GainNode(c, { gain: 0 }),
          d = c.createMediaStreamDestination();
        o.connect(g).connect(d);
        o.start();
        for (let i = 0; i < 60; i++) {
          const t = c.currentTime + 0.1 + 0.6 * i;
          o.frequency.setValueAtTime([440, 494, 523, 659][i % 4], t);
          // as softly as the fiddler, who is no switch
          g.gain.setValueAtTime(0, t);
          g.gain.linearRampToValueAtTime(0.25, t + 0.04);
          g.gain.setValueAtTime(0.25, t + 0.54);
          g.gain.linearRampToValueAtTime(0, t + 0.6);
        }
        return (self.share = d.stream);
      };
      await $("tab").onclick();
    });
    assert(await page.evaluate(() => !!desk.tab && !desk.lesson));
    // a share that ends too early leaves no button behind that can do nothing
    await page.evaluate(() => $("teach").onclick());
    await page.evaluate(() => share.getTracks().forEach((t) => (t.stop(), t.dispatchEvent(new Event("ended")))));
    await page.waitForFunction(() => $("teach").hidden, null, { timeout: 10000 });
    assert(await page.evaluate(() => !desk.tab && !desk.lesson && /before there was enough/.test(desk.word)));
    await page.evaluate(() => $("tab").onclick());
    await page.waitForFunction(() => !$("teach").hidden, null, { timeout: 10000 });
    await page.evaluate(() => $("teach").onclick());
    await page.waitForFunction(() => desk.lesson.length > 700, null, { timeout: 60000 });
    assert((await page.textContent("#teach")) === "That is enough");
    await page.evaluate(() => $("teach").onclick());
    // it lies on the left deck like a file, the share is over, and she plays along
    await page.waitForFunction(() => desk.lanes && desk.played.some((p) => p[5] > 0.004), null, { timeout: 60000 });
    const r = await page.evaluate(() => {
      const near = (hz) => [440, 494, 523, 659].some((f) => Math.abs(1200 * Math.log2(hz / f)) < 60);
      const sung = [...Array(desk.n).keys()].map((k) => desk.lanes[4 * k]).filter(Boolean);
      return { right: sung.filter(near).length / sung.length, notes: desk.knots.length / 6, due: desk.n / 60, tape: desk.tape.duration, tab: desk.tab, lesson: desk.lesson, over: share.getTracks().every((t) => t.readyState === "ended") };
    });
    assert(r.right > 0.9 && Math.abs(r.notes / r.due - 1) < 0.35 && r.tape > 6 && !r.lesson && !r.tab && r.over, JSON.stringify(r));
    // from memory she needs it no longer, and it is gone
    await page.evaluate(() => $("recall").onclick());
    assert(await page.evaluate(() => desk.kept && !desk.part && !desk.node.buffer && !desk.channels.flat().length));
  },
  async "it fits a phone"(page) {
    const ids = await page.$$eval("[id]", (all) => all.map((e) => e.id));
    assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), [], "two things of one name");
    await page.setViewportSize({ width: 360, height: 740 });
    for (const go of ["circle", "game", "lab", "band", "state"]) {
      await page.evaluate((g) => document.querySelector(`[data-go=${g}]`).onclick(), go);
      await wait(250);
      assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), go);
      for (const b of await page.$$("nav button:visible")) {
        const { x, width } = await b.boundingBox();
        assert(x >= 0 && x + width <= 360, go);
      }
    }
    // the desk: all of it on one screen, a part at a time, water above, menu below
    // whoever watched the water until the controls went finds them again at the desk
    await page.waitForFunction(() => document.body.classList.contains("idle"), null, { timeout: 20000 });
    await page.evaluate(fiddler);
    await page.waitForFunction(() => desk.lanes && !desk.student, null, { timeout: 60000 });
    for (const name of ["Practise", "Memory", "Keys", "Facets", "Mix"]) {
      await page.click(`#tabs >> text="${name}"`);
      await wait(400);
      const r = await page.evaluate(() => ({ bar: $("bar").scrollHeight, seen: $("bar").clientHeight, wide: document.documentElement.scrollWidth, parts: [...document.querySelectorAll("[data-in]")].filter((e) => e.offsetHeight).map((e) => e.dataset.in) }));
      assert(r.bar <= r.seen + 1 && r.bar <= 600 && r.wide <= 360 && new Set(r.parts).size === 1 && r.parts[0] === name.toLowerCase(), name + JSON.stringify(r));
    }
    assert(!(await page.isVisible("nav [data-go=game]")));
    await page.click("#menu");
    assert(await page.isVisible("nav [data-go=game]"));
    await page.click("#menu");
    await page.mouse.click(180, 60);
    assert(!(await page.isVisible("#pause")));
    await page.mouse.click(180, 60);
    assert(await page.isVisible("#pause"));
    // it does not stop at the end, neither with a loop there nor without
    await page.evaluate(() => desk.cue(9.3));
    await page.waitForFunction(() => desk.place() > 0.3 && desk.place() < 3, null, { timeout: 10000 });
    await page.evaluate(() => (desk.practise(700, 1000), desk.cue(9.3)));
    await page.waitForFunction(() => desk.place() > 6.4 && desk.place() < 8, null, { timeout: 10000 });
  },
};

module.exports = { fiddler };
if (require.main === module)
  (async () => {
  const browser = await chromium.launch({
    args: ["--autoplay-policy=no-user-gesture-required", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
  });
  let failed = 0;
  for (const [name, test] of Object.entries(tests)) {
    if (process.argv[2] && !name.includes(process.argv[2])) continue;
    const page = await browser.newPage({ viewport: { width: 640, height: 400 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.route(/^https?:/, (r) => (errors.push("asked for " + r.request().url()), r.abort()));
    try {
      await page.goto(url);
      await page.evaluate(() => (quality = 0.3)); // drawn by the processor here
      await test(page);
      assert.deepEqual(errors, []);
      console.log("ok    ", name);
    } catch (e) {
      failed++;
      console.log("FAILED", name, "\n", e.message, errors);
    }
    await page.close();
  }
  await browser.close();
  process.exit(failed ? 1 : 0);
})();
