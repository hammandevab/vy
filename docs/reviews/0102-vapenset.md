# Grenen vapenset – Arena 25: fraktionernas egna vapen

Granskad: `cykeln..vapenset` (`bd6d09b`, `df8b3b9`), två commits. Jag skrev inte koden och har
inte ändrat i den. Mina tester ligger i `modules/arena/rules/src/review_0102.rs` (sexton) och
`modules/arena/src/review_0102.rs` (sex); en rad i varje `lib.rs` tar in dem. Fjorton är gröna och
åtta ignorerade: de visar fynd 1, 2 och 4–8.

**Dom.** Slå ihop efter fynd 1–3. Butikerna gör det du bad om: varje fraktion säljer sina vapen och
inga andra, ingen väg in i rummet ger någon en annan fraktions vapen utom att ta upp det från
marken (som det är tänkt), och rummet och sidan är överens. Men:

- **Bör, ditt beslut:** stridsyxan och staven är inte värda att köpa. En barbar slår ut snabbare
  med sin kniv, som är gratis, och en magiker snabbare med pistolen den börjar med. Stavens skott
  tar 21 i bröstet, inte 48 som butiken säger, och mot en väst räcker inte ett helt magasin (fynd 1).
- **Bör:** magikerna ser den som skjuter med den ljuddämpade pistolen, fast anteckningen säger att
  de inte gör det. Bottarna gör rätt, sidan inte (fynd 2).
- **Bör:** två omritade bilder visar inte det de säger: `marken` ett vapen av fyra och
  `fjarilskniv` den vanliga kniven. De fyra nya modellerna byggs före de gamla (fynd 3).
- **Liten:** tre magiker som skjuter mot himlen fyller rummets tolv platser för granater, och då
  kastas ingen granat av något lag (4). Bottarna köper och tar upp fel saker (5, 6), och
  magikernas bottar hör vad som är i handen, inte skottet (7). Småsaker (8).

**Vad ändrades.** Varje fraktions butik säljer sex eller sju vapen (`faction::arsenal`), och rummet
vägrar ett köp utanför. Fyra nya vapen, nummer 12–15: Infiltratörernas ljuddämpade pistol (de
börjar med den), Barbarernas stridsyxa (hugger som kniven, 2,2 m, genom västen), Magikernas stav
(lysande skott som smäller lite) och Cyborgernas rälsgevär (går genom det mesta utom sten och
betong). Kemisterna köper granater för halva priset och bär två napalm. Bottarna köper det närmaste
fraktionen säljer. Sidan visar fraktionens butik och har modeller, ljud och HUD för det nya.
Trådens version är 23. Fem nya fall, fyrtio bilder ritades om.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 055 312 byte (+81 080 mot
basen, mest de fyra skottens ljud), 84 % av 8 MiB och under taket 7 400 000 i
`tools/test_modules.sh`. SPEC-12.2.4: dyraste bilden är som förut 98 % (`stadentornettrangsel`
frame 132); de fem nya kostar 58–73 %.

**Risk.** Inget kraschar, och motorn utan tick håller. Det som märks är spelet: två av de fyra
egna vapnen lönar sig inte (fynd 1), och magikerna ser det som skulle vara dolt (2). Fynd 4 är ett
sätt att fuska som en spelare kan hitta. Fynd 3 gör att två bilder i sviten inte längre prövar
det de säger.

**Bevis.**

- **Tester:** reglerna har 346 gröna och 9 ignorerade med mina, 337 och 2 utan. Sidan har 330 och
  2, utan mina 325 och 1. Mina åtta ignorerade faller med `--ignored`. fmt är rent, och clippy med
  testerna och för wasm32 (som `test_modules.sh` kör den) är rent.
- **`vy-room`:** 17 av 17 Arena-tester gröna. De fem rummen som hämtas ikapp kostar tillsammans
  293,2 miljoner bränsle mot 294,6 som testet räknar från (taket 309,3); dyraste anropet 64,4
  miljoner av 80, Stadens högst 49,1. Att bottarna köper annat kostar inget.
