# Granskning 0026 – Fyllda polygoner ritas av shadern med referensens kanträkning

Commit `22cd1bd` på grenen `gpu-fill` (förälder `d7d0d6c`, v0.3.1), inte uppskickad. Granskaren
skrev ingen av koden.

Kört i en egen arbetskopia på `22cd1bd` (`/tmp/review26`, återställd och ren). Sonder, inlagda
fel och utfall ligger i `/tmp/r26work`; `README.txt` där säger hur de körs om. Allt GL är Mesa
llvmpipe under Xvfb, på två kärnor. Inget grafikkort har sett koden, varken hos författaren
eller hos mig.

**Rekommendation.** **Merge efter 0026:1.** Räkningen är referensens och vinsten är den
noteringen säger. Det som ska rättas först är provet vid start: det är det enda som står mellan
en drivrutin som räknar fel och ägarens skärm, och det ser i dag bara en duk om 64 × 64 pixlar.
0026:2 (gränsen för shaderns arbete) hindrar inte, men bör avgöras av en mätning på ett
grafikkort.

Det ägaren behöver veta:

1. **Räkningen är referensens. Jag hittade ingen polygon där den inte är det.** 1,8 miljoner
   elaka polygoner mot tiny-skia i release, 1,4 miljoner av dem tagna av shaderns regel,
   3,7 miljarder pixlar: 0 avvikande byte, och ingen polygon som regeln släpper förbi men
   referensen ritar annorlunda. Hela kedjan (display list → referensrenderaren) på 6 000
   listor: 0 avvikande pixlar där GL-vägen ritar. Likheten tar slut vid 2²⁹ pixlar, dit ingen
   display list når (0026:4).
2. **Shadern är modellen, också i OpenGL ES.** GLSL-funktionen är `fill::coverage` sats för
   sats (läst sida vid sida), och GL-testets exakta prov ger 0 av 1 810 432 pixlar fel.
   Noteringen säger att ES-vägen inte går att köra här. Det går: med en rad ändrad ger Mesa en
   ES 3.2-kontext, och hela GL-testet är grönt där med samma tal (0026:3).
3. **Provet vid start fångar grova fel men inte fina, och inget utanför 64 pixlar** (0026:1).
   Ett inlagt avrundningsfel i shadern (32767 i stället för 32768) går igenom provet och ritar
   pixlar upp till 57 nivåer fel (40 utan felet). Ett fel som bara syns från 128 pixlar och
   utåt går igenom både provet och testets exakta prov. På llvmpipe fäller testsviten dem; på
   ägarens kort finns bara provet.
4. **Vinsten stämmer.** Mätt om i release, samma binär med fyllningen på och av: Hopp nivå 5
   i 2560 × 1080 bygger 7,4 → 0,28 ms och skickar 6 074 → 515 kB per bild; Dockor nivå 6
   8,0 → 1,6 ms och 2 540 → 1 119 kB. Tabellen i `docs/EXEMPEL.md` stämmer.
5. **Gränsen för shaderns arbete är satt tolv gånger över det Hopp använder, och är inte mätt
   på något kort** (0026:2). På en grafikdrivrutin i mjukvara kostar en lista vid gränsen
   0,5 s per bild i 1280 × 800 och 1,3 s i 2560 × 1080, där v0.3.1:s väg tar 16 och 39 ms.
   En lika dyr lista utan polygoner fanns redan (32 klipp i varandra: 0,43 och 0,8 s), så det
   är ingen ny sorts fara, men en ny väg till den.
6. **Grindarna jag körde är gröna, och klienten ryms:** 24 725 440 byte, 274 560 under taket.

**Vad ändrades.** I fönstrets GL-väg rasteriserades varje `PATH` på processorn till en textur.
Nu ställer `crates/vy-render/src/fill.rs` upp kanterna för en fylld polygon så som tiny-skia
gör (fyra heltal per kant, klippt mot duken), och fragmentshadern i `gl.rs` gör referensens
heltalsräkning för sin pixel ur en kanttabell (heltalstextur). Bara polygoner med två aktiva
kanter på varje delrad och högst sexton kanter tas; allt annat går som förut. Ett prov vid
start stänger av fyllningen om drivrutinen inte ger referensens byte. Devtools "Bildtid" har
två rader till.

