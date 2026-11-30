# Granskning 0028 – En GL som ritas av processorn lämnas för klientens egen mjukvaruväg

Commit `37be0b0` på grenen `mjukvaru-gl` (förälder `b5080d0`, releasen v0.3.2), inte uppskickad.
Granskaren skrev ingen av koden.

Kört i en egen arbetskopia på `37be0b0` (`/tmp/review28`, återställd och ren). Sonder, inlagda
fel och utfall ligger i `/tmp/r28work`; `README.txt` där säger hur de körs om. Allt är Mesa
25.2.8 llvmpipe under Xvfb (X11), på två kärnor. Inget grafikkort, inget Windows, inget macOS
och inget Wayland har sett koden, varken hos författaren eller hos mig.

**Rekommendation.** **Merge efter 0028:1.** Påståendet håller i allt jag mätte, och jag hittade
ingen sida och inget läge där GL-vägen på llvmpipe är snabbare. Det som ska till först är
några rader: skälet till att GL lämnas står bara på stderr. Devtools säger ingenting, och på Windows
har release-bygget ingen stderr. Den enda risk jag inte kan pröva här, att ett riktigt
grafikkort tas för en mjukvaruritare, skulle alltså inte synas där ägaren tittar.

Det ägaren behöver veta:

1. **Processorvägen är snabbare på llvmpipe, 1,9–7,3 gånger per bild, i alla lägen jag mätte.**
   Dockor nivå 4 i 1024 × 720: 62 bilder/s mot 31 på sidans egen rad (författaren: 62 mot 25;
   GL-talet varierar mellan körningar, här 23 och 31). I 1600 × 1000: 61 mot 9.
2. **Inget läge funnet där ändringen är en försämring.** Också när sidan står still och bara
   adressfältet ändras kostar GL-vägen 10,3 ms mot 2,1. Bara bufferbytet tar 7–9 ms i
   1024 × 720 och 19 ms i 1600 × 1000 på llvmpipe.
3. **Namnlistan har ingen falsk träff som jag kan hitta**, men bara Mesas namn är avlästa på en
   maskin. Windows, SwiftShader och Apple är ur minnet, mitt och författarens (se Bevis).
4. **Skälet syns inte i klienten** (0028:1). Loggen i devtools säger "raster: fast software
   path" och inget om att en GL fanns och valdes bort.
5. **GL öppnas ändå, och blir kvar** (0028:3). På en sådan dator håller klienten 100 MB och fem
   trådar för en GL den inte använder, och starten tar 95 ms mot 36 utan GL. Så var det i
   v0.3.2 också; ändringen gör det inte sämre, men "som när ingen GL finns" stämmer inte där.
6. **Fönstret fungerar efter att kontexten släppts**, kört på X11: rätt bild, också efter ny
   storlek, inmatning och avslut. Wayland och Windows är lästa, inte körda.
7. **Grindarna jag körde är gröna**, och `SPEC.md`, ABI, `Cargo.*`, `modules/` och `vy-render`
   är orörda (0 rader).

**Vad ändrades.** `gl::software_renderer` känner igen åtta mjukvaruritare på namnet i raden ur
`GlRaster::version`, utan hänsyn till skiftläge. När fönstret öppnas med en sådan kontext och
`VY_GL_SOFTWARE` inte är satt släpper `gpu::open` kontexten och lämnar fönstret till softbuffer,
med en rad på stderr. Två filer i `crates/vy-shell` (98 rader) och två noteringar.

**Spec-id som berörs.** Ingen mening ändras. SPEC-11.3.2 låter fönstret välja väg ("får"), och
processorvägens bild är referensens. Prövat mot SPEC-13.2.2 och SPEC-13.2.3 (tid per bild),
SPEC-13.1.1 (start) och SPEC-13.3.1 (minne). `tools/spec_trace.py`: 143 av 143 (kört).

**Risk.** Åt ena hållet: ett grafikkort vars namn innehåller något av de åtta tas för
mjukvara. Klienten ritar då rätt men långsammare än den kunde, och ingenting på skärmen säger
varför. Åt andra hållet: en mjukvaruritare med okänt namn tar GL-vägen som förut. Bilden kan
inte bli fel av ändringen: processorvägen är referensen. Ingen sandlåda, import eller
capability berörs. `vy-cli`, konformanssviten och `--screenshot` öppnar aldrig ett fönster.

