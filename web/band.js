// The band: concerts, a mixer, organ stops and a tracker.
//
// A second instance of the instrument, which makes no sound, keeps the notes for the eye.
// It is told the same numbered actions as the one that plays, so both hold the same page.

// what a guitarist can do for a note, in the order of `guitar::Way::ALL`
const WAYS = [
  ["As the piece wants", "every note has its own way"],
  ["Pick", "struck with a pick"],
  ["Hammer-on", "a fingertip comes down on the fret, no pick"],
  ["Slide", "along the string, fret by fret"],
  ["Bend", "pushed aside until it is a whole tone higher"],
  ["Palm mute", "the edge of the hand lies on the bridge"],
  ["Pinch", "the thumb brushes the string behind the pick: it squeals"],
  ["Harmonic", "a finger rests on a node"],
  ["Dive", "the bar lets the strings down"],
  ["Tremolo", "to and fro as fast as the pick can"],
  ["Scrape", "the pick's edge along the winding"],
  ["Feedback", "close to the loudspeaker, until a higher tone takes over"],
  ["Swell", "the volume knob opened after the pick"],
];
const PLAYERS = ["Strings", "Flute", "Piano", "Organ", "Harp", "Electric guitars", "Choir"];
const STOP_NAMES = ["10⅔′ for a 32′", "16′", "8′", "4′", "2⅔′", "2′", "1⅗′", "Mixture", "Trumpet 8′", "Bombarde 32′", "Trombone 16′", "Clarion 4′", "Celeste", "Gallery organ", "Hummingbird 1′"];
// everything but the celeste, which is for quiet places
const TUTTI = (1 << 14) - 1 - (1 << 12);
const KEY_NAMES = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
// two rows of letters are two octaves, as in the trackers of 1987
const TYPED = Object.fromEntries("KeyZ KeyS KeyX KeyD KeyC KeyV KeyG KeyB KeyH KeyN KeyJ KeyM Digit0 . KeyQ Digit2 KeyW Digit3 KeyE KeyR Digit5 KeyT Digit6 KeyY Digit7 KeyU KeyI".split(" ").map((k, i) => [k, i > 12 ? i - 2 : i]));
delete TYPED.Digit0;

