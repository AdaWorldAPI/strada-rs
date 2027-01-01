// The sound. The same little engine runs in an AudioWorklet, where a touch is
// heard at once, or in a worker that renders a little ahead where there is no
// worklet. Both are fed with piece, seed and numbered actions, nothing else.

function engine(binary) {
  const w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
  const size = w.look_len();
  return {
    start: (piece, seed, from) => w.start(piece, seed, from),
    now: () => w.now(),
    // one command: a start, an action with its address, a tape, a bow arm's memory, or bytes for the chip
    obey(c) {
      if (c.start) return w.start(...c.start);
      // a MIDI file for the band
      if (c.midi) {
        const at = w.midi_room(c.midi.length); // may move the memory, so first
        new Uint8Array(w.memory.buffer, at, c.midi.length).set(c.midi);
        return w.midi();
      }
      if (c.act) return w.act(...c.act);
      // what the bow arm of the first player learnt before
      if (c.hand) {
        new Uint8Array(w.memory.buffer, w.hand_at(), c.hand.length).set(c.hand);
        return w.hand_give();
      }
      if (c.tape) {
        const at = w.tape_room(c.tape.length / 2); // may move the memory, so first
        new Int16Array(w.memory.buffer, at, c.tape.length).set(c.tape);
        return w.tape_load();
      }
      for (let i = 0; i < c.tell.length; i += 3) w.tell(c.tell[i], c.tell[i + 1], c.tell[i + 2]);
    },
    render(left, right, at) {
      const from = w.render(); // may move the memory, so first
      const s = new Float32Array(w.memory.buffer, from, 96);
      for (let i = 0; i < 48; i++) {
        left[at + i] = s[2 * i];
        right[at + i] = s[2 * i + 1];
      }
    },
    look() {
      const from = w.look();
      return new Float32Array(w.memory.buffer, from, size).slice();
    },
  };
}

function workletMain() {
  registerProcessor(
    "strada",
    class extends AudioWorkletProcessor {
      constructor({ processorOptions }) {
        super();
        this.e = engine(processorOptions.binary);
        this.left = new Float32Array(48);
        this.right = new Float32Array(48);
        this.have = 0;
        this.on = false;
        this.count = 0;
        this.block = null;
        this.port.onmessage = ({ data }) => {
          if (data.stop) this.on = false;
          else {
            if (data.start) {
              this.on = true;
              this.have = this.count = 0;
              this.id = data.id;
            }
            const at = this.e.now();
            const ok = this.e.obey(data);
            if (data.act && ok) this.port.postMessage({ acted: [at, ...data.act] });
            if (data.midi && ok) this.port.postMessage({ acted: [at, data.midi] });
            if (data.start) this.port.postMessage({ length: ok, id: data.id });
          }
        };
      }
      // one millisecond, and a look with its 10 ms of sound for whoever wants to see
      turn(at) {
        this.e.render(this.left, this.right, 0);
        const n = this.count++ % 10;
        if (!n) this.block = { id: this.id, at, look: this.e.look(), left: new Float32Array(480), right: new Float32Array(480) };
        this.block.left.set(this.left, 48 * n);
        this.block.right.set(this.right, 48 * n);
        if (n === 9) this.port.postMessage(this.block);
      }
      process(_, [[l, r]]) {
        if (!this.on) return true;
        for (let i = 0; i < l.length; i++) {
          if (!this.have) {
            this.turn(currentTime + i / sampleRate);
            this.have = 48;
          }
          const k = 48 - this.have--;
          l[i] = this.left[k];
          (r || l)[i] = this.right[k];
        }
        return true;
      }
    },
  );
}