**Bevis.** Eget, på `37be0b0`, release:

- **Mätt om i ett riktigt fönster under Xvfb.** En tillfällig sond skriver tiden för varje
  presenterad bild (`rita` + `visa` i `pace::Sample`); talen är P50, och 62 bilder/s är
  klientens tak. "GL" är samma binär med `VY_GL_SOFTWARE=1`.

  | | processorvägen | GL på llvmpipe |
  | --- | --- | --- |
  | Dockor nivå 4, 1024 × 720 | 62 bilder/s · 8,0 ms | 23 bilder/s · 41,5 ms |
  | Dockor nivå 4, 1600 × 1000 | 61 bilder/s · 14,0 ms | 9 bilder/s · 101,9 ms |
  | Hopp grafik 3 i spel, 1024 × 720 | 62 bilder/s · 9,8 ms | 28 bilder/s · 33,9 ms |
  | Rymd, roterande kropp och 300 partiklar | 62 bilder/s · 5,2 ms | 39 bilder/s · 23,8 ms |
  | `list` rullad ned och upp (238 bilder) | 4,2 ms | 19,3 ms |
  | `document` rullad ned och upp (70 bilder) | 5,2 ms | 27,4 ms |
  | `document` stilla, text i adressfältet | 2,1 ms | 10,3 ms |
  | första bilden: `document`, `list` | 10,9 · 7,9 ms | 30,3 · 26,6 ms |
  | första bilden: `widgets`, `gallery` | 10,7 · 11,1 ms | 19,8 · 31,1 ms |

  Sidans egen rad: Dockor, i binären utan sond, 62 bilder/s · 16,1 ms mot 31 · 31,9 ms; Hopp
  62 · 16,1 ms mot 31 · 32,1 ms. Fönstret gjordes 1600 × 1000 med `XResizeWindow` (ingen
  fönsterhanterare behövs). Rullning, klick och tangenter gick in med XTest.
- **Namnlistan, känt.** Jag sökte Mesa-bibliotekets alla 219 940 strängar efter de åtta namnen
  utan hänsyn till skiftläge. Träffarna är llvmpipes och softpipes egna namn, interna
  identifierare och Vulkans två drivrutins-id för lavapipe och SwiftShader. Inget namnformat
  för ett kort i samma Mesa innehåller något av dem: `ATI R300` …, `AMD CEDAR` …,
  `i915 (chipset: %s)`, `SVGA3D; %s %s %s`, och omslagen `virgl (%s)`, `zink Vulkan %d.%d(%s
  (%s))` och `D3D12 (%s)`, som bär den underliggande ritarens namn. AMD:s "LLVM" och Intels
  "Mesa" träffar inte: listan har `llvmpipe`, inte `LLVM`. AMD:s tabell över kortnamn
  (`amdgpu.ids`, 688 rader) har ingen träff. Klienten här säger `(llvmpipe)`.
- **Namnlistan, antaget.** Ingenting på maskinen listar vad Windows, SwiftShader eller Apple
  rapporterar, och jag har inget nät. `Microsoft Basic Render Driver` (WARP, som Mesas
  D3D12-drivrutin skriver som `D3D12 (…)`), `GDI Generic`, `SwiftShader` och `Apple Software
  Renderer` är ur minnet. Jag känner inget kort vars `GL_RENDERER` eller `GL_VERSION`
  innehåller något av de åtta, och inget fall där "swrast" eller "Software Rasterizer" står i
  `GL_VERSION`. Det är frånvaro av motexempel, inte ett bevis.
- **Fönstret, kört (X11).** Fönstret har rotfönstrets visual (djup 24) med och utan
  GL-konfiguration. Efter ny storlek 800 × 600 är skärmbilden pixel för pixel den som
  `VY_NO_GL` ger (0 pixlar skiljer; mot GL-vägen 384). F12, klick och Ctrl+W når klienten,
  och den slutar med status 0 i alla tre lägena.
- **Fönstret, läst.** `GlContext` släpper kontexten före ytan, och fönstret överlever båda.
  glutin gör inte kontexten icke-aktuell: på EGL förstörs den då först när processen slutar
  (EGL:s regel ur minnet; mätt i 0028:3). Samma släpp sker redan i `leave_gpu` och vid vanligt
  avslut. Inget i ordningen är nytt. På WGL anropar glutin `wglDeleteContext` (läst), som
  släpper en aktuell kontext först (Microsofts dokumentation, ur minnet).
