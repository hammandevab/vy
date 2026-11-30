# Hopp: grafiken och fem nivåer

2026-11-28, efter `1e4d6f1`. Ägaren bad om mycket mer grafik i Hopp, för att kunna väga bildtakt mot
kraft i klienten. Sidan ritar nu en hel värld och har fem grafiknivåer som går att byta medan man
spelar, och en rad som visar vad varje bild kostar. Banan och reglerna är orörda. `docs/notes/hopp.md`
beskriver spelet; talen under "Mätt" där gäller versionen före den här.

Samma dag blev Hopp ett helt spel med 24 banor: se `docs/notes/hopp-spel.md`. Nivå 5 är glesare
efter det och talen nedan gäller versionen före.

## Vad som ritas

- **Kulissen.** Ett hav långt nedanför: band av `RECT` tvärs över fönstret mellan vågkammar som
  ligger stilla i världen, så de kommer emot en när figuren springer. Långt bort, där kammarna
  skulle ligga tätare än ett band får vara smalt, används varannan, var fjärde, var åttonde.
  Glitter på vattnet och moln mellan havet och öarna ligger i rutnät som står stilla (molnens
  driver med vinden). I ett högt fönster syns horisonten, och där finns en himmel och en sol.
- **Öarna.** Under varje ö hänger en klippa som smalnar och lutar lite åt sitt håll. Över sidorna
  går en gräskant, från nivå 4 med gräs som hänger ned. Ovanpå: rutor, blommor och gräs som vajar
  och viker undan där figuren står. Plattformarna som åker har pilar åt det håll de är på väg och
  en låga under sig. Fjädern har en spiral och hoppar ut när den kastar.
- **Det som bara syns.** 24 öar som inte hör till banan: tolv vid sidan av den och tolv långt
  nedanför, sedda genom mer luft. 28 träd, varav nio på banans öar. Figuren springer genom träden;
  de är inte med i reglerna.
- **Figuren, mynten och fyren.** Roboten har armar, ett mörkt glas med ögon som blinkar, ett bälte
  och en lampa på ryggen. Mynten vrids med en kant som syns från sidan och blänker när de står
  rakt mot ögat. Fyrens sten har åtta sidor och vrids i ett sken, med en ljusstråle uppåt.
- **Det som flyger.** Damm vid avstamp och landning och under fötterna, gnistor när ett mynt tas
  och när fjädern kastar, ljus där figuren sätts tillbaka och vid en flagga den nått, papper vid
  fyren, och korn som svävar i luften. Gnistorna är det enda i bilden som har ett eget tillstånd;
  det går på bildernas `dt_ms` och drar sina slumptal ur ett tal som börjar likadant i varje spel.

Allt annat är en funktion av platsen och spelets klocka. Därför står bilden stilla när spelet
vilar (SPEC-6.2.2), och samma tangenter i samma frames ger samma display list (SPEC-2.1.5).

## Vad en bild kostar

Det som styrde arbetet var vad värden tar betalt för. Den debiterade 32 bränsle per byte den läser
från sidan och per byte den skriver till display list (`FUEL_PER_HOST_BYTE`). Sedan den 30
november 2026 är det 8 (`FUEL_PER_DRAW_BYTE`, `docs/notes/avgift-per-byte.md`), och de debiterade
talen i tabellen är en fjärdedel; resten av anteckningen gäller avgiften 32. En banas kommandon
läses först och skrivs sedan, så de räknas två gånger:

| Form | Byte i listan | Debiterat |
| --- | --- | --- |
| `RECT` | 25 | 800 |
| `PATH` med tre hörn | 47 | 2 656 |
| `PATH` med fyra hörn | 56 | 3 232 |
| `PATH` med åtta hörn | 92 | 5 536 |
| `PATH` med sexton hörn | 164 | 10 144 |

