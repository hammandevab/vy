#!/usr/bin/env python3
"""Rewrite the Arena block of conformance/cases.toml and the manifest's
resources, from moments of rooms printed by the rules themselves."""
import json, re, subprocess
from pathlib import Path
ROOT = str(Path(__file__).resolve().parent.parent)
RES = ["asphalt","cobble","sand","concrete","brick","crate","container","sandstone","plaster","roof","metal","sky","wood","paving","house_plaster","house_brick","grass","leaves","hay","rock","hazard","grating","cladding","goods","jungle","forest","water","snow","ice","firs","stands","tents"]

def moment(seed, ms, how=()):
    cmd = ["cargo", "run", "-q", "-p", "arena-rules", "--example", "moment", "--", str(seed), str(ms)] + list(how)
    r = subprocess.run(cmd, cwd=f"{ROOT}/modules/arena", capture_output=True, text=True, check=True)
    return dict(l.split(": ", 1) for l in r.stdout.strip().splitlines())

# Skärgården's own (`modules/arena/src/skar.rs`), as `smide/ny_plats.py` of the smithy lists a place's files (`FILER`, then
# `BYGGDA`): what lies under `skar` is made by `recept/skargarden.toml` there, and the rest is Kullen's.
KULLEN = {"orter.bin": 0, "berg.webp": 1024, "tall.webp": 1024, "gnista.png": 64}
SKAR = {"plats.bin": 0, "mark.bin": 0, "orter.bin": 0, "trad.bin": 0, "sten.bin": 0, "vaxter.bin": 0, "himmel.bin": 0, "hall.webp": 1024,
        "stig.webp": 4, "havsbotten.webp": 1024, "badd-yta.webp": 4, "berg.webp": 1024, "orter.webp": 512, "block.webp": 4, "klippa.webp": 4,
        "ek.webp": 4, "bjork.webp": 4, "ronn.webp": 4, "tall.webp": 1024, "gran.webp": 4, **{f"himmel-{k}.webp": 1024 for k in range(6)},
        "himmel-topp.webp": 512, "himmel-berg.webp": 1024, **{f"himmel-moln-{k}.webp": 1024 for k in range(3)}, "gnista.png": 64,
        "bygg.bin": 0, "snar.webp": 1024, "kort.webp": 1024, "panel.webp": 1024, "virke.webp": 1024, "tak.webp": 1024, "syn.bin": 0, "vader.webp": 4}
FILES = [(f"modules/arena/res/{x}.webp", "image/webp", 512, 512) for x in RES]
for x, w in SKAR.items():
    where = "modules/kullen/res" if x in KULLEN else "modules/arena/res/skar"
    FILES.append((f"{where}/{x}", "image/" + x.rsplit(".", 1)[1] if w else "application/octet-stream", w, w))
