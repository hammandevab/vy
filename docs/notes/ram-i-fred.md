# Fönstrets ram lämnas i fred när bara sidan rör sig

Gren `ram-kopia`. Skrivet av byggagenten. Bara `crates/vy-shell` ändras: ingen mening i
`SPEC.md`, ingenting i ABI 1.0, ingen sida.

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

- **`Shell::compose` lämnar ramen som den är** när kromets ritlista och fönstrets storlek är
  desamma som sist, sidan ritas under ramen, och ingenting ritas i eller över sidans yta:
  ingen markering, inget sökfält, inga sökträffar, inget devtools, ingen fråga om en
  capability och ingen länkadress. Då är ramen redan det den ska vara. Skalet minns det i
  `frame_plain` (sidans yta, när ramen är kromet med den ytan tom). Allt annat går hela vägen
  som förut.
- **`Shell::frame_serial`** räknar de kompositioner som kan ha ändrat ramen. Två anrop med
  samma tal gav samma ram.
- **Fönstret jämför inte två ramar med samma tal** (`Presented::update_counted`): ingenting
  ändrades, och historiken över ändringar säger det. I debug-byggen prövar en `debug_assert`
  att ramarna verkligen är lika. Processorvägen går samma väg; där ritas sidan in i ramen, så
  varje bild av sidan har ett nytt tal och jämförs som förut.

## Mätt

Hopp nivå 5 och Dockor nivå 6 i spel, 2560 × 1080, release, 150 bilder (sonden i
`tests/gl.rs`, tillfällig), och jämförelsen för sig på en ram om 2560 × 1080 (60 varv):

| | före | efter |
| --- | --- | --- |
| `Shell::frame` per bild av sidan (P50) | 2,9–3,0 ms | 0,02 ms |
| jämförelsen av ramen (P50) | 0,84 ms | 30 ns |

Tillsammans med shaderns fyllning är huvudprocessens arbete på processorn för en bild av Hopp
på nivå 5 här: 3,0 + 0,8 + 8 ms i v0.3.1, 0,02 + 0 + 0,3 ms nu. Kvar är GL-anropen, som en
grafikdrivrutin i mjukvara gör långsamma och som inte säger något om ett grafikkort.

## Tester

- `a_moving_page_leaves_the_frame_as_it_is` (skalet, skala 1,5, Hopp i spel): under bilder av
  sidan är ramen densamma och talet detsamma; med devtools öppet komponeras varje bild; efter
  devtools, sökfältet, zoom, ny fönsterstorlek, processorvägen och tillbaka, och ett flikbyte
  är ramen i varje steg byte för byte den som komponeras från ingenting sparat
  (`composited_afresh`), och sidans plats densamma.
- `a_frame_of_the_same_count_is_not_compared` (fönstret): samma tal jämförs inte och ger
  "inget ändrat" i historiken; ett nytt tal jämförs som förut; en ram utan tal nollställer;
  en annan storlek är en hel ny ram.
- GL-testets klass `window` (åtta kompositioner av ett skal mot processorvägens komposition)
  är oförändrad och grön.

## Inte prövat

- Inget riktigt fönster och inget grafikkort. Fönstrets egna vägar (`gpu::present` och
  `App::present` i `window.rs`) har inget test; de är tre rader var som anropar det som är
  testat.
- En markering, en capability-fråga och en länkadress över sidan prövas inte av det nya
  testet: villkoren för dem är lästa, inte körda där. (Devtools och sökfältet körs.)
- Processorvägens fönster (softbuffer) är orört och inte kört.
