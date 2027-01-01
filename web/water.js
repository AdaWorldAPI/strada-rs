// The picture. Nothing in it reacts to the finished sound. It is drawn from what
// was measured on the way: the complex partials that leave each instrument, the
// bow, and the places of openings and listener.
//
// The water shows the sound field itself, slowed down. Every wave keeps its true
// length, c / f in metres, and runs at SLOW metres a second instead of 343. A point
// at distance r shows what the source sent out r / SLOW seconds ago, so an attack
// can be watched leaving. Interference depends on lengths only and is therefore
// the one that is heard. Three things are not acoustics: waves fade with the square
// root of the distance as they do on water, brightness is exposed like a camera,
// and high partials are drawn lower than they are.
const SLOW = 1.15,
  COLUMNS = 1024,
  VOICES = 3,
  ROWS = 4 * VOICES;

const quad = `#version 300 es
in vec2 p; out vec2 q; void main(){ q = p; gl_Position = vec4(p, 0., 1.); }`;

const fieldShader = `#version 300 es
precision highp float; precision highp sampler2D;
in vec2 q; out vec4 o;
uniform sampler2D past; uniform float head, seconds;
uniform vec4 src[4];   // x, z, voice, strength
uniform float turn[4]; // phase of the source
uniform vec4 area;     // centre x, z, half width, half depth
const float SLOW = ${SLOW.toFixed(3)};
vec4 at(float t, int row){
  float i = floor(t); float u = t - i; int c = int(mod(i, ${COLUMNS}.));
  return mix(texelFetch(past, ivec2(c, row), 0), texelFetch(past, ivec2((c + 1) % ${COLUMNS}, row), 0), u);
}
void main(){
  vec2 p = area.xy + q * area.zw;
  float h = 0., bright = 0., low = 0.;
  vec2 pair[6]; for (int k = 0; k < 6; k++) pair[k] = vec2(0.);
  for (int s = 0; s < 4; s++) {
    if (src[s].w <= 0.) continue;
    float r = length(p - src[s].xy);
    float back = r / SLOW;
    if (back > seconds) continue;
    float t = head - back * 100.;
    int row = int(src[s].z) * 4;
    vec4 info = at(t, row + 3);
    float a = src[s].w / sqrt(r + .12) * smoothstep(seconds, seconds * .7, back);
    for (int k = 0; k < 6; k++) {
      vec4 two = at(t, row + k / 2);
      vec2 z = (k & 1) == 0 ? two.xy : two.zw;
      float ph = float(k + 1) * info.x + turn[s];
      vec2 e = vec2(cos(ph), sin(ph));
      vec2 w = a * vec2(z.x * e.x - z.y * e.y, z.x * e.y + z.y * e.x);
      float tall = 1. / float(k + 1);
      h += w.x * tall;
      // the two openings share their source and add before squaring
      if (s < 2) pair[k] += w; else { bright += dot(w, w); if (k < 2) low += dot(w, w); }
    }
  }
  for (int k = 0; k < 6; k++) { float i = dot(pair[k], pair[k]); bright += i; if (k < 2) low += i; }
  o = vec4(h, bright, low, 1.);
}`;

