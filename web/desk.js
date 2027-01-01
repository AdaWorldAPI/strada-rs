// Two bytes, coarse and fine, of a facet in the rows of lance-graph's 512 byte nodes.
const rail = (rows, row, facet, i) => rows[512 * row + 16 * facet + 4 + 2 * i] + 256 * rows[512 * row + 16 * facet + 5 + 2 * i];
// The notes as the monitor draws them, read from the rows: first look, end, pitch,
// whether the bow is set, the earlier note with the same figure or -1, last distance.
function notesOf(rows) {
  const n = rows.length / 512 - 1,
    out = new Float32Array(6 * n);
  for (let i = 0; i < n; i++) {
    const r = i + 1,
      passes = rows.subarray(512 * r + 16 * 31 + 4, 512 * r + 512).filter((b) => b);
    out.set([rail(rows, r, 2, 0), rail(rows, r, 2, 1), rail(rows, r, 3, 0) / 256, rail(rows, r, 1, 4) === r ? 1 : 0, rail(rows, r, 1, 2) - 1, passes.length ? (Math.min(...passes) - 1) / 127 : 0], 6 * i);
  }
  return out;
}
const MOMENTS = 32;

// Two decks and a monitor. On the left a recording, on the right Strada, who plays
// what was lifted from it: the recording becomes register writes, and those are
// played live by chip, wood or bow like any other tune.
class Desk {
  constructor(sound) {
    this.sound = sound;
    this.hop = 0;
    this.look = new Float32Array(75);
    this.fade = 0.5;
    this.feeling = [0, 0, 0, 0, 0]; // soft, hesitant, longing, lingering, rotor
    this.blocks = new Map(); // what Strada sounded like, by 10 ms of the recording
    this.played = []; // [look, Hz meant, speed, force, contact, loudness, Hz heard]
    setInterval(() => this.round(), 400); // also while nobody looks and nothing is drawn
    this.w = new WebAssembly.Instance(new WebAssembly.Module(sound.binary)).exports;
    // What her bow arm knows of the violin: for every tone how little force holds it, up
    // and down, as far as practice has proved it. It belongs to the arm and not to a piece, so it stays for the next one.
    this.hand = new Uint8Array(this.w.hand_len());
  }
  feels(hand) {
    hand.forEach((b, i) => b && (this.hand[i] = b));
  }
  // rows where the instrument can read them
  lay(rows) {
    const w = this.w,
      to = w.keep(rows.length / 512);
    new Uint8Array(w.memory.buffer, to, rows.length).set(rows);
  }
  // ---- from memory: rows that were kept, and no recording at all
  // The notes as she keeps them. Bytes 4.. of facet 27 in row 0 are the recipe; its
  // last four are the seed.
  async open(file) {
    if (file.size % 512 || file.size > 512 * 65536) throw Error("These are not notes of Strada.");
    this.remember(new Uint8Array(await file.arrayBuffer()), file.name.replace(/\.[^.]+$/, ""));
  }
  remember(rows, name) {
    const before = this.kept;
    this.kept = rows;
    let n;
    try {
      n = this.recall();
    } catch (e) {
      this.kept = before;
      throw e;
    }
    this.eject();
    this.kept = rows;
    this.w.hand_read();
    this.feels(new Uint8Array(this.w.memory.buffer, this.w.hand_at(), this.hand.length).slice());
    this.name = name;
    seed = new DataView(rows.buffer, rows.byteOffset).getUint32(16 * 27 + 12, true) || seed;
    this.take(n);
    this.cue(0);
    this.onready?.();
  }
  // what the instrument makes of the kept rows, with this feeling
  recall() {
    const w = this.w;
    this.lay(this.kept);
    const wrong = w.recall(...this.feeling);
    if (wrong) throw Error(new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.complaint(), wrong)));
    const n = w.looks(),
      of = (Kind, at, length) => new Kind(w.memory.buffer, at, length).slice();
    return {
      n,
      lanes: of(Float32Array, w.lanes(), 4 * n),
      sure: new Uint8Array(n).fill(127),
      picture: new Uint8Array(120 * n),
      writes: of(Float64Array, w.registers_at(), w.registers()),
      rows: of(Uint8Array, w.rows_at(), 512 * w.rows()),
    };
  }
  take(data) {
    Object.assign(this, data);
    this.knots = notesOf(this.rows);
    this.harmony = this.standing();
    this.strokes = [];
    for (let i = 0; i < this.n; i++) if (this.lanes[4 * i + 3]) this.strokes.push(i);
    this.plain = this.writes;
    this.figures = this.kept ? [] : this.returning();
    if (this.kept) {
      this.tape = { duration: this.n / 100 + 0.8 };
      this.channels = [[], []];
    }
  }
  // the sections of the piece: first and last look, key, states, and the steps the bass
  // takes above home
  standing() {
    const out = [],
      w = this.w;
    this.lay(this.rows);
    for (let r = 1; r < this.rows.length / 512; r++) {
      const at = w.stands(r),
        [known, home, mode, sure, a, b, c, bass, first] = new Float32Array(w.memory.buffer, at, 9);
      if (!known) continue;
      const span = this.knots.subarray(6 * r - 6, 6 * r - 4);
      let s = out.at(-1);
      if (s?.first !== first) out.push((s = { first, from: span[0], home, mode, sure, near: [a, b, c].filter(Boolean), bass: [] }));
      s.to = span[1];
      if (bass >= 0 && s.bass.at(-1) !== bass) s.bass.push(bass);
    }
    return out;
  }
  feel(...feeling) {
    this.feeling = feeling;
    if (!this.kept) return;
    const at = this.place() / this.tape.duration;
    this.take(this.recall());
    this.cue(at * this.tape.duration);
  }
  // the melody of Starwake, played the way these notes were played
  carry() {
    const w = this.w;
    this.lay(this.kept || this.rows);
    const n = w.carry_over(30);
    if (!n) throw Error("There is nobody to learn from yet.");
    this.remember(new Uint8Array(w.memory.buffer, w.kept_at(), 512 * n).slice(), `Starwake, in the manner of ${this.name}`);
  }
  // ---- the left deck
  async load(file) {
    if (/\.noderows$/i.test(file.name)) return this.open(file);
    this.put(await this.sound.ctx.decodeAudioData(await file.arrayBuffer()), file.name.replace(/\.[^.]+$/, ""));
  }
  put(tape, name) {
    this.eject();
    this.tape = tape;
    this.name = name;
    const left = tape.getChannelData(0),
      right = tape.getChannelData(Math.min(1, tape.numberOfChannels - 1));
    this.channels = [left, right];
    let sum = 0,
      peak = 0.01;
    for (let i = 0; i < left.length; i += 7) {
      sum += left[i] ** 2 + right[i] ** 2;
      peak = Math.max(peak, Math.abs(left[i]), Math.abs(right[i]));
    }
    this.trim = Math.min(0.12 / (Math.sqrt((3.5 * sum) / left.length) + 1e-5), 0.95 / peak, 8);
    this.cue(0);
    this.study();
  }
  eject() {
    this.node?.stop();
    this.partNode?.stop();
    this.student?.terminate();
    this.rest();
    this.learned = this.better = this.figures = this.rows = this.kept = null;
    this.passes = [];
    this.tab?.getTracks().forEach((t) => t.stop());
    this.tabNodes?.forEach((n) => n.disconnect());
    this.sound.stop();
    this.node = this.student = this.tab = this.tabNodes = this.tape = this.lanes = this.writes = this.lesson = this.word = this.part = this.partNode = null;
    this.done = 0;
  }
  // somebody else's tab, heard as it plays; nothing is kept unless she is asked to learn
  async listenIn() {
    const media = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } });
    if (!media.getAudioTracks().length) {
      media.getTracks().forEach((t) => t.stop());
      throw Error("That share has no sound. Choose a tab and tick its sound.");
    }
    this.eject();
    this.tab = media;
    this.name = "Listening to a tab";
    const ctx = this.sound.ctx;
    const code = `registerProcessor("strada-tap", class extends AudioWorkletProcessor {
      constructor() { super(); this.l = new Float32Array(480); this.r = new Float32Array(480); this.n = 0; }
      process([[l, r]]) {
        if (l) for (let i = 0; i < l.length; i++) {
          this.l[this.n] = l[i]; this.r[this.n++] = (r || l)[i];
          if (this.n === 480) { this.port.postMessage([this.l, this.r]); this.n = 0; }
        }
        return true;
      }
    });`;
    if (!this.tapped) {
      const load = (u) => ctx.audioWorklet.addModule(u);
      await load(URL.createObjectURL(new Blob([code], { type: "text/javascript" }))).catch(() => load("data:text/javascript," + encodeURIComponent(code)));
      this.tapped = true;
    }
    const from = ctx.createMediaStreamSource(media),
      tap = new AudioWorkletNode(ctx, "strada-tap", { numberOfOutputs: 0 });
    from.connect(tap);
    this.tabNodes = [from, tap];
    this.fresh();
    this.at = ctx.currentTime;
    tap.port.onmessage = ({ data: [l, r] }) => {
      if (!this.tab) return;
      this.hear(l, r);
      if (!this.lesson) return;
      this.lesson.push([l, r]);
      if (this.lesson.length >= 60000) this.learnTab(); // ten minutes, as for a file
    };
    // whoever ends the share while she is learning has shown her enough
    media.getAudioTracks()[0].addEventListener("ended", () => {
      if (this.tab !== media) return;
      if (this.lesson?.length >= 300) return this.learnTab();
      const word = this.lesson ? "The share ended before there was enough to learn from." : "The share has ended.";
      this.eject();
      this.word = word;
      this.name = "Your own music";
      this.onready?.();
    });
  }
  // Learn from the tab. The first call begins to hold its sound in memory, the second
  // ends the share and puts it on the left deck like a file. It is in this page's memory
  // and nowhere else, until something else is put there or she plays from memory.
  learnTab() {
    if (!this.lesson) return void (this.lesson = []);
    const heard = this.lesson;
    if (heard.length < 300) throw Error("That was too short to learn from. Let it play for a few seconds more.");
    const tape = this.sound.ctx.createBuffer(2, 480 * heard.length, 48000);
    heard.forEach((h, i) => [0, 1].forEach((e) => tape.copyToChannel(h[e], e, 480 * i)));
    this.put(tape, "What she heard in a tab");
    this.onready?.();
  }
  // ---- what the recording plays
  study() {
    const [l, r] = this.channels;
    // ten minutes are as much as fits comfortably into a browser's memory
    const n = Math.min(l.length, 48000 * 600);
    const pcm = new Float32Array(n);
    for (let i = 0; i < n; i++) pcm[i] = 0.5 * (l[i] + r[i]);
    const student = (this.student = new Worker(URL.createObjectURL(new Blob([lifterMain.toString(), "\nlifterMain()"], { type: "text/javascript" }))));
    // Last of all the voice she follows is taken out of the recording, for a fader that
    // moves only that. Four minutes at most: it takes as much memory as the recording.
    const sides = [],
      length = Math.min(l.length, 48000 * 240);
    const divide = (voice) => {
      if (voice) sides.push(voice);
      if (sides.length < 2 && (navigator.deviceMemory || 8) >= 4) {
        const side = [l, r][sides.length].slice(0, length);
        return student.postMessage({ side }, [side.buffer]);
      }
      student.terminate();
      this.student = null;
      if (sides.length < 2) return;
      this.part = this.sound.ctx.createBuffer(2, length, 48000);
      sides.forEach((s, e) => this.part.copyToChannel(s, e));
      if (this.only) this.cue(this.place());
    };
    // hand over the sound around the next notes, until every row is complete
    const attend = (at) => {
      const n = Math.min(MOMENTS, this.rows.length / 512 - at);
      if (n <= 0) {
        return divide();
      }
      const moments = new Float32Array(9600 * n);
      for (let i = 0; i < n; i++) {
        const middle = 240 * (rail(this.rows, at + i, 2, 0) + rail(this.rows, at + i, 2, 1));
        for (let k = 0; k < 4800; k++) {
          moments[9600 * i + 2 * k] = l[middle - 4800 + k] || 0;
          moments[9600 * i + 2 * k + 1] = r[middle - 4800 + k] || 0;
        }
      }
      student.postMessage({ at, moments }, [moments.buffer]);
    };
    student.onmessage = ({ data }) => {
      if (data.done !== undefined) return void (this.done = data.done);
      if (data.voice) return divide(data.voice);
      if (data.at) {
        // practice may have written behind facet 14 already
        for (let i = 0; i < data.rows.length; i += 512) this.rows.set(data.rows.subarray(i, i + 15 * 16), 512 * data.at + i);
        return attend(data.at + data.rows.length / 512);
      }
      this.take(data);
      attend(1);
      this.enter();
      this.onready?.();
    };
    student.onerror = () => ((this.done = -1), (this.student = null));
    student.postMessage({ binary: this.sound.binary, pcm }, [pcm.buffer]);
  }
  // the row of the note that sounds at a look, or of the last one before it
  rowAt(look) {
    let r = 0;
    while (r < this.knots.length / 6 && this.knots[6 * r] <= look) r++;
    return r;
  }
  // the graph as it is kept: the rows as they are, 512 bytes each, with her seed, what
  // practice has proved to her arm, and the title
  known() {
    // with what her arm has felt since
    const w = this.w;
    this.lay(this.kept || this.rows);
    new Uint8Array(w.memory.buffer, w.hand_at(), this.hand.length).set(this.hand);
    w.hand_write();
    const title = new TextEncoder().encode(this.name);
    const at = w.letters(title.length); // may move the memory, so first
    new Uint8Array(w.memory.buffer, at, title.length).set(title);
    w.entitle();
    const r = new Uint8Array(w.memory.buffer, w.kept_at(), (this.kept || this.rows).length).slice();
    new DataView(r.buffer).setUint32(16 * 27 + 12, seed, true);
    return r;
  }
  save() {
    const r = this.known();
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([r], { type: "application/octet-stream" }));
    a.download = `${this.name}.noderows`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
  }
  // stretches in which an earlier figure comes back, the longest first
  returning() {
    const k = this.knots,
      runs = [];
    for (let i = 0, from = -1; i <= k.length; i += 6) {
      const back = i < k.length && k[i + 4] >= 0;
      if (back && from < 0) from = i;
      if (!back && from >= 0) {
        if (i - from >= 24) runs.push([k[from], k[i - 5], i - from]);
        from = -1;
      }
    }
    return runs.sort((a, b) => b[2] - a[2]).slice(0, 4).sort((a, b) => a[0] - b[0]);
  }
  // ---- practice
  practise(from, to) {
    this.rest();
    [from, to] = [Math.max(0, from | 0), Math.min(this.n, to | 0)];
    // begin and end with a note, not inside one
    for (let i = 0; i < this.knots.length; i += 6) {
      const [a, b] = this.knots.subarray(i, i + 2);
      if (a < from && b > from) from = a;
      if (a < to && b > to) to = b;
    }
    this.loop = [from, to];
    this.passes = [];
    this.coach = [this.lecture(from, to, 6, (distance) => this.passes.push(distance), () => (this.coach = null))];
    this.cue(from / 100 - 0.4);
  }
  // The whole piece, stretch after stretch, several at once where there are processors
  // for it. What was practised before stays; the music goes on meanwhile.
  practiseAll() {
    this.rest();
    const cuts = [0];
    for (let i = 0; i < this.knots.length; i += 6) if (this.knots[i] - cuts.at(-1) >= 800) cuts.push(this.knots[i]);
    if (this.n - cuts.at(-1) < 300 && cuts.length > 1) cuts.pop();
    cuts.push(this.n);
    const whole = (this.whole = { of: cuts.length - 1, done: 0, first: 0, best: 0 });
    let next = 0;
    this.coach = [];
    const go = () => {
      if (this.whole !== whole || next >= whole.of) return;
      const [from, to] = [cuts[next], cuts[++next]];
      let [first, best] = [0, 9];
      const one = this.lecture(from, to, 3, (d) => ((first ||= d), (best = Math.min(best, d))), () => {
        this.coach = this.coach?.filter((c) => c !== one);
        whole.first += first;
        whole.best += best;
        if (++whole.done === whole.of) this.coach = null;
        else go();
      });
      this.coach.push(one);
    };
    for (let k = clamp((navigator.hardwareConcurrency || 2) - 2, 1, 4); k--; ) go();
  }
  // somebody who practises one stretch in the background
  lecture(from, to, passes, heard, over) {
    const coach = new Worker(URL.createObjectURL(new Blob([coachMain.toString(), "\ncoachMain()"], { type: "text/javascript" })));
    coach.onmessage = ({ data }) => {
      if (data.over) {
        coach.terminate();
        over();
      } else {
        this.learn(from, to, data);
        this.feels(data.hand);
        heard(data.distance);
      }
      this.onpass?.();
    };
    coach.onerror = () => this.rest();
    coach.postMessage({ binary: this.sound.binary, lanes: this.lanes.slice(4 * from, 4 * to), passes, hand: this.hand });
    return coach;
  }
  rest() {
    this.coach?.forEach((c) => c.terminate());
    this.coach = this.loop = this.whole = null;
  }
  // put the practised stretch into the whole part; it is heard from the next round on
  learn(from, to, { writes, rows }) {
    const cycle = (look) => (0.3 + look / 100) * 985248,
      [a, b] = [cycle(from), cycle(to)],
      old = this.better || this.plain,
      out = [],
      state = new Map();
    let i = 0;
    for (; i < old.length && old[i] < a; i += 3) out.push(old[i], old[i + 1], old[i + 2]), state.set(old[i + 1], old[i + 2]);
    for (let k = 0; k < writes.length; k += 3) {
      const at = writes[k] + (from / 100) * 985248;
      if (at >= a && at < b) out.push(at, writes[k + 1], writes[k + 2]);
    }
    for (; i < old.length && old[i] < b; i += 3) state.set(old[i + 1], old[i + 2]);
    // behind it the chip has to know what it would have known
    for (const [reg, v] of state) out.push(b, reg, v);
    for (; i < old.length; i += 3) out.push(old[i], old[i + 1], old[i + 2]);
    this.better = Float64Array.from(out);
    this.learned = [...(this.learned || []).filter((l) => l.to <= from || l.from >= to), { from, to, knots: notesOf(rows) }];
    // and the notes know it: from facet 17 on a row is about playing and learning
    const mine = new Map();
    for (let r = 1; r < rows.length / 512; r++) mine.set(from + rail(rows, r, 2, 0), r);
    for (let r = 1; r < this.rows.length / 512; r++) {
      const m = mine.get(rail(this.rows, r, 2, 0));
      if (m) this.rows.set(rows.subarray(512 * m + 272, 512 * m + 512), 512 * r + 272);
    }
    this.writes = this.better;
  }
  // ---- the transport
  place() {
    return this.tape ? clamp(this.sound.heard() - this.at, 0, this.tape.duration) : 0;
  }
  fresh() {
    this.into = this.w.tune_in();
    this.blocks.clear();
    this.newest = -1;
    this.played.length = 0;
    this.hop = 0;
    water?.reset();
  }
  cue(second) {
    const ctx = this.sound.ctx;
    this.node?.stop();
    second = clamp(second, 0, Math.max(0, this.tape.duration - 0.5));
    this.fresh();
    const node = (this.node = ctx.createBufferSource());
    if (!this.kept) node.buffer = this.tape;
    this.left ??= ctx.createGain();
    this.leftPan ??= ctx.createStereoPanner();
    node.connect(this.left).connect(this.leftPan).connect(ctx.destination);
    const start = ctx.currentTime + 0.06;
    node.start(start, second);
    // the same sound once more, but only her voice and upside down: it takes away
    this.partNode?.stop();
    this.partNode = null;
    if (this.part && second < this.part.duration) {
      const voice = (this.partNode = ctx.createBufferSource());
      voice.buffer = this.part;
      this.away ??= ctx.createGain();
      voice.connect(this.away).connect(this.leftPan);
      voice.start(start, second);
    }
    this.at = start - second; // when the recording's first sample would have sounded
    this.hop = Math.ceil(second * 100);
    this.enter();
    this.mix();
  }
  // Strada joins in, wherever the recording is. Her stage starts at once and counts
  // from its own zero; the notes are then written so that they fall into place.
  enter() {
    if (!this.writes) return;
    this.sound.start(PIECE.live, seed);
    this.sound.send({ hand: this.hand });
    this.perform();
    const id = this.sound.id;
    this.sound.onfirst = (at, look) => {
      if (id !== this.sound.id) return;
      const zero = at - look[0]; // her zero in the time of the context
      // the lifted tune has 300 ms of silence in front, the recording has none
      const cut = (zero + 0.3 - this.at) * 985248;
      const w = this.writes,
        state = new Map(),
        out = [];
      let i = 0;
      for (; i < w.length && w[i] < cut + 0.1 * 985248; i += 3) state.set(w[i + 1], w[i + 2]);
      // what the chip would know by now, with the gate closed
      for (const [reg, v] of state) out.push(0, reg, reg === 4 ? v & 0xfe : v);
      for (; i < w.length; i += 3) out.push(w[i] - cut, w[i + 1], w[i + 2]);
      this.sound.tell(out);
    };
  }
  perform() {
    const who = value("deck") || "bow";
    this.sound.act(DO.levels, ...{ chip: [1, 0, 0], wood: [0, 1, 0], bow: [0, 0, 1] }[who]);
    this.sound.act(DO.front, 1, 0, 0);
    this.sound.act(DO.room, 0.4, 0, 0);
  }
  mix() {
    const t = this.sound.ctx.currentTime;
    const u = (this.fade * Math.PI) / 2,
      only = this.only && this.part && !this.kept && !this.split;
    const [a, b] = this.kept ? [0, 1] : this.split || only ? [only ? 0.8 : 1, only ? Math.sin(u) : 1] : [Math.cos(u), Math.sin(u)];
    const gone = only ? a * (1 - Math.cos(u)) : 0;
    this.left?.gain.setTargetAtTime(a * (this.trim || 1), t, 0.02);
    this.away?.gain.setTargetAtTime(-gone * (this.trim || 1), t, 0.02);
    this.sound.out.gain.setTargetAtTime(b * 1.5, t, 0.02);
    this.leftPan?.pan.setTargetAtTime(this.split ? -1 : 0, t, 0.02);
    this.sound.pan.pan.setTargetAtTime(this.split && !this.kept ? 1 : 0, t, 0.02);
    this.share = [a * (this.trim || 1), b * 1.5, gone * (this.trim || 1)];
  }
  leave() {
    this.eject();
    const t = this.sound.ctx.currentTime;
    this.sound.out.gain.setTargetAtTime(1, t, 0.02);
    this.sound.pan.pan.setTargetAtTime(0, t, 0.02);
  }
  // her sound comes back with every look
  receive(at, look, left, right) {
    const k = Math.round((at - this.at) * 100);
    this.blocks.set(k, [left, right]);
    this.newest = k;
    if (this.blocks.size > 300) this.blocks.delete(this.blocks.keys().next().value);
    this.played.push([k, look[16], look[17], look[18], look[19], look[21], look.at(-3)]);
    if (this.played.length > 1500) this.played.splice(0, 500);
  }
  // ---- the water: both decks as they are mixed
  hear(left, right) {
    const pcm = new Float32Array(this.w.memory.buffer, this.into, 960);
    for (let i = 0; i < 480; i++) {
      pcm[2 * i] = left[i];
      pcm[2 * i + 1] = right[i];
    }
    this.look.set(new Float32Array(this.w.memory.buffer, this.w.overhear(), 75));
    water?.overhear(this.at + this.hop * 0.01, this.look);
    attend(left, right);
    this.hop++;
  }
  // at the end of the stretch, or of the whole, it begins again: with what she has
  // learned in the meantime
  round() {
    if (!this.tape || this.sound.ctx.state !== "running") return;
    const all = this.tape.duration - 0.05;
    if (this.place() >= (this.loop ? Math.min(this.loop[1] / 100 + 0.6, all) : all)) this.cue(this.loop ? this.loop[0] / 100 - 0.4 : 0);
  }
  flow() {
    if (!this.tape) return;
    this.round();
    const [l, r] = this.channels,
      [a, b, gone] = this.share,
      away = gone ? [0, 1].map((e) => this.part.getChannelData(e)) : null,
      left = new Float32Array(480),
      right = new Float32Array(480);
    for (let n = 0; n < 80 && this.at + this.hop * 0.01 < this.sound.ctx.currentTime - 0.005; n++) {
      const o = this.hop * 480,
        hers = this.blocks.get(this.hop);
      // her sound arrives late, on a slow machine very late; wait for it, but not for ever
      if (!hers && this.writes && !(this.newest > this.hop) && this.at + this.hop * 0.01 > this.sound.ctx.currentTime - 0.8) return;
      if (o + 480 > this.tape.duration * 48000) return;
      for (let i = 0; i < 480; i++) {
        const x = hers ? b * hers[0][i] : 0,
          y = hers ? b * hers[1][i] : 0,
          [p, q] = this.kept ? [0, 0] : [l[o + i], r[o + i]];
        if (this.split && !this.kept) {
          left[i] = 0.5 * a * (p + q);
          right[i] = 0.5 * (x + y);
        } else {
          left[i] = a * p + x - (away ? gone * (away[0][o + i] || 0) : 0);
          right[i] = a * q + y - (away ? gone * (away[1][o + i] || 0) : 0);
        }
      }
      this.hear(left, right);
    }
  }
}

