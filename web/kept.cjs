// A song is learnt, kept by the server in lance-graph, the server is started anew, and
// the song is there. Needs a built server: node web/kept.cjs [path of strada-server]
const { chromium } = require("playwright"),
  assert = require("assert"),
  { spawn } = require("child_process"),
  fs = require("fs"),
  os = require("os"),
  path = require("path");
const { fiddler } = require("./test.cjs");
const root = path.join(__dirname, "..");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "strada-"));
const env = { ...process.env, PORT: "8123", STRADA_PAGE: path.join(root, "dist/strada.html"), STRADA_KEEP: dir, STRADA_KEY: "open sesame" };
const url = "http://localhost:8123/";
let server;
const up = async () => {
  server = spawn(process.argv[2] || path.join(root, "server/target/release/strada-server"), { env, stdio: "inherit" });
  for (let i = 0; i < 100; i++) {
    if (await fetch(url + "health").then((r) => r.ok, () => false)) return;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw Error("The server did not start.");
};
const down = () => new Promise((r) => (server.on("exit", r), server.kill("SIGTERM")));
(async () => {
  await up();
  const browser = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const open = async () => {
    const page = await browser.newPage();
    await page.goto(url);
    await page.evaluate(() => (quality = 0.25));
    return page;
  };
  // nobody without the key, and nothing that is no song
  assert.equal((await fetch(url + "songs")).status, 401);
  assert.equal((await fetch(url + "songs", { headers: { Authorization: "Bearer guess" } })).status, 401);
  const key = { Authorization: "Bearer open sesame" };
  assert.equal((await fetch(url + "songs", { method: "POST", headers: key, body: new Uint8Array(2048) })).status, 422);
  let page = await open();
  page.on("dialog", (d) => d.accept(/key/i.test(d.message()) ? "open sesame" : "Über Wasser"));
  await page.evaluate(fiddler);
  await page.waitForFunction(() => desk.lanes && shelf.there, null, { timeout: 60000 });
  await page.evaluate(() => $("keep").onclick());
  await page.waitForFunction(() => shelf.songs.length === 1, null, { timeout: 20000 });
  const notes = await page.evaluate(() => desk.rows.length / 512 - 1);
  await page.close();
  await down();
  await up();
  page = await open();
  page.on("dialog", (d) => d.accept("open sesame"));
  await page.evaluate(() => (enter("music"), (desk ??= new Desk(sound)), shelf.look()));
  await page.evaluate(() => shelf.list());
  assert.deepEqual(await page.evaluate(() => shelf.songs.map((s) => [s.title, s.notes])), [["Über Wasser", notes]]);
  await page.evaluate(() => (($("songs").value = shelf.songs[0].id), $("songs").onchange()));
  await page.waitForFunction(() => desk.kept && desk.place() > 1 && $("name").textContent === "Über Wasser", null, { timeout: 30000 });
  console.log(`ok     a song of ${notes} notes is still there after the server was started anew`);
  await browser.close();
  await down();
  fs.rmSync(dir, { recursive: true });
})().catch((e) => {
  console.error(e);
  server?.kill();
  process.exit(1);
});