- **Vad CI och testerna täcker.** GL-testet öppnar kontexten med `vy_shell::gl::open` (rad
  1717) och berörs inte: grönt utan variabeln (kört). Inget CI-steg startar fönsterklienten:
  `cargo test --workspace` har ingen skärm, och klienten körs bara med `--screenshot`.
  `tests/cold_start.rs` startar fönstret bara när två byggen jämförs för hand. Ingenting i CI
  har alltså tyst bytt väg. Men den som prövar GL-vägen i fönstret under Xvfb för hand, som
  granskning 0025 och 0027 gjorde, måste nu sätta `VY_GL_SOFTWARE=1`.
- **Inlagda fel**, ett i taget mot `cargo test -p vy-shell --lib`:

  | fel | utfall |
  | --- | --- |
  | `software_renderer` svarar alltid `None` | fälls (`llvmpipe (LLVM 20.1.2, 256 bits)`) |
  | svarar alltid `Some` | fälls (`softpipe`) |
  | jämförelsen skiftlägeskänslig | fälls (`LLVMPIPE`) |
  | bara namnet görs till gemener, inte listan | fälls (`Software Rasterizer`) |
  | `VY_GL_SOFTWARE` läst omvänt | **överlever**: 103 gröna (0028:2) |
- **Orört:** `git diff b5080d0 37be0b0` över `SPEC.md`, `crates/vy-abi`, `docs/ABI-1.0.md`,
  `Cargo.toml`, `Cargo.lock`, `modules/`, `crates/vy-render`: 0 rader.
- **Grindar jag körde om:** `cargo fmt --all --check`; `spec_trace.py`; `cargo test -p vy-shell
  --lib` (103 gröna, 1 ignorerad, 136 s); clippy för `vy-shell` med alla mål, med och utan
  `gl`; GL-testet under Xvfb utan `VY_GL_SOFTWARE` (grönt). Klienten i release: 24 723 776
  byte (taket 25 000 000).

Från författaren, inte omkört: `cargo test --workspace` (500 tester), arbetsytans clippy,
modulernas grindar och konformanssvitens 128 fall.

**Prestandagrinden.** `bench --compare` är inte körd, av någon. Läst: benchen går genom det
huvudlösa skalet, som aldrig når `gpu::open`.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny import. Namnet kommer från drivrutinen, inte från en sida,
och det enda det styr är vilken av två vägar som ritar samma bild.

## Fynd

**0028:1 – Medel. Skälet till att GL lämnas står bara på stderr.**
Kört: utan variabeln säger loggen i devtools `[host] raster: fast software path, byte for byte
the reference …` och ingenting mer (`exit-default-logg.png`). Raden om att GL:en ritas av
processorn, och att `VY_GL_SOFTWARE=1` behåller den, går bara till stderr. Läst: release-bygget
på Windows är ett GUI-program utan konsol (`windows_subsystem`, `main.rs`), så där går raden
ingenstans. Tas ett riktigt kort för mjukvara ser ägaren bara att klienten är långsammare än
väntat. `leave_gpu` gör redan rätt: där står skälet först i raden som går till flikarnas logg.
**Åtgärd:** låt `gpu::open` lämna skälet vidare, och sätt det först i `raster_line` i
`resumed`, till exempel `GL not used (drawn by the CPU: llvmpipe; VY_GL_SOFTWARE=1 keeps it);
raster: …`. Gärna samma sak för "no GL (…)", som har samma lucka sedan förut.

**0028:2 – Låg. Valet i `gpu::open` har inget test.**
Författaren säger det själv. Med `is_none()` vänt till `is_some()` är hela `--lib` grönt, och
GL-testet går inte den vägen. Felet ger tillbaka v0.3.2:s beteende utan att något märks.
**Åtgärd:** bryt ut valet till en ren funktion av (`Option<&str>`, variabeln satt eller inte)
och pröva de fyra fallen. Det går att göra i samma commit som 0028:1.

**0028:3 – Låg (upplysning). GL öppnas, pipelinen byggs, och allt blir kvar i processen.**
Huvudprocessen efter 8 s med `document`, och starten fram till raden `presentation:` (median av
tio, `hello`):