- **Konformans:** alla 75 Arena-fall är ok. Femton avviker 0,011–0,090 %: tre som på basen
  (`staden`, `stadentornet`, `stadencyklar`) och tolv vars rumssvar spelades in på nytt men som
  behöll sina gamla bilder (fynd 8). Jag har sett de fem nya bilderna och elva av de omritade, och
  jämfört tolv omritade med basen pixel för pixel; där hittade jag fynd 3.
- **Butiken** (gröna test): varje fraktions butik, och den utan fraktion, ryms i fem fönster
  (1280 × 800 ned till 640 × 480 och 400 × 600), varje rad där pekaren hittar den. Priserna sidan
  visar är rummets. För alla fem fraktioner köper siffrorna det sidan ritar på den raden, till
  rummets pris. Butiken i 640 × 480 och 800 × 600 ritade jag också som bilder i en kopia utanför
  trädet: Barbarernas och Infiltratörernas ser rätt ut.
- **Motorn utan tick** (grönt test): tolv sekunder med bottar, magiker med stav mot cyborger med
  rälsgevär: `advance` och `advance_by_ticks` ger samma rum var 50:e ms. Sidan genom 1 500 frames
  av en sådan runda där spelaren skjuter staven: klienten vägrar inget; 41 skott smällde och 9
  rälsskott avlossades.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Köpa utanför fraktionen | Går inte. Varje nummer 0–255, för båda lagen i alla tjugo par av fraktioner, i köptiden, i spelet och efter rundan, som input och som sidans bytes: ingen får ett vapen fraktionen inte säljer, och rummets pris på ett sådant är inget (grönt test). |
| Fel fraktions vapen | Bara från marken, som tänkt. Övertagande sker inom laget, och lagen byts aldrig; en ny match och en ny runda för den som slagits ut börjar från början (läst och prövat). I Sist kvar finns inga fraktioner och inget av de fyra bland det som ligger på kartan (grönt test, en miljon dragningar). En bot tar upp staven och yxan (fynd 6). |
| Startpistolen | Rätt i tjugo matcher där fraktionerna dras om (Infiltratörerna på båda sidor), i rundan efter att man slagits ut och i rundan efter att man kom in mitt i en (grönt test). En infiltratör som tagit upp en vanlig pistol får den utbytt mot en ljuddämpad med fullt magasin nästa runda; ofarligt. |
| Yxan | Träffar på 2,4 m (butiken säger 2,2, räknat till bröstets mitt; kroppen ger resten, som för knivens 1,7), tar 82 genom västen, slår ut bakifrån, och en lagkamrat får en tredjedel. Inte genom en vägg på 40 cm på Varvet. En plankvägg på 20 cm på Kanalen hugger kniven sönder på fyra hugg, yxan inte på sex (fynd 8). Flödet säger "Stridsyxa". Bottar köper den inte och svingar den aldrig (fynd 6). Om den är värd pengarna: fynd 1. |
| Stavens skott | 21 i bröstet, 13 genom en väst. Det skadar magikern själv som granatkastaren gör (9 mot en vägg en meter bort) och en lagkamrat med högst 40. Inte genom en vägg: det smäller på den här sidan. Samma rum med `advance` och `advance_by_ticks`. De tolv platserna: fynd 4. |
| Rälsgeväret | Går genom tre i rad (95, 81 och 96; den tredje träffas lägre, i magen) och inte den fjärde, och genom 6 m containrar med 79 kvar. Det `look::resist` inte nämner, som betong och sten, stoppar det. Gårdsregeln (ett skott genom en vägg stannar där en gård börjar) gäller alla vapen; läst, inte prövat. 95 slår inte ut någon med ett skott i bröstet, prickskyttegevärets 115 gör det. Cyborgbottar köper det (fynd 5). |
| Ljuddämpat | Inget spårljus, inget eko, öronen ringer inte, och det hörs ut till ungefär 11 m mot 100 för en pistol (räknat ur `sound::reach`). Men mynningsflamman ritas (fynd 8), och sidans magiker ser skytten (fynd 2). Rummet berättar om varje skott med vapnets nummer för alla, men det berättar också var alla står, så en ändrad sida lär sig inget mer av det. |
| Balans | Fynd 1. Uppsättningarna skiljer sig: varje fraktion saknar något de andra har, och fyra av fem har ett eget vapen. Men Kemisterna har fem av sina sex vapen gemensamma med Barbarerna, och deras skillnad är granaterna. Två napalm för 400 är en fjärdedel av priset per napalm; rummet har bara fyra eldar åt gången, så jag tror inte att det blir för starkt. |
| Sidan | Butiken: se Bevis. Hörnet skriver 2 vid en kemists napalm (grönt test). De gamla ljuden är byte för byte som förut (testet från granskning 0089 är grönt); de nya har jag inte hört. |
| Bilderna | `kopbild` pekar nu på prickskyttegeväret och säger det. De fem nya visar det de säger. `marken` och `fjarilskniv`: fynd 3. Tolv gamla bilder: fynd 8. |

