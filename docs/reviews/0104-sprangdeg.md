# Grenen c4 – Arena 27: sprängdeg, och barrikader som håller

Granskad: `flaggan..c4` (`45dca80`), en commit. Jag skrev inte koden och har inte ändrat i den.
Mina tester ligger i `modules/arena/rules/src/review_0104.rs` (tretton) och
`modules/arena/src/review_0104.rs` (fem); en rad i varje `lib.rs` tar in dem. Elva är gröna och
sju ignorerade: de visar fynd 1–7.

**Dom.** Slå ihop efter fynd 1, 2, 3 och 4. Det ägaren bad om håller: en barrikad tar nu 13–130
skott eller hugg och tre granater, sprängdegen tar bort precis det som går sönder inom fyra meter
och inget annat, motorn utan tick ger samma rum med sprängdeg i spel, och sidan läser, visar och
låter den som rummet har den. Men:

- **Bör:** i Zoner står anfallande bottar utan sprängdeg vid försvararnas barrikader i upp till en
  och en halv minut, runda efter runda; förut sköt de ner dem (fynd 1).
- **Bör:** bottarnas egen sprängdeg slår ut deras eget lag: i Zoner 19 av de egna mot 1
  motståndare på 23 satta (fynd 2).
- **Bör:** den som tar över en bot får inte dess sprängdeg, men behåller sin egen från innan den
  slogs ut (fynd 3).
- **Bör:** en napalm bränner bort en barrikad på 5,5 s, tvärtemot anteckningen (fynd 4).
- **Liten:** smällen slår ut inom 1,5 m, inte 2 (5); höger musknapp med sprängdeg blir ett
  knivhugg på sidan (6); listan säger "Spränggranat" (7); kvarglömt (9). **Ditt beslut:**
  bottarna köper sprängdeg där inget finns att spränga (8).

**Vad ändrades.** Barrikader tar en tiondel av skott och hugg (`BARRICADE_SHOT`) och en fjärdedel av
en granats smäll (`BARRICADE_BURST`); dörrar och gipsväggar som förut. Sprängdeg (`gear::C4`, 1 500,
en åt gången, handen 8, tangent 9) läggs en halv meter framför fötterna eller vid dem, smäller efter
4 s, tar bort allt som går sönder inom 4 m och skadar inom 5 m (högst 250). Bottar sätter den vid
det andra lagets barrikad och köper den ibland. Trådens version 25, sidans ruta, ikon, paket i hand
och lagt med blinkande lampa, pip och smäll, raden i butiken. Två nya fall, sex omritade bilder.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: `arena.wasm` är 7 072 443 byte, under taket
7 400 000; regelmodulen 889 677. SPEC-12.2.4: dyraste bilden är som förut 98 %
(`stadentornettrangsel` frame 132); de två nya kostar 72 %.

**Risk.** Inget kraschar och motorn utan tick håller. Det som märks är bottarna i Zoner: står still
vid en barrikad (1), och spränger sig själva och sitt lag när de har sprängdeg (2). En människa som
försvarar med barrikader mot bottar vinner därför lättare än förut. Fynd 3 och 4 är små att rätta.

**Bevis.**

- **Tester:** reglerna har 391 gröna och 7 ignorerade med mina, 383 och 2 utan. Sidan har 341 och
  3, utan mina 338 och 1. Mina sju ignorerade faller med `--ignored`. fmt är rent, clippy med
  testerna och för wasm32 är rent.
- **`vy-room`:** 17 av 17 Arena-tester gröna, också `the_workflows_expect_the_wire_s_version` (CI
  säger 25). De fem rummen som hämtas ikapp kostar 279,3 miljoner bränsle (281,9 i förra
  granskningen, taket 309,3); dyraste anropet 66,2 miljoner av 80. Rummen där bygger inga
  barrikader, så sprängdegen kostar där bara bottarnas köp.
- **Konformans:** `tools/arena_cases.py` skriver samma `cases.toml`. Alla 81 Arena-fall är ok;
  `staden` 0,042 %, `stadentornet` 0,020 och `stadencyklar` 0,042 som på basen, resten 0,000. Jag har
  sett `sprangdeg`, `sprangdeglagd` och `kop`: paketet i handen med lampa och sladdar, rutan "9" med
  ikonen, panelen "Sprängdeg", paketet på kajen framför barrikaden, raden i Utrustning.