FILES += [(f"modules/arena/res/skar/{x}.qoa", "application/octet-stream", 0, 0) for x in ("mas", "vagor")]
# The hands and the weapons made for them (`modules/arena/src/hands.rs`), after every other: the smithy's `vapen/gor.py` makes them.
HANDS = {"hander.vyt": 0, "hander.webp": 1024, "hander-yta.webp": 512, "hander-tyg.webp": 1024, "hander-tyg-yta.webp": 512}
HANDS |= {f"{w}{e}": n // k for w, k in (("pistol", 1), ("karbin", 1), ("kniv", 2)) for e, n in ((".vyt", 0), (".webp", 1024), ("-yta.webp", 512))}
for x, w in HANDS.items():
    FILES.append((f"modules/arena/res/hand/{x}", "image/webp" if w else "application/octet-stream", w, w))
# The two teams' figures (`modules/arena/src/lag.rs`), which the smithy's `lag/gor.py` makes.
def worn(x, ends):
    FILES.extend((f"modules/arena/res/lag/{x}{e}", "image/webp" if w else "application/octet-stream", w, w) for e, w in ((".webp", 1024), ("-yta.webp", 512), *((f"{n}.vyt", 0) for n in ("", "-mellan", "-langt", *ends))))
worn("kustjagare", ("-halsduk", "-hjalm", "-huvud", "-rygg", "-vast"))
worn("skogskarl", ("-halsduk", "-hjalm", "-huvud", "-rygg", "-vast", "-skort", "-topp"))
FILES += [(f"modules/arena/res/hand/{x}-mellan.vyt", "application/octet-stream", 0, 0) for x in ("pistol", "karbin", "kniv")]
# What the factions have on (`lag/dress.py` there): of these the page needs at most two, and not to begin (SPEC-M.4.1).
LATER = len(FILES) + 1
for x in ("infiltratorer", "barbarer", "magiker", "kemister", "cyborger"):
    worn(x, ("-hjalm",))
# What Fjället has of its own (`recept/fjallet.toml`, `MOUNTAIN` in `modules/arena/src/skar.rs`), last of all, and not to begin either: the rest it shares with Skärgården.
FJALL = {"plats.bin": 0, "mark.bin": 0, "trad.bin": 0, "vaxter.bin": 0, "himmel.bin": 0, "sno.webp": 1024, "is-hel.webp": 1024, "is-yta.webp": 8, "gran-sno.webp": 1024,
         **{f"himmel-{k}.webp": 1024 for k in range(6)}, "himmel-topp.webp": 512, "himmel-berg.webp": 1024, **{f"himmel-moln-{k}.webp": 1024 for k in range(3)},
         "bygg.bin": 0, "granbryn.webp": 1024, "granskott.webp": 1024, "syn.bin": 0, "vader.webp": 1024, "berg-fjall.webp": 1024}
for x, w in FJALL.items():
    FILES.append((f"modules/arena/res/fjall/{x}", "image/webp" if w else "application/octet-stream", w, w))
res = "\n".join(f'  {{path = "{p}"' + (f", w = {w}, h = {h}" if w else "") + "}," for p, _, w, h in FILES)
lines = ",\n".join(f'    {{"path": "../../{p}", "mime": "{m}"' + (f', "w": {w}, "h": {h}' if w else "") + "}" for p, m, w, h in FILES)

def listing(rooms):
    """The server's answer to `list`: how many rooms, then for each its
    code, its players and what it says of itself (wire::write_info: the
    version, 2 since Arena 19, then game, map, phase, round, score,
    figures, bots, standing)."""
    out = [len(rooms)]
    for code, players, info in rooms:
        out += [len(code)] + list(code.encode()) + [players, 10, 2] + info
    return out

def case(name, note, w, h, frames, seed=None, ms=None, how=(), events=(), semantic=None, count=None):
    # The room is asked for ten frames later since Arena 19 (JOIN): a case
    # that goes into a room runs ten frames more, and what it shows comes
    # as many frames later.
    if any(e.startswith(JOIN) for e in events):
        frames += 10
    out = [f'[[case]]', f'name = "{name}"'.ljust(52) + f'# {note}', 'module = "arena"', f'width = {w}', f'height = {h}', 'scale = 1', f'frames = {frames}']
    if seed is not None or count is not None:
        out.append('capabilities = ["net"]')
    out += ['resources = [', res, ']']
    if semantic:
        out.append(f'semantic = "{semantic}"')
    if seed is not None:
        m = moment(seed, ms, how)
        out += ['fetch = [',
                f'  {{url = "http://localhost:8080/_vy/room/arena/join", hex = "{m["join"]}"}},',
                f'  {{url = "http://localhost:8080/_vy/room/arena/sync", hex = "{m["sync"]}"}},',
                ']']
    if count is not None:
        # The rooms the server lists (`listing`).
        out += ['fetch = [',
                f'  {{url = "http://localhost:8080/_vy/room/arena/list", hex = "{bytes(count).hex()}"}},',
                ']']
    if events:
        out.append('events = [')
        out += [f'  {e}' for e in events]
        out.append(']')
    return "\n".join(out) + "\n"

ENTER = '{kind = "key_down", code = 40, after_frames = 1},'
JOIN = '{kind = "fetch_done", after_frames = 60},'
SYNC = '{kind = "fetch_done", after_frames = 2},'

head = '''# arena: exempelsidan Arena (modules/arena) – ett spel i förstaperson för två lag om fem i ett rum på
# servern (docs/multiplayer/README.md), ritat genom 3D-lagret (ABI 1.1), från Arena 16 i linjärt ljus med punktljus och glas
# (ABI 1.5, SPEC bilaga H), och styrt med låst mus (ABI 1.2, SPEC bilaga E). Sidan börjar i sin startmeny och ber om ett rum först när spelaren väljer det; Enter i
# menyn är "Spela nu". Under tiden räknar den fram sina modeller, en per frame: när den bana den börjar
# på går att rita (60 frames, Kanalen, från Arena 19) kan den be sin server om rummet. Sedan avkodar den sina inspelade ljud, lite
# per frame, och lämnar dem till klienten en tagning i taget (ABI 1.3, SPEC bilaga F; headless spelas
# ingenting), sin musik på samma sätt och inte under en runda, och de andra banornas modeller; servern
# bestämmer allt.
# Headless finns ingen server: utan inspelade svar nekas fetch_begin och sidan säger det; med dem svarar
# "servern" som en gjorde i ett ögonblick av en match. Svaren är utskrivna av reglerna själva:
#   (cd modules/arena && cargo run -p arena-rules --example moment -- <frö> <ms> [map:<k>] [buy] [zones] [nades] [smoke] [scope] [heavy] [weapon:<nr>] [blade:<k>] [ground] [out] [feed] [crowd] [cloud:<x>,<y>]… [at:<x>,<y>,<vinkel>])
# är rummet med fröet efter så många ms, med en spelare som står still på sin startplats och nio bottar,
# på bana k (från Arena 19 0 Kanalen, zonspelets 1 Varvet och 2 Staden där den sista som står vinner;
# de åtta första banorna är borta: Hamnen, Kvarteret, Ruinen, Bangården, Lagret, Borgen, Byn och Bruket;
# på Staden står åtta cyklar, och med ride cyklar spelaren på den som stod närmast, med riders var och
# en i en crowd på sin)
# (med buy har spelaren köpt karbin, väst och hjälm; med zones spelar rummet zonspelet; med nades har
# spelaren en granat av varje sort; med smoke har spelaren kastat en rökgranat rakt fram när rundan
# började, eller åt ett visst håll med smoke:<vinkel>; med scope har spelaren prickskyttegeväret med
# kikarsiktet uppe; med cloud:<x>,<y> står ett fullvuxet rökmoln på en plats, så många som rummet rymmer, och med
# fire:<x>,<y> brinner napalm där;
# med heavy har spelaren den tunga pistolen i handen; med weapon:<nr> reglernas vapen med det numret, och
# med blade:<k> en kniv av ett annat slag; med ground ligger de fyra nya vapnen på marken framför
# spelaren; med out är spelaren ute och blicken följer laget; med feed har fem slagits ut de senaste tre
# sekunderna, på alla sätt flödet visar (sidan visar dem när den kommer in);
# med at:<x>,<y>,<vinkel> har spelaren ställts på en plats; platser i decimeter). `join` är svaret på sidans begäran att komma in (biljett, plats 0, rumskoden PROV) och `sync`
# svaret på dess första fråga. Musen låses vid Enter (headless ges låset genast, SPEC-E.2.8) och fallets
# pointer_delta vrider blicken. Sidan begär en ny frame hela tiden, så varje fall har ett bestämt antal
# frames; rummets klocka går med dem, så figurerna hinner röra sig några steg och ritas mitt i dem.
#   python3 tools/arena_cases.py
# skriver om det här blocket när trådformatet eller banorna ändras.

'''
IN = [ENTER + "  # Enter i startmenyn: spela nu, och musen låses vid det trycket", JOIN + "         # modellerna är byggda efter 60 frames; den sextioförsta ber om ett rum", SYNC + "          # svaret på första frågan: rummets läge"]
def turn(dx, dy, after, note=""):
    return ['{kind = "pointer_delta", dx = %d, dy = %d, after_frames = %d},%s' % (dx, dy, after, ("   # " + note) if note else "")]
cases = [
    case("arena-1280x800@1", "startmenyn över Skärgården (Arena 37): spelen stora till vänster, flikarna och namnet i listen överst (Kanalen är byggd efter 56 frames, och Skärgården efter den: granskning 0090, fynd 2)", 1280, 800, 240, semantic="arena"),
    case("arena-1280x800@1-rumslista", "startmenyn när folk spelar: listan över rummen på servern, de fullaste först, med spel, bana, hur långt de kommit och hur många som spelar; ett rum valt; svaret kommer i andra framen", 1280, 800, 240,
         count=listing([
             # game, map, phase, round, score, figures, bots, standing
             # (Banorna från Arena 19: 0 Kanalen, 1 Varvet, 2 Staden.)
             ("UT1", 6, [0, 0, 2, 4, 2, 1, 10, 4, 7]),
             ("SIST1", 4, [2, 2, 2, 1, 0, 0, 10, 6, 9]),
             ("KATT", 3, [0, 0, 1, 2, 1, 0, 3, 0, 3]),
             ("ZON1", 2, [1, 1, 1, 1, 0, 0, 10, 8, 10]),
             ("UT2", 10, [0, 0, 3, 7, 4, 2, 10, 0, 6]),
         ]),
         events=['{kind = "fetch_done", after_frames = 2},  # listan över rummen',
                 '{kind = "pointer_down", x = 900, y = 551, after_frames = 40},  # ett klick väljer det andra rummet',
                 '{kind = "pointer_up", x = 900, y = 551},']),
    case("arena-390x844@1-meny", "startmenyn på en stående telefon: flikarna under namnet, spelen under varandra och rummen under dem", 390, 844, 240),
    case("arena-800x600@1-meny", "startmenyn i ett mindre fönster, innan banan bakom den är byggd", 800, 600, 4),
    case("arena-1280x800@1-nekad", "ingen server: Enter i startmenyn, och rutan som säger att sidan inte når den (sidan frågar efter ett rum när Kanalen är byggd, efter 56 frames: granskning 0090, fynd 2)", 1280, 800, 65,
         events=[ENTER + "  # Enter i startmenyn: spela nu"], semantic="arena-nekad"),
    case("arena-1280x800@1-kop", "Kanalen i köptiden (frö 3, 2,5 s): startplatsen, butiken öppen med vapen, skydd och granater", 1280, 800, 61, 3, 2500, how=["map:0"], semantic="arena-kop",
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken']),
    case("arena-1280x800@1-hjalmar", "Kanalen i köptiden med hjälmar (frö 3, 2,5 s, helmets): spelaren framför laget, vänd mot det, så att ansiktena under hjälmarna syns", 1280, 800, 67, 3, 2500, how=["map:0", "helmets", "at:-330,40,49152"],
         events=IN),
    case("arena-1280x800@1-runda", "Kanalen när rundan just börjat (frö 3, 7,2 s): musen låst sedan Enter, blicken längs gården där laget springer ut", 1280, 800, 67, 3, 7200, how=["map:0"],
         events=IN + turn(3300, 60, 3, "en knapp kvarts varv åt höger")),
    case("arena-1280x800@1-trangsel", "Kanalen i spel med tre lagkamrater tätt runt spelaren (frö 3, 6,2 s, crowd): ingen går igenom någon, och sidan förutser sin figur bland dem inom budgeten", 1280, 800, 140, 3, 6200, how=["map:0", "crowd"],
         events=IN),
    case("arena-800x600@1-tabell", "Kanalen (frö 2, 30 s) i ett mindre fönster: Tab under låset visar ställningen (SPEC-E.2.6)", 800, 600, 113, 2, 30000, how=["map:0"],
         events=IN + ['{kind = "key_down", code = 43, after_frames = 53},  # Tab är sidans medan musen är låst']),
    case("arena-1280x800@1-kanalen", "Kanalen i spel (frö 3, 9 s): spelaren på norra bron, två och en halv meter upp, blicken söderut längs den torrlagda kanalen: kajerna, trappan och sliprampen ner, slussporten och södra bron", 1280, 800, 129, 3, 9000, how=["map:0", "at:-20,140,32768,25"],
         events=IN),
    case("arena-1280x800@1-varvet", "zonspelet på Varvet (frö 5, 30 s): spelaren på ställningen vid fartyget, blicken mot rampen upp till däcket fem meter upp och hallen med zon A bortom", 1280, 800, 129, 5, 30000, how=["map:1", "zones", "at:-140,10,16384,25"],
         events=IN),
    case("arena-1280x800@1-folj", "Kanalen (frö 3, 9 s): spelaren är ute, och blicken följer en lagkamrat bakifrån; den är en bot, och E tar över den", 1280, 800, 67, 3, 9000, how=["map:0", "out"],
         events=IN),
    case("arena-1280x800@1-mvp", "zonspelet på Varvet (frö 3, 91 s; 105 s före fraktionernas vapen, Arena 25, och 127 s före fraktionerna, Arena 23): rundan är slut; rundans MVP och spelarens skada i rundan och matchen", 1280, 800, 129, 3, 91000, how=["map:1", "zones"],
         events=IN),
    case("arena-1280x800@1-pistoler", "Kanalen när rundan just börjat (frö 3, 7,2 s): den tunga pistolen i handen, blank med trägrepp; handen med fingrar om greppet", 1280, 800, 67, 3, 7200, how=["map:0", "heavy"],
         events=IN + turn(1200, 120, 3)),
    case("arena-1280x800@1-spurt", "Kanalen när rundan just börjat (frö 3, 7,2 s, Arena 20): spelaren spurtar ut från gården med karbinen buren lågt och vriden över kroppen, och andningen syns som ett streck under hälsan", 1280, 800, 67, 3, 7200, how=["map:0", "buy", "sprint"],
         events=IN + ['{kind = "key_down", code = 26, after_frames = 1},  # W: framåt', '{kind = "key_down", code = 25, after_frames = 1},  # V: spurta']),
    case("arena-1280x800@1-glid", "som spurt, men Ctrl trycks två gånger snabbt i spurten: spelaren glider, lågt och lutad, och sidan förutser glidningen själv (Arena 20, dubbeltrycket Arena 21)", 1280, 800, 67, 3, 7200, how=["map:0", "buy", "sprint"],
         events=IN + ['{kind = "key_down", code = 26, after_frames = 1},  # W: framåt', '{kind = "key_down", code = 25, after_frames = 1},  # V: spurta', '{kind = "key_down", code = 224, after_frames = 1},  # Ctrl', '{kind = "key_up", code = 224, after_frames = 1},', '{kind = "key_down", code = 224, after_frames = 1},  # Ctrl igen: glid']),
    case("arena-1280x800@1-barrikad", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 22): barrikaden byggd över brons början, plankor kant i kant och kryss på båda sidor", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "built"], events=IN),
    case("arena-1280x800@1-port", "Kanalen, gården där kulverten mynnar (frö 3, 9 s, Arena 22): porten av bräder med handtag, halvt sönderskjuten och därför mörkare", 1280, 800, 129, 3, 9000, how=["map:0", "at:-190,-210,49152,0", "worn"], events=IN),
    case("arena-1280x800@1-bygger", "Kanalen, vid platsen för barrikaden vid norra bron (frö 3, 9 s, Arena 22): E hålls nere och mätaren visar hur långt bygget har kommit", 1280, 800, 129, 3, 9000, how=["map:0", "at:-75,140,16384,25", "building"],
         events=IN + ['{kind = "key_down", code = 8, after_frames = 2},  # E: bygg']),
    case("arena-1280x800@1-fraktion", "Kanalen i köptiden (frö 3, 2 s, Arena 23): raden säger att laget är Barbarerna mot Cyborgerna, och över hälsan står X – Stridsrop med en stapel som fylls tills rundan börjar", 1280, 800, 129, 3, 2000, how=["map:0", "faction:1,4"], events=IN),
    case("arena-1280x800@1-stridsrop", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 23): Barbarerna, och lagkamraterna nära spelaren lyser rött av stridsropet", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "crowd", "faction:1,3", "cry"], events=IN),
    case("arena-1280x800@1-giftmoln", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 23): ett grönt giftmoln från Kemisterna står på bron framför spelaren", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "faction:4,3", "gas:-40,140"], events=IN),
    case("arena-1280x800@1-skanning", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 23): Cyborgernas skanning, och motståndarna syns som röda märken med avstånd genom väggarna", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "faction:4,1", "scan"], events=IN),
    case("arena-1280x800@1-skugga", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 23): Infiltratörerna, och lagkamraten spelaren ser på är i sin skugga, en skimrande genomskinlig gestalt", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "crowd", "faction:0,2", "shadow"], events=IN),
    case("arena-1280x800@1-eldklot", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 23): Magikernas eldklot, kastat för 0,2 sekunder sedan, flyger österut över bron (fallet tar slut strax efter rummets svar: sidan låter klotet smälla där rummet gör det, granskning 0096, fynd 6)", 1280, 800, 68, 3, 9000, how=["map:0", "at:-95,140,16384,25", "faction:2,1", "fireball"], events=IN),
    case("arena-800x600@1-klader-infiltratorer", "Kanalen i köptiden (frö 3, 2,5 s, Arena 24): spelaren nära laget, vänd mot det; laget är Infiltratörerna, i svart med huva, axlar och remmar i lagets färg, och långa glasögon (Arena 37)", 800, 600, 240, 3, 2500, how=["map:0", "at:-342,40,49152", "faction:0,1"],
         events=IN),
    case("arena-800x600@1-klader-barbarer", "Kanalen i köptiden (frö 3, 2,5 s, Arena 24): spelaren nära laget, vänd mot det; laget är Barbarerna, med päls över axlarna, horn på mössan, och gördel och flikar i lagets färg (Arena 37)", 800, 600, 240, 3, 2500, how=["map:0", "at:-342,40,49152", "faction:1,4"],
         events=IN),
    case("arena-800x600@1-klader-magiker", "Kanalen i köptiden (frö 3, 2,5 s, Arena 24): spelaren nära laget, vänd mot det; laget är Magikerna, i långa kåpor i lagets färg, med spetsig luva och bårder som lyser svagt (Arena 37)", 800, 600, 240, 3, 2500, how=["map:0", "at:-342,40,49152", "faction:2,3"],
         events=IN),
    case("arena-800x600@1-klader-kemister", "Kanalen i köptiden (frö 3, 2,5 s, Arena 24): spelaren nära laget, vänd mot det; laget är Kemisterna, i skyddsdräkt i lagets färg, med gasmask och två tankar på ryggen (Arena 37)", 800, 600, 240, 3, 2500, how=["map:0", "at:-342,40,49152", "faction:3,0"],
         events=IN),
    case("arena-800x600@1-klader-cyborger", "Kanalen i köptiden (frö 3, 2,5 s, Arena 24): spelaren nära laget, vänd mot det; laget är Cyborgerna, med bröstplåt och hög axelplåt i lagets färg, en arm av stål och ett öga som lyser (Arena 37)", 800, 600, 240, 3, 2500, how=["map:0", "at:-342,40,49152", "faction:4,2"],
         events=IN),
    case("arena-1280x800@1-minor", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 24): spelaren håller en mina, två till i fickan, och två av lagets minor ligger på kajen framför, armerade, deras ljus rött och blinkande", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "mines", "mine:-65,140", "mine:-50,137"],
         events=IN),
    case("arena-1280x800@1-tangenter", "startmenyn: fliken Tangenter, varje sak man gör och dess två tangenter", 1280, 800, 6, semantic="arena-tangenter",
         events=['{kind = "pointer_down", x = 614, y = 36, after_frames = 3},  # fliken Tangenter', '{kind = "pointer_up", x = 614, y = 36},']),
    case("arena-1280x800@1-egetrum", "startmenyn: fliken Eget rum, en kod, spelet, banan, bottarna och om rummet syns i listan", 1280, 800, 6,
         events=['{kind = "pointer_down", x = 364, y = 36, after_frames = 3},  # fliken Eget rum', '{kind = "pointer_up", x = 364, y = 36},']),
    case("arena-800x600@1-installningar", "startmenyn i ett mindre fönster: fliken Inställningar, musen, ljudet och musiken", 800, 600, 6,
         events=['{kind = "pointer_down", x = 365, y = 26, after_frames = 3},  # fliken Inställningar', '{kind = "pointer_up", x = 365, y = 26},']),
    case("arena-1280x800@1-musik", "startmenyn i sju sekunder: musiken avkodas, lite per frame efter ljuden, och lämnas till klienten en del i taget; varje frame ryms i budgeten", 1280, 800, 420,
         events=['{kind = "pointer_down", x = 640, y = 150, after_frames = 3},  # ett tryck i sidan: sedan får den spela (SPEC-F.2.5)', '{kind = "pointer_up", x = 640, y = 150},']),
    case("arena-1280x800@1-rok", "Kanalen (frö 3, 9 s): spelarens rökgranat har slagit ut tolv meter bort; spränggranaten i handen, bländgranaten kvar", 1280, 800, 83, 3, 9000, how=["map:0", "nades", "smoke:24576"],
         events=IN + ['{kind = "key_down", code = 33, after_frames = 3},  # 4 tar spränggranaten']),
    case("arena-1280x800@1-napalm", "Kanalen (frö 3, 9 s): napalm brinner sex meter framför och två meter till vänster om spelaren på gården där laget börjar, fullvuxen sedan en och en halv sekund: marken svart, eldtungorna blå vid foten och orange och gula upp mot spetsen", 1280, 800, 129, 3, 9000, how=["map:0", "at:-390,-60,16384", "fire:-330,-40"],
         events=IN),
    case("arena-1280x800@1-ielden", "Kanalen (frö 3, 9 s): spelaren står i kanten av napalm som brinner; inga tungor närmare ögat än en meter, och bilden ryms i budgeten", 1280, 800, 129, 3, 9000, how=["map:0", "at:-390,-60,16384", "fire:-365,-60"],
         events=IN),
    case("arena-1280x800@1-rokkant", "Kanalen (frö 3, 9 s): spelaren ställd i kanten av ett rökmoln nere i kanalen, där bollarna och det grå möts; rasteriseringen ryms i budgeten (granskning 0052, fynd 1)", 1280, 800, 67, 3, 9000, how=["map:0", "cloud:-30,55", "at:-30,8,0"],
         events=IN),
    case("arena-1280x800@1-rokfyra", "Kanalen (frö 3, 9 s): fyra rökmoln framför spelaren nere i den torrlagda kanalen, två av dem fem meter bort, och ställningen uppe: bollarna ritas och tar det mesta av sin del av bilden (granskning 0052, fynd U3)", 1280, 800, 67, 3, 9000,
         how=["map:0", "buy", "cloud:-50,50", "cloud:-10,50", "cloud:-50,85", "cloud:-10,85", "at:-30,6,0"],
         events=IN + ['{kind = "key_down", code = 43, after_frames = 3},  # Tab: ställningen']),
    case("arena-1280x800@1-roksex", "Kanalen (frö 3, 9 s): sex rökmoln framför spelaren nere i kanalen och ställningen uppe, det dyraste granskningen hittade: bollarna skulle kosta mer än sin del, så luften hitom molnen är tjock i stället och ingen boll ritas", 1280, 800, 67, 3, 9000,
         how=["map:0", "buy", "cloud:-50,50", "cloud:-10,50", "cloud:-50,85", "cloud:-10,85", "cloud:-55,110", "cloud:-5,110", "at:-30,6,0"],
         events=IN + ['{kind = "key_down", code = 43, after_frames = 3},  # Tab: ställningen']),
    case("arena-1920x1080@1-roksex", "samma sex moln i ett större fönster, där världen tar mindre av bilden och bollarnas del är dubbelt så stor: varje moln ritas som det är", 1920, 1080, 67, 3, 9000,
         how=["map:0", "buy", "cloud:-50,50", "cloud:-10,50", "cloud:-50,85", "cloud:-10,85", "cloud:-55,110", "cloud:-5,110", "at:-30,6,0"],
         events=IN + ['{kind = "key_down", code = 43, after_frames = 3},  # Tab: ställningen']),
    case("arena-1280x800@1-kikare", "Kanalen (frö 1, 9 s) genom kikarsiktet från norra bron, blicken söderut längs kanalen och lite sänkt, ett rökmoln tjugofem meter bort: genom siktet har bollarna en mindre del", 1280, 800, 133, 1, 9000,
         how=["faction:4,1", "map:0", "scope", "cloud:-20,-110", "at:-20,140,32768,25"],
         events=IN + turn(0, 600, 71, "blicken lite ner; genom siktet går den en fjärdedel så fort")),
    case("arena-1280x800@1-kast", "Kanalen (frö 3, 6,9 s): rökgranaten i luften en halv sekund efter kastet, bländgranaten i handen", 1280, 800, 67, 3, 6900, how=["map:0", "nades", "smoke:24576"],
         events=IN + ['{kind = "key_down", code = 34, after_frames = 3},  # 5 tar bländgranaten']),
    case("arena-1280x800@1-kopbild", "Kanalen i köptiden (frö 3, 2,5 s): butikens sex grupper med Infiltratörernas vapen (Arena 25), och pekaren över prickskyttegeväret: en bild av det från sidan och dess siffror", 1280, 800, 61, 3, 2500, how=["map:0"],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken'] + turn(160, -1, 1, "sidans egen pekare till prickskyttegevärets rad")),
    case("arena-1280x800@1-marken", "Kanalen i köptiden (frö 3, 2,5 s): de fyra nya vapnen ligger på marken framför spelaren, på sidan, vart och ett åt sitt håll (tio frames till sedan Arena 25: modellerna byggs en efter en, granskning 0102, fynd 3)", 1280, 800, 71, 3, 2500, how=["map:0", "at:-30,10,0", "ground"],
         events=IN + turn(0, 900, 3, "blicken ner mot marken")),
    case("arena-1280x800@1-kopyxa", "Kanalen i köptiden (frö 3, 2,5 s, Arena 25): Barbarernas butik, deras egna vapen, och pekaren över stridsyxan: en bild av den och vad den gör", 1280, 800, 61, 3, 2500, how=["map:0", "faction:1,4"],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken'] + turn(-140, 34, 1, "sidans egen pekare till stridsyxans rad")),
    case("arena-1280x800@1-kopralsgevar", "Kanalen i köptiden (frö 3, 2,5 s, Arena 25): Cyborgernas butik, deras egna vapen, och pekaren över rälsgeväret", 1280, 800, 61, 3, 2500, how=["map:0", "faction:4,1"],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken'] + turn(160, -1, 1, "sidans egen pekare till rälsgevärets rad")),
    case("arena-1280x800@1-yxa", "Kanalen när rundan just börjat (frö 3, 7,2 s, Arena 25): Barbarernas stridsyxa i handen", 1280, 800, 67, 3, 7200, how=["map:0", "faction:1,4", "weapon:13"],
         events=IN),
    case("arena-1280x800@1-stav", "Kanalen, kajen vid norra bron när rundan just börjat (frö 3, 7,2 s, Arena 25): Magikernas stav i handen, och ett lysande skott från den på väg bort längs bron", 1280, 800, 67, 3, 7200, how=["map:0", "faction:2,4", "at:-95,140,16384,25", "weapon:14", "fire"],
         events=IN),
    case("arena-1280x800@1-ralsgevar", "Kanalen när rundan just börjat (frö 3, 7,2 s, Arena 25): Cyborgernas rälsgevär i handen", 1280, 800, 67, 3, 7200, how=["map:0", "faction:4,1", "weapon:15"],
         events=IN),
    case("arena-1280x800@1-kulspruta", "Kanalen när rundan just börjat (frö 3, 7,2 s): den lätta kulsprutan i handen", 1280, 800, 67, 3, 7200, how=["map:0", "weapon:9"],
         events=IN + turn(1200, 120, 3)),
    case("arena-1280x800@1-granatkastare", "Kanalen när rundan just börjat (frö 3, 7,2 s): granatkastaren i handen, trumman och den korta grova pipan", 1280, 800, 129, 3, 7200, how=["map:0", "weapon:11"],
         events=IN + turn(1200, 120, 3)),
    case("arena-1280x800@1-granska", "Kanalen när rundan just börjat (frö 3, 7,2 s): automatkarbinen granskas, vriden så att dess vänstra sida syns", 1280, 800, 105, 3, 7200, how=["map:0", "weapon:8"],
         events=IN + ['{kind = "key_down", code = 9, after_frames = 3},  # F granskar vapnet']),
    case("arena-1280x800@1-kniv", "Kanalen när rundan just börjat (frö 3, 7,2 s): den böjda kniven i handen, hållen med spetsen uppåt så att bladets böj syns", 1280, 800, 67, 3, 7200, how=["map:0", "blade:3"],
         events=IN + turn(1200, 120, 3)),
    case("arena-1280x800@1-flode", "Kanalen (frö 3, 9 s): fem utslagna de senaste tre sekunderna, på alla sätt flödet visar: huvudskott genom vägg med assist, två med ett skott av spelaren med bländassist, genom rök utan kikarsikte av en bländad, och en granat med spelarens assist", 1280, 800, 67, 3, 9000, how=["map:0", "feed"],
         events=IN),
    case("arena-1280x800@1-knivar", "Kanalen i köptiden (frö 3, 2,5 s): butikens sju knivar i två spalter, och pekaren över fjärilskniven", 1280, 800, 61, 3, 2500, how=["map:0"],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken'] + turn(117, 134, 1, "sidans egen pekare till fjärilsknivens rad")),
    case("arena-1280x800@1-fjarilskniv", "Kanalen när rundan just börjat (frö 3, 7,2 s): fjärilskniven i handen, de blå skaften med hål (tio frames till sedan Arena 25: modellerna byggs en efter en, granskning 0102, fynd 3)", 1280, 800, 77, 3, 7200, how=["map:0", "blade:7"],
         events=IN + turn(1200, 120, 3)),
    case("arena-1280x800@1-fjarilsflipp", "som fjarilskniv, men F trycks: kniven slås igen och upp, bladet mitt i sitt varv mellan skaften", 1280, 800, 118, 3, 7200, how=["map:0", "blade:7"],
         events=IN + ['{kind = "key_down", code = 9, after_frames = 3},  # F: kniven slås igen och upp']),
    case("arena-1280x800@1-fonsterhopp", "sist kvar på Staden (frö 3, 20 s): spelaren springer mot ett fönster i ett radhus söder om huvudgatan, duckar i hoppet och kommer in genom det; förut tog framen strax efter hoppet mer än budgeten och sidan stoppades (Arena 11, på Byn)", 1280, 800, 112, 3, 20000, how=["map:2", "at:-350,-310,0"],
         events=IN + ['{kind = "key_down", code = 224, after_frames = 20},  # vänster Ctrl: ducka',
                      '{kind = "key_down", code = 26, after_frames = 1},  # W: framåt, mot fönstret',
                      '{kind = "key_down", code = 44, after_frames = 6},  # mellanslag: hopp']),
    case("arena-1366x768@1-utkik", "sist kvar på Staden (frö 3, 20 s) i en vanlig bärbar skärm: från tornets utsiktsplats, blicken ner över raderna österut (granskning 0058, fynd 1, på Byn)", 1366, 768, 129, 3, 20000, how=["map:2", "at:-420,-530,16384,90"],
         events=IN + turn(0, 900, 71, "blicken ner över taken, 22 grader")),
    case("arena-1280x800@1-ringen", "sist kvar på Staden (frö 3, 110 s; frö 5 före minorna, Arena 24, vars match nu är slut då): ringen har dragit ihop sig och spelaren står utanför den i huvudgatans västra ände, blicken in mot den längs gatan: ringens vägg av ljus, kanten som lyser och vägen in", 1280, 800, 129, 3, 110000, how=["map:2", "at:-575,10,16384"],
         events=IN + turn(0, 100, 71)),
    case("arena-800x600@1-sisttabell", "sist kvar på Staden (frö 3, 60 s) i ett mindre fönster: Tab visar en lista för alla, de som står först", 800, 600, 113, 3, 60000, how=["map:2"],
         events=IN + ['{kind = "key_down", code = 43, after_frames = 53},  # Tab är sidans medan musen är låst']),
    case("arena-1280x800@1-stadenvagg", "sist kvar på Staden (frö 3, 8 s): gaveln på en rad hus, där golvets kant i övervåningen låg i samma plan som väggen och blinkade; nu ritas bara väggen (ägaren, 14 december)", 1280, 800, 129, 3, 8000, how=["map:2", "at:-80,-123,49152"],
         events=IN),
    case("arena-1280x800@1-staden", "sist kvar på Staden (frö 3, 8 s, Arena 18): spelaren i huvudgatans västra ände, blicken österut längs bilarna, träden och raderna mot gångbron och bussen, höjden till vänster", 1280, 800, 129, 3, 8000, how=["map:2", "at:-575,10,15500"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-hojden", "sist kvar på Staden (frö 3, 20 s): spelaren uppe på höjden vid torget, blicken mot nordväst över stånden och brunnen mot kyrkan och klocktornet", 1280, 800, 129, 3, 20000, how=["map:2", "at:120,200,54000,35"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-stadentrangsel", "sist kvar på Staden (frö 3, 20 s, crowd): tre andra tätt runt spelaren på huvudgatan, blicken mot den första av dem och höjdens mur, tunneln och trappan i norr; en tät stad med figurer nära inom budgeten", 1280, 800, 140, 3, 20000, how=["map:2", "crowd", "at:-300,0,16384"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-stadentornet", "sist kvar på Staden (frö 3, 20 s): spelaren i tornets utsiktsplats nio meter upp i sydväst, blicken mot nordost över hela staden, den dyraste utsikten att rita där (granskning 0087, fynd 1)", 1280, 800, 129, 3, 20000, how=["map:2", "at:-420,-530,8192,90"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-stadentornettrangsel", "samma utsikt med tre andra tätt intill (crowd): förut 102 % av budgeten (granskning 0087, fynd 1)", 1280, 800, 129, 3, 20000, how=["map:2", "crowd", "at:-420,-530,8192,90"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-stadencykel", "sist kvar på Staden (frö 3, 20 s, Arena 19): spelaren intill en cykel som står på huvudgatan, lutad och vänd längs gatan, blicken ner mot den; tangenten som sätter en på den", 1280, 800, 129, 3, 20000, how=["map:2", "at:-285,2,8000"],
         events=IN + turn(0, 600, 71)),
    case("arena-1280x800@1-cykelrullar", "sist kvar på Staden (frö 3, 8 s, Arena 24): spelaren hoppade av cykeln i full fart på huvudgatan, och cykeln rullar vidare framför den österut, upprätt och allt långsammare", 1280, 800, 129, 3, 8000, how=["map:2", "at:-575,10,16384", "roll:-565,10,64"],
         events=IN),
    case("arena-1280x800@1-stadencyklar", "sist kvar på Staden (frö 3, 8 s): spelaren cyklar, styret och händerna på handtagen nederst, blicken österut längs huvudgatan", 1280, 800, 129, 3, 8000, how=["map:2", "at:-575,10,15500", "ride"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-stadencyklister", "sist kvar på Staden (frö 3, 20 s, crowd, riders): de andra tätt runt spelaren sitter på var sin cykel, händerna på styret och fötterna på pedalerna", 1280, 800, 140, 3, 20000, how=["map:2", "crowd", "riders", "at:-300,0,16384"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-granden", "sist kvar på Staden (frö 3, 20 s): spelaren i gränden mellan två rader hus, blicken österut", 1280, 800, 129, 3, 20000, how=["map:2", "at:-400,-177,16384"],
         events=IN + turn(0, 150, 71)),
    case("arena-1280x800@1-flaggan", "flaggan på Gården (frö 3, 8 s, Arena 26): spelaren har gått ut från sin start förbi skärmarna, blicken österut mot flaggan på sin stång mitt på den låga stenytan, de två pelarna, rabatterna, den låga muren och containern i norr", 1280, 800, 129, 3, 8000, how=["map:3", "at:-140,0,16384"],
         events=IN),
    case("arena-1280x800@1-flaggbar", "flaggan på Gården (frö 3, 8 s, Arena 26): spelaren bär flaggan och är på väg hem, blicken västerut mot skärmarna framför starten; raden säger att den har flaggan, och flaggan syns på den lilla kartan där spelaren är", 1280, 800, 129, 3, 8000, how=["map:3", "at:-60,0,49152", "carry"],
         events=IN),
    case("arena-1280x800@1-flaggtagen", "flaggan på Gården (frö 3, 8 s, Arena 26): motståndaren bär flaggan på ryggen, stången över axeln, och springer mot sin start; raden säger vem som har den", 1280, 800, 129, 3, 8000, how=["map:3", "at:-60,0,16384", "theycarry:30,-10,16384"],
         events=IN),
    case("arena-1280x800@1-flaggtillbaka", "flaggan på Gården (frö 3, 8 s, Arena 26): spelaren slogs ut och kommer tillbaka vid sin start om en sekund, som raden räknar ner; flaggan föll och står på gräset där den föll", 1280, 800, 129, 3, 8000, how=["map:3", "at:-80,40,16384", "flagat:-30,60", "back"],
         events=IN),
    case("arena-1280x800@1-sprangdeg", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 27): spelaren håller sprängdeg framför den byggda barrikaden, ett paket i tejp med två sladdar och en lampa, och rutan för den nere till höger", 1280, 800, 129, 3, 9000, how=["map:0", "at:-80,140,16384,25", "built", "c4"],
         events=IN),
    case("arena-1280x800@1-sprangdeglagd", "Kanalen, kajen vid norra bron (frö 3, 9 s, Arena 27): sprängdeg lagd vid den byggda barrikaden, två sekunder från att smälla, lampan röd", 1280, 800, 129, 3, 9000, how=["map:0", "at:-95,140,16384,25", "built", "c4at:-68,140"],
         events=IN),
    case("arena-1280x800@1-fabriken", "Fabriken (frö 3, 8 s, Arena 28): spelaren i Linjen, korridoren från Lastgården mot mitten, blicken österut förbi pressen och transportbandet; ljuset i strimmor genom takfönstren", 1280, 800, 169, 3, 8000, how=["map:4", "at:-270,-15,16384"],
         events=IN),
    case("arena-1280x800@1-fabrikenbalkong", "Fabriken (frö 3, 8 s, Arena 28): spelaren uppe på balkongen över mitten, blicken sydost över ugnen", 1280, 800, 169, 3, 8000, how=["map:4", "at:-100,105,24000,35"],
         events=IN),
    case("arena-1280x800@1-fabrikenlagret", "Fabriken (frö 3, 8 s, Arena 28): spelaren i lagret, blicken österut längs en gång mellan hyllorna", 1280, 800, 169, 3, 8000, how=["map:4", "at:-440,250,16384"],
         events=IN),
    case("arena-1280x800@1-djungeln", "zonspelet på Djungeln (frö 3, 8 s, Arena 29): spelaren vid lägrets mynning, blicken österut längs stigen genom den täta djungeln mot fickan med klippan; trädkronorna över stigens kanter", 1280, 800, 169, 3, 8000, how=["map:5", "zones", "at:-370,0,16384"],
         events=IN),
    case("arena-1280x800@1-djungelntemplet", "zonspelet på Djungeln (frö 3, 8 s, Arena 29): spelaren på gården framför försvararnas tempel, blicken norrut mellan de rasade murarna mot pyramiden i tre avsatser; zon A", 1280, 800, 169, 3, 8000, how=["map:5", "zones", "at:350,215,0"],
         events=IN),
    case("arena-1280x800@1-djungelnbyn", "zonspelet på Djungeln (frö 3, 8 s, Arena 29): spelaren i försvararnas by, blicken västerut under hyddorna på pålar med trappan upp och gångarna mellan dem; zon B", 1280, 800, 169, 3, 8000, how=["map:5", "zones", "at:450,-310,51000"],
         events=IN),
    case("arena-1280x800@1-fjallet", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren nere på pisten i dalen, blicken norrut uppför den: granskogen som väggar på båda sidor, gångbron över pisten, backen upp på platån och toppen bakom", 1280, 800, 169, 3, 8000, how=["map:6", "at:180,-520,0"],
         events=IN),
    case("arena-1280x800@1-fjalletlinbanan", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren bakom värdshuset i dalen under linbanan, blicken norrut längs vajern över gläntan med stolpen, trappan upp på platån och gondolerna mot toppen", 1280, 800, 169, 3, 8000, how=["map:6", "at:500,-230,0"],
         events=IN),
    case("arena-1280x800@1-fjallettoppen", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren på toppen sju meter upp, vid pistens backe ner till platån, blicken söderut nerför pisten mot platån och dalen, granskogens toppar på båda sidor", 1280, 800, 169, 3, 8000, how=["map:6", "at:210,350,32768,70"],
         events=IN),
    case("arena-1280x800@1-fjallettunneln", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren framför tunnelns mynning i klippan i dalen, blicken norrut in i tunneln under platån", 1280, 800, 169, 3, 8000, how=["map:6", "at:-270,-20,0"],
         events=IN),
    case("arena-1280x800@1-fjalletskidor", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren står på ett par skidor på pisten i dalen, stavarna i händerna nederst, blicken norrut uppför pisten", 1280, 800, 169, 3, 8000, how=["map:6", "at:210,-260,0", "ride"],
         events=IN),
    case("arena-1280x800@1-fjalletskidakare", "sist kvar på Fjället (frö 3, 20 s, crowd, riders, Arena 30): de andra tätt runt spelaren står på var sina skidor, lite framåtlutade med stavarna i händerna och spetsarna i snön", 1280, 800, 200, 3, 20000, how=["map:6", "crowd", "riders", "at:180,-300,0"],
         events=IN),
    case("arena-1280x800@1-fjalletuthyrning", "sist kvar på Fjället (frö 3, 8 s, Arena 30): spelaren på platån vid skiduthyrningen, blicken västerut mot två par skidor som ligger i snön framför boden med stavarna över sig", 1280, 800, 169, 3, 8000, how=["map:6", "at:-30,130,49152,35"],
         events=IN),
    case("arena-1280x800@1-skargarden", "flaggan på Skärgården (frö 3, 8 s, Arena 31, i egen dräkt från Arena 36): spelaren på sin hemö en meter över havet, blicken österut mot hällen upp på mellanön, klippan där och snåren och martallarna på båda sidor", 1280, 800, 250, 3, 8000, how=["map:7", "at:-370,0,16384,10"],
         events=IN),
    case("arena-1280x800@1-skargardengrottan", "flaggan på Skärgården (frö 3, 8 s, Arena 31, i egen dräkt från Arena 36): spelaren i sundet norr om mellanön, i vattnet, blicken österut in i grottan under åsen", 1280, 800, 250, 3, 8000, how=["map:7", "at:-300,160,16384,0"],
         events=IN),
    case("arena-1280x800@1-skargardenflaggan", "flaggan på Skärgården (frö 3, 8 s, Arena 31, i egen dräkt från Arena 36): spelaren i vattnet utanför båthusets norra dörr, blicken mot nordost över skäret med flaggan i ringen av fyra rösen", 1280, 800, 250, 3, 8000, how=["map:7", "at:-110,-40,8192,0"],
         events=IN),
    case("arena-1280x800@1-skargardenboden", "flaggan på Skärgården (frö 3, 8 s, Arena 31, i egen dräkt från Arena 36): spelaren inne i det röda båthuset vid dörren från bryggan, blicken österut mot båten på golvet, lådorna med fisk vid dörren mot mitten till vänster", 1280, 800, 250, 3, 8000, how=["map:7", "at:-150,-90,16384,5"],
         events=IN),
    case("arena-1280x800@1-skargardenstugan", "flaggan på Skärgården (frö 3, 8 s, Arena 31, i egen dräkt från Arena 36): spelaren uppe på mellanön två meter över havet, blicken mot västsydväst mot den röda stugans norra dörr och hörnbräder, martallarna bakom", 1280, 800, 250, 3, 8000, how=["map:7", "at:-160,80,45056,20"],
         events=IN),
    case("arena-1280x800@1-virveln", "racet på Virveln (frö 3, 4 s, Arena 32): spelaren kör den första cykeln på startgriden på framrakan, ljusen släcks om två sekunder, de andra cyklarna bredvid och framför", 1280, 800, 169, 3, 4000, how=["map:8", "seat:1"],
         events=IN),
    case("arena-1280x800@1-virvelnkurvan", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren kör in i östra kurvan, doseringen i trappsteg upp mot muren till höger, fem cyklar framför", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:560,-300,4096", "pack:670,-160,1500", "still"],
         events=IN),
    case("arena-1280x800@1-virvelnbron", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren på bron tre meter upp över bakrakan, blicken västerut mot brons slut där hoppet är och västra kurvan bortom", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:200,300,49152,60", "still"],
         events=IN),
    case("arena-1280x800@1-virvelntunneln", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren i tunneln under bron, blicken västerut längs mynten och lådorna, stödmuren till höger", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:220,265,49152", "still"],
         events=IN),
    case("arena-1280x800@1-virvelnpassagerare", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren sitter på pakethållaren och ser över förarens huvud, fem cyklar framför på framrakan, siktet och cykelns boost och sak nere i mitten", 1280, 800, 169, 3, 12000, how=["map:8", "seat:2", "at:-120,-300,16384", "pack:60,-300,16384", "item:3", "still"],
         events=IN),
    case("arena-1280x800@1-virvelngenvagen", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren i genvägen genom västra kurvans insida, blicken söderut mot vägtullens portal och de gula och svarta ränderna", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:-485,190,32768", "still"],
         events=IN),
    case("arena-1280x800@1-virvelnsaker", "racet på Virveln (frö 3, 12 s, Arena 32): olja på banan och en radiostyrd drönare på väg mot spelaren, mynt längs muren och en rad lådor; spelaren har en drönare och tre boost och åker på en", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:120,-310,16384", "oil:190,-300", "drone:300,-290,49152", "item:3", "boosts:3", "boost", "still"],
         events=IN),
    case("arena-1280x800@1-virvelncyklar", "racet på Virveln (frö 3, 12 s, Arena 32): spelaren står vid muren och ser fem cyklar från sidan, en förare och en passagerare på pakethållaren på varje", 1280, 800, 169, 3, 12000, how=["map:8", "seat:1", "at:0,-345,0", "pack:-10,-275,16384", "still"],
         events=IN),
    case("arena-1280x800@1-virvelnbutik", "racet på Virveln (frö 3, 12 s, Arena 32): passageraren öppnar butiken med B: vapen, granater och skydd åt föraren, och cykelns nitro, olja, mina och drönare", 1280, 800, 77, 3, 12000, how=["map:8", "seat:2", "money:900", "still"],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken']),
    case("arena-1280x800@1-lavinen", "racet på Lavinen (frö 3, 4 s, Arena 33): spelaren åker skidor först på startgriden i dalen, ljusen släcks om två sekunder, de andra med sina slädar bredvid och framför, skymningen över snön", 1280, 800, 169, 3, 4000, how=['map:9', 'seat:1'],
         events=IN),
    case("arena-1280x800@1-lavinenbacken", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren vid foten av Backen, blicken norrut uppför den, brant först och flack sedan, boostplattorna som liftens band och fem åkare med slädar framför", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:590,-410,0', 'pack:590,-280,0,40', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenkronet", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren på Krönet åtta meter upp, blicken västerut, snövallen över skogen till vänster, en sten i filen och fem åkare med slädar framför", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:520,150,49152,90', 'pack:330,150,49152,90', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenisbron", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren i nedre filen under Isbron, blicken norrut: bron av is åtta meter upp och tunnelns mynning i Toppen bortom", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:-10,-20,0', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenklyftan", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren på västra krönet före Klyftan, blicken västerut över klyftan till hyllan fyra meter lägre, mynten i luften över den", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:-280,150,49152,90', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenserpentinerna", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren överst på serpentinernas första ben, blicken norrut nerför det mot hårnålen", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:-610,215,0,50', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinentunneln", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren i tunneln genom Toppen, blicken söderut mot svängen i S, lamporna på väggarna", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:-10,395,32768', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinengruvan", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren vid gruvgångens mynning i tunneln, blicken söderut genom gången, genvägen, med tullens bom och gula och svarta ränder", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:85,350,32768', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinensaker", "racet på Lavinen (frö 3, 12 s, Arena 33): is på Krönet och en radiostyrd drönare på väg mot spelaren, en rad lådor och mynt; spelaren har en drönare och tre boost och åker på en", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:540,150,49152,90', 'oil:490,150,90', 'drone:400,160,16384,90', 'item:3', 'boosts:3', 'boost', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenslador", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren står vid kanten av startrakan och ser fem åkare från sidan, var och en med en passagerare sittande i släden bakom", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:1', 'at:0,-490,0', 'pack:-10,-430,16384', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenpassagerare", "racet på Lavinen (frö 3, 12 s, Arena 33): spelaren sitter i släden och ser över åkarens huvud, fem åkare framför på startrakan, siktet och slädens is nere i mitten", 1280, 800, 169, 3, 12000, how=['map:9', 'seat:2', 'at:-120,-450,16384', 'pack:60,-450,16384', 'item:1', 'still'],
         events=IN),
    case("arena-1280x800@1-lavinenbutik", "racet på Lavinen (frö 3, 12 s, Arena 33): passageraren öppnar butiken med B: vapen, granater och skydd åt åkaren, och slädens nitro, is, mina och drönare", 1280, 800, 77, 3, 12000, how=['map:9', 'seat:2', 'money:900', 'still'],
         events=IN + ['{kind = "key_down", code = 5, after_frames = 2},  # B öppnar butiken']),
    case("arena-1280x800@1-paus", "pausmenyn (Kanalen, frö 3, 7,2 s): Escape släpper musen; rummets kod, vad det spelar, inställningarna", 1280, 800, 61, 3, 7200, how=["map:0"], semantic="arena-paus",
         events=IN + ['{kind = "key_down", code = 41, after_frames = 2},  # Escape under låset är klientens: den släpper musen (SPEC-E.2.4)']),
]
p = f"{ROOT}/conformance/cases.toml"
s = open(p, encoding="utf-8").read()
a = s.index("# arena: exempelsidan Arena")
# The block ends where the next module's block begins, if one comes after
# it (the intyg cases do).
m = re.compile(r"\n# (?!arena)[a-z0-9]+: ").search(s, a + 1)
rest = s[m.start() + 1:] if m else ""
open(p, "w", encoding="utf-8").write(s[:a] + head + "\n".join(cases) + ("\n" + rest if rest else ""))

p = f"{ROOT}/conformance/manifests/arena.json"
s = open(p, encoding="utf-8").read()
a = s.index('  "resources": [')
b = s.index('  ],', a)
s = s[:a] + '  "resources": [\n' + lines + "\n" + s[b:]
s = re.sub(r'(  \],\n)(  "later": \d+,\n)?', f'\\g<1>  "later": {LATER},\n', s, count=1)
open(p, "w", encoding="utf-8").write(s)
print("ok")
