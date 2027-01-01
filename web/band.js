// The band: concerts, a mixer, organ stops and a tracker.
//
// A second instance of the instrument, which makes no sound, keeps the notes for the eye.
// It is told the same numbered actions as the one that plays, so both hold the same page.

const PLAYERS = ["Strings", "Flute", "Piano", "Organ"];
const STOP_NAMES = ["10⅔′ for a 32′", "16′", "8′", "4′", "2⅔′", "2′", "1⅗′", "Mixture", "Trumpet 8′", "Bombarde 32′", "Trombone 16′", "Clarion 4′", "Celeste", "Gallery organ", "Hummingbird 1′"];
// everything but the celeste, which is for quiet places
const TUTTI = (1 << 14) - 1 - (1 << 12);
const KEY_NAMES = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
// two rows of letters are two octaves, as in the trackers of 1987
const TYPED = Object.fromEntries("KeyZ KeyS KeyX KeyD KeyC KeyV KeyG KeyB KeyH KeyN KeyJ KeyM Digit0 . KeyQ Digit2 KeyW Digit3 KeyE KeyR Digit5 KeyT Digit6 KeyY Digit7 KeyU KeyI".split(" ").map((k, i) => [k, i > 12 ? i - 2 : i]));
delete TYPED.Digit0;

