# PR #59 – Grafik 1: världen och ljuset

Granskad: `f910b36..b199e44` på grenen `grafik`, ett commit. Jag skrev inte koden och har inte ändrat
i den. Mina tester ligger sist i `modules/arena/src/tests.rs` och ändrar inte sidan.

**Kort.** Grenen gör det noteringen säger, och allt är sidans eget: inget fryst är rört. Himlen,
dimman, ljuset och de nya bilderna ser bra ut i alla teman jag tittade på. Bilden kostar högst två
procentenheter mer att rita, och inget fönster jag prövade går över. Men den nya skuggan vid foten
av väggar och lådor är fel i hörnen. I inre hörn ligger två remsor på varandra (fynd 1). I yttre
hörn, vid tunna väggars ändar och där två lådor står i rad finns en kil av oskuggat golv med hård
kant (fynd 2). Rättningen är några tiotal rader på ett ställe, och jag har provat den.

**Vad ändrades.** Bara sidan Arena och dess bilder:

- Varje bana har en egen himmel som lyser mot banans sol, och himlen har en ny bild med moln.
- Dimman är full först vid 200–260 meter (förut 95–150), så att himlen syns. Den grå dagen behåller
  sitt dis.
- En mörk remsa på marken längs foten av allt som står där ("skugga vid foten").
- Alla 21 bilder är ritade om i 512 × 512 (förut 256) och får relief av skriptet.
- Ljuset är omstämt på varje bana, och Byns horisont har runda kullar och granar.
- Alla Arenas guldbilder är ritade om. Fallen och manifestet säger 512 × 512.

**Spec-id som berörs.** Inga ändras. Utanför `modules/arena` ändras bara guldbilderna, manifestet,
bildernas mått i `conformance/cases.toml` och `tools/arena_cases.py`, `docs/EXEMPEL.md` och
noteringen. Mätt mot: SPEC-5.3.3, SPEC-9.3.3 och SPEC-12.2.4 (vad en bild får kosta), SPEC-4.1.5
och SPEC-6.5.1 (paketets bilder och deras mått), SPEC-D.6.3 (en bild ska vara kvadratisk, sidan en
2-potens högst 1024; 512 går). Fynd 1 handlar om SPEC-D.7.2: av två ytor på samma djup vinner den
som ritades först.

**Risk.** Allt gäller hur sidan ser ut. Det värsta som kan hända är att två bilder i rad kostar för
mycket och klienten stoppar sidan (SPEC-5.3.3). Jag fann ingen sådan bild, men marginalen när sidan
bygger modeller under spel har krympt (fynd 3). Fynd 1 och 2 ser den som står nära en vägg.

**Bevis.** I `modules/arena`, med mina tester:

- fmt och clippy (nativt med `--all-targets`, och för wasm32) ger ingen anmärkning.
- Sidan: 91 gröna, 3 röda som är ignorerade, alla tre mina. Reglerna: 139 gröna.
- Alla 36 konformansfall för Arena går igenom (0,000 % skillnad). ABI-kontrollen säger 1.3 OK.
- `make_textures.py`, körd i en kopia, skriver alla 21 bilder byte för byte som de ligger i
  grenen.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Inget fryst rört | Ja. `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*.md`, `crates/`, `modules/hopp` och `docs/3d-lager` är orörda. |
| Vad en bild kostar att rita | Högst två procentenheter mer, och ingen bild kapas (nästa stycke). |
| Bränslet | Inom budget, men byggandet under spel är tyngre (fynd 3). |
| Fel i bilden | Remsornas hörn (fynd 1 och 2), och två bilder som inte går ihop i kanten (fynd 4). Inga remsor ligger utanför golvet. Himlen, solens sken, horisonten och zenit ser rätt ut, också i kvällen, skymningen och den grå dagen. |
| Banor som byggs, byte av bana | Rätt: varje banas himmel hör till banan och byggs med den. Hamnen är klar efter 48 bilder, och fallen tillåter 50 (förut 45). Byn tar 57 (54). |
| Skriptet för bilderna | Ger samma byte varje gång. På den här maskinen, med annat arbete igång, tog det 3 min 20 s, inte en minut. |
| Paketets storlek | Bilderna är 4,39 MB (förut 0,97 MB). Gränsen är 32 MB. Avkodade bilder tar omkring 26 MiB, och klienten tillåter 256 MiB. Sidan är 433 638 byte (+5 362). Inget i CI eller på sajten mäter storleken. |
| Dokumenten | Nästan rätt ("Smått"). |