## Fynd

**1 (bör, ditt beslut). Stridsyxan och staven är inte värda att köpa.**

- Mätt i rummet mot en som står still med 100 i hälsa, i bröstet, så fort vapnet skjuter: en barbar
  slår ut med kniven på två hugg och 451 ms, med yxan på två hugg och 601 ms, med väst lika. Yxan
  kostar 1 500, tar gevärets plats, och barbaren går lite långsammare med den. Den ger en halv
  meter mer.
- En magiker slår ut med pistolen den börjar med på fyra skott och 453 ms (8 m), med
  automatkarbinen på 273 ms, med staven på fem skott och 1 804 ms. Mot en väst räcker inte
  magasinets sex. Ett skott som träffar smäller 15 cm framför där det mötte kroppen, alltså en
  halv meter från bröstets mitt, och smällen avtar i kvadrat: 21 av 48. Butiken säger "Skada upp
  till 48".
- Som jämförelse: rälsgeväret två skott och 1 601 ms, med väst lika; prickskyttegeväret ett skott;
  den ljuddämpade pistolen 644 ms mot den vanligas 453 (den är svagare, som tänkt).
- Du bad om fraktioner som inte spelas lika. Köper ingen yxan spelar Barbarerna med nästan samma
  vapen som Kemisterna.
- Rättning, ditt beslut: låt yxan hugga lika fort som kniven eller så hårt att den slår ut på ett
  hugg; räkna stavens smälla från där skottet mötte kroppen, eller höj den, så att tre skott räcker;
  och låt butiken säga vad en träff gör. Tycker du att de är bra som de är: ta bort testet.
- Test: `review_0102_each_faction_s_own_weapon_puts_out_one_faster_than_its_free_one`, ignorerat;
  det skriver ut alla siffrorna ovan.

**2 (bör). Magikerna ser den som skjuter ljuddämpat.**

- Anteckningen: "magikerna ser inte den som skjuter med den". Bottarna gör så (`bot::known`), men
  sidan tar tiden för varje skott rummet berättar om (`Pace::fired_at`, vid `hap::SHOT` i
  `client.rs`) och ritar märket med avståndet över varje fiende som skjutit de senaste två
  sekunderna (`MAGE_SEES_MS`). Mitt test med sidan: utan skott inget märke, efter en pistol ett
  märke, efter den ljuddämpade pistolen också ett.
- Rättning: låt sidan minnas tiden för fiendens senaste skott som inte är `weapons::quiet`, och rita
  märket efter den.
- Test: `review_0102_a_mage_sees_no_mark_over_one_who_fires_a_silenced_pistol` (sidan), ignorerat.

**3 (bör). Två bilder visar inte längre det de säger.**

- `marken` säger att fyra vapen ligger på marken; bilden visar revolvern. `fjarilskniv` säger
  "fjärilskniven i handen, de blå skaften med hål"; bilden visar den vanliga kniven (rutan i hörnet
  visar fjärilskniven). Basen visade båda rätt.
- Varför: `three::jobs` bygger nu de fyra nya modellerna med det varje karta behöver, före
  revolvern, automatkarbinen, kulsprutan, jaktgeväret, knivarna av andra slag och fjärilskniven. I
  fallens sista frame är de inte klara. Ritade i en kopia med nio och tio frames till syns alla fyra
  vapnen och fjärilskniven. Bilderna ritades om utan att någon såg det.
- I spel är det tio frames i början och märks knappt. Men fallen prövar inte längre det de säger.
- Rättning: bygg bara den ljuddämpade pistolen tidigt (Infiltratörerna börjar med den) och de tre
  andra efter de gamla vapnen, rita om och titta på bilderna.
