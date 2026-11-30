# Fyllda polygoner ritas av grafikkortet

Gren `gpu-fill`. Skrivet av byggagenten. Bara klienten ändras: ingen mening i `SPEC.md`,
ingenting i ABI 1.0, ingen sida. Granskad i `docs/reviews/0026-gpu-fyllning.md`; det som står
här är läget efter rättningarna av 0026:1–0026:5, och de rättningarna är inte granskade om.

## Varför

I fönstret på Windows och Linux ritade grafikkortet rektanglar, text och bilder, men varje
`PATH` rasteriserades först på processorn (tiny-skia) till en textur av täckning som laddades
upp i varje bild. Hopp och Dockor är nästan bara fyllda polygoner, så för dem gjorde
grafikkortet lite. Mätt här i 2560 × 1080 (ägarens skärm), sidan i spel, release, 150 bilder:

| | bygga åt kortet (P50) | till kortet per bild |
| --- | --- | --- |
| Hopp nivå 5 | 7,9–8,6 ms | 6 057 kB |
| Dockor nivå 6 | 8,5 ms | 2 524 kB |
| Dockor nivå 4 | 7,0 ms | 2 616 kB |

"Bygga" är ren processortid i huvudprocessen. Maskinen här är långsam (två kärnor, 2,1 GHz),
men av en bild på 16 ms är det hälften.

## Vad som är byggt

**Referensens egen kanträkning, gjord av shadern.** Referensen fyller en bana med tiny-skias
kantutjämnande fyllare. Den är heltalsräkning: varje pixelrad är fyra delrader; varje kant
stegas i 16.16 fixpunkt med en kvarts pixels upplösning; på varje delrad läggs det som ligger
mellan kanterna till pixlarnas täckning i sextondelar (64 + 64 + 64 + 63 = 255 för en hel
pixel). För en polygon behövs fyra heltal per kant: x på kantens första delrad, steget per
delrad, första och sista delrad. Med dem kan en fragmentshader göra samma räkning för sin egen
pixel och få samma byte.

- `crates/vy-render/src/fill.rs` är den halva som inte är GLSL. `polygon_edges` ställer upp
  kanterna som tiny-skia gör (`LineEdge::new`, och dess linjeklippare när polygonen når utanför
  duken), och `coverage` är shaderns räkning, skriven i Rust för att kunna prövas pixel för
  pixel mot tiny-skia.
- `crates/vy-render/src/gl.rs`: kanterna går till kortet som en heltalstextur (`RGBA32I`, en
  texel per kant), en fylld polygon är en instans som pekar ut sina kanter, och shaderns
  funktion `fill` är `coverage` översatt sats för sats.

**Vilka banor.** En fyllning (inget streck) med en kontur av räta linjer, där varje delrad som
korsar polygonen har exakt två aktiva kanter, en uppåt och en nedåt, och högst sexton kanter
efter klippning. Varje konvex polygon är sådan. Regeln prövas på de uppställda kanterna, inte
på geometrin. Allt annat (kurvor, streck, flera konturer, självkorsande former med fyra
korsningar på en delrad) går som förut genom en täckningstextur. En polygon som referensen inte
ritar något av (helt utanför duken, utan bredd eller höjd, eller ett hörn som sticker in mindre
än till första delradens mitt) blir ingen instans alls.

**Gräns för shaderns arbete.** Shadern går igenom polygonens kanter för varje pixel i dess
fotavtryck. Summan av det över en bilds polygoner får vara högst 32 kanter per pixel av duken
(`FILL_EDGES_PER_PIXEL`): åtta fyrhörningar stora som duken, bakom varandra. Mätt i
2560 × 1080: Hopp i spel på nivå 5 ligger mellan 2 och 11, Dockor på nivå 6 kring 2. Gränsen
är alltså tre gånger det mesta en sida här har behövt. Den är inte mätt på något grafikkort
(granskning 0026:2); första versionen hade 128, som på en grafikdrivrutin i mjukvara kostade
0,5 s per bild i 1280 × 800. Över gränsen ritas polygonen ur täckning som förut, och den vägen
har sin egen gräns (åtta dukar, sedan ritar processorvägen bilden). Rasterbudgeten
(SPEC-5.3.3) gäller som förut: GL-vägen ritar bara de opkoder referensen hinner med.

**Gräns för koordinater.** En polygon med en koordinat över 2²⁷ pixlar tas inte. Vid 2²⁹ slår
tiny-skias egen radräkning om, och referensen ritar då ingenting av en polygon som täcker
duken (granskning 0026:4). En display list bär högst 2²⁴ logiska pixlar, så det ligger en
skala om åtta bort.

**Prov vid start.** Shaderns räkning måste ge referensens byte, och bara drivrutinen kan visa
att den gör det. När pipelinen byggs ritas elva polygoner, en i taget, och läses tillbaka;
varje pixel jämförs med `fill::coverage`. De är valda efter vad en drivrutin kan räkna fel på
(granskning 0026:1):