Till det kommer sidans eget arbete, ungefär hälften så mycket till. Det var mer än jag först
räknade med: mätt i bränsle blev arbetet tre till fyra gånger fler instruktioner än samma kod
byggd nativt (callgrind räknade omkring en halv miljon per bild på nivå 3). Troligen för att
varje operand hämtas med en egen instruktion i WebAssembly. Profilen visade ingen enskild dyr
funktion, så det fanns inget ställe att laga; det som hjälpte var att göra mindre.

Första versionen av den nya bilden kostade 4,9 M bränsle på nivå 3 och 15,7 M på nivå 5, alltså
dubbla budgeten. Det som tog ned det, i ordning efter verkan:

- **Rita mindre av det som inte syns.** Träd långt bort ritas i en del, klippan i ett stycke,
  gräskanten utelämnas när den är tunnare än två pixlar, och rutor, blommor och gräs ritas bara
  där en enhet är bred nog i fönstret. Öarna långt nedanför ritas alltid kalt.
- **En yta, en bana.** Den gamla sidan fyllde varje sida av en låda och strök den sedan i samma
  färg, för att dölja skarven mot grannen. Pennan låter i stället varje hörn gå 0,7 pixel utåt.
  Det kostar några instruktioner och inga byte.
- **Räkna inte på det som inte ritas.** För en låda längs axlarna säger ögats plats vilka sidor
  som syns, innan något projiceras. Hörnen projiceras en gång och delas av sidorna. Det som hamnar
  utanför fönstret skickas inte.
- **Bygg för fart.** `opt-level = 3` i stället för `"s"`: modulen blir 112 849 byte i stället för
  80 575, och en bild på nivå 5 kostar 5,44 M i stället för 6,62 M.
- **En buffert.** `Path::clear` i SDK:t låter sidan bygga alla banor i en bild i samma `Path`.

Därefter är nivåerna avvägda så att vad sidan skickar ungefär dubblas för varje steg upp till
nivå 3 och växer med hälften för nivå 4 och 5.

## Mätt

Före start i 1280 × 800. Ritsteg, kB och sidans räkning står i de semantiska träden för fallen
`hopp-1280x800@1` och `-level1`, `-level2`, `-level4`, `-level5`; bränslet är `conformance --stats`.

| Nivå | Ritsteg | varav `PATH` | Display list | Bränsle | Sidans egen räkning |
| --- | --- | --- | --- | --- | --- |
| 1 | 114 | 101 | 7 kB | 0,68 M (8 %) | 9 % |
| 2 | 341 | 223 | 16 kB | 1,45 M (18 %) | 18 % |
| 3 | 672 | 438 | 32 kB | 2,73 M (34 %) | 34 % |
| 4 | 1 107 | 660 | 49 kB | 3,98 M (50 %) | 50 % |
| 5 | 1 768 | 897 | 71 kB | 5,44 M (68 %) | 70 % |

I bränsle är stegen 2,1, 1,9, 1,5 och 1,4 gånger. Ett kB är 1 000 byte.

Dyraste bilden på nivå 5, riktigt bränsle:

| Fönster | Bränsle | Hur |
| --- | --- | --- |
| 1280 × 800 | 5,68 M (71 %) | hela spelet, konformansfallet `hopp-1280x800@1-max`, 1 437 frames |
| 800 × 600 | 5,21 M | 722 frames, `spec_5_3_3_hopp_keeps_the_budget_through_a_run` |
| 1920 × 1080 | 5,73 M | samma test |
| 3440 × 1440 | 6,05 M (76 %) | samma test |
| 1080 × 1920 | 5,97 M | samma test |
| 1920 × 100 | 3,94 M | samma test |
| 3440 × 200 | 4,66 M | samma test |
| 7680 × 400 | 5,70 M | samma test |

Och 90 frames från start, mätt med egna fall (`conformance --stats`): 5,64 M i 3840 × 2160, 5,65 M
i 7680 × 4320, 6,31 M i 5120 × 1440, 6,13 M i 7680 × 600, 5,55 M i 12000 × 400, 4,69 M i
400 × 2000 och 3,52 M i 320 × 240.

Rasteriseringen tar 2–17 % av sin egen budget i konformansfallen. Modulen är 112 849 byte.