- Inget test; bilderna är beviset.

**4 (liten). Stavens skott kan fylla rummets tolv platser.**

- Granater, granatkastarens och stavens skott, eldklot, gas och rullande cyklar delar tolv platser
  för båda lagen (`nade::NADES`). Ett skott som inte möter något flyger 2,5 s, och staven skjuter
  var 450:e ms. Tre magiker som skjuter mot himlen fyller alla tolv. Då kastas det andra lagets
  granat inte (den blir kvar i handen, och rummet säger inget), och ett eldklot går förlorat med sina
  20 sekunders väntan.
- I vanligt spel händer det inte: längs kanalen tog skotten högst 7 platser, och i tolv sekunder
  med bottar högst 2. Men det är ett sätt för ett lag att ta granaterna från det andra.
- Rättning: ge skotten en egen lista, eller låt en stav ha högst två–tre i luften, eller låt dem
  leva kortare.
- Test: `review_0102_bolts_leave_room_for_a_grenade_and_a_fireball`, ignorerat.

**5 (liten). Bottarnas köp.**

- En skicklig bot med pengar vill ibland ha prickskyttegeväret (`bot::buy`). Barbarerna och
  Kemisterna säljer varken det, rälsgeväret eller jaktgeväret, och `bot::instead` har inget i
  dess ställe, så boten går in med pistolen: 3 av 40 rundor i mitt prov, för båda.
- Anteckningen säger att ingen bot köper rälsgeväret, men en cyborgbot köper det i
  prickskyttegevärets ställe (3 av 40).
- Ingen bot köper napalm, så Kemisternas gåva syns inte hos bottarna, och ingen köper yxan eller
  staven. Med bottar spelas fraktionerna mer lika än med människor.
- Rättning: låt `instead` för prickskyttegeväret falla tillbaka på karbinen, rätta anteckningen,
  och låt kemistbottar köpa napalm ibland.
- Tester: `review_0102_a_rich_skilled_bot_buys_a_long_weapon_whatever_its_faction`, ignorerat;
  `review_0102_a_skilled_cyborg_bot_buys_the_rail_gun_in_the_sniper_s_place`, grönt (det visar vad
  koden gör).

**6 (liten). Bottar tar upp staven och yxan.**

- En bot tar inte upp granatkastaren (granskning 0086, fynd 3), men `State::drop_for` släpper
  igenom staven, vars skott smäller som granatkastarens, och yxan.
- En bot med yxa svingar den aldrig: den tar det bästa den har skott till (`bot::best`), och yxan
  har inga. Den skjuter med pistolen, och utan pistol hugger den med kniven (mitt prov: fem
  knivhugg, inget med yxan). Så länge den har yxan köper den inget gevär (läst).
- Rättning: som granatkastaren i `drop_for` för staven och yxan, eller låt `best` räkna yxan.
- Tester: `review_0102_a_bot_takes_up_neither_a_staff_nor_an_axe` och
  `review_0102_a_bot_with_an_axe_swings_it`, ignorerade.

**7 (liten). Magikernas bottar hör vad som är i handen, inte skottet.**

- `bot::known` frågar om vapnet i fiendens hand när boten tänker är ljuddämpat, inte om skottet
  var det. En infiltratör som skjuter karbinen och tar pistolen i handen hörs inte; en som skjuter
  ljuddämpat och tar karbinen hörs.
- Rättning: minns på figuren om dess senaste skott var tyst.
- Test: `review_0102_a_mage_bot_hears_the_shot_and_not_the_hand`, ignorerat.

**8 (liten). Småsaker.**

- Yxan räknas inte som ett blad när den hugger i det som går sönder (`shot::wall_harm`): 55 mot
  knivens 120. Test: `review_0102_the_axe_splits_wood_at_least_as_the_knife_does`, ignorerat.
- Butiken säger att yxan tar 55, fast varje köpare är en barbar och tar 82.
- Den ljuddämpade pistolens mynningsflamma ritas, på spelarens egen och på andras. "Skottet syns
  inte" stämmer för spårljuset.
