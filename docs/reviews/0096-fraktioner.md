# PR #53 – Arena 23 del 1: fraktionerna

Granskad: `da9adb1..be7cd62`, fyra commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `modules/arena/rules/src/review_0096.rs` (sju) och `modules/arena/src/review_0096.rs`
(tre); en rad i varje `lib.rs` tar in dem. Tre är gröna och sju ignorerade: de visar fynd 1–7.

**Dom.** Slå ihop efter fynd 1. Det som bär är rätt: motorn utan tick är definitionen också när
spelaren trycker X när som helst, med alla fem fraktionerna i båda spelen; tråden läses som den
skrivs; X når rummet en gång och mätaren följer rummets klocka. Alla 62 Arena-fall är som
guldbilderna, och de gamla ljuden är byte för byte desamma. Men:

- **Måste:** cyborgernas bottar skjuter genom väggar på det skanningen visar. I provet träffar en
  bott tio gånger på en och en halv sekund genom en vägg från golvet till över huvudet (fynd 1).
- **Bör:** den som kommer in under frysningen får varken 125 i hälsa, rustningen eller någon förmåga
  den rundan (2). Eldklotet och giftet kastas åt det håll spelaren tittade en fråga tidigare (3).
  Hörnkartan visar en infiltratör i sin skugga för hela laget (4). Giftet skadar genom väggar (5).
- **Liten:** sidan låter eldklotet studsa vidare, och bilden `eldklot` visar det liggande (6). Den som
  tar över en bott får inte det förmågorna gjort med den (7). Texter och bilder (8).
- **Ägarens beslut:** balansen. Bland bottar vinner barbarerna 65 % av rundorna och magikerna 40 %
  (9).

**Vad ändrades.** Varje lag får en av fem fraktioner per match i utslagning och zonspel, dragen ur
rummets frö och matchens nummer (`State::faction`, `faction.rs`). Varje fraktion har en egenskap och
en förmåga på X (`Input::Ability`, `State::use_ability`), redo när rundans spel börjar och igen efter
20–35 s. Barbarerna har 125 i hälsa och kniven ×1,5, kemisterna bränns inte och ser inte rök,
cyborgerna får rustning och hjälm varje runda; magikernas egenskap och infiltratörernas tysta steg
finns bara på sidan. Bottarna (utom de lättaste) använder förmågorna. Tråden är version 20. Sidan
har tangenten X, rutan över hälsan, raden i köptiden, utseendet vid effekterna, märken genom väggar
och fyra nya ljud. Sex nya fall och 34 guldbilder med den nya rutan. CI kör inte Mac.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 5 649 001 byte av 8 MB, rummets modul
816 996. SPEC-F.2.2: ljuden sidan håller är 15 302 458 byte, 91 % av 16 MiB; det lämnar 1,5 MB åt
del 1b och 2. SPEC-12.2.4: se Bevis.

**Risk.** Fynd 1 är det en spelare märker först: att bli skjuten genom väggen av bottar var
trettionde sekund. Fynd 2–5 gör att förmågor och egenskaper inte gäller som texten säger, för vissa
spelare eller på fel ställe. Inget kraschar och inget ger en ändrad sida mer än förut.

**Bevis.**

- **Tester:** reglernas 288 gröna och 7 ignorerade (grenens 286 och 2, mina 2 och 5); sidans 303
  gröna och 3 ignorerade (grenens 302 och 1, mina 1 och 2). Alla sju ignorerade faller med
  `--ignored`. fmt och clippy (`--all-targets -D warnings`) är rena i `modules/arena`. (Testernas
  commit säger "tolv tester, fem gröna"; det är tio, tre gröna.)
- **Konformans:** alla 62 Arena-fall är ok, 0,000 % skillnad. De nya kostar 49–63 % av en bild
  (`giftmoln` dyrast); det dyraste är 92 % (`stadentornettrangsel`), som förut.
