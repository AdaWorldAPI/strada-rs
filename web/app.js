// Addresses of the actions, in the order of `strada::director::Action::ALL`.
const DO = Object.fromEntries(
  ["release", "levels", "body", "touch", "openings", "phase", "spread", "listener", "front", "hand", "handBack", "pluck", "knock", "turn", "sway", "room", "ear", "improvise", "step", "player", "stops", "tempo", "span", "score", "place", "understand", "mouth", "impromptu", "plane", "decide", "way", "solo"].map((n, i) => [n, i]),
);
const PIECE = { circle: 0, closed: 1, long: 2, comma: 3, unison: 4, live: 5, strings: 6, stringsClosed: 7, states: 8, band: 64 };
const ACTS = [0, 1100, 2200, 3200, 4550, 5500, 6100, 7300, 10848].map((f) => (f * 312 * 63) / 985.248);
const ACT_NAMES = ["Remanence", "Contact", "Doppelspalt", "Ascent", "The unclosed circle", "Release", "Lark", "Concerto"];
const STEPS = [3200, 3310, 3460, 3600, 3730, 3855, 3970, 4080, 4185, 4285, 4380, 4470, 4550].map((f) => (f * 312 * 63) / 985.248);
// A Dorian, two octaves, for a bow in the hand
const SCALE = [1, 9 / 8, 6 / 5, 4 / 3, 3 / 2, 5 / 3, 9 / 5].flatMap((r) => [220 * r, 440 * r]).concat(880).sort((a, b) => a - b);

const $ = (id) => document.getElementById(id);
const show = (id, on) => ($(id).hidden = !on);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const sound = new Sound(unpack(instrument));
const saying = new Say(sound);
const canvas = $("view");
let water,
  world,
  mode = "title", // title, circle, lab, comma, game
  seed = 7,
  paused = false,
  bowing = false, // the pointer draws the bow instead of moving the listener
  closed = false,
  worldBy = null, // the listener's own choice of picture, 0..1, or null for the staging
  machine = 0,
  quality = 1;

try {
  water = new Water(canvas);
} catch (e) {
  $("trouble").textContent = e.message + ". The sound works without the picture.";
  show("trouble", true);
}

// ---- pieces

function enter(next) {
  forget();
  mode = next;
  document.body.dataset.mode = mode;
  awake(); // what had faded out is there again
  document.body.classList.remove("bare");
  show("title", false);
  show("bar", true);
  show("gameBar", mode === "game");
  show("stateBar", mode === "state");
  show("acts", mode === "circle");
  show("bandBar", mode === "band");
  show("labButton", mode !== "band");
  for (const b of document.querySelectorAll("nav [data-go]")) b.setAttribute("aria-pressed", b.dataset.go === mode);
  show("desk", mode === "music");
  if (mode === "music") show("lab", false);
  $("mine").setAttribute("aria-pressed", mode === "music");
  $("pause").textContent = "Pause";
}
async function play(next, from = 0) {
  await sound.open();
  sound.pause((paused = false));
  if (mode === "music") desk.leave();
  water?.reset();
  enter(next);
  const piece = { circle: closed ? PIECE.closed : PIECE.circle, lab: PIECE.long, comma: value("strings") === "two" ? (closed ? PIECE.stringsClosed : PIECE.strings) : closed ? PIECE.unison : PIECE.comma, game: PIECE.live, band: PIECE.band, state: PIECE.states + +$("state219").value - 1 }[mode];
  sound.start(piece, seed, from | 0);
  if (mode === "game") {
    world ??= new World();
    world.launch();
    levels();
    invent();
  }
  if (mode === "band") {
    band ??= new Band();
    band.concert(+$("concert").value || 1);
    band.turn(band.show);
  }
  $("pause").textContent = "Pause";
  if (mode === "lab") show("lab", true);
  $("name").textContent = { circle: "", lab: "Laboratory", comma: closed ? "Two tones, tempered" : "Two tones, a comma apart", game: "The machine that dreamed it was wood", state: STATES[$("state219").value - 1].name, band: "The band" }[mode];
  controls();
}

// The game's sound goes the way of its picture: machine, wood, bow.
function levels() {
  const u = 1 - machine;
  const bow = clamp((u - 0.35) / 0.5, 0, 1),
    chip = clamp(1 - u / 0.7, 0, 1);
  sound.act(DO.levels, Math.max(chip, 0.12 * (u < 0.95)), 2 * Math.min(u, 1 - u), bow);
  worldBy = u;
}

const keys = new Set();
const KEY = { ArrowUp: 1, ArrowDown: 2, ArrowLeft: 4, ArrowRight: 8, KeyW: 1, KeyS: 2, KeyA: 4, KeyD: 8, Space: 16 };
let goal = null,
  pulse = false;
