# Tassar: byggagentens noteringar

Ägaren bad den 3 december 2026 om ett nytt spel: två hundar som springer på två ben och tar sig
genom hinderbanor tillsammans, den ena med WASD och mellanslag, den andra med piltangenterna och
höger Ctrl, allt i 3D, med knappar som den ena står på för att den andra ska komma vidare.

## Vad som byggdes

- `modules/tassar`: spelet, fem banor, 19 egna tester. Manifestutkast, sex konformansfall och
  två budgettester i `vy-cli`, varav det ena spelar varje bana till slut i den byggda modulen.
- `vy-shell`: höger Ctrl ensam är sidans tangent medan sidan har tangentbordet.
- Provbygget för Windows har Tassar med en egen `.cmd`.

## Beslut på vägen

- **Ett öga, inte delad skärm.** Lagret har en `SCENE` per lista (SPEC-D.4.2). Ögat tittar på
  mitten av de två och backar när de går isär; ett koppel på 18 enheter håller dem inom bilden.
  Det styr hur banorna är byggda: den som håller en knapp står aldrig mer än 18 enheter från dit
  den andra ska.
- **Banorna går bortåt och uppåt.** Ögat står bakom och ovanför. En kant som är högre än 2 bakom
  hundarna skymmer dem, så ingen bana går nedåt.
- **Platser på marken, inte öar i himlen.** Första utkastet var svävande öar över ett hav, som
  Hopp 3D. Ägaren sade ifrån samma dag: banorna ska inte se ut som Hopp 3D. Världen gjordes om
  till fem platser med egen mark, eget ljus och egna färger. Spelets regler och banornas mått
  behölls.
- **Mötesplatsen kräver båda.** En mötesplats gäller först när båda är på den samtidigt; den som
  åker på den andras huvud räknas. Efter varje bro som bara bär den ena ligger en mötesplats där
  bron slutar, så att de två tar den i samma steg som de kommer över. R tar båda till senaste
  mötesplatsen om någon ändå fastnar.
- **Ingen lagring.** Sidan begär ingenting. Bästa tiderna finns bara i minnet. Sparade tider är
  ett eget steg, med tester för vad sidan gör med ett sparat värde den inte själv skrivit.
- **Inga bilder.** Modellerna har bara färg i hörnen. Det höll modulen liten och bygget kort.

## Mått

- Modulen: 188 316 byte.
- Störst modell: 2 488 hörn (trädgårdens första terrass). Testet
  `no_model_is_more_than_a_frame_builds` håller 2 500.
- Bygget: 17 bildrutor för trädgården med hundarna, 4–7 för de andra. Dyraste bildruta 45 % av
  budgeten.
- En bildruta i spel: omkring 0,5 M bränsle, 25 000–38 000 trianglar.
- Rasteriseringens budget: högst 47 %, vid trädgårdens mötesplats.
- En ensam hund hoppar ett gap på 4,62 och tar en kant på 2,00, mätt i spelet.

## Det som kostade

- **Taggbuskar på 11 000 hörn.** Första rosenrabatten byggde en rundad klump och sex koner per
  ruta om 0,7. Två sådana bildrutor kostade 14,9 M bränsle och sidan stängdes av. Nu är en ruta
  en kon, tre taggar och en blomma.
- **Långa väggar i skuggkartan.** En häck på 84 enheter i sju band fyllde rasteriseringens budget
  ensam (SPEC-D.4.1 debiterar rutan kring varje triangel). Väggar delas nu i längder om tre, band
  görs bara de översta sju enheterna, och häckar, rumsväggar och allt djupare än åtta enheter
  kastar ingen skugga.
- **Konformansfall för en sida som aldrig vilar.** Kortet före start begär en ny bildruta hela
  tiden. Utan `after_frames` kör sviten bildrutor så länge sidan begär dem, så varje händelse i
  fallen säger hur många bildrutor som går före den.

## Efter granskning 0040

- **Gropen i huset** mellan köksbänken och hyllan är nu en spis som är på.
- **Husets bortre gula knapp** ligger i gångens mynning, där ögat ser den mellan bokhyllorna, och
  raden nederst följer den hund som är längst fram.
- **Höger Ctrl** stänger bara av skalets egna kommandon; kopiera, klipp ut och klistra in är kvar.
- **Flotten** går hem på en sekund, så den som skickade den hinner inte ikapp.
- **En hiss som kommer ner** stannar på huvudet på den som står under.
- **Fjällets klippa** mellan broarna är en mötesplats.
- **Testet om en ensam hund** är ersatt av mätningar i spelet, och varje bana spelas till slut i
  den byggda modulen.

## Inte gjort

- **Ljud.** Finns inte i ABI:t. Ägarens plan har ljud som nästa steg efter frysningen av 1.1.
- **Två spelare på var sin dator.** Samma plan.
- **Handkontroller.** ABI:t har bara tangentbord och pekare.
- **Sparade tider och upplåsta banor.** Alla fem banor går att välja från start.
- **Benen i testet.** De styrda spelarna tar 17 av 22 ben; testet kräver inte alla.