const sceneShader = `#version 300 es
precision highp float; precision highp sampler2D;
in vec2 q; out vec4 o;
uniform sampler2D field; uniform vec4 area; uniform vec2 px;
uniform vec3 eye, aim; uniform float lens, aspect, time;
uniform vec4 gap;      // openings: centre x, centre z, distance, size
uniform vec2 open;     // light of the two openings
uniform vec3 voices;   // loudness of the three players
uniform vec4 string;   // corner, swing, light, rosin
uniform vec2 you; uniform float seen;
uniform float steps, beat, gold, haze;
uniform vec4 lamp[7]; uniform vec3 tint[7];
const vec3 GOLD = vec3(1., .60, .20), CYAN = vec3(.35, .80, .95);
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }

// one sound hole: a leaning stem that swells in the middle, curls over at both ends
// and closes in an eye, the lower one larger
float hole(vec2 p){
  vec2 a = vec2(-.045, .22), b = vec2(.045, .78);
  float u = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0., 1.);
  float stem = length(p - a - u * (b - a)) - mix(.009, .024, 1. - pow(abs(2. * u - 1.), 1.7));
  vec2 t = p - vec2(.112, .792), l = p - vec2(-.120, .206);
  float curl = t.y > -.01 ? abs(length(t) - .068) - .010 : 9.;
  curl = min(curl, l.y < .012 ? abs(length(l) - .076) - .010 : 9.);
  float eyes = min(length(p - vec2(.166, .775)) - .030, length(p - vec2(-.180, .228)) - .039);
  float nick = length(vec2(max(abs(p.x) - .034, 0.), p.y - .5)) - .005;
  return min(min(stem, curl), min(eyes, nick));
}
vec3 holes(vec2 p){
  vec3 c = vec3(0.);
  for (int i = 0; i < 2; i++) {
    float side = i == 0 ? -1. : 1.;
    float d = hole(vec2(side * (p.x - gap.x - side * .5 * gap.z) , p.y - .04 * gap.w) / gap.w) * gap.w;
    float l = open[i];
    d = max(d, 0.);
    c += l * (GOLD * (.030 / (d + .028) * exp(-d * 2.1) + .9 * exp(-d * 46.)) + vec3(1., .86, .62) * 1.5 * exp(-d * 190.));
  }
  return c;
}
// the string with the corner that runs round it once a period
vec3 wire(vec2 p){
  float v = (p.y - .02) / 1.75;
  if (v < 0. || v > 1. || string.z <= 0.) return vec3(0.);
  float u = string.x < .5 ? 2. * string.x : 2. - 2. * string.x;
  float side = string.x < .5 ? 1. : -1.;
  float top = 4. * u * (1. - u) * string.y * side;
  float x = v < u ? top * v / max(u, 1e-3) : top * (1. - v) / max(1. - u, 1e-3);
  float d = abs(p.x - gap.x - x);
  return string.z * vec3(1., .90, .74) * (.9 * exp(-d * 420.) + .0016 / (d + .008)) * smoothstep(0., .03, v) * smoothstep(1., .9, v);
}
// twelve fifths round the octave; pure ones overshoot by 7 degrees
vec3 ring(vec2 p){
  if (steps < 0.) return vec3(0.);
  p -= vec2(0., 2.55);
  vec3 c = vec3(0.);
  float r = length(p), a = atan(p.x, p.y);
  float done = clamp(steps / 12., 0., 1.);
  c += GOLD * .05 * exp(-abs(r - 1.5) * 60.) * done;
  for (int n = 0; n <= 12; n++) {
    float here = clamp(steps - float(n) + 1., 0., 1.);
    if (here <= 0.) break;
    float ang = float(n) * ${(Math.log2(1.5) * 2 * Math.PI).toFixed(7)};
    vec2 s = 1.5 * vec2(sin(ang), cos(ang));
    float d = length(p - s);
    float last = (n == 0 || n == 12) ? 1. + 2.2 * beat * step(12., steps) : 1.;
    vec3 t = n == 12 ? CYAN : GOLD;
    c += here * t * last * (.0011 / (d * d + .0007) * .55 + .006 / (d + .05));
  }
  return c;
}
vec3 sky(vec3 dir, float mirror){
  float up = max(dir.y, 0.);
  float all = voices.x + voices.y + voices.z;
  vec3 c = mix(vec3(.016, .024, .052), vec3(.0025, .0035, .012), smoothstep(0., .5, up));
  c += (vec3(.10, .050, .020) * (.25 + .6 * all) + CYAN * .012) * exp(-up * 15.);
  if (mirror < .5) {
    vec2 g = vec2(atan(dir.x, -dir.z) * 90., dir.y * 90.);
    vec2 cell = floor(g); float s = hash(cell);
    if (s > .972) c += vec3(.75, .82, 1.) * .5 * smoothstep(.22, .0, length(fract(g) - .5 - .25 * vec2(hash(cell + 3.) - .5, hash(cell + 7.) - .5))) * smoothstep(.02, .25, up) * (.5 + .5 * sin(time * (1. + 3. * s) + 40. * s));
  }
  return c;
}
// what stands on the water, each in its own plane, seen no further than far
vec3 things(vec3 from, vec3 dir, float far){
  vec3 c = vec3(0.);
  float t = (gap.y - from.z) / dir.z;
  if (t > 0. && t < far) { vec3 h = from + dir * t; if (h.y > -.02) c += holes(h.xy) + wire(h.xy); }
  t = (-1.6 - from.z) / dir.z;
  if (t > 0. && t < far) {
    vec3 h = from + dir * t;
    for (int i = 0; i < 2; i++) {
      float l = i == 0 ? voices.y : voices.z;
      float x = h.x - (i == 0 ? -3.1 : 3.1);
      float tall = smoothstep(2.3, .2, h.y) * step(0., h.y);
      c += l * tall * (i == 0 ? vec3(1., .48, .16) : vec3(.95, .72, .42)) * (.9 * exp(-abs(x) * 40.) + .020 / (abs(x) + .03) * exp(-abs(x) * 1.4));
    }
  }
  t = (-4.5 - from.z) / dir.z;
  if (t > 0. && t < far) { vec3 h = from + dir * t; if (h.y > 0.) c += ring(h.xy); }
  for (int i = 0; i < 7; i++) {
    if (lamp[i].w <= 0.) continue;
    vec3 to = lamp[i].xyz - from; float along = max(dot(to, dir), 0.);
    float d = length(to - dir * along);
    c += lamp[i].w * tint[i] * (.0034 / (d * d + .0026) + .014 / (d + .07) * exp(-d * 1.5));
  }
  return c;
}
// heights in metres: a loud first partial lifts the water by about two centimetres
float water(vec2 p){ return .020 * texture(field, (p - area.xy) / area.zw * .5 + .5).x; }
void main(){
  vec3 f = normalize(aim - eye), r = normalize(cross(f, vec3(0., 1., 0.))), u = cross(r, f);
  vec3 dir = normalize(f * lens + r * q.x * aspect + u * q.y);
  vec3 c;
  if (dir.y > -.0005) c = sky(dir, 0.) + things(eye, dir, 1e4);
  else {
    float t = -eye.y / dir.y;
    vec3 p = eye + dir * t;
    vec2 uv = (p.xz - area.xy) / area.zw;
    float inside = smoothstep(1., .82, max(abs(uv.x), abs(uv.y)));
    vec2 e = vec2(max(1.5 * px.x, .0026 * t), 0.);
    vec2 slope = inside * vec2(water(p.xz + e.xy) - water(p.xz - e.xy), water(p.xz + e.yx) - water(p.xz - e.yx)) / (2. * e.x);
    vec4 w = texture(field, uv * .5 + .5) * inside;
    vec2 g = vec2(max(2.6 * px.x, .0040 * t), 0.);
    float bend = inside * (water(p.xz + g.xy) + water(p.xz - g.xy) + water(p.xz + g.yx) + water(p.xz - g.yx) - .080 * w.x) / (g.x * g.x);
    // a breath of wind so that silence is not a mirror
    vec2 b = p.xz * 2.1;
    slope += .007 * vec2(sin(b.x * 1.3 + b.y * .7 + time * .9) + .6 * sin(b.y * 2.9 - time * 1.3), cos(b.y * 1.1 - b.x * .9 + time * .7) + .6 * sin(b.x * 3.1 + time * 1.1));
    float soft = 1. / (1. + .010 * t * t);
    vec3 n = normalize(vec3(-slope.x * soft, 1., -slope.y * soft));
    vec3 m = reflect(dir, n); m.y = abs(m.y) + .002;
    float fres = .03 + .97 * pow(1. - max(dot(n, -dir), 0.), 5.);
    m = normalize(m);
    c = (sky(m, 1.) + things(p, m, 1e4)) * (.10 + .90 * fres);
    // light carried by the water where the waves are strong, gold where they focus
    float glow = w.y / (.35 + w.y);
    c += mix(CYAN * .5, GOLD, w.z / (w.y + 1e-4) * .55) * glow * .085 * (.35 + .65 * gold) * (.55 + .9 * smoothstep(-.1, .5, w.x));
    c += gold * GOLD * .30 * pow(clamp(-bend * .19, 0., 1.), 3.) * smoothstep(.0, .25, w.y);
    // far out the water becomes the foot of the sky
    c = mix(c, sky(normalize(vec3(dir.x, .004, dir.z)), 1.) * .34, smoothstep(haze, 45., t));
    float you_d = length(p.xz - you);
    c += things(eye, dir, t);
    c += seen * CYAN * (.35 * exp(-abs(you_d - .13) * 70.) + .5 * exp(-you_d * 60.));
  }
  c = c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14);
  c = pow(clamp(c, 0., 1.), vec3(1. / 2.2));
  o = vec4(c + (hash(q * 517. + fract(time)) - .5) / 200., 1.);
}`;

