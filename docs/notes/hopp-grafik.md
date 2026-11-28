# Hopp: grafiken och fem nivåer

2026-11-28, efter `1e4d6f1`. Ägaren bad om mycket mer grafik i Hopp, för att kunna väga bildtakt mot
kraft i klienten. Sidan ritar nu en hel värld och har fem grafiknivåer som går att byta medan man
spelar, och en rad som visar vad varje bild kostar. Banan och reglerna är orörda. `docs/notes/hopp.md`
beskriver spelet; talen under "Mätt" där gäller versionen före den här.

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

Det som styrde arbetet var vad värden tar betalt för. Den debiterar 32 bränsle per byte den läser
från sidan och per byte den skriver till display list (`FUEL_PER_HOST_BYTE`). En banas kommandon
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
- **Bygg för fart.** `opt-level = 3` i stället för `"s"`: modulen blir 113 320 byte i stället för
  80 146, och en bild kostar 16–22 % mindre (nivå 5 före start: 5,33 M mot 6,32 M).
- **`Path::polygon` i SDK:t** skriver en sluten bana i ett anrop. Det gav en procent. `Path::clear`
  låter sidan använda en buffert för alla banor i en bild.

Därefter är nivåerna avvägda så att varje steg ungefär dubblar vad sidan skickar upp till den
fjärde, och den femte ligger på två tredjedelar av budgeten.

## Mätt

Före start i 1280 × 800 (`conformance --stats` på en egen fallfil):

| Nivå | Ritsteg | varav `PATH` | Display list | Bränsle | Sidans egen räkning |
| --- | --- | --- | --- | --- | --- |
| 1 | 114 | 101 | 7 kB | 0,67 M (8 %) | 9 % |
| 2 | 341 | 223 | 16 kB | 1,44 M (18 %) | 18 % |
| 3 | 672 | 438 | 32 kB | 2,68 M (34 %) | 34 % |
| 4 | 1 107 | 660 | 49 kB | 3,92 M (49 %) | 51 % |
| 5 | 1 768 | 897 | 71 kB | 5,33 M (67 %) | 70 % |

Dyraste bilden på nivå 5, genom ett spel:

| Fönster | Bränsle | Hur |
| --- | --- | --- |
| 1280 × 800 | 5,57 M (70 %) | hela spelet, konformansfallet `hopp-1280x800@1-max`, 1 437 frames |
| 800 × 600 | 5,10 M | 480 frames, `spec_5_3_3_hopp_keeps_the_budget_through_a_run` |
| 1920 × 1080 | 5,77 M | samma test |
| 3440 × 1440 | 6,15 M (77 %) | samma test |

Rasteriseringen tar 2–17 % av sin egen budget i konformansfallen. Mjukvaruvägen tog på
byggmaskinen (två kärnor) 1,8, 3,6, 5,3, 6,8 och 7,3 ms per bild på nivå 1 till 5, i 1280 × 800
mitt i ett hopp (`vy-cli bench --runs 100`, P50). Talen svänger med någon millisekund mellan
körningar. Modulen är 113 320 byte.

Sent i banan ser ögat färre öar framför sig, och en bild på nivå 5 kostar då 2–3 M. Banan är alltså
tyngst i början.

## Sidans egen räkning och taket

En sida kan inte se sitt bränsle. Pennan räknar därför själv: 32 per debiterad byte, och för sitt
eget arbete 180 000 per bild, 400 per rektangel, 1 150 per bana, 100 per kommando och 500 för en
form som visade sig ligga utanför fönstret. Talen är mätta, inte härledda. Raden nederst visar
summan som andel av budgeten.

`spec_5_3_3_hopp_keeps_the_budget_through_a_run` håller räkningen mot vad runtimen debiterade,
bild för bild: som mest 2,5 hundradelar av budgeten under och 3,7 över. Testets gränser är 4 och
5,5.

När räkningen når 6,6 M ritas resten av bilden som nivå 1 ritar den. Kvar till 8 M är då 1,4 M,
och en hel bild på nivå 1 kostar under 1 M i varje fönster jag prövat. Nivå 5 når inte dit i
1920 × 1080 (5,96 M räknat som mest genom ett helt spel), 3440 × 1440 (6,36 M) eller 1080 × 1920
(6,33 M). I 3000 × 600 gör den det: det närmaste i bilden ritas då kalt, och bilden kostar som mest
6,8 M räknat. Marginalen i 3440 × 1440 är fyra procent. På en bredare skärm än så kan taket nås i
enstaka bilder.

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