- **Motorn utan tick** (grönt): arton rum, Utslagning, Zoner och Flaggan, fyra minuter vardera,
  barrikaderna byggda och halva bottarna med sprängdeg, människor som köper, tar och lägger: 515
  smällde, 128 två i samma ögonblick, 457 efter att den som lade den slogs ut, 308 efter att den
  lämnat rummet, 112 sedan rundan slutat, 277 satta att smälla när rundan slutar och 52 när nästa
  börjar. `advance` och `advance_by_ticks` ger samma rum fält för fält.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import. Tråden säger bara spelarens egen
sprängdeg; lagd sprängdeg syns för alla, som en granat som ligger. Grenen rör varken `SPEC.md`,
`docs/SPEC-fryst.txt`, `docs/ABI-*`, Hopp eller 3D-facit.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Motorn utan tick | Håller; se Bevis (grönt). |
| De fyra spelen | Köps för 1 500 i Utslagning, Zoner och Flaggan, en åt gången, inte i Sist kvar; tas i handen i köptiden men läggs först när rundan spelas. Den som står behåller den till nästa runda; den som slås ut tappar ingen (som granater) och har ingen nästa runda, i Flaggan inte heller när den kommer tillbaka med sitt kit (grönt). Övertagning: fynd 3. Gården har inget som går sönder: fynd 8. |
| Smällen: vad den tar bort | 432 smällar runt allt som går sönder på Kanalen och Varvet: det inom 4 m är borta, genom allt (94 gånger med något emellan), och det längre bort är inte ens nött, där en granat nöter ut till 7 m (grönt). |
| Smällen: skada | Utan och med väst: 161/104 rakt ovanför, 129/83 på 1 m, 76/49 på 2 m, 33/21 på 3 m, 7/4 på 4 m, inget på 5. Den som lade den tar som en motståndare, laget 85 % (som granater). Inget genom väggar, och inget bakom barrikaden den spränger (grönt). Två meter: fynd 5. |
| Barrikaderna | Drag för att ta en (förut): kniv 22 (3), tungt hugg 14 (2), yxa 13 (2), pistol 87 (9), tung pistol 52 av 42 skott den har (5), k-pist 130 (10), hagelgevär 15 (2), karbin och automatkarbin 87 (8), lätt kulspruta 87 av ett magasin på 100 (9), prickskytt 24 (3), revolver och jaktgevär 33 (4, 3), ljuddämpad pistol 130 av 96 (10), rälsgevär 29 av 20 (3); granat och granatkastare 3 (1). Inget vapen är verkningslöst; avrundningen nedåt gör k-pist, ljuddämpad pistol och hagel 17–29 % svagare än en tiondel. Dörr och gipsvägg tar som förut (grönt). Napalm: fynd 4. |
| Bottarna | Utslagning på Kanalen, allt byggt, ingen sprängdeg: 24–25 rundor på 20 min, ingen på tid, ingen står 10 s vid en barrikad; de går runt. Zoner: fynd 1. Egen sprängdeg: fynd 2. Köp: fynd 8. |
| Tråden version 25 | Sidan läser den egna sprängdegen och den lagda (grönt); ett svar av version 24 ger "en annan version" (`review_0103_the_page_reads_the_flag_of_version_24`, nu med `VERSION - 1`, grönt). |
| Sidan | 9 tar sprängdegen i ett nytt spel och listan heter "Sprängdeg"; tangenter sparade före Arena 27 får 9 om den är ledig och annars ingen (grönt). Rutan med "9" och ikon syns när den köpts, 9 tar den, panelen säger "Sprängdeg", avtryckaren lägger den i rummet, sidan låter "lagd" och tar vapnet igen, rutan försvinner (grönt). Pipet: åtta på fyra sekunder, varje en gång hur bilderna än faller, från där den ligger, sedan smällen (grönt). Höger knapp: fynd 6. Listan: fynd 7. En annan figur: fynd 9. |
| Kostnaden | Se Bevis: bränslet i `vy-room` 1 % lägre än förra granskningen, de nya fallen 72 % av ramen. |

## Fynd

**1 (bör). I Zoner står bottar utan sprängdeg vid försvararnas barrikader.**