- på en duk om 64 × 64: inne på duken, över dess kanter, mycket större än duken, tunnare än en
  pixel, på åttondels pixlar (där ett x avrundat åt fel håll syns) och en med sexton kanter;
- på remsor så långa som den största duk fyllningen tar (8 191 pixlar), en liggande och en
  stående: x och delrader med alla bitar de kan ha;
- två av dem pekar ut kanter på tabellens senare rader, en över ett radslut.

Alla elva måste gå att rita. Skiljer sig en enda pixel stängs fyllningen av för den kontexten
och polygonerna ritas ur täckning som i v0.3.1. Raden `raster:` i loggen och i devtools flik
"Bildtid" säger vilket: "polygons filled by the shader", eller varför inte.
`VY_NO_GPU_FILL=1` i miljön stänger av fyllningen för hand, och då ritas inte heller provet.

**Devtools.** "Bildtid" har två rader till: `polygoner fyllda av kortet` och `banor räknade av
processorn`, medianer per bild.

## Mätt efter ändringen

Samma körning som ovan (2560 × 1080, release, 150 bilder i spel):

| | bygga, före | efter | till kortet, före | efter | polygoner av shadern | banor kvar på processorn |
| --- | --- | --- | --- | --- | --- | --- |
| Hopp nivå 5 | 7,9–8,6 ms | 0,26–0,28 ms | 6 057 kB | 515 kB | 755 | 4 |
| Dockor nivå 6 | 8,5 ms | 1,7–1,8 ms | 2 524 kB | 1 119 kB | 1 475 | 1 |
| Dockor nivå 4 | 7,0 ms | 1,65 ms | 2 616 kB | 1 063 kB | inte räknat | 1 |

Det som blir kvar i Dockor är en enda bana: golvets rutnät, nio linjer ritade som ett streck
om en pixel med ett fotavtryck på 1 988 × 358 pixlar. Den kostar 0,7 MB och det mesta av de
1,7 ms. Streck ritas inte av shadern.

`docs/EXEMPEL.md` har tabellen för Hopps fem nivåer i 1280 × 800 och 1920 × 1080, mätt på
`tests/gl.rs`s sätt: 1,2–7,9 ms före, 0,4–1,4 ms efter.

**På en grafikdrivrutin i mjukvara blir det inte snabbare.** Där kör processorn shadern, och
det är inte billigare än tiny-skia. Samma mätning (`to glFinish`, P50, Mesa llvmpipe), före
och efter:

| | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- |
| 1280 × 800, före | 14,4 ms | 21,7 ms | 27,6 ms | 31,6 ms | 36,0 ms |
| 1280 × 800, efter | 17,0 ms | 22,2 ms | 28,1 ms | 32,6 ms | 36,6 ms |
| 1920 × 1080, före | 26,3 ms | 37,9 ms | 51,6 ms | 54,5 ms | 59,8 ms |
| 1920 × 1080, efter | 26,6 ms | 41,6 ms | 59,0 ms | 66,7 ms | 69,4 ms |

I den här mätningen är det 1–22 % långsammare. Granskaren mätte om i samma binär och samma
session och fick mellan 7 % snabbare och 7 % långsammare. Säkert är bara att det inte blir
snabbare där. Det hör till ett fynd för sig: på en mjukvaru-GL är klientens egen mjukvaruväg
snabbare än GL-vägen, före och efter (granskning 0025 mätte 63 mot 41 bilder/s). Klienten
borde välja mjukvaruvägen själv där. Det är inte gjort här.

## Bevis

- **Modellen mot tiny-skia, byte för byte** (`fill.rs`, i `cargo test`): 4 000 konvexa
  polygoner på duken, 4 000 över dukens kanter, 6 000 godtyckliga polygoner (konvexa eller
  inte, självkorsande eller inte: antingen avvisade eller rätt), 1 500 rektanglar, flisor och
  jättar, och 3 000 trianglar med en kant så flack att dess lutning inte ryms i tiny-skias tal
  och kläms. Varje pixel på duken jämförs med `Mask::fill_path`. Inga konvexa avvisas.
  Punkterna skalas bit för bit som referensen skalar dem (2 000 fall, sju skalor).
- **Modellen mot referensrenderaren** (`fill.rs`): 600 display lists med en svart polygon på
  vit duk, sex skalor, ritade av `vy_render::render`: varje pixel är 255 minus modellens
  täckning.
- **Granskarens sonder** (granskning 0026, inte i repot): 1,8 miljoner polygoner valda för att
  vara elaka, 1,4 miljoner tagna, 3,7 miljarder pixlar, 0 avvikande.
- **Shadern mot modellen, byte för byte** (`tests/gl.rs`, Mesa llvmpipe): provets elva och 800
  genererade polygoner, 591 med något på duken, 8 252 585 pixlar, 0 som inte är referensens
  byte. Granskaren körde samma test i en OpenGL ES 3.2-kontext från Mesa: grönt, samma tal.
- **Provet fäller det det ska** (inlagda fel i shadern, ett i taget, se commit-meddelandet
  för utfallet): x avrundat med 32767, x utan bitarna över 2²⁵, och bara kanttabellens första
  rad läst. De tre gick igenom det första provet.