// Listen to a whole recording, away from the page.
function lifterMain() {
  let w;
  const of = (Kind, at, length) => new Kind(w.memory.buffer, at, length).slice();
  onmessage = ({ data: { binary, pcm, at, moments, side } }) => {
    // the voice she follows, out of one channel
    if (side) {
      const to = w.desk(side.length);
      new Float32Array(w.memory.buffer, to, side.length).set(side);
      const voice = of(Float32Array, w.voice(), side.length);
      w.desk(0);
      return postMessage({ voice }, [voice.buffer]);
    }
    // the sound around some of the notes, for what only the sound can say
    if (moments) {
      const n = moments.length / 9600,
        to = w.moment();
      for (let i = 0; i < n; i++) {
        new Float32Array(w.memory.buffer, to, 9600).set(moments.subarray(9600 * i, 9600 * (i + 1)));
        w.attend(at + i);
      }
      return postMessage({ at, rows: of(Uint8Array, w.rows_at() + 512 * at, 512 * n) });
    }
    w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    const to = w.desk(pcm.length);
    new Float32Array(w.memory.buffer, to, pcm.length).set(pcm);
    for (let done = 0; done < 1; postMessage({ done })) done = w.lift();
    const n = w.looks();
    postMessage({
      n,
      lanes: of(Float32Array, w.lanes(), 4 * n),
      sure: of(Uint8Array, w.sure(), n),
      picture: of(Uint8Array, w.picture(), 120 * n),
      writes: of(Float64Array, w.registers_at(), w.registers()),
      rows: of(Uint8Array, w.rows_at(), 512 * w.rows()),
    });
  };
}

// Practise a passage, pass after pass, and report every one.
function coachMain() {
  onmessage = ({ data: { binary, lanes, passes, hand } }) => {
    const w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    new Uint8Array(w.memory.buffer, w.hand_at(), hand.length).set(hand);
    const at = w.passage(lanes.length / 4); // may move the memory, so ask before looking at it
    new Float32Array(w.memory.buffer, at, lanes.length).set(lanes);
    const tell = (pass, distance) =>
      postMessage({
        pass,
        distance,
        writes: new Float64Array(w.memory.buffer, w.registers_at(), w.registers()).slice(),
        rows: new Uint8Array(w.memory.buffer, w.rows_at(), 512 * w.rows()).slice(),
        hand: new Uint8Array(w.memory.buffer, w.hand_at(), w.hand_len()).slice(),
      });
    tell(0, w.meet());
    for (let i = 1; i <= passes; i++) tell(i, w.practise());
    postMessage({ over: true });
  };
}

// Play the low strings and the drum of a piece beforehand: the last act of the circle is
// more than a phone can bow in real time.
function rehearsalMain() {
  onmessage = ({ data: { binary, piece, seed } }) => {
    const w = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    const n = w.rehearse(piece, seed);
    const tape = new Int16Array(w.memory.buffer, w.tape_at(), 2 * n).slice();
    postMessage(tape, [tape.buffer]);
  };
}

function workerMain() {
  let e,
    id = 0;
  onmessage = ({ data }) => {
    if (data.binary) e = engine(data.binary);
    else if (data.need) {
      if (data.id !== id) return;
      // a block of `need` milliseconds with a look at every tenth
      const left = new Float32Array(48 * data.need),
        right = new Float32Array(48 * data.need),
        looks = [];
      const from = e.now();
      for (let i = 0; i < data.need; i++) {
        e.render(left, right, 48 * i);
        if (i % 10 === 0) looks.push(e.look());
      }
      postMessage({ id, from, left, right, looks }, [left.buffer, right.buffer]);
    } else if (data.take) {
      // a whole performance again, from its actions
      const { start, deeds, ms, tape } = data.take;
      e.start(...start);
      if (tape) e.obey({ tape });
      const pcm = new Int16Array(96 * ms),
        l = new Float32Array(48),
        r = new Float32Array(48);
      let d = 0;
      for (let i = 0; i < ms; i++) {
        while (d < deeds.length && deeds[d][0] <= e.now()) e.obey(again(deeds[d++]));
        e.render(l, r, 0);
        for (let k = 0; k < 48; k++) {
          pcm[96 * i + 2 * k] = l[k] * 32767;
          pcm[96 * i + 2 * k + 1] = r[k] * 32767;
        }
        if (i % 2000 === 0) postMessage({ part: i / ms });
      }
      postMessage({ pcm }, [pcm.buffer]);
    } else {
      if (data.start) id = data.id;
      const at = e.now(),
        ok = e.obey(data);
      if (data.act && ok) postMessage({ acted: [at, ...data.act] });
      if (data.midi && ok) postMessage({ acted: [at, data.midi] });
      if (data.start) postMessage({ length: ok, id: data.id });
    }
  };
}

// a deed is a moment and an action, or a moment and a file
function again(deed) {
  return deed[1] instanceof Uint8Array ? { midi: deed[1] } : { act: deed.slice(1) };
}

