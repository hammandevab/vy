# Dockor: hur många ytor en bild rymmer

Gren `dockor`. Skrivet av byggagenten. Frågan kom från ägaren: hur långt går grafiken att pressa
om nästa sida är ett fightingspel i tre dimensioner? Svaret behövde siffror, så sidan `dockor` är
en testsida som mäter dem. Hur den används och nivåtabellen står i `docs/EXEMPEL.md`.

**Efter den 30 november 2026:** den tredje vägen nedan är gången. Värden tar 8 bränsle per byte
av display listen i stället för 32, och nivå 6 kostar 3,12 M (39 %) i stället för 6,55 M. Talen i
den här anteckningen är från när avgiften var 32; de nya står i `docs/notes/avgift-per-byte.md`
och i `docs/EXEMPEL.md`. Nivåerna är inte utökade.

## Vad som är byggt

`modules/dockor`: två dockor med femton delar var. En del är en tunna av plana ytor (en solfjäder
av trianglar i var ände, fyrhörningar emellan), och sex nivåer ger en docka 180 till 1 500 ytor.
Ställningen är en funktion av en klocka (`body::Pose::at`): gard, gung, steg, rakt slag med
främre handen, spark med bakre benet, den andra dockan en halv period senare. Sidan vrider
hörnen, väljer bort bortvända ytor i delens eget rum (två skalärprodukter per yta), belyser
resten, lägger dem i en ordningstabell med 640 fack och skickar varje yta som en `PATH`.

Tester i modulen: 21. Konformansfall: 11. I `vy-cli`:
`spec_5_3_3_dockor_reckons_its_frames`.

## Vad mätningen säger

**Taket.** Två dockor om 1 500 ytor, 1 450 ritade, kostar 6,55–6,66 M av 8 M (82–83 %). Två om
1 980 kostade 8,71 M (109 %). Det sista mättes under bygget, innan nivåerna sattes, och hålls
inte av något test; granskaren mätte om det och fick samma tal. Det är taket för sidan som den
skickar ytorna, inte för formatet: se den första vägen nedan.

**Bränslet är inte tiden** (granskning 0024:2, mätt av granskaren på en Linux-maskin med två
kärnor, release, utan fönster, 1280 × 800):

| Nivå | 1 | 4 | 6 |
| --- | --- | --- | --- |
| `vy_frame`, debiterat | 0,87 ms | 4,26 ms | 6,55 ms |
| `vy_frame`, klockad tid | 0,05 ms | 0,22 ms | 0,31 ms |
| rasterisering i mjukvara, P50 | 3,1 ms | 5,6 ms | 7,1 ms |

Anropet tar en tjugondel av vad det debiteras som. Det som tar tid på riktigt är
rasteriseringen: omkring 2,5 ms för rummet och 3 µs per ritad yta, redan på nivå 1 över
SPEC-13.2.1:s 2 ms. Dubbelt så många ytor som nivå 6 vore, uträknat, 11–12 ms av bildens 16 i
mjukvaruvägen. Lyfts det räknade taket är det alltså rasteriseringen som tar emot. GL-vägen är
inte mätt för sidan.

**Var bränslet går** (nivå 6, medel över 150 bilder, 6,61 M; mätt genom att bygga modulen med ett
steg i taget borttaget):

| Del | Bränsle | Andel |
| --- | --- | --- |
| värdens avgift för ytornas byte (32 per byte in och ut) | 4,68 M | 71 % |
| bygga `PATH` i SDK:t (`Path::move_to`, `line_to`, `close`) | 0,55 M | 8 % |
| ljus, färg och ordningstabell för de ritade | 0,53 M | 8 % |
| växa ytan en halv pixel (`Projector::outline`) | 0,44 M | 7 % |
| se på alla ytor: vrida hörnen, hålla ytan mot ögat | 0,27 M | 4 % |
| väggen, golvet, skuggorna, raderna och knapparna | 0,14 M | 2 % |

Det som sätter taket är alltså inte sidans räknande utan vad värden tar betalt för byten.

## Fyra sätt att flytta taket

Inget av dem är gjort här. Det första hittade granskaren (0024:1); de andra står i den ordning
de skulle ge mest.

1. **Ingen `close` för fyllda ytor, inom ABI 1.0.** Värden fyller en öppen bana som om den vore
   sluten, så kommandot gör inget för en fyllning men är 9 byte in och 9 ut: 576 av ytans
   omkring 4 500 bränsle. Granskaren byggde sidan utan det: nivå 6 kostar då 5,62 M (70 %) mot
   6,55, och två dockor om 1 980 ytor ryms på 7,47–7,50 M (93–94 %). Alla elva guldbilder blev
   bildpunkt för bildpunkt desamma utom raden nederst. Haken: ingenstans i specen står att en
   fyllning sluter en öppen bana. Sidan skulle luta sig mot vad rasteriseraren gör i dag, och
   mjukvaruvägen är den enda som är prövad. Om meningen ska in i specen, och om det går utan att
   röra den frysta bilaga C, är ägarens beslut. Till dess skickar sidan `close`.
2. **En triangellista i ABI 1.1.** En fyrhörning är i dag 45 byte in och 56 byte ut, eftersom
   varje yta bär alla sina hörn. I en tunna delar en yta varje hörn med tre andra. En opkod med
   en hörnlista och index skulle bära ungefär ett hörn, fyra till sex index och en färg per yta.
   Uträknat, inte mätt: 2 000–2 600 bränsle per ritad yta mot 4 500 i dag, alltså 1,7–2,3 gånger
   så många ytor (granskarens efterräkning; min första, 2,5 gånger, saknade färgen och det sidan
   fortfarande gör för varje yta). Delade hörn går inte ihop med att sidan växer varje yta en
   halv pixel: värden måste då rita grannytor utan söm, och det är ett nytt sätt att
   rasterisera, inte bara en opkod. Det är en spec-ändring med hotanalys.