**Spec-id som berörs.** Ingen mening ändras. Prövat mot SPEC-11.3.2 (GL-vägens tolerans),
SPEC-5.3.3 (rasterbudgeten styr vilka opkoder som ritas) och SPEC-12.3.1 (storlek). `SPEC.md`,
`crates/vy-abi`, `docs/ABI-1.0.md`, `Cargo.toml`, `Cargo.lock` och `modules/` är orörda (diff
mot `d7d0d6c`: 0 rader, kört). `tools/spec_trace.py`: 143 av 143 (kört).

**Risk.** Räknar shadern fel på ett kort ritas fyllda polygoner fel i fönstret på Windows och
Linux. `vy-cli`, konformanssviten och Mac-klienten är opåverkade, och ingen grind märker det,
eftersom ingen grind kör på ett kort. Skyddet är provet vid start och `VY_NO_GPU_FILL`. Är
gränsen för shaderns arbete för hög kan en sida göra fönstret segt, på en mjukvaru-GL mycket
segt. Ingen sandlåda, import eller capability berörs.

**Bevis.** Eget, på `22cd1bd`:

- **Modellen mot tiny-skia** (`probe_fill.rs`, generatorerna A–F och H; `Mask::fill_path`,
  varje pixel). Punkter på och en ulp eller 1/512 från hela pixlar, kvartar, delradernas mitt
  (k/4 + 1/8) och 1/256-steg; på dukens sidor och hörn; konvexa höljen med kollineära och
  dubblerade punkter, medurs och moturs; godtyckliga polygoner (flugor, spikar, nyp); flisor
  och höjder kring 1/4096; koordinater upp till 2²⁷ (det en display list bär, gånger skala 8);
  dukar från 1 × 1 till 96 × 7, remsor om 8191 × 1 till 8191 × 64 åt båda håll, och
  8191 × 8191 (rader i urval); kanter så flacka att lutningen kläms till ett `i32`
  (106 709 polygoner). Release (fill.rs ensam mot tiny-skia): 1 801 650 fall, 1 403 401
  tagna, 161 101 "ingenting", 3 738 miljoner pixlar, **0 avvikande, 0 fall där `Some(0)` ges
  men referensen ritar**. Av 1 050 650 konvexa (3–10 hörn före klippning) avvisas ingen.
  Samma generatorer i debug (referensens egna `debug_assert` på): 281 245 fall, 0 avvikande
  under 2²⁹.
- **Hela kedjan** (generator G, debug): 6 000 listor med en svart polygon på vit duk, skala
  0,5–3, ritade av `raster_reference::render` och av `raster::render`. 4 799 tagna, 3 718 233
  pixlar: varje pixel inom opkodens fotavtryck är 255 minus modellens täckning, i båda.
  `Pixmap::fill_path` med skala och `Mask::fill_path` ger alltså samma täckning.
- **GLSL mot Rust, läst.** Samma satser. Skillnaderna är utan verkan: `stop` börjar på
  −2147483647 i stället för `i32::MIN`; `* 16` i stället för `<< 4`. För en polygon regeln
  tar är det som skiftas aldrig negativt och ingen summa slår om (x ligger inom duken, högst
  8191 · 4 · 65536 + 32768 < 2³¹), så varken `>>` på negativa tal eller omslag i GLSL kommer
  någonsin i fråga. Index i tabellen är aldrig negativa.
- **OpenGL ES, kört.** `context()` ändrad att be om ES först: "OpenGL ES 3.2 (llvmpipe …)",
  GL-testet grönt på 114 s, `fill` 0 av 1 810 432, `polygons` och `pages` samma tal som i GL.
- **GL-testet** på commiten: debug grönt på 115 s, release grönt (281 s med bygge). `polygons`
  0,022 % mot 0,023 % från täckning, 3,1 mot 47,2 MB; `pages` 3,228 % / 0,101 % / störst 40 /
  värsta bild 0,624 %. Talen för `pages`, `frame_2000`, `random` och `strokes` är desamma som
  i författarens fil från v0.3.1 (`/tmp/gpufill/before-gl.txt`); föräldern körde jag inte.