- **Rummet:** alla `vy-room`-tester gröna. `the_longest_a_page_can_stay_away_…` ger 49 608 021
  bränsle mot 49 583 969 före grenen, samma frö. Över åtta frön av rummets slump är det dyraste
  anropet 40–63 miljoner med grenen och 43–60 utan; ingen ökning som syns, men provets gräns på 50
  håller bara för det frö provet använder, före som efter. Ett anrop får kosta 100.
- **Ljuden:** `make_sounds.py` ger `ljud.vyl` byte för byte, och de 88 gamla ljuden är oförändrade.
  De nya är 0,9–1,4 s, två tagningar var.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp, 3D-facit eller något under `crates/`.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Rättvisa och balans | Dragningen är jämn: två olika fraktioner, alla fem kommer över 60 frön, och rummets övriga slump är som förut. Men i en match avgör dragningen mycket (fynd 9). |
| Motorn utan tick | Grönt: `advance` och `advance_by_ticks` ger samma rum var tiondel i 45 s, med alla fem fraktionerna på båda sidor, i båda spelen, med bottar av nivå 2 och en spelare som trycker X, skjuter och går vid slumpade tillfällen (`…_the_engine_is_the_definition_with_the_player_s_ability`). Inget i förmågorna ändrar en bana. När skuggan, ropet och skanningen tar slut är ingen händelse; tiderna läses bara när en bott tänker, någon skadas eller rummet svarar, och det sker vid samma tider båda vägarna. |
| Tråden | Grönt: lagens fraktioner, när spelarens förmåga är redo, varje figurs `fx` och varje molns gas och lag läses som rummet har dem, och ett svar som klipps var som helst läses inte (`…_what_the_factions_add_reads_back_…`). Svaret blir högst 22 byte längre; det fullaste svaret ryms (review_0088, grönt). |
| Sidan mot rummet | Grönt: mätaren är full när spelet börjar, X två gånger ger en användning, mätaren töms och sidan har rummets tid (`…_x_uses_the_ability_once_…`). Avvikelser: fynd 3, 4 och 6. Trycker man X några millisekunder innan sidan tror att förmågan är redo skickas inget, utan besked; det har jag bara läst. |
| Bottarna | De lättaste använder inga förmågor. Övriga: stridsrop, eldklot och gift mot en fiende inom 25 m som de vänder sig mot, skanning när de inte ser någon efter 8 s, skugga ibland på väg. Bottar ser en infiltratör i skugga bara inom 4 m och kemister ser genom rök. Fel: fynd 1. Bottar går inte ur giftet, som de inte gick ur napalm förut. |
| Gamla tester | Inget försvagat i onödan. `tests2` (röken) och `tests6` (vapnen) sätter fraktionerna till inga, för att en kemist ser genom rök och en barbar tål mer; det de prövar gäller den som inte har någon fraktion. `review_0064` tillåter 125 för barbarer, `review_0088` räknar två byte till, `review_0089` fyra ljud till, `tests.rs` de nya ljudens byte och 450 bilder i stället för 400 för att göra dem. Resten är `..Cloud::NONE`. Fallet `mvp` togs vid 105 s i stället för 127, för att matchen går annorlunda; `kikare` ger laget cyborger så att spelaren ser röken. |
| Kostnad | Rummet och bilderna: se Bevis. Ett giftmoln är ett eldslag var 250 ms i 7 s över sex moln och tio figurer, och en skannad fiende kostar en bott mindre än en vanlig (ingen siktlinje prövas). |
| Fusk | Förmågan har ingen tidsstämpel och används när rummet hör den; en ändrad sida kan inte använda den oftare. Rummet skickar alla figurers platser, som förut, så en ändrad sida ser genom skuggan; det kunde den redan genom väggar. |

## Fynd

**1 (måste). Cyborgernas bottar skjuter genom väggar på det skanningen visar.**