Sent i banan ser ögat färre öar framför sig, och en bild på nivå 5 kostar då 2–3 M. Banan är alltså
tyngst i början.

Vad klienten gör av bilderna, på byggmaskinen (två kärnor), mitt i ett hopp:

| | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- |
| Mjukvaruvägen, 1280 × 800 (`vy-cli bench --runs 100`, P50) | 1,9 ms | 3,7 ms | 5,1 ms | 6,9 ms | 7,5 ms |
| GL-vägen före grafikkortet, 1280 × 800 | 1,7 ms | 3,4 ms | 5,5 ms | 6,6 ms | 7,8 ms |
| GL-vägen före grafikkortet, 1920 × 1080 | 2,4 ms | 5,0 ms | 9,7 ms | 9,2 ms | 9,5 ms |
| Uppladdad täckning per bild, 1920 × 1080 | 1,7 MB | 3,9 MB | 4,9 MB | 5,5 MB | 5,3 MB |

GL-raderna är från `tests/gl.rs` byggd i release, som skriver ut dem (P50 av 32). "Före
grafikkortet" är instanser, klipptabell, banornas täckning och GL-anrop: det arbetet görs på
processorn vilket kort som än sitter i datorn. Resten av GL-vägens tid här är Mesa llvmpipe, en
grafikdrivrutin i mjukvara, och säger inget om ett riktigt kort. I GL-vägen är nivå 3 till 5
nästan lika tunga i 1920 × 1080: det som kostar där är ytan banorna täcker, och den är redan på
nivå 3 omkring tre fönster. Fler små banor lägger lite till.

Klienten ritar som mest en bild var sextonde millisekund (`FRAME_MS`), alltså 62,5 i sekunden. En
dator som hinner visar 60–63 bilder/s på alla nivåer; raden avrundar 62,5 till 63.

## Sidans egen räkning och taket

En sida kan inte se sitt bränsle. Pennan räknar därför själv: 32 per debiterad byte, och för sitt
eget arbete 180 000 per bild, 400 per rektangel, 1 050 per bana, 100 per kommando, 500 för en
form som visade sig ligga utanför fönstret och 60 för varje ruta den ser på i glittrets och
molnens rutnät. Talen är mätta, inte härledda. Raden nederst visar summan som andel av budgeten.

`spec_5_3_3_hopp_keeps_the_budget_through_a_run` håller varje bilds räkning mot vad runtimen
debiterade för den bilden, 722 bilder i vart och ett av nio fall: som mest 2,8 hundradelar av
budgeten under och 2,6 över. Testets gränser är 4 och 5,5.

Vad som håller en bild inom budgeten, efter granskning 0021:1:

- **Detaljerna går efter ett fönster 800 högt.** Hur mycket av ett ting som ritas avgörs av hur
  stort det vore där (`Pen::fine`). En större skärm får samma bild skarpare, inte en dyrare:
  3840 × 2160 kostar som 1920 × 1080.
- **Kulissen har en egen del.** Glitter och moln slutar när räkningen når 1,9 M, och rader där
  de vore mindre än ett par pixlar ritas inte. I ett lågt brett fönster ser ögat annars hur
  mycket hav som helst.
- **Världen tar slut.** När fönstret visar allt blir ett bredare inte dyrare: 6,54 M räknat i
  5120 × 1440 och 6,53 M i 20000 × 1000, genom botens hela spel. Ett fall från startön kostar
  mer (uppföljningen, U1): 6,72 M räknat i 7680 × 1200 i modulens test, 6,81 M i granskarens
  sökning från alla plattformar.
- **Taket.** Når räkningen ändå 6,9 M ritas resten av bilden som nivå 1 ritar, utan öarna och
  träden som bara syns. Kvar till 8 M är då 1,1 M: resten av en bild på nivå 1 är högst 0,7 M, och
  räkningens fel ryms i de 0,4 M som blir över (dess test tillåter 0,32 M under). Ingen bild
  har nått taket, men det dyraste fallet är 0,09 M ifrån.
  `a_frame_with_too_little_room_is_finished_plainly` prövar det genom att ge sidan mindre rum.

