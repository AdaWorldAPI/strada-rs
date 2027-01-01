// Two decks and a monitor. On the left a recording, on the right Strada, who plays
// what was lifted from it: the recording becomes register writes, and those are
// played live by chip, wood or bow like any other tune.
class Desk {
  constructor(sound) {
    this.sound = sound;
    this.hop = 0;
    this.look = new Float32Array(75);
    this.fade = 0.5;
    this.blocks = new Map(); // what Strada sounded like, by 10 ms of the recording
    this.played = []; // what her string did: [look, Hz, speed, force, contact]
    this.w = new WebAssembly.Instance(new WebAssembly.Module(sound.binary)).exports;
  }
  // ---- the left deck
  async load(file) {
    const tape = await this.sound.ctx.decodeAudioData(await file.arrayBuffer());
    this.eject();
    this.tape = tape;
    this.name = file.name.replace(/\.[^.]+$/, "");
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
    this.student?.terminate();
    this.tab?.getTracks().forEach((t) => t.stop());
    this.tabNodes?.forEach((n) => n.disconnect());
    this.sound.stop();
    this.node = this.student = this.tab = this.tabNodes = this.tape = this.lanes = this.writes = null;
    this.done = 0;
  }
  // somebody else's tab, heard as it plays; nothing is kept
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
    tap.port.onmessage = ({ data: [l, r] }) => this.tab && this.hear(l, r);
  }
  // ---- what the recording plays
  study() {
    const [l, r] = this.channels;
    // ten minutes are as much as fits comfortably into a browser's memory
    const n = Math.min(l.length, 48000 * 600);
    const pcm = new Float32Array(n);
    for (let i = 0; i < n; i++) pcm[i] = 0.5 * (l[i] + r[i]);
    const student = (this.student = new Worker(URL.createObjectURL(new Blob([lifterMain.toString(), "\nlifterMain()"], { type: "text/javascript" }))));
    student.onmessage = ({ data }) => {
      if (data.done !== undefined) return void (this.done = data.done);
      student.terminate();
      this.student = null;
      Object.assign(this, data);
      this.strokes = [];
      for (let i = 0; i < this.n; i++) if (this.lanes[4 * i + 3]) this.strokes.push(i);
      this.enter();
      this.onready?.();
    };
    student.onerror = () => ((this.done = -1), (this.student = null));
    student.postMessage({ binary: this.sound.binary, pcm }, [pcm.buffer]);
  }
  // ---- the transport
  place() {
    return this.tape ? clamp(this.sound.heard() - this.at, 0, this.tape.duration) : 0;
  }
  fresh() {
    this.into = this.w.tune_in();
    this.blocks.clear();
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
    node.buffer = this.tape;
    this.left ??= ctx.createGain();
    this.leftPan ??= ctx.createStereoPanner();
    node.connect(this.left).connect(this.leftPan).connect(ctx.destination);
    const start = ctx.currentTime + 0.06;
    node.start(start, second);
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
    const [a, b] = this.split ? [1, 1] : [Math.cos((this.fade * Math.PI) / 2), Math.sin((this.fade * Math.PI) / 2)];
    this.left?.gain.setTargetAtTime(a * (this.trim || 1), t, 0.02);
    this.sound.out.gain.setTargetAtTime(b * 1.5, t, 0.02);
    this.leftPan?.pan.setTargetAtTime(this.split ? -1 : 0, t, 0.02);
    this.sound.pan.pan.setTargetAtTime(this.split ? 1 : 0, t, 0.02);
    this.share = [a * (this.trim || 1), b * 1.5];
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
    if (this.blocks.size > 300) this.blocks.delete(this.blocks.keys().next().value);
    this.played.push([k, look[16], look[17], look[18], look[19], look[21]]);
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
    this.hop++;
  }
  flow() {
    if (!this.tape) return;
    const [l, r] = this.channels,
      [a, b] = this.share,
      left = new Float32Array(480),
      right = new Float32Array(480);
    for (let n = 0; n < 80 && this.at + this.hop * 0.01 < this.sound.ctx.currentTime - 0.005; n++) {
      const o = this.hop * 480,
        hers = this.blocks.get(this.hop);
      if (o + 480 > l.length) return;
      for (let i = 0; i < 480; i++) {
        const x = hers ? b * hers[0][i] : 0,
          y = hers ? b * hers[1][i] : 0;
        if (this.split) {
          left[i] = 0.5 * a * (l[o + i] + r[o + i]);
          right[i] = 0.5 * (x + y);
        } else {
          left[i] = a * l[o + i] + x;
          right[i] = a * r[o + i] + y;
        }
      }
      this.hear(left, right);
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
      const text = desk.tab ? "A tab can be seen in the water. To play along, load a file." : desk.done < 0 ? "This recording could not be followed." : `Finding the violin: ${Math.round(100 * (desk.done || 0))} %`;
      g.fillText(text, 14 * dpr, H / 2);
      return;
    }
    const now = desk.place() * 100,
      first = Math.round(now) - 300,
      high = H * 0.72;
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
    line("#8fe3f2", 2, seen);
    line("#ffc65c", 2.5, desk.played.filter((p) => p[0] >= first && p[0] <= now && p[5] > 0.002).map((p) => [p[0], p[1]]));
    // strokes: how long, which way, how strong
    const base = H * 0.97,
      tall = H * 0.2;
    g.fillStyle = "rgb(240 233 220 / .10)";
    g.fillRect(0, high, W, 1 * dpr);
    desk.strokes.forEach((s, i) => {
      const end = desk.strokes[i + 1] ?? desk.n;
      if (end < first || s > first + 600) return;
      g.beginPath();
      g.moveTo(X(s), base);
      let last = s;
      for (let t = s; t < end && lanes[4 * t] > 0; t += 2) {
        g.lineTo(X(t), base - tall * clamp(1 + lanes[4 * t + 1] / 26, 0.04, 1));
        last = t;
      }
      g.lineTo(X(last), base);
      const live = now >= s && now < end;
      g.fillStyle = i % 2 ? (live ? "#8fe3f2" : "rgb(143 227 242 / .38)") : live ? "#ffc65c" : "rgb(255 198 92 / .38)";
      g.fill();
      // the players' own signs for down and up
      g.strokeStyle = "#f0e9dc";
      g.lineWidth = 1.5 * dpr;
      const [x, y, u] = [X(s) + 2 * dpr, high + 5 * dpr, 7 * dpr];
      g.beginPath();
      if (i % 2) g.moveTo(x, y), g.lineTo(x + u / 2, y + u), g.lineTo(x + u, y);
      else g.moveTo(x, y + u), g.lineTo(x, y), g.lineTo(x + u, y), g.lineTo(x + u, y + u);
      g.stroke();
    });
    g.fillStyle = "#f0e9dc";
    g.fillRect(W / 2 - dpr / 2, 0, dpr, H);
  }
}
