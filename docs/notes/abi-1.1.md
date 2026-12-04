# ABI 1.1: omfång och läge

Skrivet av byggagenten. Ersätter förslaget som låg här förut (`abi-1.1-forslag.md` i historiken).

## Vad ägaren har bestämt

- **`SPRITE` är med:** en del av en bild till en rektangel på sidan, med spegling.
- **Ingen toning.** Förslaget hade ett fält `color` som multiplicerades med bildens färg. Ägaren
  frågade om inte en sådan sak lägger räkning i klienten som ska ligga i sidan, och det gör den.
  Fältet är struket: klienten väljer en källpixel per målpixel och gör inget med den.
- **Ljud är inte med.** Det blir 1.2, efter en genomgång med ägaren.
- **Förslagets `MESH` är inte med:** en opkod för trianglar i 2D. Ägaren valde att sänka avgiften
  per byte i stället, se nedan. Den `MESH` som står i bilaga D i dag (SPEC-D.6.2) är en annan sak:
  3D-lagrets, som kom senare (`docs/notes/3d-lager.md`).

## Vad som står i specen nu

`SPEC.md` bilaga D och SPEC-4.3.3–4, med hotanalysen i `docs/reviews/hotanalys-dl-sprite.md`.
Bilagan är inte fryst. Den fryses genom ett `spec:`-commit när ägaren säger till, och **ingen
klient släpps med ABI 1.1 före det**: en release är det som gör en opkod omöjlig att ta tillbaka.

- `dl_sprite(x, y, w, h, resource_id, sx, sy, sw, sh, flags)`, import nummer 33.
- `SPRITE`, opkod 0x09, 28 byte. 0x07 och 0x08 är reserverade sedan frysningen och används inte.
- Ritregeln är heltal (SPEC-D.3.2). Målets kanter avrundas till sextondels pixlar, en pixel
  ritas när dess mitt ligger i målet, och källpixeln är en heltalskvot. Inget flyttal avgör
  vilken pixel som väljs, så processorn och grafikkortet kan inte välja olika, och två brickor
  intill varandra delar exakt samma kant.
- Spegling är samma regel med källans kolumner eller rader i omvänd ordning (SPEC-D.3.3).
- Två versionsregler, som behövs första gången det finns två minor-versioner: en klient avvisar
  ett paket som kräver en nyare minor än den själv har, och en modul får bara importera det som
  finns i den version manifestet anger.

Varje ny mening har minst ett test som körs (`tools/spec_trace.py`: 152 av 152 när det här
skrevs, före 3D-lagret). De tre ignorerade testerna i `cargo test --workspace -- --ignored` var de
gamla; inget av dem gällde 1.1. Läget inför frysningen står i `docs/notes/frysning-1.1.md`.

## Val som gjordes på vägen

- **Inga `fit`-lägen.** `IMAGE` har tre. En sprite har ett: källan sträcks över målet. Sidan
  räknar själv ut sin målrektangel (princip 3).
- **Spegling bara genom `flags`.** En negativ bredd ritar ingenting, som för `IMAGE`. Två sätt
  att säga samma sak vore ett alias (princip 1).
- **En sprite som inte kan ritas ritar ingenting**, inte den grå platshållaren som `IMAGE` har.
  En sådan sprite kommer bara ur en lista som ljuger, eller ur en bild som huvudprocessen inte
  fick plats med; en fylld låda där en figur med genomskinlig bakgrund skulle stå är längre
  från det rätta än ingenting.
- **Hela bilden ritas med `dl_image`.** `dl_sprite` med hela bilden som källa går, men det
  kanoniska sättet att rita en hel bild är `dl_image` med `fit` 2 (princip 1), och SDK:ts
  dokumentation säger det.
- **Felens ordning är bestämd** (SPEC-D.2.2), så att en sida ser samma kod i varje klient.
- **Manifestet säger versionen, verktyget prövar den.** `vy-publish` och `vy-dev` ska vägra
  bygga ett paket vars modul importerar något nyare än utkastet anger, hellre än att räkna ut
  versionen åt författaren.

## `MESH`: felet i förslaget

Förslaget sade att en opkod med trianglar skulle ge 1,7–2,3 gånger fler ytor per bild. Talet
kom ur `docs/notes/dockor.md` och gällde ett annat format än det förslaget beskrev: en lista av
hörn som ytorna delar, med index. Formatet i förslaget, trianglar med tre egna hörn och en
färg, är 28 byte per triangel in till klienten och lika många ut. En fyrhörning blir två
trianglar, 112 byte, mot 101 för dagens `PATH` (45 in, 56 ut). Det ger ingenting för
fyrhörningar, som är vad sidorna ritar; en ensam triangel blir 56 byte mot 83.