- **Mätt om, release** (författarens sond genom `GlContext::compose`, 150 bilder i spel,
  2560 × 1080; "av" är `VY_NO_GPU_FILL=1`, alltså v0.3.1:s väg i samma binär):

  | | bygga, av | på | till kortet, av | på | polygoner / banor kvar |
  | --- | --- | --- | --- | --- | --- |
  | Hopp nivå 5 | 7,38 ms | 0,28 ms | 6 074 kB | 515 kB | 755 / 4 |
  | Dockor nivå 6 | 8,04 ms | 1,64 ms | 2 540 kB | 1 119 kB | 1 475 / 1 |

  Hopp nivå 1–5 så som `tests/gl.rs` mäter (processorn före kortet, P50): 1280 × 800 på
  0,31–1,10 ms, av 1,26–6,70; 1920 × 1080 på 0,46–1,17 ms, av 1,85–8,97; till kortet
  0,29–0,47 MB mot 0,96–5,40. Shaderns arbete i samma körning: Hopp 1,6–10,9 kanter per pixel
  (median 2,9), Dockor 1,6–2,0. Noteringens "2 till 10" och "kring 2" stämmer.
- **Storlek.** `cargo build --release -p vy-shell`, byggt två gånger: 24 725 440 byte. v0.3.1
  var 24 682 296 i CI, så ändringen kostar omkring 43 000 byte (olika maskiner).
- **Grindar jag körde om:** `cargo fmt --all --check`, `spec_trace.py`, `cargo test -p
  vy-render --lib` (48 gröna, 1 ignorerad; `fill::` 8 av 8), GL-testet (ovan), clippy för
  `vy-render` och `vy-shell` med alla mål, och för `vy-shell` utan `gl` (macOS-stubbens väg).
- **Inlagda fel:** 34 i `fill.rs` mot enhetstesterna och 9 mot GL-testet (0026:5).

Från författaren, inte omkört: `cargo test --workspace` (493 tester), arbetsytans clippy,
modulernas grindar, konformanssviten och Dockor nivå 4.

**Prestandagrinden.** `bench --compare` körde jag inte, och författaren hänvisar till att
mjukvaruvägarna är orörda. Det räcker: `fill.rs` byggs bara med `gl` eller i test, `raster.rs`
och `renderer.rs` är orörda (läst i diffen), och benchen går inte genom fönstret.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. En sidas flyttal når ny kod i huvudprocessen (`polygon_edges`)
och nytt arbete i shadern. Koden: 0 panik i 2,1 miljoner fall, också med koordinater upp till
3 · 10³⁸, och GL-ritningen ligger redan under `guarded`. Arbetet: begränsat, se 0026:2.
Noteringens stycke "Hot och risk" stämmer i sak men inte i två av talen (0026:3).

## Fynd

**0026:1 – Medel. Provet vid start ser inte det det är till för.**
`check_fills` ritar sex polygoner på 64 × 64, en instans i taget med första kant 0, och
jämför med `fill::coverage`. Fyra inlagda fel i GLSL-koden visar vad som slinker förbi:

| inlagt fel i shadern | provet vid start | testets exakta prov (600 till) | resten av GL-testet |
| --- | --- | --- | --- |
| en hel pixel är 64 på varje delrad | fäller (139 av 24 576) | fäller | märker inget |
| x avrundas med 32767 | **godkänner** | fäller (103 av 1 810 432) | märker inget (störst 57) |
| x fel från 128 pixlar (bitar över 2²⁵ borta) | **godkänner** | **godkänner** | fäller (418 fel) |
| bara kanttabellens första rad läses | **godkänner** | **godkänner** | bara `pages` fäller |