// From the old machine to the new world: fewer colours and larger dots, then less so.
const finalShader = `#version 300 es
precision highp float;
in vec2 q; out vec4 o;
uniform sampler2D scene, old; uniform vec2 size; uniform float world, machine;
const vec3 VIC[16] = vec3[16](${[
  "000000", "ffffff", "68372b", "70a4b2", "6f3d86", "588d43", "352879", "b8c76f",
  "6f4f25", "433900", "9a6759", "444444", "6c6c6c", "9ad284", "6c5eb5", "959595",
]
  .map((h) => "vec3(" + h.match(/../g).map((x) => (parseInt(x, 16) / 255).toFixed(4)).join(",") + ")")
  .join(",")});
float bayer(vec2 p){ ivec2 i = ivec2(p) & 3; int a = i.x ^ i.y; return float(((a & 1) << 3) | ((i.y & 1) << 2) | (a & 2) | ((i.y & 2) >> 1)) / 16. - .47; }
void main(){
  vec2 uv = q * .5 + .5;
  vec3 c;
  if (world > .995) c = texture(scene, uv).rgb;
  else {
    float rows = mix(200., size.y, pow(world, 3.));
    vec2 grid = vec2(rows * size.x / size.y * .5, rows);
    grid.x = mix(grid.x, size.x, pow(world, 3.));
    vec2 cell = floor(uv * grid);
    c = texture(scene, (cell + .5) / grid).rgb;
    // the chip has few dark colours: keep the hue and let the dots make the shade
    float grey = dot(c, vec3(.3, .55, .15));
    vec3 lift = clamp(grey + (c - grey) * 2.3, 0., 1.) * 1.05 + bayer(cell) * .17;
    float best = 9.; vec3 near = VIC[0];
    for (int i = 0; i < 16; i++) { vec3 d = lift - VIC[i]; float e = dot(d * d, vec3(.9, 1.2, .7)) + (i == 11 || i == 12 || i == 15 ? .030 : 0.); if (e < best) { best = e; near = VIC[i]; } }
    c = mix(near, c, smoothstep(.15, .9, world));
  }
  if (machine > 0.) {
    // the machine's own picture, in its own proportions, dissolving cell by cell
    float a = size.x / size.y / 1.6;
    vec2 b = q * (a > 1. ? vec2(a, 1.) : vec2(1., 1. / a)) * 1.06;
    vec2 cell = floor((b * .5 + .5) * vec2(40., 25.));
    float s = fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453);
    if (s < machine * 1.02) c = max(abs(b.x), abs(b.y)) < 1. ? texture(old, vec2(b.x, -b.y) * .5 + .5).rgb : VIC[0];
  }
  o = vec4(c, 1.);
}`;