3. **Avgiften per byte** (gjord den 30 november 2026). `FUEL_PER_HOST_BYTE` var 32 och är en konvention i `vy-runtime`
   (`lib.rs`), inte ett tal i specen: kommentaren säger att den är vald så att fyra textkörningar
   på 64 KB spränger budgeten, och SPEC-5.3.3 säger bara att kopiering debiteras. För `dl_path`
   är värdens arbete en kopia, och den debiteras som textformning. Med 8 per byte för display
   listens kopior skulle nivå 6 kosta omkring 3,1 M (uträknat: 1,93 + 4,68 / 4), alltså rum för
   mer än dubbelt så många ytor. Det ändrar vad varje sida kostar och varje tal i
   budgettesterna, och det är ägarens beslut. Rasteriseringen har sin egen budget i ritade
   pixlar och berörs inte.
4. **Sidans eget arbete**, 29 %. `Path` i SDK:t lägger varje kommando med tre anrop på en
   `Vec<u8>` (omkring 75 instruktioner per kommando); ett kommando i ett stycke vore ungefär
   hälften. Det ändrar varje moduls byte och bränsle, också Hopps, vars räkning är passad mot
   dagens, så det hör till en egen ändring. `outline` går också att göra billigare.

Flera ytor i en `PATH` ger inget: granskaren prövade att slå ihop på varandra följande ytor i
samma färg, och bilden blev 0,04 M billigare och 0,157 % annorlunda.

Före ett beslut om ABI 1.1 bör GL-vägen och ett riktigt fönster mätas: det avgör om fler ytor
alls går att visa i 62,5 bilder i sekunden.

## För ett fightingspel

Vid 83 % finns inget kvar till spelet. Två figurer om 1 000–1 200 ytor tar 53–66 % och lämnar en
tredjedel till logik, träffar, effekter och mätare. Utseendet blir plana ytor i en färg var, med
sorteringsfel där kroppar korsas (ingen z-buffert). Vad en riktig dator hinner rita i sekunden är
inte mätt: det är det enda sidan inte kan säga härifrån.

## Sidans räkning

Raden nederst säger "budget ≈ N %". Sidan räknar: 85 000 per bild, 90 per yta den ser på, 1 116
per yta den ritar, och 32 för varje byte värden kopierar och skriver (sidan räknar byten själv).
Talen är passade mot runtimens bränsle för 900 bilder, 150 på varje nivå. Antalet ytor och
antalet ritade följs åt (ungefär hälften ritas på varje nivå), så de två talen går inte att
skilja ur de bilderna ensamma; talet per sedd yta är därför taget ur ett bygge där ingen yta
ritas. Testet i `vy-cli` håller raden inom en och en halv hundradel av budgeten: som mest 0,9
under och 0,5 över i 2 910 bilder, i sex fönster. Ett fel på en femtedel i talet per ritad yta
eller i avgiften fäller testet; ett lika stort fel i talet per bild gör det inte, för det är
två tusendelar av budgeten.

## Granskning 0024

Granskaren mätte om nivåtabellen och fördelningen och fick samma tal. Det som ändrades efter den:

- **0024:1** (ingen `close`) och **0024:2** (tiden): står ovan, med granskarens tal. Sidan är
  inte ändrad för dem.
- **0024:3** (golvet ritades ut och in med ögat vridet mer än omkring 52 grader). Mattans hörn
  låg längre från rummets mitt än ögat, så ett hörn kom bakom ögat. Mattan är nu mindre än
  cirkeln ögat går runt på. Test: `the_floor_is_before_the_eye`, varje grad till 72 åt båda
  håll. Guldbilden `dockor-960x640@1.5-turned` är nu tagen vid 60 grader och nästan fullt svaj.
- **0024:4** (ljusa linjer där väggens band möts). Varje band börjar på en hel bildpunkt och går
  ned till fönstrets underkant. Test: `the_wall_has_no_gaps`.
- **0024:5** (talet 1 980 stod kvar i manifestet, i fallens kommentarer och i `Cargo.toml`).
  Rättat.
- **0024:6** (i ett smalt fönster sade den ritade raden inte vilken nivå som gick över). Radens
  kortare former säger "nivå 6 över". Test: `the_bar_and_the_line_fit_their_window`.
- **0024:7** (testerna). Ljusets nedre gräns prövas, golvet och väggen har fått sina tester, och
  budgettestets gräns är en och en halv hundradel i stället för två.

De här rättningarna är inte granskade.

## Inte gjort, inte prövat

- Ingen har sett sidan röra sig. Bilderna är stillbilder ur konformanssviten.
- Bildtakten på en riktig dator, i mjukvaru- och GL-vägen, är inte mätt: `tests/gl.rs` kör inte
  den här sidan.
- Rörelserna är sinuskurvor och ingen animation att tala om; dockorna går inte att styra och
  träffar inte varandra.
- En yta ritas en halv pixel större för att stänga sömmarna. En yta som bara är någon pixel
  stor blir då märkbart större; på de här storlekarna syns det inte i guldbilderna.
- Trianglarna i tunnornas ändar räknas som ytor som alla andra. Av en dockas ytor är mellan en
  femtedel (nivå 6) och två tredjedelar (nivå 1) trianglar, som kostar 83 byte i stället för 101.