- `bot::sees_figure` säger att en bott ser varje skannad fiende, var den än står, genom vad som helst
  och oavsett åt vilket håll botten tittar. Botten gör då allt den gör med en fiende den ser: vänder
  sig, siktar på bröst eller huvud, står still eller kliver åt sidan, och skjuter.
- I testet står en bott 4 m från en fiende, med en vägg från golvet till över huvudet mellan dem. Utan
  skanning skjuter den inte. Med skanning skjuter den 16 skott med pistolen på 1,5 s, och 10 av dem
  går genom väggen och träffar. Det gäller varje bott i laget, inte bara de inom 30 m.
- Mätt över 4 800 rundor flyttar skanningen inte mycket i vinsterna (cyborgerna vinner 49 % utan,
  50 % med), men det är just det en spelare ser.
- Rättning: en skannad fiende som inte syns ger botten en riktning att vända sig mot och gå till
  (`mind.lead`), inte något att skjuta på. Vill man att bottar ska skjuta genom väggar, gör det som
  `spray` gör: ett par skott, och bara där skottet når fram.
- Test: `review_0096_a_bot_does_not_fire_into_a_wall_at_one_it_knows_of_by_the_scan`, ignorerat.

**2 (bör). Den som kommer in under frysningen får inget av sin fraktion.**

- `State::seat` ställer den som kommer in under frysningen i rundan med `hp = FULL`, utan rustning,
  och med förmågan aldrig redo (`ability_ready` är `NEVER`). Bara `start_round` ger fraktionens
  gåvor.
- I testet kommer två vänner in en sekund in i frysningen: barbaren får 100, cyborgen ingen rustning,
  och ingen av dem kan använda X den rundan. Mätaren står tom hela rundan. Det gäller varje spelare
  som kommer in under de sex sekunderna, och bottar som fyller en plats då.
- Rättning: en funktion för det fraktionen ger när rundan börjar (hälsa, rustning, förmågan redo när
  spelet börjar, effekterna nollade), kallad både från `start_round` och från `seat`.
- Test: `review_0096_one_who_comes_in_during_the_freeze_has_its_faction_s_gifts`, ignorerat.

**3 (bör). Eldklotet och giftet går åt det håll spelaren tittade en fråga tidigare.**

- Rummet tar en frågas drag före dess sikte (`wire::read_ask`), och `Input::Ability` har inget eget
  sikte som `Input::Shot` har. Kastet går åt det håll rummet hörde senast, alltså en rundtur sedan.
- I testet har spelaren vänt sig från öster till väster och trycker X: eldklotet flyger österut.
- Rättning: `Input::Ability { seq, yaw, pitch }` som skottet har (tråden byter ändå version i den här
  grenen), eller låt rummet ta frågans sikte före en förmåga.
- Test: `review_0096_the_fireball_and_the_gas_go_the_way_the_player_looked_when_it_pressed`, ignorerat.

**4 (bör). Hörnkartan visar en infiltratör i sin skugga.**

- Sidan ritar en infiltratör i skugga som skimrande luft, och bottarna ser den bara inom 4 m. Men
  lagets spaning för hörnkartan (`Client::spot`) frågar inte efter skuggan: i testet står den 12 m
  framför spelaren och syns som en röd prick för hela laget.
- Samma ställe frågar efter rök också för kemister, som ser genom röken i bilden.
- Rättning: hoppa över en fiende med `fx::SHADOW` längre bort än 4 m i `spot`, och fråga inte efter
  rök när laget är kemister.
- Test: `review_0096_the_map_in_the_corner_does_not_show_one_in_its_shadow`, ignorerat.

**5 (bör). Giftet skadar genom väggar.**

- `fire_beat` skadar den vars bröst är inom 3,5 m från molnets mitt och frågar inte efter väggar.
  I testet tar en fiende 2,5 m bort, på andra sidan en vägg, 32 i skada på två sekunder.
- Napalm bränner bara på sin egen sida sedan granskning 0075 (`Fire::reaches`), och en granat skadar
  bara den den når (`shot::clear`).
