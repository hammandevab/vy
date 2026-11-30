# En GL som ritas av processorn: klienten tar sin egen mjukvaruväg

Gren `mjukvaru-gl`. Skrivet av byggagenten. Bara `crates/vy-shell` ändras: ingen mening i
`SPEC.md`, ingenting i ABI 1.0, ingen sida. Granskad i `docs/reviews/0028-mjukvaru-gl.md`; det
som står här är läget efter rättningarna av 0028:1–0028:4, och de rättningarna är inte
granskade om.

## Varför

På en dator utan grafikkort ger systemet ändå en OpenGL-kontext, ritad av processorn (Mesa
llvmpipe på Linux, WARP på Windows, SwiftShader). Klienten tog då GL-vägen, och den är där
långsammare än klientens egen mjukvaruväg, som är gjord för just den här bilden:

- Granskning 0025: Hopp nivå 3 i ett fönster om 1024 × 720 under llvmpipe gav 41 bilder/s på
  GL-vägen och 63 på processorvägen.
- Granskning 0026:2: en lista med 32 klipp i varandra kostar en mjukvaru-GL 0,4 s per bild i
  1280 × 800; processorvägen ritar den på 3,3 ms. Shaderns fyllning av polygoner gör inte
  saken bättre där.
- Mätt nu, efter v0.3.2:s ändringar (release, riktigt fönster under Xvfb, 1024 × 720, Mesa
  llvmpipe, två kärnor, sidans egen rad): Dockor nivå 4 ger **62 bilder/s (16,1 ms)** på
  processorvägen och **25 bilder/s (39,3 ms)** på GL-vägen i min körning; granskaren fick 23,
  28 och 31 på GL-vägen i tre.
- Granskning 0028 mätte åtta lägen (Dockor i två storlekar, Hopp i spel, Rymd, två sidor som
  rullas, en sida som står still, och första bilden av fyra sidor): processorvägen är 1,9–7,3
  gånger snabbare per bild i alla åtta. I 1600 × 1000 ger Dockor 61 bilder/s mot 9.

## Vad som är byggt

- `gl::software_renderer(namn)` känner igen en mjukvaruritare på drivrutinens eget namn:
  `llvmpipe`, `softpipe`, `swrast`, `SwiftShader`, `Microsoft Basic Render Driver`, `GDI
  Generic`, `Software Rasterizer`, `Apple Software Renderer`. Ett namn den inte känner tas
  för ett grafikkort.
  Namnet är drivrutinens `GL_RENDERER`. Bara Mesas namn är avlästa på en maskin; de övriga är
  ur minnet, och tre av dem kan inte nå koden i dag (macOS har ingen GL-väg, en GL utan
  OpenGL 3.3 ger ingen kontext att fråga, och klienten ber inte om ANGLE).
- När fönstret öppnas och kontexten är en sådan släpper klienten GL-kontexten och ritar med
  processorvägen (`gl::left_for_the_cpu`).
- **Skälet står i klienten**, inte bara på stderr (granskning 0028:1): raden som varje fliks
  logg och devtools flik "Bildtid" visar börjar då `GL not used (drawn by the CPU: llvmpipe;
  VY_GL_SOFTWARE=1 keeps it); raster: fast software path …`. Ett release-bygge på Windows har
  ingen stderr, och ett grafikkort som togs för en mjukvaruritare skulle annars inte synas
  där ägaren tittar. Samma sak gäller nu när ingen GL alls kunde öppnas: skälet står först i
  raden.
- `VY_GL_SOFTWARE=1` i miljön behåller GL-vägen ändå. Det är så GL-vägen går att pröva utan
  grafikkort: den som kör klienten i ett fönster under Xvfb för att se GL-vägen måste nu
  sätta den. GL-testet (`tests/gl.rs`) öppnar kontexten själv och berörs inte.

Valet görs en gång, när fönstret öppnas. Det mäter ingenting: en långsam drivrutin med ett
okänt namn tar GL-vägen som förut.

**GL öppnas ändå.** Klienten måste öppna kontexten för att få veta vem som ritar den, och
Mesa och LLVM som då laddats blir kvar i processen. Granskaren mätte (0028:3): 142 MB och 16
trådar i huvudprocessen mot 40 MB och 11 när GL aldrig öppnas (`VY_NO_GL=1`), och 95 ms till
första raden mot 36. Så var det i v0.3.2 också. Att inte öppna GL alls kräver att klienten vet
svaret i förväg; det är inte gjort.

## Prövat

- `a_software_gl_is_known_by_its_name`: namn så som drivrutiner skriver dem, tio mjukvaruritare,
  åtta kort (NVIDIA, Intel, AMD, Apple, ANGLE över Direct3D) och ett tomt namn.
- `a_software_gl_is_left_unless_kept`: valets fyra fall (mjukvaruritare eller inte, behållen
  eller inte) och skälets ordalydelse.
- GL-testet kräver att en kontext som kallar sig llvmpipe känns igen som mjukvaruritare: CI:s
  Mesa-steg prövar igenkänningen mot en riktig sträng.
- Klienten i ett riktigt fönster under Xvfb, Dockor: utan variabeln tar den processorvägen och
  säger varför; med `VY_GL_SOFTWARE=1` säger den `presentation: OpenGL … polygons filled by
  the shader`. Granskaren körde dessutom ny fönsterstorlek, inmatning och avslut efter att
  kontexten släppts (X11): bilden är pixel för pixel den som `VY_NO_GL` ger.

## Inte prövat

- Windows (WARP), macOS och Wayland. macOS har ingen GL-väg i klienten.
- En dator med grafikkort: att ett korts namn inte tas för en mjukvaruritare är prövat på
  namnlistan i testet och, av granskaren, mot Mesas egna namnformat för kort; inte på ett kort.
- Valet i fönstret (`gpu::open` i `window.rs`) är tre rader kring den testade funktionen och
  har inget eget test; det behöver ett fönster.
- Fler än två kärnor: både llvmpipe och klientens egen väg delar arbetet på kärnorna, och
  förhållandet på åtta eller sexton är inte mätt.
- Ett fönster vars visual har alfa, under en kompositör (granskning 0028, "Inte prövat"):
  processorvägen kunde där bli genomskinlig. Det gäller sedan förut när GL lämnas under
  körning, och är inte utrett.
- Rättningarna efter granskningen är inte granskade om.
