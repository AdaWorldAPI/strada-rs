// Somebody says something, and it is sung. Nothing of it leaves the page or is kept.

// what can be felt, from one end to the other, in the order of `resonance::AXES`
const FEEL = [
  ["sad", "glad"],
  ["calm", "awake"],
  ["settled", "torn"],
  ["distant", "near"],
  ["lost", "clear"],
];
const big = (w) => w[0].toUpperCase() + w.slice(1);
// a feeling in words: what stands out of it
const felt = (f) => {
  const out = f
    .map((v, a) => [v, a])
    .filter(([v]) => v !== -8 && Math.abs(v) > 1)
    .sort((a, b) => Math.abs(b[0]) - Math.abs(a[0]))
    .slice(0, 3)
    .map(([v, a]) => (Math.abs(v) > 4 ? "very " : "") + FEEL[a][+(v > 0)]);
  return out.join(", ") || "even";
};
const sayMain = () => {
  onmessage = ({ data: { binary, pcm, rate, song, hum, longs, i, it } }) => {
    const w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    const at = w.midi_room(pcm.byteLength);
    new Uint8Array(w.memory.buffer, at, pcm.byteLength).set(new Uint8Array(pcm.buffer));
    const text = (n) => new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.reasons_at(), n));
    // no song asked for: it is music, and to be heard
    if (!i) return postMessage({ told: text(w.listen(rate)) });
    const n = w.say(rate, song, hum, longs, ...i, ...it);
    const out = Float32Array.from(new Int16Array(w.memory.buffer, w.sung_at(), n), (v) => v / 32768);
    postMessage({ out, told: text(w.said()) }, [out.buffer]);
  };
};