class Band {
  constructor() {
    this.ball = [0.3, 0];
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
    // other notes have other reasons, once the hand rests
    if (a[0] === DO.step) {
      clearTimeout(this.rethink);
      this.rethink = setTimeout(() => (this.act(DO.understand, +$("understand").checked), (this.reasons = null)), 800);
    }
  }
  // notes, and how they are played now
  state() {
    const at = this.w.page_state(); // may move the memory, so first
    const s = new Float32Array(this.w.memory.buffer, at, 11 + 2 * PLAYERS.length);
    const n = PLAYERS.length,
      t = 6 + 2 * n;
    return { steps: s[1] - s[0], from: s[0], to: s[1], rest: s[2], split: s[3], tempo: s[4], faster: s[5], levels: s.slice(6, 6 + n), parts: s.slice(6 + n, t), stops: s[t], alone: !!s[t + 1], room: s[t + 2], size: s[t + 3], understands: !!s[t + 4] };
  }
  page() {
    const at = this.w.page_at();
    return new Uint8Array(this.w.memory.buffer, at, this.lines * this.w.page_steps());
  }
  concert(n) {
    this.cursor = [0, 0];
    this.follow = n > 0;
    this.reasons = null;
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
    this.reasons = null;
    this.refresh();
    $("concert").value = "";
  }
  // a piece nobody wrote; the same number and mood are the same piece
  impromptu(song = 1 + Math.floor(Math.random() * 1e6)) {
    this.song = song;
    this.act(DO.impromptu, song, number("glad") / 100, number("awake") / 100);
    this.cursor = [0, 0];
    this.follow = true;
    this.reasons = null;
    this.refresh();
    $("concert").value = "-1";
  }
  // a solo nobody wrote; the same number and daring are the same solo
  solo(song = 1 + Math.floor(Math.random() * 1e6)) {
    this.song = song;
    this.act(DO.solo, song, number("daring") / 100);
    this.cursor = [0, 0];
    this.follow = true;
    this.reasons = null;
    this.refresh();
    $("concert").value = "-2";
  }
  write(key) {
    const [line, step] = this.cursor;
    this.act(DO.step, line, step, key);
  }
  build() {
    $("concert").innerHTML = this.names.map((n, i) => `<option value="${i + 1}">${n}</option>`).join("") + `<option value="-1">The choir makes something up</option><option value="-2">The guitars make up a solo</option><option value="0">An empty page</option><option value="" hidden>Your file</option>`;
    $("players").innerHTML = PLAYERS.map(
      (n, i) => `<div class="player"><label class="fader"><span>${n}</span> <input type="range" min="0" max="100" data-level="${i}"></label>
        <select data-part="${i}" aria-label="What the ${n.toLowerCase()} give of each note"><option value="0">whole notes</option><option value="1">only the beginning</option><option value="2">only what follows</option></select></div>`,
    ).join("");
    $("stops").innerHTML = STOP_NAMES.map((n, i) => `<button type="button" data-stop="${i}" aria-pressed="false">${n}</button>`).join("");
    $("concert").onchange = () => $("concert").value && (+$("concert").value === -2 ? this.solo() : +$("concert").value < 0 ? this.impromptu() : this.concert(+$("concert").value));
    $("newSong").onclick = () => this.impromptu();
    $("solo").onclick = () => this.solo();
    $("daring").onchange = () => $("concert").value === "-2" && this.solo(this.song);
    $("ways").innerHTML = WAYS.map(([name], i) => `<button type="button" data-way="${i - 1}" aria-pressed="${i === 0}">${name}</button>`).join("");
    $("waySay").textContent = WAYS[0][1];
    $("ways").onclick = (e) => {
      const way = e.target.dataset.way;
      if (way === undefined) return;
      this.act(DO.way, +way);
      for (const b of $("ways").children) b.setAttribute("aria-pressed", b === e.target);
      $("waySay").textContent = WAYS[+way + 1][1];
    };
    for (const id of ["glad", "awake"]) $(id).onchange = () => $("concert").value === "-1" && this.impromptu(this.song);
    $("players").addEventListener("input", (e) => {
      const i = e.target.dataset.level ?? e.target.dataset.part;
      this.act(DO.player, +i, document.querySelector(`[data-level="${i}"]`).value / 100, +document.querySelector(`[data-part="${i}"]`).value);
    });
    // drag the choir's mouth: down opens it, left is round, right is wide
    const lips = $("lips");
    const lead = (e) => {
      const b = lips.getBoundingClientRect(),
        x = clamp((e.clientX - b.left) / b.width, 0, 1) * 2 - 1;
      this.leads = true;
      this.act(DO.mouth, clamp((e.clientY - b.top) / b.height, 0, 1), Math.max(0, -x), Math.max(0, x));
      e.preventDefault();
    };
    lips.onpointerdown = (e) => (lips.setPointerCapture(e.pointerId), lead(e));
    lips.onpointermove = (e) => lips.hasPointerCapture(e.pointerId) && lead(e);
    $("lipsFree").onclick = () => ((this.leads = false), this.act(DO.mouth, -1));
    // turn the ball: up is against the board, down along it, sideways one direction lags
    const ball = $("ball");
    const turn = (dx, dy) => {
      this.ball = [clamp(this.ball[0] - dy, -1, 1), (this.ball[1] + dx + 1) % 1];
      this.act(DO.plane, ...this.ball);
    };
    let from = [0, 0];
    ball.onpointerdown = (e) => (ball.setPointerCapture(e.pointerId), (from = [e.clientX, e.clientY]), e.preventDefault());
    ball.onpointermove = (e) => {
      if (!ball.hasPointerCapture(e.pointerId)) return;
      turn((e.clientX - from[0]) / 300, (e.clientY - from[1]) / 60);
      from = [e.clientX, e.clientY];
    };
    ball.onkeydown = (e) => {
      const d = { ArrowUp: [0, -0.1], ArrowDown: [0, 0.1], ArrowLeft: [-0.05, 0], ArrowRight: [0.05, 0] }[e.key];
      if (d) turn(...d), e.preventDefault();
    };
    $("decide").onclick = () => this.act(DO.decide);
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
    $("understand").onchange = () => this.act(DO.understand, +$("understand").checked);
    $("ribbon").onpointerdown = (e) => {
      const b = $("ribbon").getBoundingClientRect();
      $("bandStrip").value = (1000 * (e.clientX - b.left)) / b.width;
      $("bandStrip").oninput();
    };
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
    for (let i = 0; i < PLAYERS.length; i++) {
      document.querySelector(`[data-level="${i}"]`).value = Math.round(100 * s.levels[i]);
      document.querySelector(`[data-part="${i}"]`).value = s.parts[i];
    }
    $("tempo").value = s.tempo;
    $("hall").value = Math.round(100 * s.room);
    $("aloneStops").checked = s.alone;
    $("understand").checked = s.understands;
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
    const sings = this.state().levels[PLAYERS.indexOf("Choir")] > 0;
    show("lead", sings);
    if (sings && this.show === "players") this.lips();
    const swings = ["Harp", "Electric guitars"].some((w) => this.state().levels[PLAYERS.indexOf(w)] > 0);
    show("swing", swings);
    show("hands", this.state().levels[PLAYERS.indexOf("Electric guitars")] > 0);
    if (swings && this.show === "players") this.swing();
    if (this.stale && this.show === "tracker") this.draw();
    if (this.stale && this.show === "why") this.explain();
  }
  // the ball with how strings are plucked (ring) and where the one plucked last is by now (dot)
  swing() {
    const c = $("ball"),
      b = c.getBoundingClientRect(),
      g = c.getContext("2d"),
      dpr = Math.min(devicePixelRatio || 1, 2);
    if (!b.width) return;
    const [height, turn] = sound.looks.at(-1)?.look.slice(-2) || [0, 0],
      r = b.width * 0.42;
    (c.width = b.width * dpr), (c.height = b.height * dpr), g.scale(dpr, dpr);
    g.translate(b.width / 2, b.height / 2);
    const ring = (w, h, y = 0) => (g.beginPath(), g.ellipse(0, y, w, h, 0, 0, 7), g.stroke());
    g.strokeStyle = "#8886";
    ring(r, r);
    for (const h of [-0.6, 0, 0.6]) ring(r * Math.sqrt(1 - h * h), r * 0.18 * Math.sqrt(1 - h * h), -r * h);
    // seen from a little above; what lies behind is fainter
    const at = (h, t) => {
      const w = Math.sqrt(Math.max(0, 1 - h * h)),
        a = 2 * Math.PI * t;
      g.globalAlpha = Math.cos(a) >= 0 || w < 0.05 ? 1 : 0.35;
      return [r * w * Math.sin(a), -r * h + r * 0.18 * w * Math.cos(a)];
    };
    g.beginPath(), g.arc(...at(...this.ball), 8, 0, 7), (g.strokeStyle = "#f0b65a"), (g.lineWidth = 2), g.stroke();
    g.beginPath(), g.arc(...at(height, turn), 5, 0, 7), (g.fillStyle = "#fff"), g.fill();
    g.globalAlpha = 1;
    const h = this.ball[0];
    $("ballSay").textContent = h > 0.7 ? "Against the board: loud, soon gone" : h < -0.7 ? "Along the board: soft, lasting" : "Both ways: full, then lingering";
  }
  // the mouth the choir makes, from what the page is heard to play
  lips() {
    const c = $("lips"),
      b = c.getBoundingClientRect(),
      g = c.getContext("2d"),
      dpr = Math.min(devicePixelRatio || 1, 2);
    if (!b.width) return;
    const m = sound.looks.at(-1)?.look.slice(-5, -2) || [0, 0, 0];
    (c.width = b.width * dpr), (c.height = b.height * dpr), g.scale(dpr, dpr);
    const [jaw, pursed, wide] = m,
      w = b.width * (0.24 - 0.13 * pursed * (1 - 0.4 * jaw) + 0.13 * wide),
      h = b.height * (0.03 + 0.26 * jaw + 0.05 * pursed);
    g.translate(b.width / 2, b.height / 2);
    const oval = (w, h, tone) => (g.beginPath(), g.ellipse(0, 0, w, h, 0, 0, 7), (g.fillStyle = tone), g.fill());
    oval(w + 9, h + 8 + 4 * pursed, "#b4545a");
    oval(w, h, "#1b0d10");
    if (jaw > 0.25) (g.save(), g.beginPath(), g.ellipse(0, 0, w, h, 0, 0, 7), g.clip(), (g.fillStyle = "#c9727a"), g.beginPath(), g.ellipse(0, h * 1.05, w * 0.7, h * 0.6, 0, 0, 7), g.fill(), g.restore());
    $("lipsSay").textContent = jaw > 0.62 ? "ah" : pursed > 0.55 ? (jaw > 0.3 ? "oh" : "oo") : wide > 0.5 ? (jaw > 0.3 ? "eh" : "ee") : "uh";
    show("lipsFree", !!this.leads);
  }
  // what there is to say about the piece, thought through once
  think() {
    const size = this.w.reasons(),
      r = { beats: [], moments: [] };
    for (const line of this.text(this.w.reasons_at(), size).split("\n")) {
      const [what, ...f] = line.split("\t");
      if (what === "tally") r.tally = f.map(Number);
      if (what === "beat") r.beats.push({ now: f[0], tension: +f[1], key: +f[2], others: f[3], goal: f[4], left: +f[5] });
      if (what === "moment") r.moments.push({ from: +f[0], to: +f[1], name: f[2], why: f[3], state: f[4] });
    }
    return r;
  }
  explain() {
    const c = $("ribbon"),
      b = c.getBoundingClientRect();
    if (!b.width) return;
    this.stale = false;
    const r = (this.reasons ??= this.think()),
      s = this.state(),
      n = r.beats.length,
      step = this.step < 0 ? -1 : this.step;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    if (c.width !== Math.round(b.width * dpr)) c.width = Math.round(b.width * dpr);
    if (c.height !== Math.round(b.height * dpr)) c.height = Math.round(b.height * dpr);
    const g = c.getContext("2d"),
      x = (beat) => (beat / n) * b.width,
      foot = b.height - 10;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, b.width, b.height);
    r.beats.forEach((v, i) => {
      // keys a fifth apart are neighbours in colour; minor is darker
      const minor = v.key > 11,
        fifths = (((minor ? v.key - 9 : v.key) * 7) % 12) * 30;
      g.fillStyle = `hsl(${fifths} 45% ${minor ? 34 : 52}%)`;
      g.fillRect(x(i), foot, b.width / n + 0.6, 10);
    });
    g.beginPath();
    g.moveTo(0, foot);
    r.beats.forEach((v, i) => g.lineTo(x(i + 0.5), foot - 4 - v.tension * (foot - 22)));
    g.lineTo(b.width, foot);
    g.fillStyle = "rgb(233 180 92 / .22)";
    g.fill();
    for (const m of r.moments) {
      const tone = MOMENT[m.name];
      if (!tone) continue;
      g.fillStyle = tone;
      g.fillRect(x(m.from / s.split), 2, Math.max(2, x((m.to - m.from) / s.split)), 9);
    }
    if (step >= 0) (g.fillStyle = "#fff"), g.fillRect(x(step / s.split) - 1, 0, 2, b.height);
    const beat = Math.max(0, Math.floor(step / s.split)),
      now = r.beats[beat];
    // the last word about what follows stays until the next
    const others = r.beats.slice(Math.max(0, beat - 3), beat + 1).findLast((v) => v.others)?.others;
    $("nowIs").textContent = now ? now.now : "";
    $("others").textContent = others ? `Who does not know the piece expects: ${others}.` : "";
    $("way").textContent = now?.goal ? `She is on the way to: ${now.goal}, ${now.left} ${now.left === 1 ? "beat" : "beats"} from here.` : "";
    const live = r.moments.filter((m) => m.from <= step && step < m.to + 2 * s.split && m.name !== "Expectation").slice(-3);
    const next = r.moments.find((m) => m.from > step && m.name !== "Expectation");
    const say = (m, when) => `<li><b style="color:${MOMENT[m.name] || "inherit"}">${m.name}</b> ${when}${m.why}<i>${m.state}</i></li>`;
    const html = live.map((m) => say(m, "")).join("") + (next ? say(next, `in ${Math.max(1, Math.round((next.from - step) / s.split))} beats: `) : "");
    if (html !== this.told) $("moments").innerHTML = this.told = html;
    const [asked, came, chance] = r.tally || [];
    $("tally").textContent = asked ? `${asked} dominants in this piece, ${came} % got what they wanted. After other chords the same wish would come true ${chance} % of the time.` : "";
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
const MOMENT = { Suspension: "#b98bd9", Resolution: "#8fc79a", Deception: "#e0705f", Release: "#58c9b9", Ascent: "#f2c14e", Departure: "#7f9fe0", Reunion: "#f0e9dc", Union: "#ff9f43", Freedom: "#7fd6ff", "Standing ground": "#a58a6a", Answer: "#8d93a3" };
let band = null;
