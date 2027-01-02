// Somebody says something, and it is sung. Nothing of it leaves the page or is kept.
const sayMain = () => {
  onmessage = ({ data: { binary, pcm, rate, song, glad, awake, hum } }) => {
    const w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    const at = w.midi_room(pcm.byteLength);
    new Uint8Array(w.memory.buffer, at, pcm.byteLength).set(new Uint8Array(pcm.buffer));
    const n = w.say(rate, song, glad, awake, hum);
    const out = Float32Array.from(new Int16Array(w.memory.buffer, w.sung_at(), n), (v) => v / 32768);
    postMessage(out, [out.buffer]);
  };
};

class Say {
  LONGEST = 12;
  constructor(sound) {
    this.sound = sound;
    $("say").onclick = () => (this.recorder ? this.recorder.stop() : this.listen());
    $("sayFile").onchange = async (e) => {
      const file = e.target.files[0];
      e.target.value = "";
      if (file) await this.hear(await file.arrayBuffer());
    };
    $("sayAgain").onclick = () => this.sing();
  }
  tell(what) {
    $("saySays").textContent = what;
  }
  async listen() {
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
    const end = setTimeout(() => r.state === "recording" && r.stop(), this.LONGEST * 1000);
    r.ondataavailable = (e) => parts.push(e.data);
    r.onstop = async () => {
      clearTimeout(end);
      stream.getTracks().forEach((t) => t.stop());
      this.recorder = null;
      $("say").textContent = "Say something";
      await this.hear(await new Blob(parts).arrayBuffer());
    };
    r.start();
    $("say").textContent = "Done";
    this.tell(`I am listening, up to ${this.LONGEST} seconds.`);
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
  async hear(bytes) {
    let sound;
    try {
      await this.sound.open();
      sound = await this.sound.ctx.decodeAudioData(bytes);
    } catch {
      this.hush(false);
      return this.tell("I cannot read this.");
    }
    const n = Math.min(sound.length, this.LONGEST * sound.sampleRate),
      all = Array.from({ length: sound.numberOfChannels }, (_, c) => sound.getChannelData(c));
    this.said = { rate: sound.sampleRate, pcm: Int16Array.from({ length: n }, (_, i) => (32767 * Math.max(-1, Math.min(1, all.reduce((s, c) => s + c[i], 0)))) / all.length) };
    await this.sing();
  }
  // the same words on another melody each time
  async sing(given) {
    if (!this.said) return;
    this.tell("One moment…");
    this.worker ??= new Worker(URL.createObjectURL(new Blob([`(${sayMain})()`], { type: "text/javascript" })));
    const ask = (song) => new Promise((done, no) => {
      this.worker.onmessage = (e) => done(e.data);
      this.worker.onerror = no;
      this.worker.postMessage({ binary: this.sound.binary, pcm: this.said.pcm.slice(), rate: this.said.rate, song, glad: number("sayGlad") / 100, awake: number("sayAwake") / 100, hum: number("sayHum") / 50 });
    }).catch(() => null);
    // a short sentence has few songs, and the last one again is not another one
    let sung = null;
    for (let tries = 0; tries < 6; tries++) {
      sung = await ask(given ?? 1 + Math.floor(Math.random() * 1e6));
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
    show("sayAgain", true);
  }
}
