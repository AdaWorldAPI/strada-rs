"""Pack the instrument, the water and the guest game into one offline file.

    python web/build.py            writes dist/strada.html

Needs Rust (the toolchain file says which), a C++ compiler for SLEIGH and
py65 1.2.0. C64-rs is fetched at the revision below; its assembler, lifter,
graph and bitmap code are run or included as they are.
"""

import base64
import json
import os
from pathlib import Path
import subprocess as sp
import sys

C64_RS = "https://github.com/AdaWorldAPI/C64-rs"
REVISION = "6a966fe4824ca85a8e833851c3a4d9bf87b15195"
root = Path(__file__).resolve().parent.parent
web, dist = root / "web", root / "dist"
guest = root / "target" / "c64-rs"
star = guest / "examples" / "starwake"


def run(*args, cwd=root, **kw):
    sp.run(args, cwd=cwd, check=True, **kw)


def lift():
    """The guest: assembled and lifted by C64-rs itself."""
    head = ""
    if (guest / ".git").exists():
        head = sp.check_output(["git", "rev-parse", "HEAD"], cwd=guest, text=True).strip()
    if head != REVISION:
        guest.mkdir(parents=True, exist_ok=True)
        run("git", "init", "-q", cwd=guest)
        run("git", "fetch", "-q", "--depth", "1", C64_RS, REVISION, cwd=guest)
        run("git", "checkout", "-q", "--force", REVISION, cwd=guest)
    if not (star / "out" / "lift.jsonl").exists():
        run(sys.executable, "assemble.py", cwd=star)
        part = star / "out" / "lift.part"
        with part.open("wb") as out:
            cargo = ["cargo", "run", "-q", "-p", "c64-lift", "--example", "starwake", "--"]
            run(*cargo, str(star / "out" / "code.prg"), cwd=guest, stdout=out)
        part.rename(star / "out" / "lift.jsonl")


def coded(path):
    return base64.b64encode(path.read_bytes()).decode()


lift()
run("cargo", "build", "--release", "-p", "strada-web", "--target", "wasm32-unknown-unknown")
target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target"))
wasm = target / "wasm32-unknown-unknown" / "release" / "strada_web.wasm"
rows = [json.loads(r) for r in (star / "out" / "lift.jsonl").read_text().splitlines()]
script = "\n".join(
    [
        "'use strict';",
        f'const cartridge = "{coded(star / "out" / "blank.prg")}";',
        f'const instrument = "{coded(wasm)}";',
        f"const labels = {(star / 'out' / 'labels.json').read_text()};",
        f"const rows = {json.dumps(rows, separators=(',', ':'))};",
        "const unpack = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));",
        f"// C64-rs {REVISION[:12]}, examples/starwake/graph.js",
        "const lifted = (() => {",
        (star / "graph.js").read_text(),
        "return { machine }; })();",
        f"// C64-rs {REVISION[:12]}, examples/starwake/stage.js, drawing into a canvas of its own",
        "const vic = ((document) => {",
        (star / "stage.js").read_text(),
        "return { bake, draw, canvas }; })((() => {",
        "  const own = Object.assign(document.createElement('canvas'), { width: 320, height: 200 });",
        "  return { querySelector: () => own, createElement: (t) => document.createElement(t) };",
        "})());",
        *((web / f"{name}.js").read_text() for name in ["engine", "water", "world", "desk", "band", "say", "app"]),
    ]
)
assert "</script" not in script
dist.mkdir(exist_ok=True)
page = (web / "index.html").read_text().replace("/* bundle */", script)
(dist / "strada.html").write_text(page)
print(f"dist/strada.html  {len(page) / 1024:.0f} KiB, instrument {wasm.stat().st_size / 1024:.0f} KiB")
