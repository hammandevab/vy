# ABI 1.1: förslag till omfång

Skrivet av byggagenten. **Ett förslag som väntar på ägarens beslut.** Ingenting i `SPEC.md`,
`crates/vy-abi` eller `docs/ABI-1.0.md` är ändrat, och inget av det här är byggt. En utökning
av ABI:t går inte att ta tillbaka: en opkod och en import som har funnits i en release finns i
varje 1.x-klient för alltid (SPEC-5.3.5).

## Varför

Ägaren vill kunna bygga ett fightingspel i stil med Tekken, och bad om sprites, ABI 1.1 och
ljud.

## Vad ABI 1.0 redan räcker till

**Polygoner.** Testsidan Dockor ritar två ledade dockor om 1 500 ytor var på 82–83 % av
frame-budgeten (`docs/notes/dockor.md`). Det som tar budgeten är inte geometrin utan värdens
avgift per byte: 71 % av en bilds bränsle. I fönstret ritar grafikkortet numera polygonerna
själv (`docs/notes/gpu-fyllning.md`), så klientens del är liten.

**Bilder.** `dl_image` ritar en hel resurs i en rektangel, med närmaste granne. Det ger
sprites, men bara så här:

- **En bild per ruta.** Det går inte att rita en del av en bild, så ett ark med många rutor
  (ett "spritesheet") går inte att använda. Knepet med en klipprektangel och en stor bild
  fungerar i bild men inte i budget: rasterbudgeten debiteras för hela bildens yta på duken
  gånger 16 (`place` i `crates/vy-render/src/raster.rs`, läst), så en ruta ur ett ark om
  8 × 8 kostar 64 gånger sin egen yta.
- **Ingen spegling.** En bild med negativ bredd eller höjd ritas inte alls. En figur som ska
  kunna vända sig behöver alla rutor två gånger.
- **Ingen toning och ingen genomskinlighet** utöver bildens egen.
- I fönstret blir varje resurs en egen textur och ett eget ritanrop.

En figur med 60 rutor är alltså 120 PNG-filer i paketet. Det går, men det är otympligt och
dyrt, och det är inte så någon vill bygga ett spel.

## Förslaget

### A. `SPRITE`: en del av en bild

En ny opkod och en ny import, `dl_sprite`, som ritar en rektangel ur en bild till en rektangel
på sidan.

| fält | typ | |
| --- | --- | --- |
| x, y, w, h | f32 | målet, logiska pixlar |
| sx, sy, sw, sh | u16 | källan, i bildens egna pixlar |
| resource_id | u16 | som i `IMAGE` |
| flags | u8 | bit 0 spegla vågrätt, bit 1 spegla lodrätt |
| color | u32 | multipliceras med bildens färg; `0xFFFFFFFF` ändrar inget |

32 byte per sprite. Ingen rotation, ingen ny resurstyp, ingen ny capability: bilden är en
resurs i paketet som förut.

### B. `MESH`: många trianglar i en opkod

En fylld fyrhörning är i dag en `PATH` om 45 byte in och 56 byte ut, och avgiften per byte gör
den till 4 500 bränsle. En opkod som bär en lista av trianglar med en färg var skulle kosta
2 000–2 600 per yta, alltså 1,7–2,3 gånger fler ytor per bild (`docs/notes/dockor.md`;
uträknat, inte mätt). Varje triangel fylls precis som en `PATH` med tre linjer, så referensen
och grafikkortets fyllning är redan skrivna.

För ett spel i stil med Tekken, som är polygoner och inte sprites, är B det som ger mest.

### C. Ljud: inte i 1.1

Ljud är en ny sorts sak: en ny capability, ljuddata i paketet eller genererat, tidsstyrning
och en uppspelare i klienten, som har 274 000 byte kvar under storlekstaket (SPEC-12.3.1). Det
ska ha en egen genomgång med ägaren innan något byggs, och blir 1.2.

## Hotanalys, utkast

Den riktiga hotanalysen skrivs som en sida i `docs/reviews/` när omfånget är bestämt. Det här
är vad den kommer att behöva svara på.

### A. `SPRITE`

- **Vad.** En opkod (nästa lediga nummer; `0x07` och `0x08` är reserverade och återanvänds
  inte) och import nummer 33. Läser bara paketets egna bildresurser.
- **Vem kan missbruka.** En sida som vill få klienten att arbeta eller minnas för mycket, läsa
  utanför en bild, eller rita olika på olika klienter.
- **Hur begränsas det.** Källrektangeln måste ligga inom bildens deklarerade storlek, annars
  `E_ARG` och ingen post. Kostnaden i rasterbudgeten är den synliga målytan gånger samma vikt
  som `IMAGE`, oberoende av bildens storlek. Ingen ny minnesanvändning: bilden avkodas och
  cachas som i dag, under samma tak. Avbildningen från målpixel till källpixel skrivs som en
  normativ mening med heltal, så att varje klient väljer samma källpixel (princip 5), och
  spegling är samma avbildning baklänges. Opkoden räknas mot de 65 536 per bild.
- **Test som bevisar begränsningen.** Källrektanglar på och över bildens kant; en lista av
  sprites som överskrider rasterbudgeten och stoppas där `IMAGE` stoppas; guldbilder för varje
  kombination av spegling och skalning; fuzz av avkodaren i `vy-dl`; GL-vägen mot referensen
  inom SPEC-11.3.2.

### B. `MESH`

- **Vad.** En opkod med ett antal trianglar, tre punkter och en färg var, och import nummer
  34. Ingen resurs, ingen capability.
- **Vem kan missbruka.** En sida som vill kringgå budgetarna genom att packa mycket arbete i
  en opkod.
- **Hur begränsas det.** Varje triangel debiteras rasterbudgeten som den `PATH` den
  motsvarar, och bränslet per byte som förut. Antalet trianglar per opkod har ett tak, och
  listans totala storlek det tak den har i dag. Koordinater måste vara ändliga och inom samma
  gräns som en `PATH`. Rasterbudgeten måste kunna stoppa mitt i en opkod; det är nytt och ska
  ha ett eget test.
- **Test som bevisar begränsningen.** En opkod med flest tillåtna trianglar stora som duken
  stoppas av rasterbudgeten efter lika många som motsvarande `PATH`-opkoder; byte för byte
  samma bild som samma trianglar ritade som `PATH`; fuzz; GL-vägen mot referensen.

## Rekommendation

A och B tillsammans som ABI 1.1: ett `spec:`-commit, två hotanalyser, två importer (34 i
allt; princip 3 höll 1.0 under 40). Ljud som 1.2 efter en genomgång.

## Det ägaren beslutar

1. Ska `SPRITE` in i 1.1?
2. Ska `MESH` in i 1.1?
3. Ska `SPRITE` ha `color` (toning och genomskinlighet), eller bara spegling?

Tills det är besvarat rör jag inte ABI:t. Det som går att göra utan beslut är i klienten och
SDK:t, och det fortsätter jag med.