Tre vägar, lagda fram för ägaren:

1. **Fyrhörningar med egna hörn.** Ungefär 1,3 gånger fler ytor. Uträknat, inte mätt.
2. **Delade hörn med index.** Det talet 1,7–2,3 gällde. Men sidorna döljer i dag skarvarna
   mellan ytor genom att låta varje yta växa en halv pixel, och det går inte med delade hörn.
   Klienten skulle få rita grannar utan skarv själv: mer räkning i klienten, det ägaren
   frågade om.
3. **Ingen ny opkod.** Sänk avgiften per byte för ritkommandon. Den är 32 bränsle per byte och
   satt efter text, som är dyr att forma; en polygon är en kopia. Uträknat ger en avgift om 8
   drygt 2 gånger fler ytor, utan att ABI:t rörs. Det ändrar vad varje sida kostar i budget
   och talen i budgettesterna, och det är en av frågorna som redan väntar på ägaren
   (`FUEL_PER_HOST_BYTE`).

Ägaren valde 3 den 30 november 2026. `MESH` är struken ur 1.1, och värden tar 8 bränsle per byte
av display listen i stället för 32 (`docs/notes/avgift-per-byte.md`).

## Granskning 0029 och vad den ändrade

En oberoende agent läste spec-ändringen innan något byggdes (`docs/reviews/0029-abi-1.1-spec.md`).
Tre fynd skulle rättas före bygget, och är det:

1. **Ritregeln sade inte "en källpixel, ingen filtrering".** Den första lydelsen sade bara "samma
   pixlar som `IMAGE` med `fit` 2", och ingen mening säger hur `IMAGE` väljer pixel. Regeln står
   nu själv, i heltal. Det löser två saker till som granskaren hittade: grafikkort lovar inte att
   en division i flyttal avrundas rätt, och `IMAGE` med `fit` 2 kan tappa första kolumnen när
   kanten ligger mitt i en pixel, vilket brickor intill varandra hade visat som en söm. Felet i
   `IMAGE` fanns kvar efter granskningen och är rättat sedan, se nedan.
2. **`fallback` visades inte för en sida som kräver nyare klient.** Det gör den nu, med en rad
   ovanför som säger vilken version sidan kräver. Ett paket för en nyare minor är fortfarande
   ett giltigt paket; det är modulen som avvisas.
3. **Vakten för frysningen av 1.0 gick att runda** genom att generera om `docs/ABI-1.0.md`.
   Filens SHA-256 är nu låst i testet.

Övriga fynd: villkoren för `E_ARG` och `E_RESOURCE` är utskrivna, spegling är omskriven så att
den inte kan läsas som en annan del av arket, vad som gäller utan manifest står i SPEC-4.3.4,
och hotanalysen har fått de hot och tester som saknades.

## Granskning 0030 och vad den ändrade

En annan oberoende agent läste bygget (`docs/reviews/0030-dl-sprite.md`) och prövade testerna med
mutanter: små avsiktliga fel i koden, för att se om något test märker dem. Två fynd skulle rättas
före sammanslagning:

1. **`vy-dev build` vägrade inte en modul som var nyare än sitt utkast**, fast dokumentationen
   sade det. Den som byggde en sida med `dl_sprite` och `"abi": "1.0"` i manifestet fick ett paket
   som varje klient sedan avvisade. Nu fälls bygget med en rad som säger vad manifestet ska säga.
2. **Prestandagrinden var inte körd.** Den är körd nu, se nedan.

Övrigt som rättades:

- **Självprovet nådde aldrig talen där det kan gå fel.** Skuggaren räknar med 32 bitar utan
  tecken; en skuggare som räknade med tecken hade gett andra pixlar först när täljaren gick förbi
  2^31, och provet nådde 57 % av det. Remsorna är nu dukens fulla 16 384 pixlar och tre fall går
  till 1,34 gånger 2^31.
- **Ett kort vars prov inte har körts räknas som oprövat**, och klientens loggrad säger om
  skuggaren ritar sprites och hur många provet prövade.
- **Femton mutanter överlevde.** Tre är likvärdiga med koden de ändrar. De övriga tolv fälls nu
  av skärpta tester; de tio som går att köra om utan granskarens arbetskatalog är körda om.
- **Mac-bygget kunde lämna ut en klient med 1.1 förbi spärren** som en artefakt i ett arbetsflöde.
  Artefakten heter `vy-macos-app-ofryst-abi` så länge statusraden säger "under arbete", och ett
  test binder statusradens ord till spärrarna i `release.yml` och `macos-app.yml`.