class Band {
  constructor() {
    const w = (this.w = new WebAssembly.Instance(new WebAssembly.Module(sound.binary)).exports);
    w.start(PIECE.band, 0, 0);
    this.names = this.text(...[w.concerts(), w.concerts_at()].reverse()).split("\n");
    this.lines = w.page_lines();
    this.cursor = [0, 0]; // line, step
    this.octave = 4;
    this.follow = true;
    this.step = -1;
    this.show = "players";
    this.build();
  }
  text(at, size) {
    return new TextDecoder().decode(new Uint8Array(this.w.memory.buffer, at, size));
  }
  // whatever is told the one who plays is told the one who keeps the notes
  act(...a) {
    this.w.act(a[0], a[1] || 0, a[2] || 0, a[3] || 0);
    sound.act(a[0], a[1] || 0, a[2] || 0, a[3] || 0);
    this.stale = true;
  }
  // notes, and how they are played now
  state() {
    const at = this.w.page_state(); // may move the memory, so first
    const s = new Float32Array(this.w.memory.buffer, at, 18);
    return { steps: s[1] - s[0], from: s[0], to: s[1], rest: s[2], split: s[3], tempo: s[4], faster: s[5], levels: s.slice(6, 10), parts: s.slice(10, 14), stops: s[14], alone: !!s[15], room: s[16], size: s[17] };
  }
  page() {
    const at = this.w.page_at();
    return new Uint8Array(this.w.memory.buffer, at, this.lines * this.w.page_steps());
  }
  concert(n) {
    this.cursor = [0, 0];
    this.follow = n > 0;
    this.act(DO.score, n);
    this.refresh();
  }
  async bring(file) {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const at = this.w.midi_room(bytes.length);
    new Uint8Array(this.w.memory.buffer, at, bytes.length).set(bytes);
    if (!this.w.midi()) throw new Error("This is no MIDI file, or it has no notes.");
    sound.bring(bytes);
    this.cursor = [0, 0];
    this.follow = true;
    this.refresh();
    $("concert").value = "";
  }
  write(key) {
    const [line, step] = this.cursor;
    this.act(DO.step, line, step, key);
  }
  build() {
    $("concert").innerHTML = this.names.map((n, i) => `<option value="${i + 1}">${n}</option>`).join("") + `<option value="0">An empty page</option><option value="" hidden>Your file</option>`;
    $("players").innerHTML = PLAYERS.map(
      (n, i) => `<div class="player"><label class="fader"><span>${n}</span> <input type="range" min="0" max="100" data-level="${i}"></label>
        <select data-part="${i}" aria-label="What the ${n.toLowerCase()} give of each note"><option value="0">whole notes</option><option value="1">only the beginning</option><option value="2">only what follows</option></select></div>`,
    ).join("");
    $("stops").innerHTML = STOP_NAMES.map((n, i) => `<button type="button" data-stop="${i}" aria-pressed="false">${n}</button>`).join("");
    $("concert").onchange = () => $("concert").value && this.concert(+$("concert").value);
    $("players").addEventListener("input", (e) => {
      const i = e.target.dataset.level ?? e.target.dataset.part;
      this.act(DO.player, +i, document.querySelector(`[data-level="${i}"]`).value / 100, +document.querySelector(`[data-part="${i}"]`).value);
    });
    $("stops").onclick = (e) => {
      const i = e.target.dataset.stop;
      if (i === undefined) return;
      this.act(DO.stops, this.drawn() ^ (1 << i), 0);
      this.refresh();
    };
    $("tutti").onclick = () => (this.act(DO.stops, TUTTI, 0), this.refresh());
    $("small").onclick = () => (this.act(DO.stops, 0b1100, 0), this.refresh());
    $("aloneStops").onchange = () => (this.act(DO.stops, this.drawn(), +$("aloneStops").checked), this.refresh());
    $("tempo").oninput = () => (this.act(DO.tempo, number("tempo")), this.numbers());
    $("hall").oninput = () => (this.act(DO.room, number("hall") / 100), this.numbers());
    $("bring").onclick = () => $("midi").click();
    $("midi").onchange = () => {
      const f = $("midi").files[0];
      $("midi").value = "";
      if (f) this.bring(f).then(() => show("trouble", false), (e) => (($("trouble").textContent = e.message), show("trouble", true)));
    };
    for (const b of document.querySelectorAll("#bandTabs button")) b.onclick = () => this.turn(b.dataset.part);
    const edit = {
      lower: () => this.shift(-1),
      higher: () => this.shift(1),
      goesOn: () => (this.write(1), this.move(0, 1)),
      hush: () => (this.write(0), this.move(0, 1)),
      longer: () => this.stretch(2),
      shorter: () => this.stretch(0.5),
    };
    for (const k in edit) $(k).onclick = () => (edit[k](), (this.stale = true));
    $("bandStrip").oninput = () => {
      const s = this.state();
      this.follow = $("follow").checked = true;
      this.act(DO.place, s.from + Math.round((number("bandStrip") / 1000) * (s.steps - 1)));
    };
    $("follow").onchange = () => (this.follow = $("follow").checked);
    const c = $("tracker");
    c.onpointerdown = (e) => {
      const b = c.getBoundingClientRect(),
        row = Math.floor((e.clientY - b.top - this.head) / this.high) - Math.floor(this.rows / 2);
      const line = Math.floor((e.clientX - b.left - this.left) / this.wide);
      const s = this.state();
      this.cursor = [clamp(line, 0, this.lines - 1), clamp(this.middle + row * this.grain(), 0, s.to - 1)];
      this.follow = false;
      this.refresh();
    };
    c.onwheel = (e) => (e.preventDefault(), (this.follow = false), this.move(0, Math.sign(e.deltaY) * 2));
    c.onkeydown = (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const s = this.state();
      const go = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0], PageUp: [0, (-4 * s.split) / this.grain()], PageDown: [0, (4 * s.split) / this.grain()], Home: [0, -1e4], End: [0, 1e4] }[e.code];
      if (go) this.move(...go);
      else if (e.code === "Backspace" || e.code === "Delete") this.write(0), this.move(0, 1);
      else if (e.code === "Enter") this.write(1), this.move(0, 1);
      else if (e.key === "+" || e.key === "-") this.octave = clamp(this.octave + (e.key === "+" ? 1 : -1), 1, 6);
      else if (e.code in TYPED) this.write(clamp(12 * this.octave + TYPED[e.code] + 12, 24, 96)), this.move(0, 1);
      else return;
      e.preventDefault();
      e.stopPropagation();
      this.follow = false;
      this.refresh();
    };
  }
  // stops as they are drawn now: on the way through a piece only the one who plays knows
  drawn() {
    const s = this.state();
    return s.alone && this.heard !== undefined ? this.heard : s.stops;
  }
  shift(by) {
    const page = this.page(),
      [line, step] = this.cursor,
      at = line * this.w.page_steps();
    let key = page[at + step];
    // a tone that goes on, or a silence, begins with the note before it
    for (let i = step; key < 2 && i >= 0; i--) key = page[at + i];
    this.write(key < 2 ? 60 : clamp(key + (page[at + step] > 1 ? by : 0), 24, 96));
  }
  // finest notes need many steps: then a row is a thirty-second and not every step
  grain() {
    return Math.max(1, Math.floor(this.state().split / 8));
  }
  move(lines, steps) {
    const s = this.state();
    steps *= this.grain();
    this.follow = false;
    this.cursor = [clamp(this.cursor[0] + lines, 0, this.lines - 1), clamp(this.cursor[1] + steps, 0, s.to - 1)];
    this.stale = true;
    $("follow").checked = false;
  }
  stretch(by) {
    const s = this.state();
    this.act(DO.span, s.from, s.from + clamp(Math.round(s.steps * by), 4 * s.split, this.w.page_steps()), s.rest);
    this.move(0, 0);
  }
  turn(part) {
    this.show = part;
    for (const b of document.querySelectorAll("#bandTabs button")) b.setAttribute("aria-pressed", b.dataset.part === part);
    for (const e of document.querySelectorAll("#bandBar [data-of]")) e.hidden = e.dataset.of !== part;
    this.stale = true;
  }
  numbers() {
    const s = this.state();
    $("tempoOut").textContent = `${Math.round(s.tempo)}${s.faster > 1 ? ` to ${Math.round(s.tempo * s.faster)}` : ""}`;
    $("hallOut").textContent = `${s.size.toFixed(1)} s`;
  }
  // put the controls where the sound is
  refresh() {
    const s = this.state();
    for (let i = 0; i < 4; i++) {
      document.querySelector(`[data-level="${i}"]`).value = Math.round(100 * s.levels[i]);
      document.querySelector(`[data-part="${i}"]`).value = s.parts[i];
    }
    $("tempo").value = s.tempo;
    $("hall").value = Math.round(100 * s.room);
    $("aloneStops").checked = s.alone;
    $("follow").checked = this.follow;
    this.numbers();
    this.lamps();
    this.stale = true;
  }
  lamps() {
    const now = this.drawn();
    [...$("stops").children].forEach((b, i) => b.setAttribute("aria-pressed", !!((now >> i) & 1)));
  }
  // once a picture, with the look that is heard now
  tick(L) {
    if (L) {
      if (L[10] !== this.heard) (this.heard = L[10]), this.lamps();
      if (L[9] !== this.step) {
        this.step = L[9];
        this.stale = true;
        const s = this.state();
        if (this.step >= 0 && !$("bandStrip").matches(":active")) $("bandStrip").value = (1000 * (this.step - s.from)) / s.steps;
      }
    }
    if (this.stale && this.show === "tracker") this.draw();
  }
  draw() {
    const c = $("tracker"),
      b = c.getBoundingClientRect(),
      dpr = Math.min(devicePixelRatio || 1, 2);
    if (!b.width) return;
    this.stale = false;
    if (c.width !== Math.round(b.width * dpr)) c.width = Math.round(b.width * dpr);
    if (c.height !== Math.round(b.height * dpr)) c.height = Math.round(b.height * dpr);
    const g = c.getContext("2d"),
      s = this.state(),
      page = this.page(),
      each = this.w.page_steps();
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, b.width, b.height);
    this.high = 17;
    this.head = 20;
    this.left = b.width < 500 ? 34 : 58;
    this.wide = (b.width - this.left) / this.lines;
    this.rows = Math.max(3, Math.floor((b.height - this.head) / this.high) | 1);
    if (this.follow && this.step >= 0) this.middle = this.step;
    else if (!this.follow) this.middle = this.cursor[1];
    this.middle ??= 0;
    const fine = this.grain();
    this.middle -= this.middle % fine;
    g.font = `${b.width < 500 ? 11 : 14}px ui-monospace, Menlo, Consolas, monospace`;
    g.textBaseline = "middle";
    const half = Math.floor(this.rows / 2),
      bar = 4 * s.split;
    g.fillStyle = "#b9b0a2";
    for (let v = 0; v < this.lines; v++) g.fillText(b.width < 500 ? ["Mel", 2, 3, 4, 5, 6, 7, "Bas"][v] : ["Melody", 2, 3, 4, 5, 6, 7, "Bass"][v], this.left + v * this.wide + 4, this.head / 2);
    for (let r = 0; r < this.rows; r++) {
      const i = this.middle + (r - half) * fine,
        y = this.head + r * this.high;
      if (i < 0 || i >= s.to) continue;
      if (i <= this.step && this.step < i + fine) (g.fillStyle = "rgb(233 180 92 / .28)"), g.fillRect(0, y, b.width, this.high);
      else if (i % s.split === 0) (g.fillStyle = i % bar ? "rgb(240 233 220 / .05)" : "rgb(240 233 220 / .12)"), g.fillRect(0, y, b.width, this.high);
      g.fillStyle = i % s.split ? "rgb(185 176 162 / .5)" : "#b9b0a2";
      g.fillText(b.width < 500 ? String(i / fine) : `${Math.floor(i / bar) + 1}.${Math.floor((i % bar) / s.split) + 1}.${(i % s.split) / fine + 1}`, 4, y + this.high / 2);
      for (let v = 0; v < this.lines; v++) {
        // what begins in this row, else what goes on
        let key = page[v * each + i];
        for (let k = 1; key < 2 && k < fine; k++) if (page[v * each + i + k] > 1) key = page[v * each + i + k];
        const
          x = this.left + v * this.wide;
        g.fillStyle = key > 1 ? (i <= this.step && this.step < i + fine ? "#fff" : "#e9b45c") : "rgb(185 176 162 / .35)";
        g.fillText(key > 1 ? KEY_NAMES[key % 12] + (Math.floor(key / 12) - 1) : key ? " |" : "---", x + 4, y + this.high / 2);
        if (!this.follow && v === this.cursor[0] && i <= this.cursor[1] && this.cursor[1] < i + fine) (g.strokeStyle = "#f0e9dc"), g.strokeRect(x + 0.5, y + 0.5, this.wide - 2, this.high - 1);
      }
    }
  }
}
let band = null;