## Ritordningen

`view::order` tar nu 128 ting (förut 64) och hoppar över par som inte möts i fönstret; de flesta par
gör inte det. Av två ting som går in i varandra, där inget plan skiljer dem åt, ritas det vars
mitt ligger längst bort först. Förut avgjorde numret, så fyrens sockel ritades över figuren när den
kom flygande framför. Träden på banan och flaggorna är egna ting i ordningen. Träden på öarna vid
sidan ritas med sin ö.

`the_level_can_be_finished_with_every_coin` prövar ordningen var 40:e steg genom botens spel med
allt sidan ordnar: 16 plattformar med sina klippor, 24 öar, 3 flaggor, 9 träd, 12 mynt, figuren och
fyren. Ingen ring.

## Tester

46 i modulen (29 förut). Nya eller omskrivna:

- nivåerna: tangenterna 1–5 i båda raderna, en hållen tangent väljer en gång, knappen går runt,
  varje nivå skickar mer än den före, pennans räkning av byte stämmer med vad mocken tog emot, och
  raden säger just den andel räkningen ger;
- vad varje nivå ritar: öar vid sidan, träd och moln från 2; öar nedanför, glitter och korn från
  3; mer glitter och fler korn för varje nivå över det;
- `BUDGET` sänker en nivå i taget ned till 1;
- hela spelet genom sidan på nivå 1, 3 och 5 i två fönster; nivå 5 i tio fönster till, från
  320 × 240 till 20000 × 1000, utan att nå taket; samma spel två gånger ger samma display list
  varje bild, på nivå 5;
- med för lite rum ritas bilden färdig kalt: inom rummet och en bild på nivå 1, utan korn, med
  mindre glitter, med figuren kvar och nivån orörd;
- havet och himlen fyller fönstret kant i kant på hela pixlar, i tre fönster och skalor, alla
  nivåer;
- en kropp ritas som de sidor ögat står utanför, en låda ger samma banor genom den snabba vägen
  som genom den allmänna, och en yta ritas 0,7 pixel större än den är;
- pennan räknar, också det som hamnade utanför fönstret, och ritar kalt efter taket;
- gnistorna: lika många som nivån säger, samma i varje spel, de tar slut, och de ritas sist;
- ett mynt som tas är borta ur nästa bild;
- ingen landar på en ö som bara syns: det längsta hoppet från varje plattform vid varje tid, med
  plattformens fart, det sena hoppet efter kanten och figurens bredd inräknade, når inte fram
  (minst 0,33 enheter till godo); de låga öarna ligger under där en fallen figur sätts tillbaka;
- träden står på sina öar;
- en bild i vila är en bild i vila, före start och i paus;
- raden nederst: 16, 17, 17 ms blir 60 bilder/s och 16,7 ms;
- `the_conformance_case_is_the_bots_game`: händelserna i `hopp-1280x800@1-max` är botens
  tangenter, och testet skriver ut dem när banan eller boten ändras.

Tio konformansfall (fem förut): nivå 1, 2, 4 och 5 före start i samma fönster som nivå 3, och
`-max`, ett helt spel på nivå 5 med 126 tangenthändelser, där varje bild mäts mot budgeten och
trädet till slut säger "Framme!" och tolv mynt av tolv. Det är första fallet som visar slutet
(granskning 0020:5 saknade det).

Skripten i `raster_tests.rs` (vy-cli) och `tests/gl.rs` (vy-shell) trycker nu också 5, så nivå 5
går genom den snabba mjukvaruvägen och genom GL-vägen mot referensen: 231 sidbilder på GL, den
sämsta är Hopp med 0,69 % avvikande pixlar (gränsen är 3 %).

## Fynd i klienten: stora banor i GL-vägen

När jag läste hur fönstret ritar banor hittade jag två fel i `crates/vy-render/src/gl.rs`. Båda
gäller bilder som är lagliga men som ingen sida hade skickat förrän nu.