function fly() {
  let guard = 0;
  // the hand needs its bytes 30 ms early; whoever comes close to that starts earlier
  if (world.frames > 20 && world.frames * 20 * 0.99755 < sound.horizon() - 1000 * sound.slack - 40) sound.slack = Math.min(0.5, sound.slack + Math.max(0.01, 0.1 * sound.slack));
  while (sound.looks.length && world.frames * 20 * 0.99755 < sound.horizon() && guard++ < 30) {
    let joy = 0;
    for (const k of keys) joy |= KEY[k] || 0;
    if (goal) {
      const dx = goal[0] - (world.r[64] - 12),
        dy = goal[1] - (world.r[80] - 41);
      joy |= (dx > 2 ? 8 : dx < -2 ? 4 : 0) | (dy > 2 ? 2 : dy < -2 ? 1 : 0);
    }
    if (pulse) joy |= 16;
    pulse = false;
    const over = world.r[2] !== 1;
    const { tell, deeds } = world.tick(over ? 0 : joy);
    if (tell.length) sound.tell(tell);
    deeds.forEach((d) => sound.act(...d));
  }
  const r = world.r;
  $("state").textContent = `${r[3]} of 12 prisms, hull ${r[4]}` + (r[16] ? ", shield" : "");
  show("again", r[2] !== 1);
  $("again").textContent = r[2] === 3 ? "Orbit reached. Fly again" : "Hull lost. Fly again";
}

// ---- the desk

let desk = null;
const monitor = new Monitor($("monitor"));
async function onDesk(what) {
  try {
    await sound.open();
    await sound.pause((paused = false));
    show("trouble", false);
    desk ??= new Desk(sound);
    // what she learned from a tab is ready long after the click
    desk.onready ??= () => {
      $("name").textContent = desk.name;
      $("strip").hidden = !!desk.tab;
    };
    await what(desk);
    enter("music");
    shelf.look();
    $("name").textContent = desk.name;
    $("strip").hidden = !!desk.tab;
    if (show0 === 0 && !chosen) turnTo(1);
  } catch (e) {
    if (e.name === "NotAllowedError") return; // changed their mind
    $("trouble").textContent = e.name === "EncodingError" ? "This browser cannot read that recording." : e.message;
    show("trouble", true);
  }
}
const listen = (file) => onDesk((d) => d.load(file));
const DESK_LOOK = new Float32Array(76);
// the desk's levels in the places where a stage reports its own
function deskLook() {
  const l = DESK_LOOK,
    [left, right, beat] = desk.look.subarray(72);
  l.set([desk.hop / 100, 1, +$("openA").checked, +$("openB").checked, (number("phase") * Math.PI) / 180, number("spread") / 100, 0, 2, beat]);
  l[21] = (left + right) * 0.5;
  return l;
}
// the way through the keys: a section each, and about the one that sounds
const timeOf = (look) => `${Math.floor(look / 6000)}:${String(Math.floor((look / 100) % 60)).padStart(2, "0")}`;
const STEPS_OF = "1 ♭2 2 ♭3 3 4 ♯4 5 ♭6 6 ♭7 7".split(" ");
const keyOf = (s) => `${KEYS[s.home]} ${s.sure > 0.05 ? MODES[s.mode] : "(mode unclear)"}`;
function harmony() {
  const all = desk.harmony || [];
  show("harmony", !!desk.lanes && all.length > 0);
  if (!all.length) return ($("sections").dataset.key = "");
  const key = all.map((s) => s.from + keyOf(s)).join();
  if ($("sections").dataset.key !== key) {
    $("sections").dataset.key = key;
    $("sections").replaceChildren(
      ...all.slice(0, 8).map((s) => {
        const b = document.createElement("button");
        b.type = "button";
        b.textContent = `${timeOf(s.from)} ${keyOf(s)}`;
        b.onclick = () => desk.cue(s.from / 100);
        return b;
      }),
    );
  }
  const now = Math.max(0, all.findLastIndex((s) => s.from <= desk.place() * 100)),
    s = all[now];
  [...$("sections").children].forEach((b, i) => b.setAttribute("aria-current", i === now));
  const bass = s.bass.slice(0, 12).map((b) => STEPS_OF[b]).join(" ");
  $("stands").textContent = `${bass ? `Bass ${bass}${s.bass.length > 12 ? " …" : ""}. ` : "No bass beside the melody. "}Resembles ${s.near.map((n) => attention.names[n - 1]).join(" · ")}`;
}

