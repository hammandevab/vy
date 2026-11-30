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
Bilagan är inte fryst: den fryses när den första klienten med 1.1 släpps.

- `dl_sprite(x, y, w, h, resource_id, sx, sy, sw, sh, flags)`, import nummer 33.
- `SPRITE`, opkod 0x09, 28 byte. 0x07 och 0x08 är reserverade sedan frysningen och används inte.
- Ritregeln är en likhet i stället för en formel: en sprite ritar samma pixlar som `IMAGE` med
  `fit` 2 ritar av en bild som bara är källrektangeln, och en speglad sprite samma pixlar som en
  ospeglad ritar av den speglade källan. Det går att pröva byte för byte utan att lita på att en
  formel är rätt avskriven.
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
  En platshållare visar var ett foto ska hamna; för en figur med genomskinlig bakgrund vore den
  en blinkande låda.
- **Felens ordning är bestämd** (SPEC-D.2.2), så att en sida ser samma kod i varje klient.
- **Manifestet säger versionen, verktyget prövar den.** `vy-publish` och `vy-dev` ska vägra
  bygga ett paket vars modul importerar något nyare än utkastet anger, hellre än att räkna ut
  versionen åt författaren.

## `MESH`: felet i förslaget

Förslaget sade att en opkod med trianglar skulle ge 1,7–2,3 gånger fler ytor per bild. Talet
kom ur `docs/notes/dockor.md` och gällde ett annat format än det förslaget beskrev: en lista av
hörn som ytorna delar, med index. Formatet i förslaget, trianglar med tre egna hörn och en
färg, är 28 byte per triangel in till klienten och lika många ut. En fyrhörning blir två
trianglar, 112 byte, mot 101 för dagens `PATH` (45 in, 56 ut). Det ger ingenting.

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

## Det som inte är gjort

- `dl_sprite` är inte byggd. `ABI_MINOR` är fortfarande 0 och klienten svarar 100.
- Ingen utanför projektet har läst hotanalysen.
- SPEC §15 säger att `fallback` som hel sida utan modul "kommer i 1.1". Det gäller formatet och
  inte ABI:t, och berörs inte av bilaga D; meningen är orörd.