- Rättning: kräv fri linje från molnets mitt till bröst eller huvud, som en granat gör.
- Test: `review_0096_gas_does_not_harm_through_a_wall`, ignorerat.

**6 (liten). Sidan låter eldklotet studsa vidare.**

- Rummet låter eldklotet stanna och smälla där det möter något (`nade::flies`). Sidan följer det
  mellan svaren som en granat (`Client::fly`, där bara `SHELL` stannar): det studsar och rullar och
  ritas liggande tills nästa svar säger att det är borta. I spel syns det någon bild; i testet, där
  sidan inte hör något på 1,5 s, ligger det 9,3 m från där rummet sprängde det.
- Fallet `eldklot` har bara ett svar, och guldbilden visar därför klotet liggande på bron, inte
  flygande som beskrivningen säger.
- Rättning: `nade::flies(f.kind)` i `Client::fly` (jag provade raden; testet blir grönt), rita inte
  ett liggande eldklot (som `three` gör med granatkastarens skott), och en ny bild för `eldklot`.
- Test: `review_0096_the_page_stops_a_fireball_where_the_room_bursts_it`, ignorerat.

**7 (liten). Den som tar över en bott får inte det förmågorna gjort med den.**

- `take_over` flyttar kropp, hälsa, rustning och vapen men inte `scanned_until`, `tough_until`,
  skuggan eller `ability_ready`. En skannad bott som tas över syns inte längre, och spelarens egna
  värden från förra livet gäller i stället.
- Rättning: flytta de fyra fälten; vems väntetid som gäller för förmågan bestämmer du.
- Test: `review_0096_one_who_takes_over_a_bot_has_what_the_abilities_did_to_it`, ignorerat.

**8 (liten). Texter och bilder.**

- `moment.rs` sätter fraktionerna efter att rundan börjat. Bilderna `fraktion` och `stridsrop` visar
  därför en barbar med 100 i hälsa, och `skanning` och `giftmoln` en cyborg utan rustning.
- I `skanning` skrivs avstånden över varandra när fiender står tätt ("36 m36 m").
- `client.rs`: kommentaren till `may_build` står nu över `faction_of_team`. `three.rs`: kommentaren
  till `Smoke` står över `cloud_tint`.
- EXEMPEL.md: "Eldklot flyger rakt"; det faller som granatkastarens skott och slår ner 11 m bort när
  det skjuts rakt fram (fynd 9). "Kemisterna ser inte röken": inte på hörnkartan (fynd 4).
- CI prövar inte Mac, enligt din önskan, men `release.yml` bygger fortfarande Mac. Påminnelsen att ta
  tillbaka Mac före en release finns bara som en kommentar.

**9 (ägarens beslut). Balansen.**

- Bottar mot bottar, fyra i varje lag, nivå 1, 80 frön à 60 rundor. Andel vunna rundor:

  | | Kanalen, utslagning | Varvet, zonspel | Kanalen, utan förmågor |
  | --- | --- | --- | --- |
  | Barbarerna | 65 % | 62 % | 60 % |
  | Kemisterna | 56 % | 65 % | 46 % |
  | Cyborgerna | 50 % | 46 % | 55 % |
  | Magikerna | 40 % | 38 % | 43 % |
  | Infiltratörerna | 39 % | 38 % | 46 % |

  Nivå 2 ger samma bild. Barbarer mot infiltratörer vinner 74 %. Med 100 i hälsa vinner barbarerna
  53 %, utan stridsropet 58 %: det är hälsan som väger.
- Magikernas och infiltratörernas egenskaper finns bara på sidan, så deras bottar har ingen.
- Eldklotet faller som granatkastarens skott och slår ner 11 m bort när det skjuts rakt fram; bottar
  använder det mot fiender upp till 25 m bort.
- Ett eldklot tar en av rummets fyra platser för eld och ett gift en av sex för moln, den som tar slut
  först. Det släcker sällan något, men kan.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows: bilderna kommer från den headless renderaren, med en