// the practice, as far as it has come
function lesson() {
  const { passes = [], loop, whole, coach, figures } = desk;
  show("lesson", !!desk.lanes && !desk.kept);
  show("teach", !!desk.tab);
  $("teach").textContent = desk.lesson ? "That is enough" : "Learn from this";
  show("memory", !!desk.lanes);
  harmony();
  show("recall", !desk.kept);
  show("keep", shelf.there);
  show("songsBox", shelf.there);
  show("feelings", !!desk.kept);
  show("fader", !desk.kept);
  show("splitter", !desk.kept);
  show("onlyBox", !!desk.part && !desk.kept);
  $("all").textContent = whole && coach ? "Stop practising" : "Practise it all";
  $("practise").textContent = loop ? "Stop the loop" : "Practise 8 seconds";
  const best = Math.min(...passes);
  $("passes").innerHTML = passes.map((d) => `<i style="height:${Math.round(clamp(d / 0.7, 0.05, 1) * 100)}%"${d === best ? ' class="best"' : ""}></i>`).join("");
  $("progress").textContent = whole
    ? `${coach ? `${whole.done} of ${whole.of} stretches` : "Done"}${whole.done ? `: ${Math.max(0, Math.round(100 * (1 - whole.best / whole.first)))} % closer to the recording` : ""}`
    : !passes.length
    ? coach ? "She plays it once as it is" : ""
    : `${coach ? `Pass ${passes.length}` : "Done"}: ${passes.length > 1 ? `${Math.max(0, Math.round(100 * (1 - best / passes[0])))} % closer to the recording` : "first take heard"}`;
  const key = (figures || []).join();
  if ($("figures").dataset.key === key) return;
  $("figures").dataset.key = key;
  $("figures").innerHTML = (figures || []).map(([a, b]) => `<button type="button" data-from="${a}" data-to="${b}">${timeOf(a)}</button>`).join("");
  show("figuresBox", !!figures?.length);
}
// on a small screen one part of the desk at a time, and a menu for everything else
const small = matchMedia("(max-width: 700px), (max-height: 520px)");
function tab(name) {
  $("bar").dataset.tab = name;
  for (const b of document.querySelectorAll("[data-tab]")) if (b !== $("bar")) b.setAttribute("aria-pressed", b.dataset.tab === name);
}
tab("mix");
for (const b of document.querySelectorAll("#tabs button")) b.onclick = () => tab(b.dataset.tab);
function menu(open) {
  document.querySelector("nav").classList.toggle("open", open);
  $("menu").setAttribute("aria-expanded", open);
  $("menu").textContent = open ? "Close" : "Menu";
}
$("menu").onclick = () => menu($("menu").textContent === "Menu");
document.querySelector("nav").addEventListener("click", (e) => e.target.closest("button") && !e.target.closest("#pause, #menu") && menu(false));
// a tap on the water takes the desk away and brings it back
$("view").addEventListener("click", () => document.body.classList.toggle("bare", mode === "music" && !document.body.classList.contains("bare")));
let told = 0;
function readings(time) {
  monitor.draw(desk);
  if (time - told < 120) return;
  told = time;
  lesson();
  const facets = (small.matches ? $("bar").dataset.tab === "facets" : $("showFacets").checked) && !!desk.rows;
  show("facets", facets);
  if (facets) (desk.facets ??= new Facets($("facets"), desk.w)).draw(desk.rows, Math.max(1, desk.rowAt(desk.place() * 100)));
  const clockOf = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  if (desk.tape) {
    $("strip").max = desk.tape.duration;
    if (!$("strip").matches(":active")) $("strip").value = desk.place();
    $("where").textContent = `${clockOf(desk.place())} of ${clockOf(desk.tape.duration)}`;
  } else $("where").textContent = "";
  const t = Math.round(desk.place() * 100),
    hz = desk.lanes?.[4 * t];
  if (!hz) return void ($("play").textContent = $("how").textContent = "");
  const n = note(hz);
  $("play").textContent = `${n.name} ${n.cents < 0 ? "−" : "+"}${Math.abs(n.cents)}`;
  const hers = desk.played.findLast((p) => p[0] <= t);
  $("how").textContent = `${finger(n.midi)}` + (hers && hers[3] > 0.05 ? `. Strada: ${hers[2] > 0 ? "down" : "up"} bow, ${Math.abs(hers[2]).toFixed(2)} m/s, ${hers[3].toFixed(1)} N, ${(hers[4] * 100).toFixed(0)} % from the bridge` : "");
}

// ---- which water

const VIEWS = ["Night lake", "Liquid gold", "Pool", "Trails", "Mirrors", "Oil film"];
let show0 = 0,
  show1 = 0,
  turnover = 0,
  turned = 0,
  chosen = false;
function turnTo(n) {
  if (n === show1 && turnover > 0) return;
  if (turnover > 0.5) show0 = show1;
  if (n === show0) return void (turnover = 0);
  show1 = n;
  turnover = 1e-3;
  turned = performance.now();
  $("water").value = n;
}
function views(took, kick) {
  if (turnover > 0) {
    turnover += took / 1600;
    if (turnover >= 1) [show0, turnover] = [show1, 0];
  } else if ($("auto").checked && performance.now() - turned > 22000 && (kick > 0.6 || performance.now() - turned > 34000))
    turnTo((show0 + 1) % VIEWS.length);
}

// ---- picture

const MIRROR = { lamps: new Float32Array(28), tints: new Float32Array(21) };
// behind the title somebody already plays, without a sound
let ghost = null;
function rehearse(time) {
  if (!ghost) {
    ghost = { e: engine(unpack(instrument)), from: time, l: new Float32Array(48), look: null };
    ghost.e.start(PIECE.long, seed, 0);
  }
  const to = time - ghost.from;
  for (let n = 0; ghost.e.now() < to + 30 && n < 60; n++) {
    ghost.e.render(ghost.l, ghost.l, 0);
    if (ghost.e.now() % 10 === 1) water.remember(ghost.e.now() / 1000, (ghost.look = ghost.e.look()));
  }
  return Math.min(to, ghost.e.now()) / 1000;
}
let lastDraw = 0,
  slow = 0,
  beat = 0,
  calm = 0.01,
  smoothGap = 0.09;