1. Banornas täckning packades i en textur som var 2 048 texlar bred. En bana vars synliga del var
   bredare gick inte in, och hela bilden ritades då på processorn. Hopp ritar öns ovansida som en
   bana, och den når ofta över hela fönstret. I ett fönster bredare än 2 048 fysiska pixlar
   (2560 × 1440, eller 1920 × 1080 i skala 1,5) hade alltså grafikkortet stått oanvänt i många
   bilder.
2. Texturens höjd hade inget tak. En bild med mer täckning än en textur rymmer gav ett GL-fel
   (`GL_INVALID_VALUE`) i stället för att ritas på processorn.

Rättat: texturen är så bred som fönstret kräver, och den får ha rader för åtta fönsterhöjder av
täckning, dock aldrig mer än kortets största textur. En bild med mer ritas på processorn. Åtta
räcker för Hopp: jag packade banorna ur varje bild på nivå 5 som GL-vägen gör (ett tillfälligt
test, inte kvar). Genom botens hela spel blev det som mest 3,2 fönsterhöjder, och när figuren
springer rakt ut och faller, så att ögat kommer nära stora ytor, 4,7: 10 MB i 1920 × 1080, 17 MB
i 2560 × 1440 och 38 MB i 3840 × 2160. Taket gör att vad en sida kan få huvudprocessen att
rasterisera och ladda upp per bild beror på fönstret och inte på kortet. Texturen kopieras inte
längre en extra gång före uppladdningen.

Testet i `tests/gl.rs` (klassen `large`) har två halvor. Tre ytor över 2600 × 240 ska ritas av
GL: utan breddändringen föll det med "drawn by the CPU path". Fyrtio ytor över 1100 × 1000 ska bli
rätt bild och ritas av processorvägen: före rättningen gav det `GL error 0x0501`. Det är prövat på
Mesa llvmpipe här, inte på ett riktigt grafikkort. Före nästa release bör `spec_11_3_2_gl_path`
köras på ägarens dator.

En sak att veta om GL-vägen och den här sidan: i 3840 × 2160 kan texturen bli 38 MB för en bild,
och på ett kort vars största textur är 8 192 ryms den då inte (9 938 rader), så den bilden ritas
på processorn. Det är inte nytt med rättningen, men Hopp är första sidan som når dit.

## Prestandagrinden

`vy-cli bench --runs 30` före (modulerna ur `1e4d6f1`) och efter, samma binär, samma maskin, samma
session. Alla andra moduler är byte för byte desamma som före. Två rader skiljer, båda för att
sidan själv är större och ritar mer:

| Rad | Före | Efter |
| --- | --- | --- |
| `compile.hopp` | 82 ms (34 KB) | 160 ms (110 KB) |
| `raster.page.hopp` | 2,4 ms (169 opkoder) | 6,1 ms (687 opkoder) |

Grindens bokstav är ingen regression över 5 %, och de här två raderna är över. Klienten är
densamma; det som har ändrats är sidan raderna mäter. Det är ett undantag som ägaren behöver godta
(granskning 0021:7).

Fyra rader till låg över gränsen i efterkörningen (`compile.block`, `raster.ops-2000-cold`,
`raster.mix-1800-200`, `raster.cards-2000`). De rör varken Hopp eller SDK:t och går på samma binär.
Omkörda en och en låg alla inom gränsen, så det var maskinen. Rättningen i GL-vägen rör inte
mjukvaruvägen som `bench` mäter.

## Granskning 0021

Granskaren mätte riktigt bränsle i fönster jag inte hade prövat och lade in 24 avsiktliga fel i
modulen. Det som ändrades efter den:

- **0021:1** (taket höll inte budgeten i ett lågt brett fönster: 8,4–8,9 M i 1920 × 100,
  3440 × 200 och 7680 × 400). Glittret ritades först och fick hålla på tills hela rummet var
  slut, rutorna det gick igenom räknades inte, och efter taket ritades ändå öarna och träden som
  nivå 1 aldrig ritar. Nu har kulissen en egen del, rutorna räknas, detaljerna går efter ett
  fönster 800 högt, och efter taket utelämnas det som bara syns. Samma fönster kostar 3,9, 4,7
  och 5,7 M. Budgettestet i `vy-cli` kör dem med riktigt bränsle.