// One note as lance-graph has it: thirty facets, twelve bytes each.
class Facets {
  constructor(canvas, w) {
    this.c = canvas;
    const [at, size] = [w.names_at(), w.names()]; // may move the memory, so first
    this.names = new TextDecoder().decode(new Uint8Array(w.memory.buffer, at, size)).split("\n");
  }
  draw(rows, row) {
    const c = this.c,
      dpr = Math.min(devicePixelRatio || 1, 2),
      narrow = c.clientWidth < 560,
      columns = narrow ? 2 : 3,
      each = Math.ceil(30 / columns),
      step = (narrow ? 15 : 17) * dpr;
    c.style.height = `${(each * step) / dpr}px`;
    const W = (c.width = c.clientWidth * dpr);
    c.height = each * step;
    const g = c.getContext("2d"),
      wide = W / columns,
      label = (narrow ? 92 : 104) * dpr,
      cell = (wide - label - (narrow ? 8 : 14) * dpr) / 12;
    g.font = `${(narrow ? 11 : 12) * dpr}px "Avenir Next", "Segoe UI", sans-serif`;
    g.textBaseline = "middle";
    for (let f = 2; f < 32; f++) {
      const i = f - 2,
        x = Math.floor(i / each) * wide,
        y = (i % each) * step,
        o = 512 * row + 16 * f,
        there = rows[o] | rows[o + 1];
      g.fillStyle = there ? "#f0e9dc" : "rgb(240 233 220 / .35)";
      g.fillText(this.names[f], x, y + step / 2);
      for (let k = 0; k < 12; k++) {
        const v = rows[o + 4 + k] / 255;
        // the recording's facets cool, hers warm
        g.fillStyle = there ? (f < 17 ? `hsl(190 70% ${8 + 62 * v}%)` : `hsl(41 85% ${8 + 58 * v}%)`) : "rgb(240 233 220 / .05)";
        g.fillRect(x + label + k * cell, y + 2 * dpr, cell - dpr, step - 4 * dpr);
      }
    }
  }
}