function picture(time) {
  requestAnimationFrame(picture);
  const took = time - lastDraw;
  lastDraw = time;
  if (!paused && mode === "game") fly();
  let now = sound.heard();
  let look = (sound.looks.findLast((l) => l.at <= now) || sound.looks[0])?.look;
  hud(look);
  if (mode === "band") band?.tick(look);
  if (!water || document.hidden) return;
  // give up resolution before giving up movement
  slow = slow * 0.95 + (took > 40 ? 0.05 : 0);
  if (slow > 0.5 && quality > 0.35) {
    quality *= 0.8;
    slow = 0;
  }
  const dpr = Math.min(devicePixelRatio || 1, 2) * quality;
  const box = canvas.getBoundingClientRect();
  water.size(box.width * dpr, box.height * dpr);

  if (mode === "music") {
    if (!paused) desk.flow();
    look = deskLook();
    if (!document.hidden) readings(time);
  } else if (mode === "title") {
    now = rehearse(time);
    look = ghost.look;
  }
  if (mode !== "title") ghost = null;
  water.seen = compose(look || new Float32Array(76), time, box.width / Math.max(1, box.height));
  water.draw(now, water.seen);
  views(took, water.seen.kick);
}

// From one look at the stage to everything the water needs to know.
function compose(L, time, aspect) {
  const ms = L[0] * 1000;
  const loud = [0, 1, 2].map((v) => L[16 + 20 * v + 5]);
  const play = loud.map((l) => 1 - Math.exp(-l * 9));
  smoothGap += ((L[5] || 0.09) - smoothGap) * 0.08;
  const narrow = clamp(1.25 / aspect, 1, 2.3);
  const game = mode === "game";
  const size = clamp(0.22 + 0.86 * smoothGap, 0.3, 1.15);
  let [cx, cz] = [0, 0];
  const lamps = MIRROR.lamps.fill(0),
    tints = MIRROR.tints;
  if (game) {
    const place = (t) => [((t.x - 160) / 160) * 3.3, 0.15 + (t.y / 200) * 4.4];
    world.things().forEach((t, i) => {
      const [x, z] = place(t);
      if (i === 0) [cx, cz] = [x, z];
      const c = { ship: [0.55, 0.9, 1], prism: [1, 0.72, 0.22], mine: [1, 0.13, 0.1] }[t.kind];
      const pulse = t.kind === "mine" ? 0.75 + 0.25 * Math.sin(time / 130 + i) : 1;
      lamps.set([x, t.kind === "ship" ? 0.16 : 0.2, z, t.on ? (i ? 1.5 : 1.2) * pulse : 0], 4 * i);
      tints.set(c, 3 * i);
    });
  }
  const gap = game ? 0.34 : smoothGap;
  const drift = game ? 0 : Math.sin(time / 19000) * 0.35;
  const eye = game ? [0, 3.3, 8.6 * narrow ** 0.6] : [drift, 1.25, 6.4 * narrow ** 0.8];
  const aim = game ? [0, 0, 1.6] : [drift * 0.3, 1.18 - 0.08 * narrow, 0];
  const low = L[8];
  beat += (low - beat) * 0.25;
  calm += (low - calm) * 0.012;
  const steps = mode === "comma" ? 12 : mode !== "circle" || ms < STEPS[0] ? -1 : STEPS.filter((s) => s <= ms).length - 1 + clamp((ms - STEPS[Math.max(0, STEPS.filter((s) => s <= ms).length - 1)]) / 500, 0, 1);
  const bow = L[17],
    turns = L[22] + L[23];
  const corner = (turns * (SLOW / 343) * 6) % 1;
  const side = game ? 0.35 : 0.8;
  const scene = {
    eye,
    aim,
    lens: 1.9,
    aspect,
    area: [0, 1.6, 6.4, 6.4],
    music: mode === "music",
    style: show0,
    next: show1,
    blend: turnover,
    kick: clamp((beat / (calm + 1e-3) - 1.15) * 1.6, 0, 1),
    sources: [cx - gap / 2, cz, 0, L[2] || 0, cx + gap / 2, cz, 0, L[3] || 0, -3.1, -1.6, 1, side, 3.1, -1.6, 2, side],
    turns: [0, L[4] || 0, 0, 0],
    gap: [cx, cz, gap, game ? 0.42 : size],
    open: [0.1 + (L[2] || 0) * play[0], 0.1 + (L[3] || 0) * play[0]],
    voices: play,
    // the swing is drawn large; its shape and the turning corner are the string's
    string: [corner, clamp(Math.abs(bow) * 0.16, 0, 0.17) * Math.sign(bow || 1), game ? 0 : clamp(loud[0] * 7, 0, 1) * clamp(Math.abs(L[18]) * 3, 0.05, 1), 0],
    you: [L[6] || 0, L[7] || 2],
    seen: mode === "lab" || held ? 1 : 0,
    steps,
    beat: clamp((beat / (calm + 1e-3)) ** 2 - 0.5, 0, 1.6),
    lamps,
    tints,
    gold: game ? 0.22 : 1,
    haze: game ? 14 : 7,
    world: worldBy ?? (mode === "title" ? 1 : L[1]),
    machine: game ? machine : 0,
  };
  if (game && machine > 0) {
    vic.draw(world.r, true, world.frames);
    water.machine(vic.canvas);
  }
  return scene;
}

