# Arena 22: väggar och dörrar som går sönder, och barrikader

Ägarens punkt 5 (14 december): "Förstörbara väggar/dörrar (trä/gips)" och "Barrikader och
förstärkningar: håll-tangent och förloppsmätare för försvararna vid rundstart". Planen nedan
skrevs innan arbetet började; under den står vad som blev av den.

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

## Vad som blev

- Allt i planen utom tre saker. Staden har inget som går sönder än, och försvararnas bottar
  bygger inga barrikader. Flisor och damm när något går sönder hörs men syns inte.
- Explosionen tar allt inom två sjundedelar av granatens räckvidd, alltså 2 m, och mindre ut
  till hela räckvidden, 7 m.
- Den som bygger får göra det från köptiden till 20 sekunder in i rundan. I båda spelen med lag
  sker det på den egna halvan. I zonspelet får bara försvararna bygga.
- Marken frågar varje solid om den är borta, och det kostade ett rums anrop hälften till, eftersom
  en barrikad som inte är byggd räknas som borta. Varje bana med barrikader har därför ett index
  utan dem (`index_of!(…, without BARRICADE)`), som marken använder så länge ingen är byggd. Nu
  kostar det dyraste anropet i `the_longest_a_page_can_stay_away_…` 49,4 miljoner, mot 48,4 förut
  och gränsen 50.
- Fall: `barrikad`, `port` och `bygger`. Bottarnas vägar går runt dörrar och gipsväggar, så sju
  fall med bottar fick nya bilder.

## Efter granskning 0095

- Bottarna skjuter bara på det andra lagets barrikader, och inte när någon i det egna laget står
  nära skottlinjen. En bott som möter sitt eget lags barrikad väljer en ny väg.
- Bygget börjar inte där spelaren själv står i vägen, väntar högst en sekund på att någon annan
  flyttar sig, och slutar vid första steget.
- Varje ruta i indexen har en mask över det som går sönder i rutans lista (`index_masks`,
  `fine_masks`), så den snabba vägen gäller där inget borta ligger nära. Det dyraste anropet i
  `the_longest_a_page_can_stay_away_…` kostar 49,6 miljoner. Med indexet med barrikader hela
  matchen, som när en barrikad är byggd, kostar det 50,5 miljoner, knappt 2 % mer, mot 13 % utan
  maskerna. Provets gräns är 50 miljoner, hälften av vad ett anrop får kosta.
- Bara figurer inom åtta meter (`NEAR_CHANGE`) från det som ändrades hålls tillbaka; de andras
  drag når bakåt som förut.
- Sidan ritar märken, eld, kamera och hörnkarta med sin egen mark. Trä som går sönder låter som
  trä. Ett hugg som fastnar i en figur skadar inte dörren bakom.
- Ägarens beslut, fattade av mig: barrikaden ritas tät upp till toppen, bygget hörs medan det
  pågår, och granater och napalm verkar fortfarande genom väggar.
