# ABI 1.1: omfång och läge

Skrivet av byggagenten. Ersätter förslaget som låg här förut (`abi-1.1-forslag.md` i historiken).

## Vad ägaren har bestämt

- **`SPRITE` är med:** en del av en bild till en rektangel på sidan, med spegling.
- **Ingen toning.** Förslaget hade ett fält `color` som multiplicerades med bildens färg. Ägaren
  frågade om inte en sådan sak lägger räkning i klienten som ska ligga i sidan, och det gör den.
  Fältet är struket: klienten väljer en källpixel per målpixel och gör inget med den.
- **Ljud är inte med.** Det blir 1.2, efter en genomgång med ägaren.
- **`MESH` väntar på besked.** Se nedan.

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

Varje ny mening har ett ignorerat test. `cargo test --workspace -- --ignored` visar dem.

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

Byggagenten rekommenderar 3 och att `MESH` stryks ur 1.1. Inget av det är byggt och avgiften är
inte ändrad.

## Granskning 0029 och vad den ändrade

En oberoende agent läste spec-ändringen innan något byggdes (`docs/reviews/0029-abi-1.1-spec.md`).
Tre fynd skulle rättas före bygget, och är det:

1. **Ritregeln sade inte "en källpixel, ingen filtrering".** Den första lydelsen sade bara "samma
   pixlar som `IMAGE` med `fit` 2", och ingen mening säger hur `IMAGE` väljer pixel. Regeln står
   nu själv, i heltal. Det löser två saker till som granskaren hittade: grafikkort lovar inte att
   en division i flyttal avrundas rätt, och `IMAGE` med `fit` 2 kan tappa första kolumnen när
   kanten ligger mitt i en pixel, vilket brickor intill varandra hade visat som en söm. Felet i
   `IMAGE` finns kvar och är inte rört här.
2. **`fallback` visades inte för en sida som kräver nyare klient.** Det gör den nu, med en rad
   ovanför som säger vilken version sidan kräver. Ett paket för en nyare minor är fortfarande
   ett giltigt paket; det är modulen som avvisas.
3. **Vakten för frysningen av 1.0 gick att runda** genom att generera om `docs/ABI-1.0.md`.
   Filens SHA-256 är nu låst i testet.

Övriga fynd: villkoren för `E_ARG` och `E_RESOURCE` är utskrivna, spegling är omskriven så att
den inte kan läsas som en annan del av arket, vad som gäller utan manifest står i SPEC-4.3.4,
och hotanalysen har fått de hot och tester som saknades.

## Det som väntar på ägaren

- **Frysningen av 1.1** och därmed nästa release (se ovan).
- **`MESH`** (se ovan).
- **Felet i `IMAGE` med `fit` 2** (granskning 0029:9): rätta det ändrar pixlar i en redan släppt
  opkod, om än bara i en kantkolumn. Det är inte ABI, men det är ägarens bild.

## Vad som är byggt

- `vy-abi`: `ABI_MINOR` är 1 och klienten svarar 101. Tabellerna för 1.0 är orörda och 1.1 har
  egna (`IMPORTS_1_1`, `op::ADDED_1_1`); `docs/ABI-1.1.md` genereras ur dem.
- `vy-dl`: opkoden och dess avkodning. `vy-runtime`: `dl_sprite` med felen i specens ordning,
  och en modul hålls till den version manifestet anger.
- `vy-render`: regeln i heltal i referensen och i fönstrets mjukvaruväg (samma kod), en egen
  rak avskrift av regeln i M3-rastreraren som de jämförs med, och i GL-vägen. Skuggaren räknar
  med 32 bitars heltal utan tecken och får det den behöver ur samma heltalstabell som
  polygonernas kanter. När fönstret öppnas ritar den tjugo sprites och jämför med processorn;
  stämmer det inte lämnas sprites till mjukvaruvägen.
- `vy-shell`: manifestets version följer med till flikprocessen; en sida för en nyare klient
  visar sin `fallback` med en rad ovanför; devtools listar `SPRITE`.
- `vy-sdk`: `Frame::sprite`, `Source`, `Mirror`, och värden för nativa tester prövar
  källrektanglar mot `image_sizes`. En sida som inte anropar `sprite` importerar inte
  `dl_sprite` och är fortfarande en 1.0-modul.
- `vy-cli check-abi` skriver vilken version modulen kräver; `vy-publish` och `vy-dev` vägrar
  bygga en modul som är nyare än sitt utkast.
- `modules/sprites`: referenssida 13 med fem guldbilder. Den publiceras **inte** på den publika
  sajten förrän en klient med 1.1 är släppt (`tools/publish_site.sh` hoppar över den).
- Fuzzmålet för listor ritar numera det det avkodar, mot en liten bild.

## Mätt

GL-testet på llvmpipe (Mesa 25.2.8), i felsökningsbygge:

| | resultat |
| --- | --- |
| 50 listor med ogenomskinliga sprites på en ogenomskinlig sida, 1 869 instanser | ingen pixel skiljer sig från referensen |
| 480 sprites ritade en och en (de 20 fasta och 460 genererade), 6 749 506 pixlar | ingen pixel skiljer sig |
| 50 listor med genomskinliga sprites under raka och rundade klipp | 0,19 % av pixlarna mer än 2 nivåer ifrån, som mest 33; gränsen är 3 % och 64 (SPEC-11.3.2) |
| sprites som listan ljuger om | ingen instans, samma sida |
| självprovet tillsagt att vänta sig fel | sprites ritas av processorn, byte för byte referensen; rätt igen efter ett nytt prov |

Skillnaderna i tredje raden är kantutjämningen i rundade klipp och avrundningen i blandningen,
desamma som för rektanglar; vilken källpixel som väljs skiljer sig aldrig.

## Det som inte är prövat

- **Inget riktigt grafikkort har kört det här**, bara llvmpipe. Heltalsräkningen är vald för att
  inte bero på kortets flyttal, och självprovet finns för kort som ändå räknar fel, men ingetdera
  har mött ett kort.
- Ingen utanför projektet har läst hotanalysen.
- Ett ark större än kortets största textur har inget eget test för `SPRITE`.
- Vikten 16 i rasterbudgeten är inte mätt mot vad en sprite faktiskt kostar att rita.
- Ingen sida utom referenssidan använder sprites. Hopp är inte ombyggt.
- SPEC §15 säger att `fallback` som hel sida utan modul "kommer i 1.1". Det gäller specens
  version och inte ABI:t, och berörs inte av bilaga D; meningen är orörd.