sound.onlook = (at, look, left, right) => {
  if (mode === "music" && desk) {
    sound.onfirst?.(at, look);
    sound.onfirst = null;
    desk.receive(at, look, left, right);
  } else {
    water?.remember(at, look);
    attend(left, right);
  }
};

// ---- what the sound resembles, in the words of the archive
const attention = (() => {
  const w = new WebAssembly.Instance(new WebAssembly.Module(sound.binary)).exports;
  const [at, size] = [w.labels_at(), w.labels()]; // may move the memory, so first
  const names = new TextDecoder().decode(new Uint8Array(w.memory.buffer, at, size)).split("\n");
  return { w, names, into: w.attentive(), blocks: 0 };
})();
const KEYS = "C C♯ D E♭ E F F♯ G A♭ A B♭ B".split(" ");
const MODES = ["Lydian", "Ionian", "Mixolydian", "Dorian", "Aeolian", "Phrygian"];
function forget() {
  attention.into = attention.w.attentive();
  attention.blocks = 0;
  $("hears").textContent = "";
}
function attend(left, right) {
  const { w, names } = attention;
  const pcm = new Float32Array(w.memory.buffer, attention.into, 480);
  for (let i = 0; i < 480; i++) pcm[i] = 0.5 * (left[i] + right[i]);
  w.notice();
  // the first seconds say little
  if (++attention.blocks < 300 || attention.blocks % 50) return;
  const at = w.reading();
  const [any, home, mode, sure, ...near] = new Float32Array(w.memory.buffer, at, 7);
  const tone = `home on ${KEYS[home]}, ${sure > 0.05 ? MODES[mode] : "no clear mode"}`;
  $("hears").textContent = any ? `Sounds like: ${tone}. Near: ${near.filter(Boolean).map((n) => names[n - 1]).join(" · ")}` : "";
}

// ---- numbers

let hudAt = 0;
const scope = $("scope").getContext("2d");
function hud(L) {
  const t = performance.now();
  if (!L || t - hudAt < 100 || mode === "music") return;
  hudAt = t;
  const ms = L[0] * 1000;
  if (mode === "circle") {
    const act = ACTS.findLastIndex((a) => a <= ms);
    $("name").textContent = ACT_NAMES[Math.min(act, ACT_NAMES.length - 1)];
    [...$("acts").children].forEach((b, i) => {
      b.setAttribute("aria-current", i === act);
      b.style.setProperty("--done", clamp((ms - ACTS[i]) / (ACTS[i + 1] - ACTS[i]), 0, 1));
    });
    if (sound.length > 0 && ms >= ACTS.at(-1) - 60 && !paused) pause(true);
  }
  if (mode === "game") {
    const { pc, block, length } = world.trace((t / 3000) % 1);
    $("trace").textContent = `$${pc.toString(16)}  ${block?.rows[0][2] ?? ""}   ${length} blocks this frame`;
  }
  if ($("lab").hidden) return;
  const db = (v) => (10 * Math.log10(Math.max(v, 1e-6))).toFixed(1) + " dB";
  $("with").textContent = db(L[14]);
  $("without").textContent = db(L[15]);
  $("pitch").textContent = L[16].toFixed(1) + " Hz";
  $("bowNow").textContent = `${Math.abs(L[17]).toFixed(2)} m/s ${L[17] < 0 ? "up" : "down"}, ${L[18].toFixed(2)} N`;
  const ago = sound.looks.at(-60)?.look;
  if (ago && L[0] > ago[0]) $("slips").textContent = ((L[20] - ago[20]) / (L[0] - ago[0]) / L[16]).toFixed(2);
  $("clock").textContent = L[0].toFixed(1) + " s" + (L[12] ? `, ${L[12]} samples clipped` : "");
  const { width: w, height: h } = scope.canvas;
  scope.clearRect(0, 0, w, h);
  scope.strokeStyle = "#e9b45c";
  scope.lineWidth = 2;
  scope.beginPath();
  const ls = sound.looks.slice(-300);
  const top = Math.max(0.01, ...ls.map((l) => l.look[8]));
  ls.forEach((l, i) => scope.lineTo((i / 299) * w, h - 3 - (l.look[8] / top) * (h - 6)));
  scope.stroke();
}

// ---- controls

function pause(on) {
  paused = on;
  $("pause").textContent = on ? "Continue" : "Pause";
  return sound.pause(on); // settles once the clock really stands
}
const number = (id) => +$(id).value;
const WHO = { chip: [1, 0, 0], wood: [0, 1, 0], bow: [0, 0, 1], all: [0.35, 0.35, 0.8] };
// the musical states as the instrument knows them: name and four shares of a feeling
const STATES = (() => {
  const w = new WebAssembly.Instance(new WebAssembly.Module(sound.binary)).exports;
  const [at, size] = [w.states_at(), w.states()]; // may move the memory, so first
  const text = new TextDecoder().decode(new Uint8Array(w.memory.buffer, at, size));
  return text.split("\n").map((l) => l.split("\t")).map(([name, ...feel]) => ({ name, feel: feel.map(Number) }));
})();
for (const [id, first] of [["state219", ""], ["gameState", "of their own"], ["feelState", "as learned"]])
  $(id).innerHTML = (first && `<option value="0">${first}</option>`) + STATES.map((s, i) => `<option value="${i + 1}">${s.name}</option>`).join("");
