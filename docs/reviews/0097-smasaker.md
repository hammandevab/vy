# Grenen smasaker – Arena 24: ägarens lista från 14 december

Granskad: `860f1de..8770183` (`origin/fraktioner..smasaker`), sju commits. Jag skrev inte koden och
har inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0097.rs` (fyra) och
`modules/arena/src/review_0097.rs` (fyra); en rad i varje `lib.rs` tar in dem. Fem är gröna och tre
ignorerade: de visar fynd 1, 3 och 4.

**Dom.** Slå ihop efter fynd 1 och med kommentaren i fynd 2 rättad. Det mesta håller: motorn utan
tick är fortfarande definitionen med bottar som ger upp, inga två ytor ritas på samma ställe och
ingen yta har blivit ett hål, inställningarna slås ihop rätt mellan besök, och alla 63 Arena-fall är
som guldbilderna. Men:

- **Måste:** sidan erbjuder att ta över boten i det andra laget, i fem sekunder efter varje gång en
  bott slår ut spelaren, och rummet vägrar (fynd 1).
- **Bör:** rummets prov fick en lösare gräns för att grenen gjorde rummets dyraste anrop 6 % dyrare,
  vilket commit-texten inte säger (2). En magikers bott kastar eldklotet i ansiktet på sig själv (3).
- **Liten:** kemisternas bottar håller inne giftet för lagkamrater det inte skadar (4); raden "Slog
  ut dig" i Sist kvar (6); en bott som slagits länge ger upp direkt efteråt (7); kopian av det
  servern har gäller per klient, inte per konto (8); clippy på testerna, kameran, cykeln (9).
- **Ägarens beslut:** spelarens egna skott får öronen att pipa, med kulsprutan varje sekund (5).

**Vad ändrades.** Den som slås ut följer först den som slog ut den i 5 s (`Client::killer`), sedan
laget. En smäll inom omkring 8 m eller tolv skott nära inom 2 s får öronen att pipa: ett nytt ljud,
och allt annat dämpas en stund. Sidan sparar det servern senast bekräftat (`account::confirmed`) och
slår ihop mot det. En yta i samma plan och riktning som en större ritas inte där den större ligger
(`models::first_of_two`). Kameran bakom den följda mäter tre strålar. En cykel som släpps välter
(`bike_lean`). Bottar som inte kommer närmare målet på 6 s ger upp det i 30 s (`no_headway`, Sist
kvar), går till en plats minst 15 m bort (`SPOT_APART`, alla spel), och eldklot och gas kastas inte
med en lagkamrat på vägen eller nära fienden. Sista commit: tolv bilder (en ny, `stadenvagg`) och
rummets kostnadsprov.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 5 702 249 byte, rummets modul 822 233.
SPEC-F.2.2: ljuden sidan håller är 15 546 014 byte, 92,7 % av 16 MiB; 1,2 MB kvar. SPEC-12.2.4:
dyraste bilden 92 % (`stadentornettrangsel`), som förut.

**Risk.** Fynd 1 möter varje spelare i ett rum fyllt med bottar, det vanliga rummet. Fynd 2 rör det
som stänger ett rum för alla: ett anrop över budgeten. Inget kraschar, och grenen ger en ändrad sida
inget nytt.

**Bevis.**

- **Tester:** reglernas 296 gröna och 4 ignorerade (grenens 294 och 2, mina 2 och 2); sidans 314
  gröna och 2 ignorerade (grenens 311 och 1, mina 3 och 1). Mina tre ignorerade faller med
  `--include-ignored`. fmt rent, clippy för wasm32 rent. `vy-room`: alla 47 gröna.
- **Konformans:** alla 63 Arena-fall ok, 0,000 % skillnad, med en `vy-cli` byggd tidigare (grenen
  ändrar inget under `crates/` utom ett test). `stadenvagg` kostar 63 % av en bild. En stillbild kan
  inte visa flimmer; det gör testerna.
- **Ytor:** grenens test visar att ingen ruta på 20 cm täcks två gånger. Mitt visar andra halvan:
  varje ruta på en sidoyta som inget fyller utanför täcks av någon yta, 137 840, 135 374 och 442 034
  rutor på Kanalen, Varvet och Staden, noll hål (`…_no_face_is_cut_where_nothing_else_is_drawn`).
  Tar man bort en look ur det ritade faller det, så det biter.
- **Rummet:** se fynd 2. Mätt med samma modul som `build_modules.sh` bygger (byte för byte), och
  `origin/fraktioner`s byggd på samma sätt, 100 chanser var.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Blicken på den som slog ut en | Grönt: faller eller lämnar den, går blicken till laget (`…_when_it_falls_or_goes`). Eget utslag, ringen och den egna granaten sätter ingen. En lagkamrat som slår ut en följs, med raden "Följer". En ny runda nollar inte `killer`, men 5 s har gått före frysningens slut. Fel: fynd 1 och 6. |
| Öronen | En smäll ringer efter hur nära den är; tolv skott inom 2 s och 6 m ringer med 0,45. Avståndet räknas från spelarens kropp, också när den är ute och blicken är hos någon annan. Fynd 5. |
| Inställningarna | Sammanslagningen är trevägs per inställning och per tangent. En ändring som aldrig nådde servern står kvar (grenens test), och en ändring på en annan dator vinner där den här klienten inte ändrat något. Ingen förlust jag hittar för ett konto; för två på samma klient fynd 8. |
| Två ytor i samma plan | Se Bevis. Det som går sönder och rekvisita ligger inte i rutnätet `near` läser, så en dörr kan aldrig skära bort en vägg. Ramper skär bara där de är större, och testet hittar inga hål efter dem. |
| Kameran och väggarna | Läst: tre strålar, ögat 0,45 m före det närmaste. Fynd 9. |
| Cykeln | Bara sidan: rummet är oförändrat. Fallet räknas från när sidan först såg cykeln ligga. Fynd 9. |
| Bottarna, motorn utan tick | Grönt: Sist kvar på Staden, två frön, 120 s, samma rum med `advance` och `advance_by_ticks` var kvarts sekund, och bottar gav upp åtta gånger (`…_the_engine_is_the_definition_with_bots_that_give_up`). |
| Bottarna, eldklot och gas | Grenens commit har inget test för kontrollen. Mitt gröna visar att magikern håller eldklotet med en lagkamrat 2 m från fienden och kastar ensam. Fel: fynd 3, 4 och 7. |
| Rummets kostnad | Fynd 2. |

## Fynd

**1 (måste). Sidan erbjuder att ta över boten i det andra laget.**

- I ett rum där den som är ute får ta över en bott (förvalt: `Setup::DEFAULT` har `takeover: true`)
  följer blicken nu först den som slog ut spelaren. `Client::may_take_over` frågar bara om den
  följda är en bott. Är det det andra lagets står "E: ta över boten" under namnet, och rummet vägrar
  utan besked (`State::take_over`: `b.team != f.team`).
- I fem sekunder efter varje gång en bott slår ut spelaren går det alltså inte att ta över en egen
  bott med E, fast sidan säger det. Spelaren måste först byta med musen.
- Rättning: `may_take_over` kräver samma lag som spelaren. En rad.
- Test: `review_0097_the_page_does_not_offer_to_take_over_the_one_who_put_it_out`, ignorerat. Det
  visar också att rummet vägrar trycket.

**2 (bör). Rummets prov fick en lösare gräns, och grenen var det som fällde det.**

- Sista commit byter en chans under halva budgeten mot fem chanser under fyra femtedelar. Skälet att
  en chans sade för lite stämmer: före grenen var 51 av 100 chanser över halva (granskning 0096 sade
  samma sak om åtta).
- Men det var grenen som fällde provet. På provets egen chans kostade det dyraste anropet 48,5
  miljoner bränsle före grenen och 54,7 med den. Över 100 chanser (från 0, steg 1 000):

  | Miljoner | Före grenen | Med grenen |
  | --- | --- | --- |
  | Median | 50,2 | 52,9 |
  | 9 av 10 under | 58,5 | 61,1 |
  | Dyraste | 69,7 | 74,0 |
  | Chanser över halva | 51 | 74 |

  84 av 100 blev dyrare, i snitt 6 %, som mest 34 %. Provets rum spelar utslagning, där `no_headway`
  aldrig körs. Där ändrar grenen bara `SPOT_APART` och kontrollen före eldklot och gas. Vilken av dem
  som kostar har jag inte delat upp.
- Commit-texten och kommentaren säger att mätningen var för smal, inte att grenen kostar 6 %.
  Prestandagrinden i CLAUDE.md gäller SPEC §13 och inte rummet, men tanken är densamma: en ökning
  över 5 % ska synas. Här gömdes den i den nya gränsen.
- Den nya gränsen är 80 miljoner mot 74,0 för den dyraste av de 100, som är bland de fem. Det är 8 %
  marginal. En lika stor ökning till fäller provet; en ökning på de fyra andra chanserna syns inte
  förrän de själva når 80. Ett anrop över 100 stänger rummet för alla i det.
- Rättning, i den ordningen: (a) skriv i kommentaren vad grenen kostade, med tabellen; (b) kräv också
  att de fem chanserna tillsammans (309 miljoner nu) inte växer mer än 5 %, så att nästa smygande
  ökning syns; (c) ditt beslut: godta 6 % för bottar som inte springer fram och tillbaka, eller ta
  tillbaka det i lagspelen, där fram och tillbaka inte var problemet. På längre sikt växer anropet
  med allt bottarna gör så länge rummet tar igen 10 s i ett anrop; ett rum med bottar som servern
  driver mellan anropen skulle ge marginalen tillbaka.

**3 (bör). En magikers bott kastar eldklotet i ansiktet på sig själv.**

- Grenens kontroll håller eldklotet när någon i bottens lag står på vägen eller inom 4 m från
  fienden, men räknar inte botten själv (`k != i`). Eldklotet stannar vid första figuren det möter,
  skadar alla inom 2,5 m, kastaren fullt, och lämnar en eld.
- I testet står fienden 1,5 m bort. Botten kastar och tar 72 i skada av sitt eget eldklot och
  elden. Det fanns före grenen, men det är det grenen säger sig hindra.
- Rättning: inget eldklot mot en fiende närmare än 4 m.
- Test: `review_0097_a_mage_bot_does_not_throw_its_fireball_into_its_own_face`, ignorerat.

**4 (liten). Kemisternas bottar håller inne giftet för lagkamrater det inte skadar.**

- Giftet skadar bara det andra laget (`fire_beat`), och det kastas som en rökgranat, inte i en rak
  linje. Ändå håller grenen inne det på samma villkor som eldklotet.
- I testet kastar botten giftet mot en fiende 10 m bort när den är ensam, men inte när en lagkamrat
  står 2 m från fienden, vilket är vanligt i en strid. Kemisterna blir svagare utan att någon skyddas.
- Rättning: kontrollen bara för magikerna.
- Test: `review_0097_a_chemist_bot_throws_its_gas_with_a_mate_by_the_foe`, ignorerat.

**5 (ägarens beslut). Spelarens egna skott får öronen att pipa.**

- "Ett dussin skott nära inom två sekunder, de egna också" (`client.rs`). Det egna vapnet räcker:
  karbinen får öronen att pipa två gånger per magasin, lätta kulsprutan åtta gånger på 100 skott,
  ungefär varje sekund. Varje gång är en ton på 3,2 s, och allt annat hörs upp till en tredjedel
  svagare i 1,35 s.
- Vill du det? Annars: räkna bara andras skott (`h.a != self.you`), och grenens test
  `a_hard_fight_…` får låta någon annan skjuta.
- Test: `review_0097_one_s_own_magazine_rings_one_s_ears`, grönt: det visar hur det är nu.

**6 (liten). Raden "Slog ut dig" i Sist kvar.**

- Raden visas bara när den följda är i ett annat lag (`m.team() != fig.team()`). I Sist kvar är
  laget platsens udda eller jämna nummer, så hälften av dem som slår ut en där får raden "Följer".
  Rättning: fråga efter `mode::LAST`, som `followed` gör.
- Lämnar den som slog ut spelaren och någon ny tar platsen inom 5 s, följer blicken den nya med
  "Slog ut dig". Litet. Bara läst.

**7 (liten). En bott som slagits länge ger upp direkt efteråt.**

- `no_headway` minns var botten var och sedan när, men bara när den går ensam (`go_alone`); `think`
  återvänder före det när den ser en fiende. En bott som slåss mer än 6 s inom 4 m från där den senast
  gick ensam, och rör sig när striden tar slut, ger vid första lugna tanken upp det den gick mot, i
  30 s. Det kan vara platsen där den senast såg fienden: jakten nollas (`lead_t = 0`).
- Rättning: nollställ `track` när botten ser en fiende. Bara läst.

**8 (liten). Kopian av det servern har gäller per klient, inte per konto.**

- `arena-server` i klientens lager är en per ursprung. Byter man Vy-ID på samma klient blir det
  förra kontots kopia basen, och en ändring som det förra kontot aldrig fick upp till servern går
  till det nya kontot. Före grenen gjorde den inte det. Sällsynt.
- Rättning: spara något som pekar ut kontot med kopian, och använd den bara för samma konto. Bara
  läst.

**9 (liten). Småsaker.**

- `cargo clippy --all-targets -- -D warnings` faller på grenens `tests24.rs:182`
  (`type_complexity`). Grinden kör clippy för wasm32 utan tester och är grön; efter granskning 0096
  var testerna rena också.
- Kameran: är mindre än 0,75 m fritt bakom hoppar ögat från 0,3 m bakom huvudet till 0,3 m framför,
  utan övergång, och vägen framåt mäts inte; står den följda med ansiktet mot en vägg kan ögat hamna
  i den. Läst, inte prövat.
- Cykeln: en cykel som släpps och tas upp igen mellan två svar behåller sitt nummer och välter inte.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Ljuden har jag inte lyssnat på, och `make_sounds.py` har jag
inte kört. Bottarnas balans efter ändringen har jag inte mätt. Fynd 6–9 och kameran är lästa, inte
prövade. Rummets kostnad mätte jag med ett eget litet program utanför förrådet som gör det provet
gör, för fler chanser. Jag körde inte `cargo test --workspace` i roten, `tools/test_modules.sh` som
helhet eller prestandagrinden.

## Rekommendation

Rätta fynd 1 och ta bort `#[ignore]` från dess test. Skriv in mätningen i fynd 2 i provets kommentar
och lägg till kravet på summan; slå sedan ihop. Avgör om 6 % får kosta. Ta fynd 3 och 4 i nästa vända
och ta bort `#[ignore]` från deras tester. Fynd 5 är ditt. Fynd 6–9 kan tas när som helst.