- Tolv fall fick nya rumssvar men behöll sina bilder. De klarar sig under 0,1 %, `skanning` på
  0,090. `granska` visar den vanliga pistolen i ruta 2 där sidan nu ritar den ljuddämpade, och
  `skanning` fienderna där de stod förut. Nästa lilla ändring kan tippa dem; rita om dem nu.
- Sidans långa prov (`tests::Table`, `Net`, granskning 0075 och 0083) körs nu utan fraktioner; de
  prövade förut fraktionernas kläder och gåvor i förbifarten. Mitt prov med stav och rälsgevär
  genom 1 500 frames täcker en del av det.
- Läst: staven och rälsgeväret laddas med gevärets magasinsljud (`sound::reload_plan`), och
  stavens skada räknas som granatskada i summeringen, som granatkastarens. Kommentaren "Units as
  metres." står nu över `QUIET_GAIN` i stället för `m`, och händelsen i `kopbild` säger ännu
  "automatkarbinens rad".

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte; de nya ljuden har jag läst i
`make_sounds.py` men inte hört. Gårdsregeln med rälsgeväret läste jag bara. Rummets kostnad mätte
jag med `vy-room`s egna rum, där stavar och rälsgevär finns bara om en bot köper ett. `cargo test
--workspace` i roten och prestandagrinden körde jag inte, av `vy-room` bara Arenas tester.
`tools/arena_cases.py` körde jag inte, eftersom det skriver om `cases.toml`; bilder ritade jag
bara i en kopia under `/tmp`.

## Rekommendation

Rätta fynd 2 och 3, bestäm dig om fynd 1, ta bort `#[ignore]` från deras tester och slå sedan
ihop. Fynd 4–8 kan tas i nästa vända; 5 och 6 är det du ser när du spelar med bottar.

## Efter granskningen

Rättat av byggagenten; alla åtta ignorerade tester är gröna utan `#[ignore]`. Fynd 1 var ägarens
beslut, och byggagenten tog det på hans uppdrag: båda vapnen ska löna sig.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 | Yxan tar 70, 105 i en barbars hand: ett hugg slår ut den som har full hälsa, med eller utan väst. Stavens smäll räknas en halv meter närmare än där den small (`nade::BOLT_NEAR`), så ett skott som träffar tar 54 av 55 och två slår ut på 451 ms (pistolen 453); med väst tre. Testet skriver ut alla siffror. |
| 2 | Sidan minns tiden för ett skott bara när det inte är ljuddämpat, så magikerna får inget märke över den som skjuter med den ljuddämpade pistolen. |
| 3 | Att bygga de tre andra efter de gamla vapnen prövades: då var yxan, staven och rälsgeväret inte klara i sina egna fall, ens med tio frames till. Ordningen är kvar, och `marken` och `fjarilskniv` går tio frames längre, som granskaren såg att de behöver. Båda är omritade och visar vad de säger: fyra vapen på marken, och fjärilskniven med de blå skaften. |
| 4 | Rummet har tjugo platser för det som flyger i stället för tolv, och ett skott från staven lever 1,2 s i stället för 2,5: en stav har högst tre i luften, fem magiker femton. I testet tas högst 11 av 20, granaten kastas och eldklotet flyger. |
| 5 | En bot som vill ha prickskyttegevär tar ett gevär där fraktionen inte säljer något som siktar; anteckningen säger att cyborgbottar köper rälsgeväret; kemistbottar köper napalm varannan runda. |
| 6 | Bottar tar inte upp staven eller yxan. En bot som har yxan räknar den som sitt bästa vapen och svingar den, och byter den mot ett gevär när den köper. Testets köp görs vid starten i köptiden, där en bot får köpa. |
| 7 | Figuren minns om dess senaste skott var tyst (`Figure::quiet`), och magikernas bottar frågar det. |
| 8 | Yxan hugger sönder trä som kniven; butiken säger 105; den ljuddämpade pistolen har ingen mynningsflamma; staven laddas med en egen kammare och rälsgeväret som prickskyttegeväret; kommentaren står över `m` igen och `kopbild` säger prickskyttegevärets rad. Fallen med nya rumssvar och gamla bilder är omritade, utom de tre som avviker lika mycket på basen (`staden`, `stadentornet`, `stadencyklar`). |