$("state219").onchange = () => play("state");
$("varied").onclick = () => ((seed = (seed + 1) % 1000000), ($("seed").value = seed), play("state"));
const invent = () => sound.act(DO.improvise, +$("invent").checked, +$("gameState").value, 0);
$("gameState").onchange = invent;
$("feelState").onchange = () => {
  const feel = STATES[$("feelState").value - 1]?.feel || [0, 0, 0, 0];
  const dials = [...document.querySelectorAll("[data-feel]")];
  feel.forEach((v, i) => (dials[i].value = Math.round(100 * v)));
  dials[0].onchange();
};
const SEND = {
  who: (v) => v !== "staged" && sound.act(DO.levels, ...WHO[v]),
  body: () => sound.act(DO.body, +value("body"), number("rosin"), 0),
  rosin: () => SEND.body(),
  force: () => sound.act(DO.touch, number("force"), number("speed"), number("contact") / 100),
  speed: () => SEND.force(),
  contact: () => SEND.force(),
  openA: () => sound.act(DO.openings, +$("openA").checked, +$("openB").checked, 0),
  openB: () => SEND.openA(),
  phase: () => sound.act(DO.phase, (number("phase") * Math.PI) / 180, +$("scramble").checked, 0),
  scramble: () => SEND.phase(),
  spread: () => sound.act(DO.spread, number("spread") / 9, 0, 0),
  front: () => sound.act(DO.front, number("front") / 100, 0, 0),
  ear: () => sound.act(DO.ear, +value("ear"), 0, 0),
  sway: () => sound.act(DO.sway, +$("sway").checked, 0, 0),
  room: () => sound.act(DO.room, number("room") / 100, 0, 0),
};
const value = (name) => document.querySelector(`input[name=${name}]:checked`)?.value;
const touched = new Set();
// a new start has to hear about every control that was moved
function controls() {
  if (mode === "game" || mode === "music" || mode === "band") return;
  for (const k of new Set([...touched].map((k) => (k === "rosin" ? "body" : k)))) SEND[k]?.(value(k));
  if (listener) sound.act(DO.listener, ...listener, 0);
}
$("lab").addEventListener("input", (e) => {
  const k = e.target.name || e.target.id;
  const o = $(k + "Out");
  if (o) o.textContent = e.target.value + (o.dataset.unit || "");
  if (k === "fifths") {
    closed = value("fifths") === "closed";
    if (mode === "circle" || mode === "comma") play(mode, sound.ms());
    return;
  }
  if (k === "strings") {
    if (mode === "comma") play(mode);
    return;
  }
  if (k === "look") {
    const v = value("look");
    worldBy = v === "staged" ? null : +v;
    return;
  }
  if (k === "drag") return void (bowing = value("drag") === "bow");
  if (k === "seed") return void (seed = clamp(number("seed") | 0, 0, 999999));
  touched.add(k);
  if (k === "who" && value("who") === "staged") return release();
  SEND[k]?.(value(k));
});
function release() {
  touched.clear();
  listener = null;
  $("labForm").reset();
  for (const o of document.querySelectorAll("#lab output[data-unit]")) o.textContent = $(o.id.slice(0, -3)).value + o.dataset.unit;
  worldBy = null;
  bowing = false;
  const other = closed;
  closed = false;
  sound.act(DO.release, 0, 0, 0);
  sound.act(DO.body, mode === "state" ? 0 : 3, 1, 0);
  if (other) play(mode, sound.ms());
}
$("invent").onchange = invent;
$("release").onclick = release;
$("labButton").onclick = () => show("lab", $("lab").hidden);
$("labClose").onclick = () => show("lab", false);
$("pause").onclick = () => pause(!paused);
for (const b of document.querySelectorAll("[data-go]"))
  b.onclick = () => {
    if (b.dataset.go !== "lab") show("lab", false);
    machine = b.dataset.go === "game" ? 1 : 0;
    $("machine").value = 0;
    worldBy = null;
    play(b.dataset.go);
  };
$("acts").innerHTML = ACT_NAMES.map((n, i) => `<button type="button" data-act="${i}" title="${n}"><span>${n}</span></button>`).join("");
$("acts").onclick = (e) => {
  const b = e.target.closest("[data-act]");
  if (b) play("circle", ACTS[b.dataset.act]);
};
$("machine").oninput = () => {
  machine = 1 - number("machine") / 100;
  levels();
};
$("again").onclick = () => play("game");
$("shield").onpointerdown = (e) => {
  e.preventDefault();
  pulse = true;
};
$("replay").onclick = () => {
  // the same piece, seed and actions; only the clock is new
  const deeds = sound.deeds.slice();
  sound.start(sound.piece, sound.seed, sound.from);
  water?.reset();
  let i = 0;
  const id = sound.id;
  (function next() {
    if (sound.id !== id) return;
    while (i < deeds.length && deeds[i][0] <= sound.ms() + 40) sound.repeat(deeds[i++]);
    if (i < deeds.length) setTimeout(next, 15);
  })();
};
// inside somebody else's page a download goes nowhere
$("wav").hidden = self !== top;
$("wav").onclick = async () => {
  const b = $("wav");
  b.disabled = true;
  try {
    const file = await sound.again((u) => (b.textContent = `Rendering ${Math.round(100 * u)} %`));
    const a = document.createElement("a");
    a.href = URL.createObjectURL(file);
    a.download = `strada-${seed}.wav`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  } catch (e) {
    $("trouble").textContent = "The take could not be rendered: " + e.message;
    show("trouble", true);
  }
  b.disabled = false;
  b.textContent = "Save take as WAV";
};

