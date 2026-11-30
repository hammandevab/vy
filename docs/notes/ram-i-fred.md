# Fönstrets ram lämnas i fred när bara sidan rör sig

Gren `ram-kopia`. Skrivet av byggagenten. Bara `crates/vy-shell` ändras: ingen mening i
`SPEC.md`, ingenting i ABI 1.0, ingen sida. Granskad i `docs/reviews/0027-ram-i-fred.md`; det
som står här är läget efter rättningarna av 0027:1–0027:4, och de rättningarna är inte
granskade om.

## Varför

Granskning 0025 mätte som bifynd att `Shell::frame` tog 2,7 ms per bild i 2560 × 1440 fast
ingenting i fönstrets ram ändrades. I ägarens upplösning, 2560 × 1080, är det 3,0 ms per bild
här (två kärnor, 2,1 GHz), och sedan polygonerna flyttade till shadern
(`docs/notes/gpu-fyllning.md`) var det nästan allt huvudprocessen gjorde för en bild av Hopp.

På GL-vägen ritar fönstret sidan under ramen: ramen är kromet med sidans yta genomskinlig. För
varje bild av sidan gjorde klienten ändå detta:

1. `Shell::compose` byggde kromets ritlista, fann den oförändrad, kopierade den sparade
   krombilden till ramen (hela fönstret, 11 MB) och nollställde sidans yta i kopian (10 MB).
2. Fönstret jämförde den nya ramen med den förra, pixel för pixel (22 MB lästa), för att
   veta vilka rader som skulle skickas till grafikkortet. Svaret var alltid: inga.

## Vad som är byggt

- **`Shell::compose` lämnar ramen som den är** när kromets ritlista, fönstrets storlek och
  skalan är desamma som sist, sidan ritas under ramen, och ingenting ritas i eller över sidans
  yta: ingen markering, inget sökfält, inga sökträffar, inget devtools, ingen fråga och ingen
  länkadress (`plain_layer`). Då är ramen redan det den ska vara. Skalet minns det i
  `frame_plain` (sidans yta, när ramen är kromet med den ytan tom). Allt annat går hela vägen
  som förut.
- **Vakten i debug-byggen.** Frågan, länkadressen, markeringen och sökfältet står inte i
  kromets ritlista; för dem är `plain_layer` det enda som skiljer en ny ram från en gammal
  (granskning 0027:1). I ett debug-bygge komponeras därför en ram som lämnats i fred också
  hela vägen, och de två jämförs. Något som ritas över sidan utan att `plain_layer` vet om det
  fäller då varje test som har sidan under ramen, inte bara ett test skrivet för just det.
  Release-bygget gör inte jämförelsen.
- **`Shell::frame_counted`** ger ramen tillsammans med ett tal som räknar de kompositioner som
  kan ha ändrat den. Två ramar med samma tal är samma ram.
- **Fönstret jämför inte två ramar med samma tal** (`Presented::update_counted`): ingenting
  ändrades, och historiken över ändringar säger det. I debug-byggen prövar en `debug_assert`
  att ramarna verkligen är lika. Processorvägens fönster går samma väg; där ritas sidan in i
  ramen, så varje bild av sidan har ett nytt tal och jämförs som förut.
- **Krombildens nyckel har skalan med** (granskning 0027:4, ett bifynd): samma fysiska storlek
  i en annan skala är andra pixlar. Fönstret kan inte framkalla det, men ett skal som får en
  ny skala utan ny storlek ritade kromet i den gamla.

## Mätt

Hopp nivå 5 och Dockor nivå 6 i spel, 2560 × 1080, release, 150 bilder (sonden i
`tests/gl.rs`, tillfällig), och jämförelsen för sig på en ram om 2560 × 1080:

| | före | efter |
| --- | --- | --- |
| `Shell::frame` per bild av sidan (P50), GL-arbete mellan bilderna | 2,9–3,0 ms | 0,02 ms |
| samma utan GL mellan bilderna (granskaren) | 1,4 ms | 0,01 ms |
| jämförelsen av ramen (P50) | 0,84 ms | 30 ns här, 0,2 µs hos granskaren |

Tillsammans med shaderns fyllning är huvudprocessens arbete på processorn för en bild av Hopp
på nivå 5 här: 3,0 + 0,8 + 8 ms i v0.3.1, 0,02 + 0 + 0,3 ms nu. Kvar är GL-anropen, som en
grafikdrivrutin i mjukvara gör långsamma och som inte säger något om ett grafikkort.

Prestandagrinden (`bench --compare`) är inte körd. Benchen går genom det huvudlösa skalet på
processorvägen, där ändringen lägger till en jämförelse av kromets ritlista och två villkor
som svarar nej direkt.

## Tester

- `a_moving_page_leaves_the_frame_as_it_is` (skalet, skala 1,5, Hopp i spel): under bilder av
  sidan är ramen densamma och talet detsamma; med devtools öppet komponeras varje bild; efter
  devtools, sökfältet, zoom, processorvägen och tillbaka, ny fönsterstorlek och ett flikbyte
  är ramen i varje steg byte för byte den som komponeras från ingenting sparat, och sidans
  plats densamma.
- `what_is_drawn_over_a_moving_page_is_in_the_frame` (granskning 0027:1): en fråga om en
  capability vid start, nekad över sidan i spel; frågan om sidans lagring, ställd, nekad, och
  nekad och ställd igen före nästa bild; hela sidan markerad och rensad; en länkadress under
  pekaren, av, och pekaren ut ur fönstret; samma storlek i en annan skala; en flik stängd och
  samma sida öppnad igen, så att kromet är detsamma och platsen den nya flikens; en sida som
  stannar. Ramen och sidans plats i varje steg mot kompositionen från ingenting sparat.
- `a_frame_of_the_same_count_is_not_compared` (fönstret): samma tal jämförs inte och ger
  "inget ändrat" i historiken; ett nytt tal jämförs som förut; en ram registrerad utan tal
  jämförs med nästa vad den än har för tal; talet följer ramen det registrerades för.
- Granskarens inlagda fel som överlevde första versionen, körda om mot de nya testerna: se
  commit-meddelandet för utfallet.
- GL-testets klass `window` (åtta kompositioner av ett skal mot processorvägens komposition)
  är oförändrad och grön. Den tar aldrig den snabba vägen (granskaren räknade: 0 av 21).

## Inte prövat

- Inget grafikkort, inget Windows, inget macOS (där går fönstret processorvägen).
- Ingen inmatning i ett riktigt fönster. Granskaren körde klienten under Xvfb utan tangenter
  och pekare: 325 presenteringar på GL-vägen, 321 med samma tal, ingen avvikelse. Frågan,
  markeringen och länkadressen är prövade i det huvudlösa skalet, inte genom fönstret.
- Fönstrets egna vägar (`gpu::present` och `App::present` i `window.rs`) har inget test; de
  hämtar ram och tal i ett anrop (`frame_counted`) och lämnar dem till det som är testat.
- Rättningarna efter granskningen är inte granskade om.