- **Ett underkänt prov** (`tests/gl.rs`): provet får ett facit som är en nivå fel; fyllningen
  stängs av och säger varför, förblir av när den begärs, polygonerna ritas ur täckning, och
  ett godkänt prov slår på den igen.
- **Bilden mot referensen** (SPEC-11.3.2): en ny klass `polygons`, 60 listor av konvexa
  polygoner under klipp och över dukens kanter: 0,022 % av pixlarna mer än 2 nivåer ifrån med
  shaderns fyllning, 0,023 % när samma listor ritas ur täckning; 3,1 MB mot 47,2 MB till
  kortet.
- **Alla sidor, bild för bild** (klassen `pages`, 271 bilder av de 21 modulerna): 3,228 % av
  pixlarna skiljer sig alls, 0,101 % med mer än 2, största avvikelse 40, värsta bild 0,624 %
  (hopp 800 × 600). Samma tal till tre decimaler som i v0.3.1 (`d7d0d6c`, kört här i samma
  session). `frame_2000`, `random`, `strokes` och fönstrets komposition är också oförändrade.
- **Gränserna** (klassen `large`, 1 100 × 1 000): tolv ytor stora som duken ritas av shadern;
  av tjugo ritar den sexton och fyra kommer ur täckning; fyrtio är mer täckning än pipelinen
  rymmer och ritas av processorvägen, med fyllningen eller utan; fem sexhörningar är shaderns.
- **Storlek** (granskarens bygge av första versionen): klienten 24 725 440 byte, 274 560 under
  taket i SPEC-12.3.1.

## Hot och risk

- **En sida som vill sänka klienten** får inget nytt verktyg som inte är begränsat:
  rasterbudgeten stoppar listan som förut och shaderns arbete har sin gräns. Stora polygoner
  kostar nu några kilobyte i stället för en duk täckning var (53 kB för fyrtio över duken).
  Många små kostar mer i kanter än de gjorde i täckning: granskaren mätte 65 000
  sextonhörningar om sju pixlar till 19,5 MB per bild mot 7,0 MB förut, och 65 000 trianglar
  till 6,0 mot 6,0. Taket är sexton kanter per opkod och 65 536 opkoder per lista: 16,8 MB per
  bild. Huvudprocessens eget arbete blev i granskarens värsta fall mindre än förut (44 mot
  174 ms). En lika dyr lista utan polygoner fanns redan i v0.3.1 (32 klipp i varandra).
- **En drivrutin som räknar fel** fångas av provet vid start, om felet syns på de elva
  polygonerna. Ett fel som bara syns på andra former fångas inte; `VY_NO_GPU_FILL` är vägen
  runt, också för en drivrutin som inte tål provet.
- **Avvikelse från referensen**: toleransen i SPEC-11.3.2 är orörd och testet är detsamma.
  Skillnaden mot förr är att täckningen för en polygon som klipps av dukens kant nu räknas som
  referensen räknar den (klippt mot duken) och inte mot opkodens fotavtryck.

## Inte prövat

- **Inget grafikkort har kört shadern.** Allt GL här och hos granskaren är Mesa llvmpipe.
  GLSL lovar att heltal räknas i 32 bitar; provet vid start är till för den drivrutin som
  inte håller det.
- **Gränsen för shaderns arbete** är inte mätt på något kort, varken vad 32 kanter per pixel
  kostar eller om det är för snålt för en sida som behöver mer.
- **OpenGL ES-vägen** (`#version 300 es`) har jag inte kört. Granskaren fick en ES-kontext av
  Mesa genom att be om ES först, och GL-testet var grönt. Inget steg i CI gör det.
- Vad provet vid start kostar på ett kort: elva små ritningar och elva avläsningar innan
  första bilden.
- Windows och macOS byggs av CI. macOS har ingen GL-väg och berörs inte.
- Prestandagrinden (`bench --compare`) mäter mjukvaruvägarna, som inte är rörda: `fill.rs`
  byggs bara med GL-vägen.
- Rättningarna efter granskningen är inte granskade om.

## Kvar

- Streck ritas ur täckning (Dockors rutnät ovan).
- `Shell::compose` kopierar fönstrets hela ram och nollställer sidans yta i varje bild av
  sidan: 3,0 ms per bild i 2560 × 1080 här, mätt i samma körningar (`docs/notes/bildtid.md`).
  Rättat i `docs/notes/ram-i-fred.md`.
- Klienten väljer inte mjukvaruvägen på en mjukvaru-GL (ovan). Där är 32 klipp i varandra
  också dyra: 0,4 s per bild i 1280 × 800 (granskning 0026:6), i v0.3.1 likaså. Rättat i
  `docs/notes/mjukvaru-gl.md`.
- Ett steg i CI som kör GL-testet i en ES-kontext.
- Fotavtrycket för en opkod räknas i `f32`. Med en koordinat nära ±2²⁴ tappar det bråkdelen,
  och referensen ritar då pixlar utanför det GL-vägen ritar (granskning 0026:6). Så var det
  före ändringen också.
