# Arena 22: plan för väggar och dörrar som går sönder, och barrikader

Ägarens punkt 5 (14 december): "Förstörbara väggar/dörrar (trä/gips)" och "Barrikader och
förstärkningar: håll-tangent och förloppsmätare för försvararna vid rundstart". Det här är planen,
skriven innan arbetet börjar, så att den håller också om arbetet tar flera vändor.

## Reglerna

- **Tre nya sorters solid** (`maps::look`): `DOOR` (en trädörr), `PANEL` (en tunn vägg av gips på
  reglar) och `BARRICADE` (plankor över en öppning). De är vanliga solider i kartans lista och i
  dess index, och de enda som kan gå sönder.
- **Det som är borta** hålls i rummet som en bitmängd över kartans solider. `Ground` får ett fält
  `gone`, och allt som frågar efter solider (`Near`, `all`, `set_along`, skotten) hoppar över dem.
  En barrikad är borta tills den byggs. Indexen byggs som förut vid kompilering och ändras inte.
- **Hälsa per solid som går sönder**: dörr 220, gipsvägg 320, barrikad 260. Ett skott som går in
  i en sådan tar vapnets skada gånger en faktor för materialet; kniven tar mycket av trä; en
  spränggranat tar allt inom 2 m och mindre ut till 5 m; napalm bränner trä. Vid 0 är den borta.
- **När något går sönder eller byggs** börjar alla figurer om från nu (`rewalk`). Inget drag når
  bakåt förbi det ögonblicket. Det är enklare än att räkna om historien, och samma sak som rummet
  redan gör när något ändrar marken.
- **Barrikader byggs** av försvararna, laget som börjar vid zonerna, i spelen med lag: under
  köptiden och de första 15 sekunderna av rundan. Spelaren står vid en plats för en barrikad och
  håller E. Ett nytt drag, `Input::Build { seq, t, on }`, säger när tangenten trycks ner och släpps.
  Det tar 3 sekunder, och ett händelseögonblick i rummet gör barrikaden klar. Den som går mer än
  1,5 m från platsen, skjuter eller dör avbryter. I Sist kvar finns inga barrikader.
- **Tråden**: svaret får en byte per solid som går sönder på kartan (0 borta, annars hälsan i
  256-delar) och förloppet för spelarens eget bygge. Trådens version går upp.

## Sidan

- Kartans färdiga modell tar inte med solider som går sönder. De ritas var för sig i varje bild:
  dörren med plankor och handtag, gipsväggen med sprickor som växer med skadan, och barrikaden som
  korslagda plankor.
- När något går sönder flyger flisor och damm, och det hörs: trä som knäcks och gips som rasar
  (två nya ljud). En barrikad som byggs hörs med hammarslag.
- Under bygget syns en mätare mitt på skärmen. Vid en plats syns "Håll E – barrikadera".
- Sidans egen förutsägelse av spelarens rörelse använder samma bitmängd som rummet.

## Banorna

- **Kanalen, Varvet och Staden** får dörrar och gipsväggar där det i dag är öppningar eller
  plank, utom på huvudvägarna. Varje zon får två eller tre platser för barrikader vid sina
  ingångar.

## Bottarna

- En bott vars väg går genom något som går att förstöra skjuter på det tills det är borta.
- Försvararnas bottar bygger en barrikad var vid rundstart, om det finns en ledig plats nära.

## Ordning

1. Reglerna: sorterna, bitmängden, `Ground::gone`, hälsan, skador från skott, kniv och granater,
   omstart av figurerna, och testerna. Tråden.
2. Sidan: ritningen och förutsägelsen. En bild som delresultat.
3. Barrikaderna: draget, bygget, mätaren och texten.
4. Banorna: platserna. Bilder som delresultat.
5. Bottarna, ljuden och flisorna.
6. Konformansfall, granskning och PR.