## Efter granskningen

Författaren rättade fynd 1–6 och lintfelet i fynd 9. Granskarens tester är gröna, och inget av dem
är ignorerat.

- **1.** Sidan erbjuder bara att ta över en bot i det egna laget (`may_take_over`).
  `review_0097_the_page_does_not_offer_to_take_over_the_one_who_put_it_out` är grönt.
- **2.** Testets kommentar har granskarens siffror från 100 chanser och säger att grenen gjorde de
  dyraste anropen 6 % dyrare. Ett vakt-villkor har kommit till: de fem chanserna tillsammans får
  inte bli mer än 5 % dyrare än nu, 294,6 miljoner. Med rättelsen i fynd 3 sjönk chansen från
  10 000 från 74,0 till 59,2 miljoner. Författaren beslutade att ta de 6 procenten för bottar som
  inte springer fram och tillbaka, och ägaren kan ändra det. Att göra rundans början billigare
  står kvar som en egen uppgift.
- **3.** En magikers bot kastar inte eldklotet mot en fiende närmare än 4 m. Testet är grönt.
- **4.** Kontrollen gäller bara magikerna: kemisternas gift skadar inte det egna laget. Testet är
  grönt.
- **5.** Författaren beslutade att bara andras skott räknas, och ägaren kan ändra det. Granskarens
  test heter nu `review_0097_one_s_own_magazine_does_not_ring_one_s_ears` och kräver noll gånger.
  Grenens eget test skjuter från en ur det andra laget.
- **6.** I Sist kvar står "Slog ut dig" oavsett platsens nummer.
- **7 och 8** är kvar, liksom kameran och cykeln i fynd 9.
- **9.** Typen i `tests24.rs` har fått ett namn, och clippy med testerna är ren.

Alla 63 Arena-fall är som förut. Ett falls svar från rummet ändrades, men bilden är densamma.