**Att rita.** Mätt med `vy-cli conformance --stats` i egna fall, gjorda som `tools/arena_cases.py`
gör dem, en gång med grenen och en gång med `main`:

- **De 36 fallen:** från en procentenhet mindre till en mer.
- **384 utsikter** på de sex andra banorna (åtta platser, åtta riktningar, 1280 × 800): 0 till +2,
  i snitt +0,3. Dyrast är Bangården, 69 %. Sidan räknar med 76 %.
- **Byn**, de 53 utsikterna från granskning 0058 (tornets utsiktsplats i sex fönster, torget,
  rök): 0 till −4. Kullarna och granarna kostar mindre än lådorna förut.
- **Breda och höga fönster**, de dyraste utsikterna jag fann (2048 × 512, 2400 × 440, 1920 × 540,
  724 × 1448): 0 till +2. Dyrast är 83 % i 2048 × 512 och 89 % i 2400 × 440, där sidan räknar
  med 87 och 93 %.

## Fynd

**1 (bör). I inre hörn ligger två remsor på varandra.** Det går till så här:

- Varje sida av en låda eller vägg får en remsa på marken, 1,5 cm över golvet.
- Där två saker möts i ett hörn som går inåt (vägg mot vägg, banans fyra hörn, rummen i Byns hus)
  går den enas remsa rakt in i den andras. Båda ligger i samma plan men har olika skugga.
- Var de möts avgör avrundningen av djupet. Det ger en ljus strimma ut från hörnet, just där
  skuggan borde vara mörkast. Jag har sett den i bilder från banans hörn på Hamnen och i ett hus
  på Byn.
- På ett grafikkort kan två ytor i samma plan flimra när man rör sig. Det har jag inte kunnat se,
  eftersom jag bara har bilder utan fönster.
- Det finns 48–102 sådana ställen på varje bana, 9–15 m² per bana.
- Noteringen säger att hörnen är snedskurna "så att två sidors remsor möts utan att den ena ligger
  över den andra". Det gäller bara två sidor av samma låda.

Rött test: `review_0059_no_two_skirts_lie_over_each_other`.

**2 (bör). I yttre hörn och skarvar finns en kil av oskuggat golv.** Det går till så här:

- I ett yttre hörn är båda remsorna snedskurna inåt, i stället för utåt mot varandra. Från hörnet
  går därför en kil av oskuggat golv, med hård kant där skuggan är som mörkast (40 % mörkare vid
  foten).
- Vid änden av en tunn vägg blir remsan en sned triangel, mörk på ena sidan och tom på den andra.
  Det syns tydligt vid väggstumparna på Hamnens västra sida.
- Där två saker står i rad med sidorna i samma plan skärs båda remsorna som om de slutade i ett
  hörn. Då blir det ett ljust V mitt i skuggan. Det gäller till exempel en mur byggd av längder,
  biten under ett fönster mot väggen bredvid, och två lådor sida vid sida på Bangården.
- Byns hus är byggda av bitar kring fönster och dörrar, och där blir V:na flest: 1 204 punkter av
  mina prov, mot 83–157 på de andra banorna. Vid yttre hörn är det 421–887 punkter per bana.

Röda tester:

- `review_0059_the_shade_goes_round_an_outer_corner`
- `review_0059_the_shade_runs_on_where_two_solids_stand_in_a_row`

**Rättning av 1 och 2**, provad i `models::skirts` och sedan återställd. Varje ände av en remsa
skärs efter vad som står där:

- **Yttre hörn:** remsan förlängs utåt till hörnets diagonal, så att två sidor möts där.
- **Där väggen fortsätter i en annan låda:** ingen snedskärning.
- **Där något står tvärs över sidan:** skärningen går längs diagonalen, inte rakt.
- **Där sidan delas i bitar:** ingen snedskärning.

Resultatet av provet:

- Kilarna försvann på sex banor. På Byn blev 8 punkter kvar.
- V:na försvann utom 12 punkter på Hamnen och 16 på Byn.
- Ställena där två remsor ligger på varandra blev 14–54 per bana, mot 48–102. De som är kvar är
  där två saker står närmare varandra än två remsors bredd.
- I bilderna försvann den ljusa strimman i hörnet, den sneda triangeln och V:t.
- Författarens test är fortfarande grönt.

Provet kostar mer bränsle: en bild där Byns remsor byggs kostade 71 % i stället för 60 %. Därför bör
remsorna delas i fler än två modeller (`SKIRT_PARTS`), se fynd 3.