| | RSS | trådar | start |
| --- | --- | --- | --- |
| `VY_NO_GL=1`: GL öppnas aldrig | 40 MB | 11 | 36 ms |
| som commiten: öppnad och släppt | 142 MB | 16 | 95 ms |
| släppt efter `make_not_current` (min sond) | 135 MB | 16 | – |
| `VY_GL_SOFTWARE=1`: GL används | 144 MB | 16 | 102 ms |

Det mesta är Mesa och LLVM som laddats, inte kontexten: att släppa den på riktigt ger 6 MB.
Mot SPEC-13.3.1 (400 MB med tio textflikar) är 100 MB en fjärdedel; mot SPEC-13.1.1 (150 ms)
är 60 ms mycket. Ingenting av det är nytt med commiten.
**Åtgärd:** ingen kod nu. Skriv det i noteringen, och stryk "som när ingen GL finns". Att inte
öppna GL alls kräver att klienten vet svaret i förväg (minns det från förra starten, eller
frågar i en egen process). Det är ett eget beslut.

**0028:4 – Låg (text och form).**
- `reset_reason` har förlorat sin doc-kommentar: den nya funktionen står mellan kommentaren
  och funktionen, så `software_renderer` börjar med meningen om `glGetGraphicsResetStatus`.
  Testet står dessutom före `use super::*;` i testmodulen.
- `software()` söker i hela raden, alltså också i `GL_VERSION`, som slutar med paketerarens
  egen text (här `Mesa 25.2.8-0ubuntu0.24.04.5`). Jag känner ingen falsk träff, men bara
  `GL_RENDERER` behövs: `gl.get_parameter_string(glow::RENDERER)` finns till hands.
- Tre namn kan inte nå koden i dag: `Apple Software Renderer` (macOS har ingen GL-väg), `GDI
  Generic` (OpenGL 1.1, och utan 3.3 finns ingen `GlContext` att fråga) och ANGLE-strängarna
  (klienten ber om WGL på Windows och EGL på Linux). Ofarligt; kommentaren kunde säga det.
- Noteringens "25 bilder/s" är en körning; här 23 och 31. Slutsatsen är densamma.
- `VY_GL_SOFTWARE` står bara i noteringen och i stderr-raden, inte bredvid `VY_NO_GL` i
  `docs/notes/m5-gpu.md`.
**Åtgärd:** rätta.

## Inte prövat

- **Inget grafikkort.** Att ett korts namn inte tas för mjukvara är prövat mot namn i ett test
  och mot Mesas namnformat, inte på ett kort. Det är därför 0028:1 står först.
- **Inget Windows, macOS eller Wayland.** WARP, softbuffer i ett fönster med pixelformat för
  GL (GDI efter WGL) och softbuffer på en Wayland-yta som haft en EGL-yta är lästa. Samma väg
  togs redan när kontexten inte kunde skapas efter fönstret, men nu blir den den vanliga på
  datorer utan kort.
- **Ett fönster med alfa i sin visual.** Läst: `with_transparency(false)` väljer inte bort en
  sådan konfiguration, softbuffer tar djup 32, och `to_xrgb` skriver 0 i översta byten. Under
  en kompositör kunde processorvägen i ett sådant fönster bli genomskinlig. Här är djupet 24,
  och jag har ingen kompositör. Gäller `leave_gpu` sedan förut; värt en blick på ett skrivbord.
- **Fler än två kärnor.** Både llvmpipe och klientens band delar upp arbetet på kärnorna;
  förhållandet på åtta eller sexton är inte mätt.
- Skala 1,5 och 2, fönster över 1600 × 1000, och en sida med stora bilder som rör sig
  (`gallery` står still; bara dess första bild är mätt). `widgets` rullar inte i 1024 × 720.
- Mätningarna är en körning per läge, 6–8 s, utom Dockor i 1024 × 720 (två på GL-vägen, tre
  på processorvägen). Talen på GL-vägen rör sig med en tredjedel mellan körningar.
- `leave_gpu` under körning (ett fönster som redan visat GL-bilder) framkallade jag inte.
- `cargo test --workspace`, arbetsytans clippy, modulernas grindar, konformanssviten och
  `bench --compare` körde jag inte om.
