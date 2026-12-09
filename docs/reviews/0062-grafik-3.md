# PR #62 – Grafik 3: gubbarna

Granskad: `ab51799..b819bbc` på grenen `grafik3`, ett commit. Jag skrev inte koden och har inte ändrat
i den. Mina tester ligger sist i `modules/arena/src/tests.rs` och ändrar inte sidan.

**Kort.** Grenen gör det noteringen säger. Gubbarna har fått ansikten, kläder och utrustning, och
lagen går tydligt att skilja åt: marinblått och svart mot rostrött och ljusbrunt. Inget fryst är rört,
alla grindar i `modules/arena` är gröna och alla 36 fall för Arena går igenom. Varje bild i spel
kostar 3,6 procentenheter mer bränsle, men ingen bild går över budgeten. Jag hittade tre små fel i
utseendet, och alla syns bara på nära håll (fynd 1–3).

**Vad ändrades.** Bara `models::figure_part` (och ett nytt namn, `slab_at`), 31 av Arenas 36
guldbilder, noteringen och valet `helmets` i reglernas exempel `moment`:

- Kropparna är rundare, med 14–16 hörn runt i stället för 8–12. Ansiktet har ögonvitor, iris,
  ögonlock, bryn, näsa, läppar och öron.
- Det blå laget: marinblå uniform, svart väst med fickor, radio och märke, svarta handskar och
  kängor, kort hår och en svart hjälm.
- Det röda laget: roströd jacka med uppkavlade ärmar, ljusbruna byxor, bröstsele med fickor och
  packning, röd halsduk, armband och mössa, bruna handskar och kängor, och en ljusbrun hjälm.
- Färgerna är mörkare på det som vetter nedåt och i veck (`shade`).

**Spec-id som berörs.** Inga ändras. `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*.md`, `crates/`
(också `vy-abi`), `tools/`, `docs/3d-lager/facit`, `modules/hopp` och `conformance/cases.toml` är
orörda. Mätt mot:

- SPEC-5.3.3 och SPEC-12.2.4: bränslet och ritningen i varje bild;
- SPEC-9.3.4: 8 bränsle per triangel i varje `dl_mesh`;
- SPEC-D.4.3, D.4.4 och D.5.1: gränserna för modellerna;
- SPEC-D.7.2: av två ytor på samma djup vinner den som ritades först.

**Risk.** Liten. Fynden syns bara på några meters håll eller närmare. Budgeten håller med god
marginal (se tabellen).

**Bevis.**

- I `modules/arena` ger fmt och clippy (nativt med `--all-targets` och för wasm32) inga anmärkningar.
  Sidans tester: 114 gröna och 3 ignorerade (mina, röda), både med `--release` och i grindens bygge.
  Reglernas tester: 144 gröna.
- Alla 36 fall för Arena går igenom (0,000 %), och `check-abi` säger OK. Modulen är 465 837 byte
  (förut 453 648, +2,7 %).
- 31 guldbilder har ändrats: alla där en figur eller spelarens armar syns. Fallen med menyerna,
  "nekad" och tangenterna har inga figurer.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Inget fryst rört | Ja. Diffen är `models.rs`, `moment.rs`, noteringen och 31 bilder. |
| Bränslet | Varje bild i spel kostar 285 000–297 000 bränsle mer, 3,6 procentenheter. Det gäller alla 32 fall som når spelet. Den dyraste bilden i fallen är `-mvp` på 74 % (förut 70 %). Kostnaden kommer av klientens 8 bränsle per triangel: en figur med hjälm ritar 8 816 trianglar (blå) eller 9 036 (röd), mot 4 768 förut. Tio figurer kostar högst 9 % av budgeten. Bilderna där modellerna byggs kostar som förut: den dyraste är 2,05 miljoner både före och efter. |
| Ritningen | I fallen högst 76 % (`-rokfyra`, förut 75 %). En figur kostar 40–75 % mer att rita: på 1,2 m 1,89 fönster av budgetens 64 (förut 1,33), och på 30 m 0,054 (förut 0,031). Siffrorna kommer från sidans kopia av klientens regel och räknar inte skuggkartan. Jag gjorde egna fall vid startplatsen, med tre lagkamrater omkring 6 m bort och butiken uppe. Där kostar ritningen 33–45 %, en procentenhet mer än förut, också i 2048 × 512 och i 960 × 270 med två pixlar per pixel. |
| Modellernas storlek | De laddas upp en gång: 171 KB för det blå laget och 175 KB för det röda (förut 87 KB per lag). Den största delen är det röda lagets bål med 981 hörn, 1 672 trianglar och 45 KB, långt under gränsen på 65 536 hörn. Minnet är 22–25 sidor i alla fall, som förut. |
| Ser figurerna rätt ut | Ja, på det stora hela. Lagen syns tydligt isär, ansiktena går att läsa och det finns inga glapp mellan delarna. Felen är fynd 1–3. Jag ritade egna fall på 1–6 m håll, framifrån, från sidan, bakifrån och uppifrån, med och utan hjälm, både före och efter grenen. |
| Händerna i bild | Det blå laget har svarta handskar och ett svart armbågsskydd, och det ser bra ut. Handsken är dock nästan lika svart som pistolen. Det röda lagets armar finns inte i något fall (se "Vad jag inte kunde pröva"). |
| Koden | Inga vägar till panik: en del utanför 0–9 blir en känga, och alla lag utom 0 blir röda. `shade` håller färgerna inom 0–255. Resultatet är detsamma varje gång (libm, inga hashtabeller). |
| Noteringen | Den stämmer, utom att ritningen kostade 75 % förut, inte 76 %. `helmets` fungerar, men inget fall använder det. |