class Water {
  constructor(canvas) {
    const gl = (this.gl = canvas.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "high-performance" }));
    if (!gl) throw Error("This browser has no WebGL 2");
    this.canvas = canvas;
    const full = gl.getExtension("EXT_color_buffer_float") || gl.getExtension("EXT_color_buffer_half_float");
    if (!full) throw Error("This graphics card cannot draw into floating-point textures");
    const shader = (kind, text) => {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
      return s;
    };
    const program = (text) => {
      const p = gl.createProgram();
      gl.attachShader(p, shader(gl.VERTEX_SHADER, quad));
      gl.attachShader(p, shader(gl.FRAGMENT_SHADER, text));
      gl.bindAttribLocation(p, 0, "p");
      gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
      const u = {};
      for (let i = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i--; ) {
        const name = gl.getActiveUniform(p, i).name.replace("[0]", "");
        u[name] = gl.getUniformLocation(p, name);
      }
      return { p, u };
    };
    this.field = program(fieldShader);
    this.scene = program(sceneShader);
    this.last = program(finalShader);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    const texture = (filter) => {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, filter);
      for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
      return t;
    };
    this.past = texture(gl.NEAREST);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, COLUMNS, ROWS);
    this.target = (w, h, format) => {
      const t = texture(gl.LINEAR);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, h);
      const f = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, f);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
      return { t, f, w, h };
    };
    this.cells = 640;
    this.pool = this.target(this.cells, this.cells, gl.RGBA16F);
    this.old = texture(gl.NEAREST);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    this.column = new Float32Array(4 * ROWS);
    this.scale = 1;
    this.reset();
  }
  reset() {
    const gl = this.gl;
    this.first = null; // context time of column 0
    this.head = 0;
    this.expose = [0.03, 0.03, 0.03];
    gl.bindTexture(gl.TEXTURE_2D, this.past);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, COLUMNS, ROWS, gl.RGBA, gl.FLOAT, new Float32Array(COLUMNS * ROWS * 4));
  }
  // one look at the stage, every 10 ms
  remember(at, look) {
    const gl = this.gl,
      c = this.column;
    if (this.first === null) this.first = at;
    const i = Math.round((at - this.first) * 100);
    for (let v = 0; v < VOICES; v++) {
      const o = 16 + 20 * v,
        loud = look[o + 5];
      // exposure follows the player like an eye, quickly into light, slowly into dark
      const e = this.expose;
      e[v] += (Math.max(loud, 0.012) - e[v]) * (loud > e[v] ? 0.05 : 0.004);
      const g = 1 / (e[v] + 0.01);
      for (let k = 0; k < 12; k++) c[16 * v + k] = look[o + 8 + k] * g;
      const turns = look[o + 6] + look[o + 7];
      if (!i) (this.zero ??= [])[v] = turns;
      c[16 * v + 12] = ((look[o + 6] - (this.zero[v] | 0)) + look[o + 7]) * 2 * Math.PI * (SLOW / 343);
      c[16 * v + 13] = loud;
      c[16 * v + 14] = look[o + 1];
      c[16 * v + 15] = 0;
    }
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.past);
    // columns that were skipped hold the latest one too
    for (let k = Math.max(this.head + 1, i - 20); k <= i; k++)
      gl.texSubImage2D(gl.TEXTURE_2D, 0, k % COLUMNS, 0, 1, ROWS, gl.RGBA, gl.FLOAT, c);
    this.head = i;
  }
  machine(image) {
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.old);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
  }
  size(w, h) {
    const gl = this.gl;
    [w, h] = [Math.max(2, w | 0), Math.max(2, h | 0)];
    if (this.view?.w === w && this.view.h === h) return;
    if (this.view) {
      gl.deleteTexture(this.view.t);
      gl.deleteFramebuffer(this.view.f);
    }
    this.canvas.width = w;
    this.canvas.height = h;
    this.view = this.target(w, h, gl.RGBA8);
  }
  // where a place on the canvas (-1..1) meets the water, or null above the horizon
  touch(x, y, s) {
    const sub = (a, b) => a.map((v, i) => v - b[i]),
      unit = (a) => a.map((v) => v / Math.hypot(...a));
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const f = unit(sub(s.aim, s.eye)),
      r = unit(cross(f, [0, 1, 0])),
      u = cross(r, f);
    const d = f.map((v, i) => v * s.lens + r[i] * x * s.aspect + u[i] * y);
    return d[1] < -0.02 ? [s.eye[0] - (d[0] * s.eye[1]) / d[1], s.eye[2] - (d[2] * s.eye[1]) / d[1]] : null;
  }
  draw(now, s) {
    const gl = this.gl;
    const pass = ({ p, u }, to, w, h) => {
      gl.useProgram(p);
      gl.bindFramebuffer(gl.FRAMEBUFFER, to);
      gl.viewport(0, 0, w, h);
      return u;
    };
    const bind = (slot, t) => {
      gl.activeTexture(gl.TEXTURE0 + slot);
      gl.bindTexture(gl.TEXTURE_2D, t);
      return slot;
    };
    const head = this.first === null ? 0 : Math.min(this.head - 1, (now - this.first) * 100);
    const seconds = Math.min(head / 100, COLUMNS / 100 - 1.5);
    let u = pass(this.field, this.pool.f, this.cells, this.cells);
    gl.uniform1i(u.past, bind(0, this.past));
    gl.uniform1f(u.head, Math.max(0, head));
    gl.uniform1f(u.seconds, Math.max(0, seconds));
    gl.uniform4fv(u.src, s.sources);
    gl.uniform1fv(u.turn, s.turns);
    gl.uniform4fv(u.area, s.area);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    u = pass(this.scene, this.view.f, this.view.w, this.view.h);
    gl.uniform1i(u.field, bind(0, this.pool.t));
    gl.uniform4fv(u.area, s.area);
    gl.uniform2f(u.px, (2 * s.area[2]) / this.cells, (2 * s.area[3]) / this.cells);
    gl.uniform3fv(u.eye, s.eye);
    gl.uniform3fv(u.aim, s.aim);
    gl.uniform1f(u.lens, s.lens);
    gl.uniform1f(u.aspect, s.aspect);
    gl.uniform1f(u.time, now % 1000);
    gl.uniform4fv(u.gap, s.gap);
    gl.uniform2fv(u.open, s.open);
    gl.uniform3fv(u.voices, s.voices);
    gl.uniform4fv(u.string, s.string);
    gl.uniform2fv(u.you, s.you);
    gl.uniform1f(u.seen, s.seen);
    gl.uniform1f(u.steps, s.steps);
    gl.uniform1f(u.beat, s.beat);
    gl.uniform1f(u.gold, s.gold);
    gl.uniform1f(u.haze, s.haze);
    gl.uniform4fv(u.lamp, s.lamps);
    gl.uniform3fv(u.tint, s.tints);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    u = pass(this.last, null, this.view.w, this.view.h);
    gl.uniform1i(u.scene, bind(0, this.view.t));
    gl.uniform1i(u.old, bind(1, this.old));
    gl.uniform2f(u.size, this.view.w, this.view.h);
    gl.uniform1f(u.world, s.world);
    gl.uniform1f(u.machine, s.machine);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
