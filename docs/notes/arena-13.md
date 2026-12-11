# Arena 13: fler byggnader och en bana till i Sist kvar

Gren `arena-byar`. Ägaren: "Behövs fler byggnader och någon mer bana i sist kvar läget."

## Byn

Tre nya slags byggnader, byggda med samma byggare som de andra (`byn.rs`):

- **Kyrkan** (nordväst om torget): tio gånger tjugo meter, åtta meter i tak, höga fönster längs
  sidorna, bänkar i fyra rader på var sida om mittgången, en trappa upp till en läktare tre meter
  upp. Golv av brädor.
- **Skjulet**: sex gånger fyra meter, öppet åt ett håll, en arbetsbänk längs bakväggen och ett
  vapen på bänken.
- **Marknadsstånden** på torget: en disk, bräder bakom och ett tygtak.

Dessutom en stuga till på tre ställen och ett hus i söder. Ställena där något ligger när spelet
börjar blev 62 (förut 48), tolv av dem med bättre saker. Listan med vapen på marken rymmer 64
(förut 48): det som tas upp lämnar sin plats, och när listan är full tar ett nytt vapen det äldstas
plats, som förut.

## Bruket

En ny bana för Sist kvar (`bruket.rs`), lika stor som Byn, en höstdag med solen lågt i söder och
gräset gulnat. Ett gammalt bruk: en hall av tegel (tjugo gånger trettio meter) med maskiner, ett
transportband, lårar och en gångbro tre meter upp längs östra väggen med en trappa; en skorsten
arton meter hög; en järnväg tvärs över banan med två containervagnar, en flakvagn med lårar och en
plåtvagn, med plats att gå mellan; en brädgård med fyra travar; ett lagerhus; sex arbetarstugor i
två rader längs en gata; en herrgård bakom en trädgårdsmur; kyrkan, ladan, en klippa och
klocktornet mitt i. 48 ställen med något på, tio bättre. Rum som spelar Sist kvar tar banorna i
tur: Byn, Bruket, Byn. I ett eget rum väljs banan i menyn.

Bottarnas vägar (`ways_bruket.rs`) är framräknade som Byns, med `examples/ways.rs Bruket`, och
testet räknar fram dem igen och jämför.

Trådformatet har version 11 (fler vapen på marken).

## Vad det kostar

- **Sidan, när den bygger banan.** Byns ytor byggs en modell per utseende och bild, och varje
  kloss prövades mot alla andra för att se vad som döljer dess sidor. Med kyrkan och de andra blev
  Byn 961 klossar, och den dyraste bilden kostade 94 % av en bilds budget. Nu letar sidan bara bland
  klossarna i samma rutor (åtta meter) i ett rutnät över banan (`models::Grid`); ytorna blir
  exakt desamma (testet `every_solid_that_touches_another_shares_a_square_with_it`), och den
  dyraste bilden i fallen kostar 68 % (fonsterhopp), som före Arena 13. Bruket kostar högst 57 %.
- **Sidan, när den ritar.** Utsikten från klocktornet på Bruket kostar omkring 41 %, åt alla åtta
  håll; banan har färre klossar än Byn och solen står i söder som på Byn, så att ytorna ligger längs
  skuggkartans axlar.
- **Rummet på servern.** Att hinna ikapp tio sekunder: på Byn 28–36 miljoner bränsle i tolv rum
  och 42 i ett (förut 27–34), på Bruket 22–29. Testerna håller dem under hälften av en begärans
  100 miljoner.

## Golven

Kyrkan har golv av brädor och hallen av betong, fem centimeter höga, så att man inte går på gräs
inomhus där. Stegen låter efter golvet. Husen på Byn har fortfarande gräs på bottenvåningen; det
är som förut.

## Konformans

Två nya fall: `arena-1280x800@1-bruket` (hallen och skorstenen från torget) och
`arena-1280x800@1-hallen` (inne i hallen). Byns sex fall har nya bilder: de nya byggnaderna syns,
och spelen går annorlunda när bottarna har andra vägar.