- Varvet, försvararnas barrikader byggda, ingen sprängdeg, tre rum om 20 min: 13, 23 och 12 gånger
  stod en anfallande bot 10 s eller mer vid en barrikad, längst 90–101 s. Anfallarna vann 13 av 42
  rundor, 12 gick på tid. Samma rum på `flaggan`, där de sköt ner barrikaden: längst 0,3–0,8 s,
  anfallarna vann 25 av 48, 4 på tid.
- Varför: `bot::think` sätter `stuck` så att botten väljer en annan punkt (`goal`). Men i Zoner går
  den till sin plats vid zonen (`zone_post`), inte till punkten, så vägen går genom barrikaden igen.
  I Flaggan gäller samma för flaggan, men Gården har inga barrikader.
- Rättning: en bot som står vid en barrikad utan sprängdeg tar den andra zonen eller en annan plats
  en stund, eller nöter den med sitt vapen som förut när inget annat går (en karbin tar den på tre
  magasin).
- Test: `review_0104_a_bot_without_explosive_gets_past_a_barricade`, ignorerat.

**2 (bör). Bottarnas egen sprängdeg slår ut deras lag.**

- Alla bottar med sprängdeg och allt byggt, 20 min: i Zoner satte de 23, sprängde 6 barrikader och
  slog ut 16 lagkamrater, 3 sig själva och 1 motståndare; i Utslagning 8 satta, 7 sprängda, 1 bot
  slog ut sig själv.
- Varför: botten som lagt sin går vidare mot samma mål, alltså genom barrikaden den står vid, och
  lagkamraterna samlas bakom den. Ingen kontroll motsvarar den `no_mate_near` som fanns när den sköt.
- Rättning: efter att ha lagt den går botten bort från den i fyra sekunder, bortom 5 m; bottar
  håller sig utanför 5 m från lagd sprängdeg; ingen läggs med en lagkamrat inom 5 m.
- Test: `review_0104_bots_put_out_none_of_their_own_with_explosive`, ignorerat.

**3 (bör). Den som tar över en bot får inte dess sprängdeg.**

- `take_over` flyttar vapen, granater och hand men inte `c4`. Höll botten sprängdegen står spelaren
  med handen 8 och ingen sprängdeg, och avtryckaren gör inget. Slogs spelaren ut med egen sprängdeg
  har den den kvar i botten.
- Rättning: `f.c4 = b.c4` och `g.c4 = 0`, som för granaterna.
- Test: `review_0104_one_who_takes_over_a_bot_takes_its_explosive`, ignorerat.

**4 (bör). En napalm räcker för en barrikad.**

- Anteckningen: "Napalm bränner som förut, men en eld räcker inte". Branden nöter fortfarande 12 var
  250:e ms (`burn_walls` är oförändrad), 336 på sju sekunder mot barrikadens 260: en napalm en meter
  framför tar den på 5,55 s. Napalm kostar 800, kemisterna får två för 400; sprängdegen 1 500.
- Jämför: lätt kulspruta 7 s på ett magasin, yxan 8 s, kniven 10 s. Om det håller är ditt beslut;
  napalmen motsäger anteckningen.
- Rättning: låt branden ta en del av en barrikad (som `BARRICADE_BURST`), eller skriv om anteckningen.
- Test: `review_0104_one_napalm_fire_does_not_break_a_barricade`, ignorerat.

**5 (liten). Smällen slår ut inom 1,5 m, inte 2, och skyddas av barrikaden.**

- Anteckningen och EXEMPEL.md: "den som står inom två meter slås ut". Den slår ut inom 1,5 m utan
  väst och 0,4 m med; på 2 m tar den 76 och 49.
- Den som står bakom barrikaden som sprängs tar inget: skadan räknas före barrikaden tas bort. En
  meter bakom: 0, utan barrikaden 100. Kanske meningen; då bör texten säga det.
- Rättning: skriv "inom en och en halv meter, utan väst", eller höj `C4_MOST`. Ditt beslut om
  barrikaden ska skydda.
- Test: `review_0104_the_blast_puts_out_within_two_metres`, ignorerat.

**6 (liten). Höger musknapp med sprängdeg i handen är ett knivhugg.**

- `Page::act` tar höger knapp som tungt hugg när `weapon()` är kniven, och handen 8 räknas som kniv.
  Sidan svingar som med kniven och håller kvar paketet i handen tills svaret kommer; rummet lägger
  sprängdegen.
- Rättning: höger knapp gör inget med handen 8 (eller lägger den som vänster).
- Test: `review_0104_the_right_button_with_explosive_is_no_knife_blow` (sidan), ignorerat.