const NOTES = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
const note = (hz) => {
  const m = 69 + 12 * Math.log2(hz / 440),
    n = Math.round(m);
  return { name: NOTES[((n % 12) + 12) % 12] + (Math.floor(n / 12) - 1), cents: Math.round(100 * (m - n)), midi: n };
};
// where a hand in the lowest possible position would stop it
const STRINGS = [["E", 76], ["A", 69], ["D", 62], ["G", 55]];
function finger(midi) {
  const [string, open] = STRINGS.find((s) => midi >= s[1]) || STRINGS[3];
  const up = Math.max(0, midi - open);
  if (!up) return `${string} string, open`;
  // whole steps of the hand along the string; the first position reaches seven semitones
  const position = up <= 7 ? 1 : 1 + Math.ceil((up - 7) / 1.75);
  return `${string} string, ${["1st", "2nd", "3rd"][position - 1] || position + "th"} position`;
}

// The monitor: three seconds back, three ahead. Above, the spectrum with the line that
// was followed; in gold, what her string does. Below, the strokes.
class Monitor {
  constructor(canvas) {
    this.c = canvas;
    this.g = canvas.getContext("2d");
    this.small = Object.assign(document.createElement("canvas"), { width: 600, height: 120 });
    this.image = this.small.getContext("2d").createImageData(600, 120);
  }
  draw(desk) {
    const { c, g, image } = this,
      dpr = Math.min(devicePixelRatio || 1, 2);
    const W = (c.width = c.clientWidth * dpr),
      H = (c.height = c.clientHeight * dpr);
    g.fillStyle = "#070a12";
    g.fillRect(0, 0, W, H);
    g.font = `${13 * dpr}px "Avenir Next", "Segoe UI", sans-serif`;
    if (!desk.lanes) {
      g.fillStyle = "#b9b0a2";
      const text = desk.word ? desk.word : desk.lesson ? `She has heard ${Math.floor(desk.lesson.length / 100)} s of it` : desk.tab ? "A tab can be seen in the water. Let her learn from it, or load a file." : desk.done < 0 ? "This recording could not be followed." : `Finding the violin: ${Math.round(100 * (desk.done || 0))} %`;
      g.fillText(text, 14 * dpr, H / 2);
      return;
    }
    const now = desk.place() * 100,
      first = Math.round(now) - 300,
      high = H * 0.66;
    const px = image.data;
    for (let x = 0; x < 600; x++) {
      const t = first + x,
        ok = t >= 0 && t < desk.n;
      for (let y = 0; y < 120; y++) {
        const v = ok ? desk.picture[120 * t + 119 - y] / 255 : 0,
          o = 4 * (600 * y + x);
        px[o] = 7 + 190 * v * v;
        px[o + 1] = 10 + 120 * v * v + 30 * v;
        px[o + 2] = 18 + 110 * v;
        px[o + 3] = 255;
      }
    }
    this.small.getContext("2d").putImageData(image, 0, 0);
    g.drawImage(this.small, 0, 0, W, high);
    const X = (t) => ((t - first) / 600) * W,
      Y = (hz) => high * (1 - (Math.log2(hz / 190) * 24) / 120);
    const line = (colour, width, points) => {
      g.strokeStyle = colour;
      g.lineWidth = width * dpr;
      g.beginPath();
      let before = null;
      for (const [t, hz] of points) {
        if (!(hz > 0)) {
          before = null;
          continue;
        }
        const leap = before && (t - before[0] > 3 || Math.abs(Math.log2(hz / before[1])) > 0.05);
        g[before && !leap ? "lineTo" : "moveTo"](X(t), Y(hz));
        before = [t, hz];
      }
      g.stroke();
    };
    const lanes = desk.lanes,
      seen = [];
    for (let t = Math.max(0, first); t < Math.min(desk.n, first + 600); t++) seen.push([t, lanes[4 * t]]);
    // what was heard, faint where it was uncertain
    line("rgb(143 227 242 / .35)", 2, seen);
    line("#8fe3f2", 2, seen.map(([t, hz]) => [t, desk.sure[t] > 50 ? hz : 0]));
    // what her hand means, thin; what her ear finds in her own sound, strong
    const hers = desk.played.filter((p) => p[0] >= first && p[0] <= now && p[5] > 0.002);
    line("rgb(255 198 92 / .5)", 1, hers.map((p) => [p[0], p[1]]));
    line("#ffc65c", 2.5, hers.map((p) => [p[0], p[6]]));
    // the graph: notes in order, and arcs to where the same figure was before
    const near = (off) => `hsl(${Math.round(44 - 40 * clamp(off * 1.6 - 0.2, 0, 1))} 95% 66%)`;
    for (let i = 0; i < desk.knots.length; i += 6) {
      const [a, b, midi, set, same] = desk.knots.subarray(i, i + 5);
      if (b < first || a > first + 600) continue;
      const x = X((a + b) / 2),
        y = Y(440 * 2 ** ((midi - 69) / 12));
      if (same >= 0) {
        const j = 6 * same,
          x0 = X((desk.knots[j] + desk.knots[j + 1]) / 2),
          y0 = Y(440 * 2 ** ((desk.knots[j + 2] - 69) / 12));
        g.strokeStyle = "rgb(240 233 220 / .20)";
        g.lineWidth = dpr;
        g.beginPath();
        g.moveTo(x, y);
        g.quadraticCurveTo((x + x0) / 2, Math.min(y, y0) - 46 * dpr, x0, y0);
        g.stroke();
      }
      g.beginPath();
      g.arc(x, y, (set ? 4.5 : 3) * dpr, 0, 7);
      g.fillStyle = "#f0e9dc";
      g.fill();
    }
    for (const learned of desk.learned || []) {
      if (learned.to <= first || learned.from >= first + 600) continue;
      g.fillStyle = "rgb(255 198 92 / .09)";
      g.fillRect(X(learned.from), 0, X(learned.to) - X(learned.from), high);
      for (let i = 0; i < learned.knots.length; i += 6) {
        const [a, b, midi, , , off] = learned.knots.subarray(i, i + 6);
        g.beginPath();
        g.arc(X(learned.from + (a + b) / 2), Y(440 * 2 ** ((midi - 69) / 12)), 6.5 * dpr, 0, 7);
        g.fillStyle = near(off);
        g.fill();
      }
    }
    // the bow: the line is the speed of her hand, down-bows above the middle and up-bows
    // below, through rest at every turn. Behind it how loud the recording is, with a
    // tick where a stroke begins. Which way the violinist went cannot be heard.
    const rest = (high + H) / 2,
      tall = (H - high) * 0.46,
      from = Math.max(0, first),
      to = Math.min(desk.n, first + 600),
      loud = [];
    let y = 0;
    for (let t = from; t < to; t++) loud.push((y += 0.4 * ((lanes[4 * t] > 0 ? clamp(1 + lanes[4 * t + 1] / 26, 0.04, 1) : 0) - y)));
    g.fillStyle = "rgb(143 227 242 / .26)";
    g.beginPath();
    g.moveTo(X(from), rest);
    for (let i = 0; i < loud.length; i++) g.lineTo(X(from + i), rest - tall * loud[i]);
    for (let i = loud.length; i--; ) g.lineTo(X(from + i), rest + tall * loud[i]);
    g.fill();
    g.fillStyle = "rgb(240 233 220 / .22)";
    g.fillRect(0, high, W, dpr);
    g.fillRect(0, rest, W, dpr);
    g.fillStyle = "#f0e9dc";
    for (const s of desk.strokes) if (s >= from && s < to) g.fillRect(X(s), high, 1.5 * dpr, 7 * dpr);
    const moves = desk.played.filter((p) => p[0] >= first && p[0] <= now);
    g.strokeStyle = "#ffc65c";
    g.lineWidth = 2.5 * dpr;
    g.beginPath();
    moves.forEach((p, i) => g[i && p[0] - moves[i - 1][0] < 6 ? "lineTo" : "moveTo"](X(p[0]), rest - tall * clamp(p[2] / 2, -1, 1)));
    g.stroke();
    g.fillStyle = "#f0e9dc";
    g.fillRect(W / 2 - dpr / 2, 0, dpr, H);
  }
}