## Fynd

**1 (kan). Det röda lagets remmar sticker ut.**

- De två remmarna som ska korsas på ryggen ned till packningen är vridna kring x i stället för z. De
  lutar alltså framåt och bakåt i stället för att korsas.
- Den ena sticker upp bakom axeln som en bräda, 2 cm bakom packningen och ovanför dess överkant. Den
  andra sticker ut under packningen.
- Remmarna över axlarna är korta lappar som slutar i luften både fram och bak. De når varken
  bröstselen eller packningen.
- Felet syns på varje röd figur bakifrån och från sidan.

Rättning: lägg remmarna platt mot ryggen, eller vrid dem kring z. Rött test:
`review_0062_the_straps_on_the_back_lie_on_it`: 24 hörn står bakom packningen, upp till 2,3 cm.
Med platta remmar blir testet grönt (provat).

**2 (kan). Klacken och kängan har sina sidor i samma plan.**

- Klacken är 0,1 m bred, precis som kängan. Deras sidor ligger därför i samma plan vid hälen, men i
  två olika färger.
- Klienten kan inte avgöra vilken yta som ligger framför (SPEC-D.7.2). På kängans sida syns mörka
  prickar i sulans färg, och de flyttar sig när figuren rör sig. Det syns tydligast på det röda
  lagets bruna kängor.

Rättning: gör klacken lika bred som sulan (0,104 m). Rött test:
`review_0062_no_two_sides_of_a_part_lie_in_one_plane`. Det slår bara ut på kängan, för båda lagen;
ingen annan del har något sådant. Med 0,104 blir testet grönt (provat).

**3 (kan). Hjälmen ligger över ögonen, och hakremmen hänger fritt.**

- De nya ögonen sitter högre än de gamla: vitorna når 0,1515 m över halsen. Hjälmens kant ligger
  kvar på 0,148. Med hjälm syns därför bara en smal rand av ögonen under kanten, och inga bryn.
- Remmarna hänger upp till 3 cm utanför käken och når ned under hakan, som förut. Den nya biten under hakan
  når inte remmarna, och framifrån ser den ut som ett mörkt skägg. Det syns också på 4 m håll.
- Bottarna köper väst och hjälm så snart pengarna räcker, så under en match bär många figurer
  hjälm. Ändå visar ingen guldbild en hjälm på nära håll.

Rättning: höj hjälmens kant 6 mm, och låt remmarna gå till biten under hakan eller ta bort den.
Lägg också till ett fall med `helmets`. Rött test: `review_0062_the_helmet_leaves_the_eyes_free`.
Med kanten 6 mm högre blir testet grönt (provat).

**Smått.**

- Läpparnas framsida ligger mitt i huvudets yta, så huden skär en skåra i överläppen. Det syns på
  en meters håll.
- Håret och mössan skuggas inte som resten av figuren (`shade` hoppar över dem). Mössan blir därför
  upp till en fjärdedel ljusare än den skulle ha varit med skuggning.
- Snörena på vristen svävar 2–4 mm över kängan, och det första ligger inne i skaftet. Det syns inte
  i spel.
- `slab_at` är ett tredje namn för `bevelled`, efter `block`. Det går emot princip 1: ett sätt
  att göra varje sak.
- Händerna står för en fjärdedel av en figurs trianglar (två gånger 1 004). En enklare hand för
  figurer på håll skulle spara drygt en procentenhet bränsle i varje bild. Det är inte nytt i
  grenen.

## Vad jag inte kunde pröva

- **Det röda lagets armar i bild.** Spelaren i `moment` är alltid i det blå laget, och i "sist kvar"
  bär spelaren blått. Jag har bara läst modellen: bar underarm, upprullad ärm, bruna handskar och
  inget glapp mot handen.
- **Ett riktigt fönster och GL-vägen, och figurer i rörelse.** Prickarna i fynd 2 har jag bara sett
  i stillbilder.
- **Många figurer tätt inpå i de dyraste fönstren.** Granskning 0053 mätte upp till 98,5 % med nio
  figurer 1,2 m från ögat och butiken uppe, i de värsta fönstren. Sedan dess har butiken blivit
  billigare. Varje sådan figur kostar nu ungefär 0,9 procentenheter mer, men jag har inte mätt om
  det nu går över budgeten.
- **Grindarna i roten** och `bench`, utom kompileringen. Den tar 590–690 ms både före och efter
  grenen, och låg redan över gränsen på 60 ms.

## Mina tester

| Test | |
| --- | --- |
| `review_0062_the_straps_on_the_back_lie_on_it` | röd, ignorerad, fynd 1 |
| `review_0062_no_two_sides_of_a_part_lie_in_one_plane` | röd, ignorerad, fynd 2 |
| `review_0062_the_helmet_leaves_the_eyes_free` | röd, ignorerad, fynd 3 |

**Rekommendation.** Merge. Fynden syns bara på nära håll och kräver några rader var. Jag har provat
rättningar som gör alla tre testerna gröna. Ta gärna fynd 3 först, tillsammans med ett fall med
`helmets`: många figurer bär hjälm under en match, och ägaren har inte sett den på nära håll. Fynd 1
och 2 kan vänta till nästa steg.