**3 (kan). Att bygga modeller under spel är tyngre än förut.** Det går till så här:

- De första sekunderna i ett rum bygger sidan de andra banornas modeller, en per bild, medan
  spelaren redan spelar.
- I ett långt fall på Hamnen med fyra rökmoln kostade den dyraste bilden 87 % av bränslet (förut
  83 %).
- Byns två horisontdelar och två remsdelar kommer direkt efter varandra. Det blev fyra bilder i rad
  på 61–72 % (förut högst två i rad).
- Var och en kostar mindre än den dyraste modellen förut, en av delarna av Byns hus och murar
  (omkring 60 %).
- Inget gick över budgeten. Men en tyngre bild, som Kvarteret med 45 %, plus en remsdel på
  omkring 48 % kommer nära gränsen. Två sådana bilder i rad över gränsen stoppar sidan.
- Noteringens "I spel är det som förut" stämmer för bilder utan bygge, inte för de första
  sekunderna i ett rum.

Rättning: fler delar, eller bygg inte efter klientens varning (`View::spare`).

**4 (kan). Två bilder går inte ihop i kanten.** `metal.png` har en skarv lodrätt, och
`container.png` har skarvar åt båda hållen:

- I `metal.png` är skillnaden över skarven 8,4 mot 0,8 inne i bilden.
- I `container.png` är den 6,7 mot 1,8 lodrätt och 3,0 mot 0,6 vågrätt.
- Orsaken är brus där koordinaten är skalad (`u * 0.1`, `u * 0.3`, `u * 0.5`, `v * 0.1`) på ett
  rutnät som bara går ihop över hela bilden.
- Metallen läggs var 1,2 meter och containrarna var 2,6 meter.
- Felet fanns i de gamla bilderna också. Men skriptet säger att varje bild går ihop i kanten.
- Himlen behöver inte gå ihop uppifrån och ned. Tygets linje i kanten är en söm som ritas med flit,
  var 128:e pixel.

Rättning: brus med egen period för varje led. Jag har mätt med ett skript, inte i ett test.

**Smått.**

- **Marginalen i fallen.** Hamnen är klar efter 48 bilder av 50. Nästa nya modell för varje bana
  tar en till. Grönt test: `review_0059_the_first_map_is_ready_before_the_cases_ask_for_a_room`.
- **Tabellen i `docs/EXEMPEL.md`** säger fortfarande "366 KB och 17 bilder". Det är nu 434 KB och
  21 bilder om 4,4 MB, och regelmodulen är 507 KB. Felet är äldre än grenen, men grenen gör
  bilderna fyra gånger så tunga.
- **Noteringen** säger att skriptet ritar med två processer på en minut. Det använder lika många
  processer som maskinen har kärnor.
- **Var skuggan inte finns.** Den finns inte på Byns vägar och torg, där stenläggningen är 5 cm
  hög och ligger över remsorna. Den finns inte heller på golv ovan mark, som tornet och övervåningar.
  Målade linjer blir inte mörkare vid foten. `docs/EXEMPEL.md` säger "vid foten av allt som står
  där".
- **Bildernas byte** beror på zlib och på maskinens matematikbibliotek. Här blir de desamma, men
  på ett annat system kan byten skilja fast bildpunkterna är lika.

## Vad jag inte kunde pröva

- **Fönstret och grafikkortet.** Jag har bara sett bilder utan fönster. Om fynd 1 flimrar vet du
  när du har spelat.
- **Grindarna i roten** och de andra sidornas konformansfall, och `bench`.
- **En fullständig sökning** efter den dyraste utsikten i varje fönster. Jag mätte omkring 560
  utsikter med båda versionerna.

## Mina tester

| Test | |
| --- | --- |
| `review_0059_no_two_skirts_lie_over_each_other` | röd, ignorerad, fynd 1 |
| `review_0059_the_shade_goes_round_an_outer_corner` | röd, ignorerad, fynd 2 |
| `review_0059_the_shade_runs_on_where_two_solids_stand_in_a_row` | röd, ignorerad, fynd 2 |
| `review_0059_no_skirt_lies_past_the_floor_in_the_open` | grön |
| `review_0059_the_first_map_is_ready_before_the_cases_ask_for_a_room` | grön, "Smått" |

**Rekommendation.** Merge efter fynd 1 och 2. Skuggan vid foten är grenens nya sak och syns vid
varje vägg man står nära. Rättningen ligger på ett ställe och är provad, men den måste delas i fler
modeller så att bränslet inte växer. Fynd 3, 4 och "Smått" kan vänta till Grafik 2.
