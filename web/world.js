// The guest: Starwake, a 6502 game, as C64-rs lifts and runs it. `vic` and `lifted`
// are C64-rs's own stage.js and graph.js, wrapped by the build and not changed.
//
// The game alone decides what happens. This file reads its memory after every tick,
// passes its sound-chip registers on with the cycle they belong to, and tells the
// instrument what the events of the world mean. It never writes to the machine.
class World {
  constructor() {
    this.prg = vic.bake(unpack(cartridge));
    this.reset();
  }
  reset() {
    this.game = lifted.machine(this.prg, rows, labels);
    this.r = this.game.ram;
    this.regs = new Uint8Array(25);
    this.frames = 0;
    this.was = null;
    this.states = []; // what the screen showed, by frame
  }
  // start flying: one frame with the button down
  launch() {
    this.reset();
    this.game.tick(0);
    this.game.tick(16);
    this.game.tick(0);
  }
  // one frame of the guest. Returns bytes for the chip and deeds for the director.
  tick(joy) {
    const r = this.r;
    this.game.tick(joy);
    const tell = [],
      deeds = [];
    let cycle = this.frames++ * FRAME_CYCLES;
    // the machine leaves only the last state of a frame; gates go last, as played
    for (const reg of CHIP_ORDER) {
      const v = r[0xd400 + reg];
      if (v !== this.regs[reg]) {
        this.regs[reg] = v;
        tell.push(cycle, reg, v);
        cycle += 12;
      }
    }
    const now = { phase: r[2], prisms: r[3], hull: r[4], shield: r[16], speed: r[7], y: r[80], x: r[64] };
    const w = this.was;
    if (w && w.phase === 1) {
      // a prism sets an open string ringing, higher with every one of four
      if (now.prisms > w.prisms) deeds.push([DO.pluck, (now.prisms - 1) % 4, 0.09, 0]);
      // a mine strikes the body
      if (now.hull < w.hull) deeds.push([DO.knock, 9, 0, 0]);
      // the shield turns one opening against the other, once round while it lasts
      if (now.shield) deeds.push([DO.phase, (now.shield / 50) * 2 * Math.PI, 0, 0]);
      else if (w.shield) deeds.push([DO.phase, 0, 0, 0]);
      // another way, another bow
      const way = Math.sign(now.y - w.y);
      if (way && way !== this.way) {
        if (this.way) deeds.push([DO.turn, 0, 0, 0]);
        this.way = way;
      }
      // a mine close by draws the bow to the bridge, where the tone turns to glass
      let near = 1;
      for (let i = 2; i <= 6; i += 2)
        if (r[80 + i] && !r[72 + i])
          near = Math.min(near, Math.hypot(r[64 + i] - r[64], r[80 + i] - r[80]) / 70);
      const pull = Math.round((near - 1) * 8) / 8;
      if (pull !== this.pull) deeds.push([DO.touch, 1, 1, 0.055 * pull]);
      this.pull = pull;
      // where the ship is, is where one hears from
      if (this.frames % 5 === 0) deeds.push([DO.listener, ((now.x - 130) / 110) * 1.4, 2, 0]);
      // a faster sky, another wood
      if (now.speed !== w.speed) deeds.push([DO.body, now.speed === 3 ? 1 : 0, now.speed === 4 ? 1.5 : 1, 0]);
    }
    this.was = now;
    return { tell, deeds };
  }
  // the seven sprites as places in the picture, from the registers of the video chip
  things() {
    const r = this.r;
    return Array.from({ length: 7 }, (_, i) => ({
      on: !!(r[0xd015] & (1 << i)) && (i === 0 || r[80 + i] > 0),
      x: r[0xd000 + 2 * i] + ((r[0xd010] >> i) & 1) * 256 - 12,
      y: r[0xd001 + 2 * i] - 40,
      kind: i === 0 ? "ship" : i % 2 ? "prism" : "mine",
    }));
  }
  // block that ran last, for the trace
  trace(n) {
    const t = this.game.trace;
    const pc = t[(t.length * n) | 0];
    return { pc, block: this.game.blocks.get(pc), length: t.length };
  }
}
const FRAME_CYCLES = 312 * 63;
const CHIP_ORDER = [...Array(25).keys()].filter((r) => r % 7 !== 4).concat(4, 11, 18);