**Rättningarna efter 0030 är inte granskade av någon annan än den som skrev dem.**

## Det som väntar på ägaren

- **Frysningen av 1.1** och därmed nästa release (se ovan). Ägaren vill pröva sprites på sin egen
  dator först; provbygget för Windows (`windows-prov.yml`) finns för det.

Avgjort den 30 november 2026:

- **`MESH`**: struken, avgiften sänkt i stället (se ovan).
- **Felet i `IMAGE` med `fit` 2** (granskning 0029:9) är rättat. En axel som skalas med sin egen
  kvot täcker nu exakt målrutan, i referensen, i mjukvaruvägen, i GL-vägen (som tar samma
  placering) och i M3-rastreraren. Testet `spec_5_2_3_an_image_fills_its_destination` prövar
  granskarens vittne och ett svep över bredder och kanter, och fälls av den gamla räkningen.
  Ingen guldbild ändrades: inget konformansfall har en bildkant mitt på en pixel.

## Vad som är byggt

- `vy-abi`: `ABI_MINOR` är 1 och klienten svarar 101. Tabellerna för 1.0 är orörda och 1.1 har
  egna (`IMPORTS_1_1`, `op::ADDED_1_1`); `docs/ABI-1.1.md` genereras ur dem.
- `vy-dl`: opkoden och dess avkodning. `vy-runtime`: `dl_sprite` med felen i specens ordning,
  och en modul hålls till den version manifestet anger.
- `vy-render`: regeln i heltal i referensen och i fönstrets mjukvaruväg (samma kod), en egen
  rak avskrift av regeln i M3-rastreraren som de jämförs med, och i GL-vägen. Skuggaren räknar
  med 32 bitars heltal utan tecken och får det den behöver ur samma heltalstabell som
  polygonernas kanter. När fönstret öppnas ritar den 23 fasta sprites och jämför med processorn;
  stämmer det inte, eller har provet inte körts, lämnas sprites till mjukvaruvägen.
- `vy-shell`: manifestets version följer med till flikprocessen; en sida för en nyare klient
  visar sin `fallback` med en rad ovanför; devtools listar `SPRITE`.
- `vy-sdk`: `Frame::sprite`, `Source`, `Mirror`, och värden för nativa tester prövar
  källrektanglar mot `image_sizes`. En sida som inte anropar `sprite` importerar inte
  `dl_sprite` och är fortfarande en 1.0-modul.
- `vy-cli check-abi` skriver vilken version modulen kräver; `vy-publish build` och `vy-dev build`
  vägrar bygga en modul som är nyare än sitt utkast (det senare först efter granskning 0030).
- `modules/sprites`: referenssida 13 med fem guldbilder. Den publiceras **inte** på den publika
  sajten förrän en klient med 1.1 är släppt (`tools/publish_site.sh` hoppar över den). Tassar
  är undantaget sedan den 4 december 2026, på ägarens ord: `docs/notes/tassar-pa-servern.md`.
- Fuzzmålet för listor ritar numera det det avkodar, mot en liten bild.

## Mätt

GL-testet på llvmpipe (Mesa 25.2.8), i felsökningsbygge:

| | resultat |
| --- | --- |
| 50 listor med ogenomskinliga sprites på en ogenomskinlig sida | ingen pixel skiljer sig från referensen |
| 485 sprites ritade en och en (självprovets 23 fasta och de 462 av 600 genererade som hamnade på duken), 12 697 600 pixlar | ingen pixel skiljer sig; största täljaren 1,34 gånger 2^31 |
| 50 listor med genomskinliga sprites under raka och rundade klipp | 0,19 % av pixlarna mer än 2 nivåer ifrån, som mest 33; gränsen är 3 % och 64 (SPEC-11.3.2) |
| sprites som listan ljuger om | ingen instans, samma sida |
| självprovet tillsagt att vänta sig fel | sprites ritas av processorn, byte för byte referensen; rätt igen efter ett nytt prov |

Skillnaderna i tredje raden är kantutjämningen i rundade klipp och avrundningen i blandningen,
desamma som för rektanglar; vilken källpixel som väljs skiljer sig aldrig.

## Prestandagrinden

Mätt på byggmaskinen (2 kärnor, delad), releasebyggen av `main` före grenen (24c3dd5) och av
grenen efter rättningarna (a037935), körda omväxlande i samma session. Maskinen brusar: samma
binär mot sig själv, en körning mot en annan, hamnar över grindens gräns (5 % plus 0,5 ms) på
femton av rasterraderna i 3–11 av 30 jämförelser. Därför är varje rad körd flera gånger med
vardera binären, och det som jämförs är den bästa körningen av varje.