$("water").innerHTML = VIEWS.map((v, i) => `<option value="${i}">${v}</option>`).join("");
$("water").onchange = () => {
  chosen = true;
  $("auto").checked = false;
  turnTo(number("water"));
};
$("auto").onchange = () => (turned = performance.now() - 20000);
for (const b of document.querySelectorAll("[data-file]")) b.onclick = () => $("file").click();
$("file").onchange = () => {
  if ($("file").files[0]) listen($("file").files[0]);
  $("file").value = "";
};
$("tab").onclick = () => onDesk((d) => d.listenIn());
$("teach").onclick = () => onDesk((d) => d.learnTab());
$("tab").hidden = !navigator.mediaDevices?.getDisplayMedia;
$("fade").oninput = () => {
  desk.fade = number("fade") / 100;
  desk.mix();
};
$("only").onchange = () => {
  desk.only = $("only").checked;
  if (desk.only) desk.split = $("split").checked = false;
  desk.cue(desk.place());
};
$("split").onchange = () => {
  desk.split = $("split").checked;
  desk.mix();
};
$("decks").addEventListener("change", (e) => e.target.name === "deck" && desk.perform());
$("strip").onchange = () => desk.cue(number("strip"));
$("practise").onclick = () => {
  if (desk.loop) return desk.rest();
  const t = desk.place() * 100;
  desk.practise(t - 400, t + 400);
};
$("all").onclick = () => (desk.whole && desk.coach ? desk.rest() : desk.practiseAll());
$("figures").onclick = (e) => {
  const b = e.target.closest("[data-from]");
  if (b) desk.practise(+b.dataset.from, Math.min(+b.dataset.to, +b.dataset.from + 1200));
};
$("before").onchange = () => {
  desk.writes = $("before").checked ? desk.plain : desk.better || desk.plain;
  desk.enter();
};
$("recall").onclick = () => onDesk((d) => d.remember((d.kept || d.rows).slice(), `${d.name}, from memory`));
$("save").onclick = () => desk.save();
// ---- songs kept by the server, as rows in lance-graph: only where there is one that
// keeps any, and only for whoever has its key
const shelf = {
  there: false,
  songs: [],
  async ask(path, body) {
    const key = localStorage.getItem("strada-key") || "";
    const r = await fetch(path, { method: body ? "POST" : "GET", body, headers: { Authorization: `Bearer ${key}` } });
    if (r.status === 401) {
      const given = prompt(key ? "That was not the key. The key of this server:" : "The key of this server:");
      if (!given) throw Error("Without the key nothing can be kept or opened here.");
      localStorage.setItem("strada-key", given.trim());
      return this.ask(path, body);
    }
    if (!r.ok) throw Error((await r.text()) || "The server did not answer.");
    return r;
  },
  // is there a server that keeps songs? It says so without a key
  async look() {
    if (this.asked || !location.protocol.startsWith("http")) return;
    this.asked = true;
    const r = await fetch("/songs").catch(() => null);
    this.there = r?.status === 401;
    if (this.there && localStorage.getItem("strada-key")) await this.list().catch(() => {});
  },
  async list() {
    const all = new DataView(await (await this.ask("/songs")).arrayBuffer());
    this.songs = [];
    for (let at = 0; at < all.byteLength; at += 524) {
      const first = new Uint8Array(all.buffer, at + 12, 512);
      const letters = [3, 4, 5, 6, 7, 8, 9, 10, 11].flatMap((f) => [...first.subarray(16 * f + 4, 16 * f + 16)]);
      const title = new TextDecoder().decode(new Uint8Array(letters.slice(0, [...letters, 0].indexOf(0))));
      this.songs.push({ id: all.getUint32(at, true), notes: all.getUint32(at + 4, true), title: title || "Without a title" });
    }
    const one = (text, value) => Object.assign(document.createElement("option"), { textContent: text, value });
    $("songs").replaceChildren(one(this.songs.length ? "Choose one" : "None yet", ""), ...this.songs.map((s) => one(`${s.title}, ${s.notes} notes`, s.id)));
  },
};
$("keep").onclick = () =>
  onDesk(async (d) => {
    const title = prompt("What is it called?", d.name.replace(/, from memory$/, ""));
    if (!title) return;
    d.name = title.trim();
    await shelf.ask("/songs", d.known());
    await shelf.list();
    $("keep").textContent = "Kept";
    setTimeout(() => ($("keep").textContent = "Keep it in lance-graph"), 2500);
  });