**7 (liten). Listan säger "Spränggranat".**

- Den som slås ut av sprängdeg står i listan som utslagen med spränggranat (`AS_WEAPON`), som av en
  mina.
- Rättning: ett eget vapennummer för sprängdeg i `hap::OUT`; tråden är redan version 25.
- Test: `review_0104_one_put_out_by_explosive_is_not_said_to_be_by_a_grenade` (sidan), ignorerat.

**8 (ditt beslut). Bottarna köper sprängdeg där inget finns att spränga.**

- Bottar bygger aldrig. I rum av bottar hade de sprängdeg i 14 % av rundorna i Utslagning, 9 % i
  Zoner och 21 % i Flaggan, och lade ingen. Gården har inget som går sönder, men butiken säljer den.
- Förslag: köp bara när det andra laget har byggt; sälj den inte i Flaggan.
- Test: `review_0104_how_bots_buy_explosive` och `review_0104_garden_has_nothing_to_break`, gröna.

**9 (liten). Kvarglömt.**

- En annan figur som håller sprängdeg ritas med kniven (anteckningen säger det), som en som håller
  en granat.
- Kommentaren "Whether `hand` is a bike's" i `weapons.rs` står nu över `C4_HAND`, och `rides` har
  ingen.
- Anteckningen säger att raden står "under Granater"; den står under Utrustning, som EXEMPEL.md
  säger. Den säger 872 kB för regelmodulen; jag fick 889 677 byte.

## Det jag inte prövade

Fönstret och GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden (sidan använder
befintliga: tick, lagd, smäll). Bränslet för ett rum där sprängdeg smäller mätte jag inte i
`vy-room`, vars rum inte bygger barrikader. Människor som bygger mot bottar prövade jag bara som
barrikader byggda när rundan börjar. Att en sprängd barrikad kan byggas igen under de första 20 s
läste jag men prövade inte. `cargo test --workspace` i roten och prestandagrinden körde jag inte.
Jag ritade inga bilder; de i trädet stämmer.

## Rekommendation

Rätta fynd 1, 2, 3 och 4, ta bort `#[ignore]` från deras tester och slå sedan ihop. Fynd 5–9 kan tas
i nästa vända.

## Efter granskningen

Byggaren rättade fynd 1–7 och 9 och beslutade om fynd 8. Testerna ovan är inte längre ignorerade
och är gröna.

- **1.** Utan sprängdeg går en bot någon annanstans i Utslagning. I Zoner tar en anfallare den
  andra zonen en gång per runda, och skjuter annars ner barrikaden; i Flaggan skjuter den.
  Byggarens beslut: barrikaderna ska hålla, som ägaren bad om, så en ensam bot som skjuter tar
  omkring 20 s. Testet håller nu att ingen står en halv minut och att anfallarna vinner rundor;
  längst var 21 s i de tre rummen.
- **2.** Varje bot springer bort från lagd sprängdeg inom fem och en halv meter, vems den än är,
  tills den är utom räckhåll. Med sprängdeg hos alla och allt byggt slog bottarna inte ut någon av
  sina egna på 20 minuter.
- **3.** Den som tar över en bot får dess sprängdeg, och botten har ingen kvar.
- **4.** En eld tar en fjärdedel av det den tog av en barrikad; en napalm räcker inte.
- **5.** Smällen tar bort det den spränger först och skadar sedan, så den som står bakom en
  barrikad som sprängs skadas som om ingen stod där. Högst 330 i stället för 250: den som står
  inom två meter utan väst och inom en meter med väst slås ut.
- **6.** Höger musknapp gör inget med sprängdeg i handen.
- **7.** Listan säger "Sprängdeg", "Mina" och "Eld" (`weapons::BLAST`, `MINED`, `BURNT`).
- **8.** Byggarens beslut: butiken säljer sprängdeg bara på banor där något går sönder, alltså inte
  på Gården. Bottarna köper den bara när det andra laget har en människa, eftersom bara människor
  bygger.
- **9.** En annan figur som håller sprängdeg ritas med paketet. Kommentaren till `rides` står över
  den, och anteckningen säger Utrustning och 893 kB.

Regler 396 gröna, sidan 343, `vy-room` 17, clippy och rustfmt rena, konformansens 81 fall ok.
`arena.wasm` är 7 072 680 byte.