På duken om 64 pixlar blir x i 16.16 aldrig större än 2²⁴; ett fönster om 2560 behöver 2²⁹·³.
En drivrutin som räknar heltal med 24 bitars noggrannhet, eller hämtar fel texel från rad två,
godkänns alltså, och det är just den sortens drivrutin noteringen säger att provet är till
för. Dessutom:
- Provet kräver `polygons > 0`, inte att alla sex ritades.
- `while gl.get_error() != NO_ERROR {}` har inget tak. Enligt specifikationen tar den slut;
  en drivrutin som fortsätter svara med fel hänger klienten vid start, före fallet tillbaka
  till processorvägen. Läst, inte framkallat, och att en sådan drivrutin finns har jag inte
  belagt. Ett tak kostar en rad.
- `VY_NO_GPU_FILL` hoppar inte över provet. Kraschar eller hänger drivrutinen i provets
  ritning hjälper variabeln inte; bara `VY_NO_GL`.
- Falskt underkänt såg jag inte: provet går igenom på llvmpipe i GL 4.5 och ES 3.2. Svart på
  vitt ger 255 − täckning exakt i blandningen. Det lämnar ingen sida och inget GL-tillstånd
  som första bilden inte själv sätter om (läst); `stats()` visar provets tal tills första
  sidan ritats.
**Åtgärd:** lägg till (a) en rektangel på åttondels pixlar, t.ex. (10,125; 8,375)–(50,625;
40,125) – prövat: med den fäller provet avrundningsfelet (66 av 28 672); (b) en remsa så bred
som den största duken fyllningen tar (8191 × 2) med en polygon längst ut, och en så hög;
(c) en polygon med sexton kanter; (d) en instans vars första kant ligger på tabellens andra
rad. Kräv att alla ritades. Ge slingan ett tak. Låt `VY_NO_GPU_FILL` hoppa över provet. Låt
testets exakta prov gå på samma dukar.

**0026:2 – Medel. Gränsen för shaderns arbete är inte mätt på något kort, och på en
mjukvaru-GL är den mycket dyr.**
`FILL_EDGES_PER_PIXEL` är 128. Hopp använde som mest 10,9. Vid gränsen gör shadern 512
kantprov och 128 texelhämtningar per pixel av duken och bild: 1,4 miljarder kantprov per bild
i 2560 × 1080. Vad ett kort gör med det vet ingen. Här, llvmpipe, release, P50 till
`glFinish`, två varianter av listan ritade omväxlande (`probe_gl.py`):

| lista | 1280 × 800 på | av | 2560 × 1080 på | av |
| --- | --- | --- | --- | --- |
| 32 fyrhörningar över duken (128 kanter/pixel) | 474 ms | 16 ms¹ | 1 308 ms | 39 ms¹ |
| samma och 31 rektanglar (hela rasterbudgeten) | 673 ms | 20 ms¹ | – | – |
| 8 sextonhörningar över duken | 249 ms | 83 ms | 720 ms | 255 ms |
| 3 polygoner, 11 kanter/pixel (Hopp som värst) | 50 ms | 47 ms | 126 ms | 104 ms |
| 65 000 trianglar (bygga 6,9 mot 105 ms) | 170 ms | 247 ms | – | – |
| 65 000 sextonhörningar (bygga 44 mot 174 ms) | 360 ms | 341 ms | – | – |
| 32 klipp i varandra, 4 rektanglar, inga polygoner | 434 ms | 430 ms | 800 ms | 862 ms |

¹ Ritad av processorvägen och uppladdad: listan är mer täckning än pipelinen rymmer.

Läsning: huvudprocessens eget arbete blir aldrig större än förut (bygga 44 mot 174 ms i värsta
fallet). Det som växer är shaderns, och där en mjukvaru-GL kör shadern är en lista vid gränsen
30 gånger dyrare än på v0.3.1:s väg. En lista med Hopps värsta last (11 kanter per pixel)
kostar där 6 % mer i 1280 × 800 och 21 % mer i 2560 × 1080. Sista raden visar att v0.3.1
redan har en lika dyr lista utan polygoner (klippen är orörda i diffen), så noteringens
"inget nytt verktyg som inte är begränsat" håller: begränsat är det.
Men gränsen är vald efter "trettiotvå fyrhörningar", inte efter en mätning. Klienten väljer
inte heller processorvägen på en mjukvaru-GL (noteringens "Kvar"); ingenting i skalet märker
en långsam drivrutin (läst).
**Åtgärd:** mät listan "32 fyrhörningar" på ägarens kort (sonden finns), och sätt gränsen
efter det. Utan mätning: sänk till det sidorna behöver med marginal (32 är tre gånger Hopps
värsta; `large` i GL-testet håller i dag gränsen mellan ungefär 120 och 310, läst, och får
följa med). Låt klienten välja processorvägen när `GL_RENDERER` är en mjukvarudrivrutin; det
tar också hand om sista raden.

