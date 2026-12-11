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
  och 42 i ett (förut 27–34), på Bruket 22–29 i tolv rum; granskningen mätte fyrtio rum av varje
  slag, och på Bruket blev det 22–39. Testerna håller dem under hälften av en begärans 100
  miljoner.

## Golven

Kyrkan har golv av brädor och hallen av betong, fem centimeter höga, så att man inte går på gräs
inomhus där. Stegen låter efter golvet. Efter granskningen har också husen, stugorna och tornet
golv av brädor och lagerhuset av betong (se nedan).

## Konformans

Två nya fall: `arena-1280x800@1-bruket` (hallen och skorstenen från torget) och
`arena-1280x800@1-hallen` (inne i hallen). Byns sex fall har nya bilder: de nya byggnaderna syns,
och spelen går annorlunda när bottarna har andra vägar.

## Efter granskningen

Granskningen (`docs/reviews/0074-arena-ljud-banor.md`) hade två fynd som borde rättas före merge
och två små. Rättat, med granskarens tester påslagna:

- **Fynd 1.** Två vapen på Bruket nådde bottarna aldrig: ett i kyrkan vid väggen med dörren, där
  platsen närmast det låg utanför väggen, och ett mitt på hallens hög med lårar, dit ingen bot
  hoppar. Kyrkan har nu en plats vid det vapnet (också på Byn), och hallens vapen ligger vid foten
  av högen.
- **Fynd 2, och ägarens beslut som jag fattade.** Under varje tak på varje bana lät stegen som
  brädor, också på asfalt och sand. Regeln var tänkt för bottenvåningen i Byns hus, som var gräs
  att se på men brädor att höra. Nu har husen, stugorna och tornet golv av brädor och lagerhuset
  golv av betong, fem centimeter höga som kyrkans, och stegen låter efter det som syns: regeln om
  tak är borta. Ladan och skjulet har jordgolv och låter som gräs. Fönstren är desamma; testerna
  av hoppen genom dem står nu på golvet inne i huset.
- **Fynd 3.** Ett skott uppifrån som träffar spelaren hördes vina förbi. Nu viner bara det som
  inte träffar spelaren.
- **Fynd 4.** Siffrorna för rummets bränsle i texterna är rättade efter granskningens fyrtio rum
  av varje slag, och huvudet i `conformance/cases.toml` beskriver de inspelade ljuden.