$("songs").onfocus = () => shelf.songs.length || onDesk(() => shelf.list());
$("songs").onchange = () =>
  onDesk(async (d) => {
    const song = shelf.songs.find((s) => s.id === +$("songs").value);
    if (song) d.remember(new Uint8Array(await (await shelf.ask(`/songs/${song.id}`)).arrayBuffer()), song.title);
  });
$("carry").onclick = () => onDesk((d) => d.carry());
for (const f of document.querySelectorAll("[data-feel]")) f.onchange = () => (($("rotor").textContent = f.max === "25" ? f.value / 100 : $("rotor").textContent), desk.feel(...[...document.querySelectorAll("[data-feel]")].map((f) => f.value / 100)));
$("monitor").onclick = (e) => {
  const b = $("monitor").getBoundingClientRect();
  if (desk?.tape) desk.cue(desk.place() + ((e.clientX - b.left) / b.width - 0.5) * 6);
};
ondragover = (e) => e.preventDefault();
ondrop = (e) => {
  e.preventDefault();
  if (e.dataTransfer.files[0]) listen(e.dataTransfer.files[0]);
};
const wide = () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.())?.catch(() => {});
$("full").onclick = wide;
// after a while only the water is left
let idle = 0;
const awake = () => {
  document.body.classList.remove("idle");
  clearTimeout(idle);
  idle = setTimeout(() => {
    if (!paused && mode !== "title" && mode !== "game" && ((mode !== "music" && mode !== "band") || document.fullscreenElement) && $("lab").hidden && !document.activeElement?.matches("select, input")) document.body.classList.add("idle");
  }, 4000);
};
for (const e of ["pointermove", "pointerdown", "keydown"]) addEventListener(e, awake);

// ---- hand

let held = null,
  listener = null;
const at = (e) => {
  const b = canvas.getBoundingClientRect();
  return [((e.clientX - b.left) / b.width) * 2 - 1, 1 - ((e.clientY - b.top) / b.height) * 2, b.width];
};
canvas.onpointerdown = (e) => {
  if (mode === "title" || mode === "music" || mode === "band" || (mode !== "game" && show0)) return;
  canvas.setPointerCapture(e.pointerId);
  held = { x: e.clientX, t: e.timeStamp, v: 0 };
  move(e);
};
canvas.onpointermove = (e) => held && move(e);
canvas.onpointerup = canvas.onpointercancel = () => {
  if (bowing && held && mode !== "game") sound.act(DO.hand, held.hz || 440, 0, 0);
  held = goal = null;
};
canvas.ondblclick = () => {
  if (mode === "circle") {
    listener = null;
    sound.act(DO.release, 0, 0, 0);
    controls();
  }
};
function move(e) {
  const [x, y, w] = at(e);
  if (mode === "game") {
    // the ship follows the finger over the water
    const p = water?.seen && water.touch(x, y, water.seen);
    if (p) goal = [clamp((p[0] / 3.3) * 160 + 160, 0, 319), clamp(((p[1] - 0.15) / 4.4) * 200, 0, 199)];
  } else if (bowing) {
    // across is the bow, up is the pitch
    const dt = Math.max(4, e.timeStamp - held.t);
    const v = ((e.clientX - held.x) / w) * (1000 / dt) * 1.1;
    held.v += (v - held.v) * 0.35;
    Object.assign(held, { x: e.clientX, t: e.timeStamp, hz: SCALE[clamp(Math.floor(((y + 1) / 2) * SCALE.length), 0, SCALE.length - 1)], w });
    const press = e.pressure && e.pointerType !== "mouse" ? 0.6 + e.pressure : 1;
    sound.act(DO.hand, held.hz, clamp(held.v, -2, 2), press);
  } else {
    const p = water?.seen && water.touch(x, y, water.seen);
    if (p) {
      listener = [clamp(p[0], -4, 4), clamp(p[1], 0.4, 5.5)];
      sound.act(DO.listener, ...listener, 0);
    }
  }
}
// a hand that stops moving stops the bow
setInterval(() => {
  if (bowing && held && mode !== "game" && performance.now() - held.t > 40) {
    held.v *= 0.5;
    sound.act(DO.hand, held.hz || 440, held.v, Math.abs(held.v) > 0.02 ? 1 : 0);
  }
}, 30);

onkeydown = (e) => {
  if (e.target.closest("input[type=number], input[type=range], input[type=radio], select") || mode === "title") return;
  if (e.code === "KeyP" && !e.repeat) return pause(!paused);
  if (mode !== "game" && !e.repeat && !e.ctrlKey && !e.metaKey && !e.altKey) {
    if (e.code === "KeyF") return wide();
    if (e.code === "KeyN") return ((chosen = true), turnTo((show0 + 1) % VIEWS.length));
    const n = +e.key - 1;
    if (n >= 0 && n < VIEWS.length) return ((chosen = true), turnTo(n));
  }
  if (mode !== "game" || !KEY[e.code] || e.target.closest("button")) return;
  e.preventDefault();
  if (world.r[2] !== 1 && e.code === "Space" && !e.repeat) return play("game");
  keys.add(e.code);
};
onkeyup = (e) => keys.delete(e.code);
onblur = () => keys.clear();

requestAnimationFrame(picture);
