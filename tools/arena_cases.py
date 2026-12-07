#!/usr/bin/env python3
"""Rewrite the Arena block of conformance/cases.toml and the manifest's
resources, from moments of rooms printed by the rules themselves."""
import json, re, subprocess
from pathlib import Path
ROOT = str(Path(__file__).resolve().parent.parent)
RES = ["asphalt","cobble","sand","concrete","brick","crate","container","sandstone","plaster","roof","metal","sky","cloth","wood","paving","house_plaster","house_brick"]

def moment(seed, ms, buy=False):
    cmd = ["cargo", "run", "-q", "-p", "arena-rules", "--example", "moment", "--", str(seed), str(ms)] + (["buy"] if buy else [])
    r = subprocess.run(cmd, cwd=f"{ROOT}/modules/arena", capture_output=True, text=True, check=True)
    return dict(l.split(": ", 1) for l in r.stdout.strip().splitlines())

res = "\n".join(f'  {{path = "modules/arena/res/{x}.png", w = 256, h = 256}},' for x in RES)

def case(name, note, w, h, frames, seed=None, ms=None, buy=False, events=(), semantic=None):
    out = [f'[[case]]', f'name = "{name}"'.ljust(52) + f'# {note}', 'module = "arena"', f'width = {w}', f'height = {h}', 'scale = 1', f'frames = {frames}']
    if seed is not None:
        out.append('capabilities = ["net"]')
    out += ['resources = [', res, ']']
    if semantic:
        out.append(f'semantic = "{semantic}"')
    if seed is not None:
        m = moment(seed, ms, buy)
        out += ['fetch = [',
                f'  {{url = "http://localhost:8080/_vy/room/arena/join", hex = "{m["join"]}"}},',
                f'  {{url = "http://localhost:8080/_vy/room/arena/sync", hex = "{m["sync"]}"}},',
                ']', 'events = [']
        out += [f'  {e}' for e in events]
        out.append(']')
    return "\n".join(out) + "\n"

JOIN = '{kind = "fetch_done", after_frames = 48},'
SYNC = '{kind = "fetch_done", after_frames = 2},'
def click(x, y, after):
    return [f'{{kind = "pointer_down", x = {x}, y = {y}, after_frames = {after}}},', f'{{kind = "pointer_up", x = {x}, y = {y}, after_frames = 0}},']

head = '''# arena: exempelsidan Arena (modules/arena) – ett spel i förstaperson för två lag om fem i ett rum på
# servern (docs/multiplayer/README.md), ritat genom 3D-lagret (ABI 1.1) och styrt med låst mus (ABI 1.2,
# SPEC bilaga E). Sidan räknar fram sina modeller, en per frame, och ber sin server om ett rum när den
# bana den börjar på går att rita (47 frames), gör sedan sina ljud, ett per frame (22 frames, ABI 1.3,
# SPEC bilaga F; headless spelas ingenting), och sedan de andra banornas modeller (17 frames var);
# servern bestämmer allt.
# Headless finns ingen server: utan inspelade svar nekas fetch_begin och sidan säger det; med dem svarar
# "servern" som en gjorde i ett ögonblick av en match. Svaren är utskrivna av reglerna själva:
#   (cd modules/arena && cargo run -p arena-rules --example moment -- <frö> <ms> [buy])
# är rummet med fröet efter så många ms, med en spelare som står still på sin startplats och nio bottar
# (med buy har spelaren köpt karbin, väst och hjälm). `join` är svaret på sidans begäran att komma in
# (biljett, plats 0, rumskoden PROV) och `sync` svaret på dess första fråga. Ett klick låser musen
# (headless ges låset genast, SPEC-E.2.8) och fallets pointer_delta vrider blicken. Sidan begär en ny
# frame hela tiden, så varje fall har ett bestämt antal frames; rummets klocka går med dem, så figurerna
# hinner röra sig några steg och ritas mitt i dem.
#   python3 tools/arena_cases.py
# skriver om det här blocket när trådformatet eller banorna ändras.

'''
cases = [
    case("arena-1280x800@1", "ingen server: rutan som säger att sidan inte når den", 1280, 800, 52, semantic="arena"),
    case("arena-1280x800@1-kop", "Hamnen i köptiden (frö 3, 2,5 s): startplatsen, butiken öppen", 1280, 800, 58, 3, 2500, semantic="arena-kop",
         events=[JOIN + "         # 47 frames bygger modellerna; den fyrtioåttonde ber om ett rum", SYNC + "          # svaret på första frågan: rummets läge",
                 '{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken']),
    case("arena-1280x800@1-runda", "Hamnen när rundan just börjat (frö 3, 7,2 s): musen låst, blicken längs gården där laget springer ut", 1280, 800, 64, 3, 7200,
         events=[JOIN, SYNC] + click(640, 400, 2) + ['{kind = "pointer_delta", dx = 3300, dy = 60, after_frames = 1},   # en knapp kvarts varv åt höger']),
    case("arena-1280x800@1-ruinen", "Ruinen i köptiden med karbin, väst och hjälm (frö 1, 2,5 s): sidan bygger först Hamnens modeller och sina ljud, så Ruinens kommer sist", 1280, 800, 118, 1, 2500, buy=True,
         events=[JOIN, SYNC] + click(640, 400, 62) + ['{kind = "pointer_delta", dx = 2000, dy = -200, after_frames = 1},']),
    case("arena-1280x800@1-kvarteret", "Kvarteret i köptiden (frö 2, 2,5 s): husen med fönster, laget vid starten", 1280, 800, 102, 2, 2500,
         events=[JOIN, SYNC] + click(640, 400, 44) + ['{kind = "pointer_delta", dx = -2500, dy = -300, after_frames = 1},']),
    case("arena-800x600@1-tabell", "Kvarteret (frö 2, 30 s) i ett mindre fönster: Tab under låset visar ställningen (SPEC-E.2.6)", 800, 600, 102, 2, 30000,
         events=[JOIN, SYNC] + click(400, 300, 44) + ['{kind = "key_down", code = 43, after_frames = 1},  # Tab är sidans medan musen är låst']),
]
p = f"{ROOT}/conformance/cases.toml"
s = open(p, encoding="utf-8").read()
a = s.index("# arena: exempelsidan Arena")
open(p, "w", encoding="utf-8").write(s[:a] + head + "\n".join(cases))

p = f"{ROOT}/conformance/manifests/arena.json"
s = open(p, encoding="utf-8").read()
a = s.index('  "resources": [')
b = s.index('  ],', a)
lines = ",\n".join(f'    {{"path": "../../modules/arena/res/{x}.png", "mime": "image/png", "w": 256, "h": 256}}' for x in RES)
s = s[:a] + '  "resources": [\n' + lines + "\n" + s[b:]
open(p, "w", encoding="utf-8").write(s)
print("ok")