class Say {
  LONGEST = { say: 12, play: 30 };
  BUTTON = { say: "say", play: "sayPlay" };
  constructor(sound) {
    this.sound = sound;
    $("feels").innerHTML = FEEL.map(([a, b], i) => `<label class="fader"><span>${big(a)} to ${b}</span> <input type="range" data-felt="${i}" min="-7" max="7" value="${[-1, -2, -1, 4, 3][i]}"></label>`).join("");
    for (const [what, id] of Object.entries(this.BUTTON)) {
      $(id).onclick = () => (this.recorder ? this.recorder.stop() : this.listen(what));
      $(id + "File").onchange = async (e) => {
        const file = e.target.files[0];
        e.target.value = "";
        if (file) await this.hear(await file.arrayBuffer(), what);
      };
    }
    $("sayAgain").onclick = () => this.sing();
  }
  tell(what) {
    $("saySays").textContent = what;
  }
  async listen(what) {
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false } });
    } catch {
      return this.tell("There is no microphone for this page. A recording works as well.");
    }
    // the band is silent, or it would be in the recording
    await this.sound.open();
    this.hush(true);
    const parts = [];
    const r = (this.recorder = new MediaRecorder(stream));
    const end = setTimeout(() => r.state === "recording" && r.stop(), this.LONGEST[what] * 1000);
    const button = $(this.BUTTON[what]),
      name = button.textContent;
    r.ondataavailable = (e) => parts.push(e.data);
    r.onstop = async () => {
      clearTimeout(end);
      stream.getTracks().forEach((t) => t.stop());
      this.recorder = null;
      button.textContent = name;
      await this.hear(await new Blob(parts).arrayBuffer(), what);
    };
    r.start();
    button.textContent = "Done";
    this.tell(`I am listening, up to ${this.LONGEST[what]} seconds.`);
  }
  hush(on) {
    const g = this.sound.out?.gain,
      now = this.sound.ctx?.currentTime;
    if (!g) return;
    if (on) this.loud ??= g.value;
    g.cancelScheduledValues(now);
    g.setTargetAtTime(on ? 0 : (this.loud ?? 1), now, 0.08);
    if (!on) this.loud = undefined;
  }
  async hear(bytes, what = "say") {
    let sound;
    try {
      await this.sound.open();
      sound = await this.sound.ctx.decodeAudioData(bytes);
    } catch {
      this.hush(false);
      return this.tell("I cannot read this.");
    }
    const n = Math.min(sound.length, this.LONGEST[what] * sound.sampleRate),
      all = Array.from({ length: sound.numberOfChannels }, (_, c) => sound.getChannelData(c));
    const said = { rate: sound.sampleRate, pcm: Int16Array.from({ length: n }, (_, i) => (32767 * Math.max(-1, Math.min(1, all.reduce((s, c) => s + c[i], 0)))) / all.length) };
    if (what === "play") return this.understand(said);
    this.said = said;
    await this.sing();
  }
  ask(data) {
    this.worker ??= new Worker(URL.createObjectURL(new Blob([`(${sayMain})()`], { type: "text/javascript" })));
    return new Promise((done, no) => {
      this.worker.onmessage = (e) => done(e.data);
      this.worker.onerror = no;
      this.worker.postMessage({ binary: this.sound.binary, ...data });
    }).catch(() => null);
  }
  // somebody played or hummed something: which chords, where home is, and what it says
  async understand(played) {
    this.tell("One moment…");
    const told = (await this.ask(played))?.told.split("\n");
    this.hush(false);
    if (!told?.[1]) return this.tell("I heard nothing.");
    this.played = told[2].split(" ").map(Number);
    $("sayHeard").value = "played";
    this.tell("");
    const how = felt(this.played);
    $("sayRead").textContent = told[3] === "1" ? `One line alone, perhaps at home on ${told[1]}. I hear that it is ${how}; what else it means, its chords would say. It is in the next song.` : `At home on ${told[1]}: ${told[0].replaceAll(" ", " – ")}. I hear: ${how}. It is in the next song.`;
  }
  // the same words on another melody each time
  async sing(given) {
    if (!this.said) return;
    this.tell("One moment…");
    const ask = (song) => this.ask({ pcm: this.said.pcm.slice(), rate: this.said.rate, song, i, it, hum: number("sayHum") / 50, longs: number("sayLongs") / 100 });
    // a short sentence has few songs, and the last one again is not another one
    let sung = null,
      told = "";
    const i = [...document.querySelectorAll("[data-felt]")].map((e) => +e.value);
    // what is there: what she has heard, if she has
    const heard = $("sayHeard").value;
    const it = i.map((_, a) => (heard === "played" && this.played ? this.played[a] : heard === "stand" && band ? band.w.heard(a) : -8));
    for (let tries = 0; tries < 6; tries++) {
      ({ out: sung, told } = (await ask(given ?? 1 + Math.floor(Math.random() * 1e6))) ?? { out: null, told: "" });
      if (given || !sung || sung.length !== this.sung?.length || sung.some((v, i) => v !== this.sung[i])) break;
    }
    if (!sung?.length) {
      this.hush(false);
      return this.tell("There was nothing to sing.");
    }
    const ctx = this.sound.ctx,
      buffer = ctx.createBuffer(1, sung.length, 24000);
    buffer.copyToChannel((this.sung = sung), 0);
    this.source?.stop();
    const source = (this.source = ctx.createBufferSource());
    source.buffer = buffer;
    source.connect(ctx.destination);
    source.onended = () => this.source === source && (this.hush(false), (this.source = null), this.tell(""));
    this.hush(true);
    source.start();
    this.tell("");
    // the song taken apart again: what somebody hears in it who knows only its tones
    const [chords, ...parts] = told.split("\n");
    const three = parts.map((p) => felt(p.split(" ").map(Number)));
    const same = new Set(three).size === 1 || chords.split(" ").length < 4;
    this.read = parts.map((p) => p.split(" ").map(Number));
    $("sayRead").textContent = `${chords.replaceAll(" ", " – ")}. Heard in it: ${same ? three[1] : three.join("; then ")}.${it.every((v) => v === -8) ? "" : ` She had heard: ${felt(it)}.`}`;
    show("sayAgain", true);
  }
}