- **0021:2** (tre av 24 fel fångades av ingenting, fem bara av guldbilder). Guldfall på nivå 1,
  2, 4 och 5, och tester för vad varje nivå ritar, ett taget mynt, gnistornas plats i ordningen,
  ytornas 0,7 pixel, radens andel och vad som utelämnas när rummet är slut. De 24 felen är inte
  körda om av mig.
- **0021:3** (testet om öarna räknade inte med det sena hoppet, överhänget och figurens bredd).
  Det gör det nu, och tre öar är flyttade utåt. Det testet säger är att ingen landar på en ö; en
  fallande figur kan snudda vid en sida, och det står i testets kommentar.
- **0021:4** (tre meningar sade mer än underlaget). Testet jämför nu varje bild, inte en per
  omgång. Meningen om stegen mellan nivåerna säger vad tabellen säger. Stycket om fönster som är
  för breda är omskrivet efter vad som faktiskt händer. kB är utskrivet som 1 000 byte.
- **0021:5** (raden mäter sidan, inte klienten). `docs/EXEMPEL.md` säger det nu, och att
  klienten ritar högst 62,5 bilder i sekunden. GL-testet skriver i release ut vad fönstrets väg tar
  för Hopp på varje nivå; talen står ovan. En mätare för klientens egen tid per bild vore en
  uppgift i klienten.
- **0021:6** (täckningen hade inget tak i byte; testets andra halva krävde inte processorvägen).
  Taket på åtta fönsterhöjder, ingen extra kopia, och testet kräver nu processorvägen för den
  bilden på varje maskin.
- **0021:7** (`Path::polygon` var ett andra sätt att göra samma sak). Borttagen; pennan använder
  `move_to`, `line_to` och `close`. `Path::clear` är kvar. Undantaget i prestandagrinden står
  ovan.

### Uppföljningen

Granskaren mätte om allt efter rättningarna och fann de sju fynden rättade. Två nya, båda låga:

- **U1** (botens spel är inte det dyraste; taket är närmare än texten sade). Ett fall från
  startön i ett mycket brett fönster kostar 6,81 M, 0,09 M under taket. Texterna och kommentaren
  vid `ROOM` säger det nu, och `the_highest_level_fits_a_frame` kör fallet åt fyra håll i
  7680 × 1200, 16384 × 800 och 3440 × 1440 och kräver att räkningen stannar under taket.
- **U2** (småsaker). Tabellen säger att nivå 2 har enstaka blommor. Bildtakten står som 62,5 i
  sekunden, och att raden då visar 63. `EXEMPEL.md` säger i ord att nivå 3 till 5 är lika tunga
  i GL-vägen i 1920 × 1080. Raden nederst har en tät bakgrund, så glittret inte rör sig bakom
  siffrorna; det ändrar alla tio guldbilderna i ett hörn.

Rättningarna av U1 och U2 är inte granskade av någon annan; alla grindar är körda om på dem,
utom `bench`, som inte är kört om efter att radens bakgrund blev tät.

## Inte gjort

- Ingen människa har sett den nya bilden röra sig. Jag har tittat på stillbilder ur de rasteriserade
  fallen: alla fem nivåerna, ett hopp, fjädern, ett mynt som tas, fyren, och sidan laddad i
  klienten utan fönster (`vy-shell --screenshot`). Hur det ser ut och känns i ett fönster, och
  vilken bildtakt en riktig dator håller på nivå 5, är det ägaren ska pröva.
- Bildtakten i raden är vad värden säger att bilderna tog. Sidan kan inte skilja en långsam klient
  från en klocka som går långsamt, och den ser inte vad klienten gör utöver det.
- GL-vägen är bara körd på en grafikdrivrutin i mjukvara.
- Träden går att springa igenom, och gnistorna ritas över allt annat, också när de borde skymmas.
- Nivån sparas inte mellan besök; sidan begär ingen lagring.