`vy-cli` byggd tidigare (grenen ändrar inget under `crates/`). Ljuden har jag mätt men inte lyssnat
på. Balansen har jag bara mätt med bottar; hur människor använder förmågorna, och magikernas och
infiltratörernas egenskaper på sidan, har jag inte mätt. Rummets kostnad jämförde jag med en modul
byggd utan `build_modules.sh`s omslag. Jag körde inte `cargo test --workspace` i roten,
`tools/test_modules.sh` eller prestandagrinden.

## Rekommendation

Rätta fynd 1 och ta bort `#[ignore]` från dess test; slå sedan ihop. Ta fynd 2–5 i nästa vända,
före nästa spelprov på Windows, och ta bort `#[ignore]` från deras tester. Fynd 6–8 kan tas när som
helst. Fynd 9 är ditt, helst innan egna gubbar och vapen läggs ovanpå.

## Efter granskningen

Skrivet av den som skrev koden.

- **Fynd 1, rättat.** En bott ser inte längre den som lagets skanning visar. Den vet var den står
  och går dit (`bot::known`, som sätter `mind.lead`), men skjuter bara på den den ser. Ditt test är
  grönt: inga skott genom väggen.
- **Fynd 2, rättat.** Det fraktionen ger när rundan börjar ligger i en funktion,
  `State::gifts`. Den kallas från `start_round` och från `seat` för den som kommer in under
  frysningen. Ditt test är grönt.
- **Fynd 3, rättat.** `Input::Ability { seq, yaw, pitch }` bär siktet det trycktes med, som
  skottet gör. Rummet sätter figurens sikte till det innan eldklotet eller giftet går iväg. Ditt
  test är grönt.
- **Fynd 4, rättat.** Hörnkartan visar en fiende i skugga bara inom 4 m, som bottarna ser den,
  och ett lag av kemister ser genom röken där också. Ditt test är grönt.
- **Fynd 5, rättat.** Giftet skadar bara den som molnets mitt når med fri linje till bröstet eller
  huvudet, som en granat. Ditt test är grönt.
- **Fynd 6, rättat.** `Client::fly` stoppar allt som `nade::flies`, och ett liggande eldklot ritas
  inte. Fallet `eldklot` tar nu slut strax efter rummets svar och visar klotet i luften. Ditt test
  är grönt.
- **Fynd 7, rättat.** Den som tar över en bott får de fyra fälten, och bottens väntetid för
  förmågan gäller.
- **Fynd 8, rättat.** `moment.rs` ger fraktionernas gåvor när den sätter fraktionerna, så
  bilderna visar barbaren med sin hälsa och cyborgen med rustning. Ett avstånd skrivs inte ovanpå
  ett annat. Kommentarerna står där de ska, och EXEMPEL.md säger att eldklotet flyger i en båge,
  att giftet inte går genom väggar och att bottarna inte skjuter genom dem. `release.yml` bygger
  Mac som förut. En release kräver ändå ägarens ja, och då ska Mac tillbaka i CI också.
- **Fynd 9, avgjort av mig för ägaren.** Barbarerna börjar med 110 i hälsa i stället för 125; med
  100 vann de 53 % i ditt prov. Magikernas bottar vet var den i det andra laget som just sköt
  står, i två sekunder, som sidan visar det för en spelare. Infiltratörernas tysta steg finns bara
  på sidan, så deras bottar har fortfarande ingen fördel. Balansen prövas igen när ägaren har
  spelat.

Kontroller: reglernas tester 293 gröna och 2 ignorerade, sidans 305 gröna och 1 ignorerat. De
ignorerade är gamla, från granskning 0090 och 0094. `vy-room` har alla gröna, och det dyraste
anropet kostar 48,5 miljoner. De 62 konformansfallen för Arena är som guldbilderna; sex fick nya
bilder: fraktion, stridsrop, giftmoln, skanning, eldklot och kikare. fmt och clippy (wasm32 och
testerna) är rena.
