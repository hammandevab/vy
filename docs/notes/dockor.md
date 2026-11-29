# Dockor: hur många ytor en bild rymmer

Gren `dockor`. Skrivet av byggagenten. Frågan kom från ägaren: hur långt går grafiken att pressa
om nästa sida är ett fightingspel i tre dimensioner? Svaret behövde siffror, så sidan `dockor` är
en testsida som mäter dem. Hur den används och nivåtabellen står i `docs/EXEMPEL.md`.

## Vad som är byggt

`modules/dockor`: två dockor med femton delar var. En del är en tunna av plana ytor (en solfjäder
av trianglar i var ände, fyrhörningar emellan), och sex nivåer ger en docka 180 till 1 500 ytor.
Ställningen är en funktion av en klocka (`body::Pose::at`): gard, gung, steg, rakt slag med
främre handen, spark med bakre benet, den andra dockan en halv period senare. Sidan vrider
hörnen, väljer bort bortvända ytor i delens eget rum (två skalärprodukter per yta), belyser
resten, lägger dem i en ordningstabell med 640 fack och skickar varje yta som en `PATH`.

Tester i modulen: 19. Konformansfall: 11. I `vy-cli`:
`spec_5_3_3_dockor_reckons_its_frames`.

## Vad mätningen säger

**Taket.** Två dockor om 1 500 ytor, 1 450 ritade, kostar 6,55–6,67 M av 8 M (82–83 %). Två om
1 980 kostade 8,71 M (109 %). Det sista mättes under bygget, innan nivåerna sattes, och hålls
inte av något test.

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

## Tre sätt att flytta taket

Inget av dem är gjort här. De står i den ordning de skulle ge mest.

1. **En triangellista i ABI 1.1.** En fyrhörning är i dag 45 byte in och 56 byte ut, eftersom
   varje yta bär alla sina hörn. I en tunna delar en yta varje hörn med tre andra. En opkod med
   en hörnlista och index skulle bära ungefär ett hörn och fyra till sex index per yta, under
   hälften så många byte, och sidan slapp bygga `PATH` och växa ytor. Uträknat, inte mätt:
   omkring 1 800 bränsle per ritad yta mot 4 500 i dag, alltså två och en halv gånger så många
   ytor. Det är en spec-ändring med hotanalys.
2. **Avgiften per byte.** `FUEL_PER_HOST_BYTE` är 32 och är en konvention i `vy-runtime`
   (`lib.rs`), inte ett tal i specen: kommentaren säger att den är vald så att fyra textkörningar
   på 64 KB spränger budgeten. För `dl_path` är värdens arbete en kopia, och den debiteras som
   textformning. Med 8 per byte för display listens kopior skulle nivå 6 kosta omkring 3,1 M
   (uträknat: 1,93 + 4,68 / 4), alltså rum för mer än dubbelt så många ytor. Det ändrar vad varje
   sida kostar och varje tal i budgettesterna, och det är ägarens beslut. Rasteriseringen har sin
   egen budget i ritade pixlar och berörs inte.
3. **Sidans eget arbete**, 29 %. `Path` i SDK:t lägger varje kommando med tre anrop på en
   `Vec<u8>` (omkring 75 instruktioner per kommando); ett kommando i ett stycke vore ungefär
   hälften. Det ändrar varje moduls byte och bränsle, också Hopps, vars räkning är passad mot
   dagens, så det hör till en egen ändring. `outline` går också att göra billigare.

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
ritas. Testet i `vy-cli` håller raden inom två hundradelar av budgeten: som mest 1,0 under och
0,5 över i 2 910 bilder, i sex fönster.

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