**0026:3 – Låg (text). Fyra påståenden i noteringen och commit-meddelandet håller inte.**
- "OpenGL ES-vägen … är inte körd: ingen maskin här eller i CI ger en ES-kontext." Mesa ger
  en när man ber om den (ovan). Ett steg i CI som ber om ES först skulle hålla den vägen.
- "Upp till 16 % långsammare" på mjukvaru-GL. Noteringens egen tabell säger upp till 22 %
  (54,5 → 66,7 ms) och 18 % (14,4 → 17,0). Mätt i samma binär och session är Hopp −7 … +7 %
  (1280 × 800: 14,5/14,0, 22,0/23,7, 30,0/31,2, 32,1/33,7, 35,5/37,6 ms på/av; 1920 × 1080:
  27,3/25,6, 39,1/40,0, 56,1/58,7, 64,0/63,2, 60,5/62,7). "Inte snabbare" stämmer; talet inte.
- "Nu kostar samma polygoner några kilobyte." För stora polygoner ja (53 kB för 32 över
  duken). För många små är kanterna mer än täckningen: 65 000 sextonhörningar om 7 pixlar är
  19,5 MB per bild mot 7,0 MB förut; 65 000 trianglar 6,0 mot 6,0.
- "Kanttabellen har en [gräns] (texturens största sida)." Med texturer om 16 384 är den
  gränsen 16,7 miljoner kanter (268 MB). Det som binder är 65 536 opkoder gånger sexton
  kanter: 16,8 MB per bild.
**Åtgärd:** rätta meningarna.

**0026:4 – Låg. Från 2²⁹ pixlar är modellen inte referensen, och ingenting i `fill.rs` säger
nej.**
tiny-skia skiftar gränsraderna två steg i ett `i32`; når polygonens nederkant 536 870 912
ritar referensen ingenting, medan `polygon_edges` tar polygonen (prövat: 536 870 848 lika,
536 870 912 olika; i generator C 888 avvikande av 6 535 fall mellan 2²⁹ och 2³¹, 0 av 5 512
under). I debug stannar tiny-skia där på en egen `debug_assert`. En display list bär högst
2²⁴ logiska pixlar (`MAX_MAGNITUDE`), så det krävs skala 32; skalet ger högst fönstrets skala
gånger zoom 2. Onåbart i dag, men gränsen står ingenstans, och författarens "jättar" slutar
vid 2 · 10⁶.
**Åtgärd:** `polygon_edges` svarar `None` för en koordinat över 2²⁷, med ett test.

**0026:5 – Låg. Testerna håller räkningen hårt; två konstanter och provets nej-gren håller
de inte.**
`mutate_fill.py` och `mutate_gl.py`, ett fel i taget.
- `fill.rs`, 34 fel: författarens tester fäller 19 (hel pixel 64, avrundningen borta eller
  0x7FFF, `fb`/`fe` omkastade, klipparens vändning och vänstersnitt, regeln som alltid säger
  ja, båda `Some(0)`-fallen, aldrig klippt, `last_y`, 31 i stället för 32 på två ställen,
  dukar över 8191, vindningen med flera). 15 överlever. Tretton av dem ändrar ingen pixel:
  sju ger samma bild (`>` för `>=` i klipparens sidor och rader, grenen för nästan vågräta
  linjer, alltid klippt, alltid 64-bitars division, `n < 2`), två skiljer bara om en `f64`
  hamnar utanför sin egen linje, och fyra är regelns skyddsnät (x och rader inom det gångna,
  `i32`, vindningen), som inte kan lösa ut för en sluten polygon på en duk under 8192 (läst).
  Mina sonder fäller inte heller dem.