44 i modulen (29 förut). Nya eller omskrivna:

- nivåerna: tangenterna 1–5 i båda raderna, en hållen tangent väljer en gång, knappen går runt,
  varje nivå skickar mer än den före, och pennans räkning av byte stämmer med vad mocken tog emot;
- `BUDGET` sänker en nivå i taget ned till 1;
- hela spelet genom sidan på nivå 1, 3 och 5 i två fönster, och på nivå 5 i tre till; samma spel
  två gånger ger samma display list varje bild, nu på nivå 5;
- havet och himlen fyller fönstret kant i kant på hela pixlar, i tre fönster och skalor, alla
  nivåer;
- en kropp ritas som de sidor ögat står utanför, och en låda ger samma banor genom den snabba
  vägen som genom den allmänna;
- pennan räknar, och ritar kalt efter taket;
- gnistorna: lika många som nivån säger, samma i varje spel, och de tar slut;
- öarna som bara syns ligger utom räckhåll från varje plattform vid varje tid, med plattformens
  fart inräknad, och de låga ligger under där en fallen figur sätts tillbaka;
- träden står på sina öar;
- en bild i vila är en bild i vila, före start och i paus;
- raden nederst: 16, 17, 17 ms blir 60 bilder/s och 16,7 ms;
- `the_conformance_case_is_the_bots_game`: händelserna i `hopp-1280x800@1-max` är botens
  tangenter, och testet skriver ut dem när banan eller boten ändras.

Sju konformansfall (fem förut): `-plain` är nivå 1, och `-max` är ett helt spel på nivå 5 med 126
tangenthändelser, där varje bild mäts mot budgeten och trädet till slut säger "Framme!" och tolv
mynt av tolv. Det är första fallet som visar slutet (granskning 0020:5 saknade det).

Skripten i `raster_tests.rs` (vy-cli) och `tests/gl.rs` (vy-shell) trycker nu också 5, så nivå 5
går genom den snabba mjukvaruvägen och genom GL-vägen mot referensen: 231 sidbilder på GL, den
sämsta är Hopp med 0,67 % avvikande pixlar (gränsen är 3 %).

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

Rättat i ett eget commit: texturen är så bred som fönstret kräver, och når den texturens största
höjd ritas bilden på processorn. Testet i `tests/gl.rs` (klassen `large`) föll före rättningen med
just GL-felet och går igenom efter. Det är prövat på Mesa llvmpipe här, inte på ett riktigt
grafikkort.

## Prestandagrinden

`vy-cli bench --runs 30` före (modulerna ur `1e4d6f1`) och efter, samma binär, samma maskin, samma
session. Alla andra moduler är byte för byte desamma som före, trots ändringen i SDK:t. Två rader
skiljer, båda för att sidan själv är större och ritar mer:

| Rad | Före | Efter |
| --- | --- | --- |
| `compile.hopp` | 82 ms (34 KB) | 157 ms (111 KB) |
| `raster.page.hopp` | 2,4 ms (169 opkoder) | 5,7 ms (687 opkoder) |

Fyra rader till låg över gränsen i efterkörningen (`compile.block`, `raster.ops-2000-cold`,
`raster.mix-1800-200`, `raster.cards-2000`). De rör varken Hopp eller SDK:t och går på samma binär.
Omkörda en och en låg alla inom gränsen, så det var maskinen. Rättningen i GL-vägen rör inte
mjukvaruvägen som `bench` mäter.

## Inte gjort

- Ingen människa har sett den nya bilden röra sig. Jag har tittat på stillbilder ur de rasteriserade
  fallen: alla fem nivåerna, ett hopp, fjädern, ett mynt som tas, fyren. Hur det ser ut och känns
  i ett fönster, och vilken bildtakt en riktig dator håller på nivå 5, är det ägaren ska pröva.
- Bildtakten i raden är vad värden säger att bilderna tog. Sidan kan inte skilja en långsam klient
  från en skärm med låg bildfrekvens.
- Träden går att springa igenom, och gnistorna ritas över allt annat, också när de borde skymmas.
- Nivån sparas inte mellan besök; sidan begär ingen lagring.