const source = (main) => [engine, again, main, main.name + "()"].join("\n");
const script = (main) => URL.createObjectURL(new Blob([source(main)], { type: "text/javascript" }));

class Sound {
  constructor(binary) {
    this.binary = binary;
    this.looks = []; // {at, look} in order of time, `at` in the clock of the context
    this.deeds = [];
    this.id = 0;
    this.length = 0;
    this.playing = false;
    this.slack = 0; // more notice for a live piece on a machine that is often late
    this.onlook = () => {};
  }
  async open() {
    if (this.ctx) return this.ctx.resume();
    this.ctx = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
    this.out = this.ctx.createGain();
    this.pan = this.ctx.createStereoPanner();
    this.out.connect(this.pan).connect(this.ctx.destination);
    this.ctx.resume();
    try {
      if (this.forceWorker) throw Error("asked for the worker");
      // opened from disk, a page may not load a blob here, but it may load this
      const load = (url) => this.ctx.audioWorklet.addModule(url);
      await load(script(workletMain)).catch(() => load("data:text/javascript," + encodeURIComponent(source(workletMain))));
      this.node = new AudioWorkletNode(this.ctx, "strada", {
        numberOfInputs: 0,
        outputChannelCount: [2],
        processorOptions: { binary: this.binary },
      });
      this.node.onprocessorerror = () => this.toWorker();
      this.node.port.onmessage = ({ data }) => this.hear(data);
      this.node.connect(this.out);
      this.kind = "worklet";
    } catch (e) {
      console.info("No audio worklet here, rendering ahead instead:", e.message);
      this.toWorker();
    }
  }
  toWorker() {
    this.kind = "worker";
    this.node?.disconnect();
    this.node = null;
    this.lead = 0.18;
    this.worker = new Worker(script(workerMain));
    this.worker.postMessage({ binary: this.binary });
    this.worker.onmessage = ({ data }) => this.hear(data);
    setInterval(() => this.ctx.state === "running" && this.pump(), 25);
    if (!this.playing) return;
    // the band has no score of its own: what it was told is told again
    const deeds = this.piece === PIECE.band ? this.deeds : [];
    this.start(this.piece, this.seed, deeds.length ? 0 : Math.max(0, this.ms() | 0));
    deeds.forEach((d) => this.repeat(d));
  }
  send(m) {
    (this.node ? this.node.port : this.worker)?.postMessage(m);
  }
  hear(d) {
    // a report from the run before may still be on its way
    if (d.look) d.id === this.id && this.see(d.at, d.look, d.left, d.right);
    else if (d.acted) this.deeds.push(d.acted);
    else if (d.length !== undefined) {
      if (d.id === this.id) this.length = d.length;
    } else if (d.left && d.id === this.id) {
      const b = this.ctx.createBuffer(2, d.left.length, 48000);
      b.copyToChannel(d.left, 0);
      b.copyToChannel(d.right, 1);
      const s = this.ctx.createBufferSource();
      s.buffer = b;
      s.connect(this.out);
      // late once means the lead was too short for this machine
      if (this.next < this.ctx.currentTime + 0.005) {
        if (this.begun) this.lead = Math.min(2, this.lead * 1.6);
        this.next = this.ctx.currentTime + 0.05;
      }
      this.begun = true;
      s.start(this.next);
      (this.sources ??= new Set()).add(s);
      s.onended = () => this.sources.delete(s);
      d.looks.forEach((l, i) => this.see(this.next + i * 0.01, l, d.left.subarray(480 * i, 480 * i + 480), d.right.subarray(480 * i, 480 * i + 480)));
      this.next += b.duration;
      this.asked--;
      this.pump();
    }
  }
  see(at, look, left, right) {
    const l = this.looks;
    l.push({ at, look });
    if (l.length > 1200) l.splice(0, 200);
    this.onlook(at, look, left, right);
  }
  pump() {
    if (this.worker && this.playing)
      while (this.next + this.asked * 0.03 < this.ctx.currentTime + this.lead && this.asked < 8) {
        this.asked++;
        this.worker.postMessage({ need: 30, id: this.id });
      }
  }
  start(piece, seed, from = 0) {
    [this.piece, this.seed, this.from] = [piece, seed, from];
    this.silence();
    this.deeds = [];
    this.looks.length = 0;
    this.id++;
    this.playing = true;
    this.begun = false;
    this.next = this.ctx.currentTime + 0.06;
    this.asked = 0;
    this.send({ start: [piece, seed, from], id: this.id });
    this.pump();
    this.rehearse();
  }
  // a tape of those who can play beforehand, kept as long as the piece is the same
  rehearse() {
    const key = `${this.piece} ${this.seed}`;
    if (this.taped?.key !== key) {
      this.rehearsal?.terminate();
      this.taped = null;
      if (this.piece !== PIECE.circle && this.piece !== PIECE.closed) return;
      this.rehearsal = new Worker(URL.createObjectURL(new Blob([rehearsalMain.toString(), "\nrehearsalMain()"], { type: "text/javascript" })));
      this.rehearsal.onmessage = ({ data: tape }) => {
        this.rehearsal.terminate();
        this.rehearsal = null;
        this.taped = { key, tape };
        this.rehearse();
      };
      this.rehearsal.postMessage({ binary: this.binary, piece: this.piece, seed: this.seed });
      this.taped = { key };
      return;
    }
    if (!this.taped.tape) return;
    // a second of it at a time, so that nobody who plays has to wait
    const { tape } = this.taped,
      id = this.id;
    let at = 0;
    const next = () => {
      if (id !== this.id || at >= tape.length) return;
      this.send({ tape: tape.slice(at, (at += 96000)) });
      setTimeout(next, 20);
    };
    next();
  }
  silence() {
    this.sources?.forEach((s) => s.stop());
  }
  stop() {
    this.playing = false;
    this.id++;
    this.silence();
    this.send({ stop: 1 });
  }
  pause(on) {
    return on ? this.ctx.suspend() : this.ctx.resume();
  }
  act(...a) {
    this.send({ act: a });
  }
  bring(midi) {
    this.send({ midi });
  }
  // something that was done before
  repeat(deed) {
    this.send(again(deed));
  }
  tell(bytes) {
    this.send({ tell: bytes });
  }
  // what reaches the ear now, in the clock of the context
  heard() {
    return this.ctx ? this.ctx.currentTime - (this.ctx.outputLatency || this.ctx.baseLatency || 0) : 0;
  }
  // milliseconds of the piece at the ear
  ms() {
    const l = this.looks.at(-1);
    return l ? l.look[0] * 1000 + (this.heard() - l.at) * 1000 : this.from || 0;
  }
  // writes for a live piece have to be there before this moment of it
  horizon() {
    const l = this.looks.at(-1);
    if (!l) return 150;
    const ahead = this.worker ? this.lead + 0.1 : 0.03 + this.slack;
    return l.look[0] * 1000 + (this.ctx.currentTime - l.at + ahead) * 1000 + 45;
  }
  // render what was played once more and hand back a WAV file
  again(progress) {
    return new Promise((done, fail) => {
      const w = new Worker(script(workerMain));
      w.onerror = fail;
      w.onmessage = ({ data }) => {
        if (data.part !== undefined) return progress(data.part);
        w.terminate();
        const n = data.pcm.byteLength,
          v = new DataView(new ArrayBuffer(44));
        const word = (at, s) => [...s].forEach((c, i) => v.setUint8(at + i, c.charCodeAt(0)));
        word(0, "RIFF");
        v.setUint32(4, 36 + n, true);
        word(8, "WAVEfmt ");
        [16, 0x20001, 48000, 192000, 0x100004].forEach((x, i) => v.setUint32(16 + 4 * i, x, true));
        word(36, "data");
        v.setUint32(40, n, true);
        done(new Blob([v, data.pcm], { type: "audio/wav" }));
      };
      // up to the last report, a time of the stage; what the browser believes about its
      // own latency changes from call to call
      const end = Math.round((this.looks.at(-1)?.look[0] ?? 1) * 1000);
      const ms = Math.max(1000, Math.min(this.length > 0 ? this.length : 6e5, end) - this.from);
      w.postMessage({ binary: this.binary });
      w.postMessage({ take: { start: [this.piece, this.seed, this.from], deeds: this.deeds, ms, tape: this.taped?.tape } });
    });
  }
}