- Två är riktiga hål. **Lutningens klämning** (`fdot16::div`) kan tas bort utan att något
  test märker det; generator H fäller det, och visar att porteringen är rätt. **`MAX_EDGES`
  17** överlever både enhetstesterna och hela GL-testet: GLSL-koden har `16` och `1024` i
  klartext, och inget binder dem till `MAX_EDGES` och `EDGES_PER_ROW`.
- GL-sidan, 9 fel: 7 fälls. Fel första kant fälls brett. Gränsen avstängd fälls av ett enda
  villkor (`large`, 60 sexhörningar). **Provet vid start som alltid godkänner överlever**:
  inget test får provet att säga nej, så varken avstängningen eller raden `raster:` är körd
  med ett underkänt prov. Hel pixel 64 tillsammans med ett prov som alltid godkänner fälls
  bara av det exakta provet. De övriga står i tabellen under 0026:1.
- Villkoren i `polygons`: `over` får vara 601 pixlar (en tiotusendel, räknat) fler än från
  täckning, där hela klassen har 1 408; avrundningsfelet ovan ryms. `bytes_on * 4 >
  bytes_off` tillåter 3,8 gånger dagens 3,1 MB. Slappa, men inte tomma: fel första kant
  fäller det första. Det som håller fyllningen är det exakta provet, inte de här.
- `check_fills` är `pub` och tar bort anroparens sida ("Leaves no page behind"); anropad mitt
  i en körning visar `present` ingen sida förrän nästa ritning. Skalet anropar den bara i
  `new`.
**Åtgärd:** sätt in konstanterna i shaderkällan med `format!`, eller ett test som jämför dem.
Ett enhetstest med flacka kanter (H). Ett test där provet underkänns (en krok som ger
`check_fills` fel facit räcker) och `fills()` säger varför.

**0026:6 – Låg. Bifynd, inte ändringens.**
- 32 klipp i varandra och fyra genomskinliga rektanglar kostar en mjukvaru-GL 0,43 s per bild
  i 1280 × 800 (processorvägen ensam: 3,3 ms). Så är det i v0.3.1 också. Se 0026:2.
- Fotavtrycket räknas som `x·s + (bredd)·s` i `f32`. Med en koordinat nära ±2²⁴ tappar det
  bråkdelen, och referensen ritar utanför det GL-vägen ritar: 501 pixlar i 6 000 listor i
  generator G, och 213 polygoner utan fotavtryck alls. Fyrkanten var fotavtrycket också före
  ändringen. Sett i modellen, inte i GL.

## Inte prövat

- **Inget grafikkort**, inget Windows, inget macOS. Att heltal räknas i 32 bitar, att
  `texelFetch` ur `RGBA32I` ger rätt tal, att blandningen ger 255 − täckning och vad 128
  kanter per pixel kostar är prövat på llvmpipe och ingen annanstans. ES-körningen är Mesas
  ES på samma mjukvara, inte ett kort som bara har ES.
- Föräldern `d7d0d6c` byggde jag inte. "Av" i mätningarna är fyllningen avstängd i samma
  binär; att den vägen är v0.3.1:s är läst i diffen. Storleken jämför jag med CI:s tal.
- Klienten i ett riktigt fönster. Allt gick genom GL-testets dolda fönster och det huvudlösa
  skalet. Raden `raster:` och de två nya raderna i "Bildtid" är lästa, inte sedda i panelen.
- Polygoner under klipp och med genomskinlig färg byte för byte: där gäller toleransen, som
  förut (`polygons`, `pages`).
- Hela kedjan (G) bara i debug och på dukar upp till 96 pixlar. Dukar över 8191 (där
  fyllningen ska säga nej) bara genom författarens test.
- Gränsen vid andra värden än 128, och provet med de föreslagna polygonerna utom
  rektangeln.
- En förlorad kontext mitt i provet, och en drivrutin som ger GL-fel i det.
- `cargo test --workspace`, arbetsytans clippy, modulernas grindar, konformanssviten och
  `bench` körde jag inte om.