| rader | körningar per binär | ändring, bästa mot bästa |
| --- | --- | --- |
| rasterisering, 27 rader | 6 | −2,5 % till +3,8 %, utom `raster.page.widgets` +5,6 % |
| `widgets`, `kalkyl`, `kanban` ensamma | 12 | −0,6 %, −0,8 %, +1,7 % |
| kall kompilering, 21 rader | 5 | −4,1 % till +2,4 %; summan −1,0 % |
| cacheträff, första bild, inmatning, rullning, 27 rader | 8 | −6,5 % till +5,5 % |
| flikprocessens kallstart | 24 | +2,3 % (medianen +1,9 %) |

Ingen rad är över grindens gräns. Två rader är över 5 % i sig: `raster.page.widgets`, som inte
ritar någon bild och vars väg genom rastreraren är oförändrad, och som mätt ensam tolv gånger
inte skiljer sig (−0,6 %); och `compile-hit.text`, 0,155 mot 0,163 ms, åtta mikrosekunder.
`Op` är 40 byte före och efter. Slutsats: ingen regression som går att skilja från bruset.

Grindens eget kommando, en körning mot en rapport (`bench --compare`), gav två rader:

- `compile.skriv` 119,6 ms mot 112,4. Över fem körningar av vardera är bästa 111,9 mot 111,4.
  Brus.
- `compile.sprites` 21,0 ms mot 0,14. Ingen regression utan ett fel i bänken: den gamla binären
  avvisar modulen på 0,14 ms, och bänken tidtar `Runtime::load` utan att se efter om den
  lyckades. **Bänken bör hoppa över en modul klienten avvisar**; det är inte rättat här, och
  det kommer tillbaka varje gång ABI:t får en ny import och före mäts mot efter.

Hur grinden ska döma brus är en fråga som redan väntar på ägaren. Det här är samma fråga: på
den här maskinen går en enda körning mot en enda inte att lita på åt något håll.

Nya rader: referenssidan `sprites` rasteriseras i mjukvara på 1,6–1,7 ms i median (94 opkoder,
800 × 600), modulen kompileras kallt på 20 ms (9 KB) och hämtas ur cachen på 0,1–0,2 ms.

## Det som inte är prövat

- **Ett riktigt grafikkort har kört det här, ett enda.** Ägaren körde provbygget för Windows
  (`windows-prov.yml`, commit 5ad912d) den 30 november 2026 på ett NVIDIA GeForce RTX 2080 Ti med
  drivrutin 560.94 (OpenGL 3.3). Klientens rad: `sprites drawn by the shader (23 checked)`, och
  polygonerna fylldes också av skuggaren. Självprovets 23 sprites, med täljare förbi 2^31, gav
  alltså samma bildpunkter som processorn, och sidan såg ut som facit. Inga andra kort, inget
  från AMD eller Intel och ingen Mac är prövade.
- Ingen utanför projektet har läst hotanalysen.
- Ett ark större än kortets största textur har inget eget test för `SPRITE`.
- Vikten 16 i rasterbudgeten är inte mätt mot vad en sprite faktiskt kostar att rita.
- Ingen sida utom referenssidan använder sprites. Hopp är inte ombyggt.
- Ingen släppt klient har fått en modul med `dl_sprite`. Bygget från `main` före den här grenen
  (24c3dd5, fyra commits efter v0.3.2, ABI 1.0) avvisar referenssidans modul med `unknown import
  vy::dl_sprite (SPEC-5.2)`, och dagens kod gör detsamma för ett manifest som säger 1.0. Den
  släppta binären själv är inte körd mot en sådan modul.
- **Självprovet kostar tid när fönstret öppnas**: 112 ms på llvmpipe i felsökningsbygge. Vad det
  kostar på ett riktigt kort i releasebygge är inte mätt. En dator som kör GL i mjukvara betalar
  provet och lämnar sedan ändå GL-vägen.
- **Gamla inspelningar (`.vyrec`) går inte att spela upp** i en klient byggd härifrån:
  meddelandet `Load` har fått ett fält (manifestets minor). Inspelningar är ett felsökningsverktyg
  och inget format som specen lovar, men den som har sparat en får göra om den.
- SPEC §15 säger att `fallback` som hel sida utan modul "kommer i 1.1". Det gäller specens
  version och inte ABI:t, och berörs inte av bilaga D; meningen är orörd.
