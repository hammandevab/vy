# PR #39 – Arena 18: sex agenter, skulpterade, och röken som väller upp ur marken

Granskad: `origin/main..61ee6a2` på grenen `agenter`, två commits. Jag skrev inte koden och har inte
ändrat i den. Mina tester ligger i `modules/arena/src/review_0085.rs` (en rad i `lib.rs` tar in
den). Det är tio tester: fem gröna och fem ignorerade, som visar fynd 1–4.

**Dom.** Slå ihop efter fynd 1, 2 och 3.

- **Måste före merge:** kängorna är spetsiga koner, och benen under knäskydden smalnar till en
  spets. Uttunningen i generatorn har ätit upp släta ytor (fynd 1). Det syns i varje bild med fötter.
- **Måste före merge:** röken ritas större än regelns moln. Den som står 3,7–4,2 m från mitten är
  utanför röken enligt regeln och har ingen dimma, men har ögat inne i högen och ser bara grått.
  Bottarna ser honom (fynd 2).
- **Bör före merge:** den tredje röda agenten får den förstas huvud under hjälmen, för alltid
  (fynd 3). Det är en rad att rätta.
- **Bör:** sidan räknar inte en hög vars kula är utanför fönstret, upp till 0,9 fönster (fynd 4).
  Det försvinner om fynd 2 rättas genom att högen hålls inom kulan.
- **Liten:** en figur byter kläder när någon före den går (fynd 5). `hjalmar` visar reserven
  (fynd 6). Text (fynd 7).

Resten håller. Figurfilen läses till sitt slut, och generatorn ger samma byte som den incheckade
filen. Speglingen stämmer i tredje och första person. Regeln för röken gör vad den säger. Alla 50
konformansfall är identiska med guldbilderna.

**Vad ändrades.** Två lagfigurer blir sex agenter, tre per sida. Varje kroppsdel är skulpterad som ett
avståndsfält i `res/make_figures.py` och gjord till en yta (36 former, 70 730 trianglar, 0,9 MB).
Sidan färgar den per agent och speglar vänstra lemmar. En rökgranat går av 0,3 s efter att den
blivit liggande, senast 6 s efter kastet. Molnet är en hög av fjorton tussar med tolv puffar i glas.

**Spec-id som berörs.** Inga ändras. SPEC-4.1.4: sidan är 3 981 161 byte (3,1 MB före), och gränsen är
8 MB. SPEC-9.3.3 och SPEC-D.7.1: vad klienten tar betalt för högen (fynd 4). SPEC-D.7.4: normalerna i
de speglade lemmarna.

**Risk.** Fynd 1 ser ägaren direkt. Fynd 2 drabbar den som går nära en rök: han är blind en halv
meter utanför den medan bottarna ser och skjuter honom, och en figur där är dold för spelarna men
inte för bottarna. Inget kraschar. Inget på tråden ändras (`wire::VERSION` 12, `fuse` gick redan
över).

**Bevis.**

- **Tester:** `cargo test --workspace` i `modules/arena` ger 237 gröna och 5 ignorerade (grenens 232
  och mina). `-p arena-rules` ger 195. fmt, wasm32-clippy och clippy på testerna (`-D warnings`) är rena.
- **Konformans** (grenens `arena.wasm`): 50 av 50 ok, alla 0,000 %. Den dyraste framen kostar 86 %
  (`fonsterhopp`) och den dyraste rasteriseringen 66 % (`1920x1080 roksex`), som noteringen säger.
- **Generatorn:** jag byggde om fyra former (6, 7, 31 och 33) med numpy 2.5.3 och fick samma byte
  som i filen. Tabellen över agenterna är också densamma.

**Nya beroenden.** Inga: numpy används redan av `make_music.py` och andra. **Hotbild.** Oförändrad:
ingen ny import, och filen byggs in i sidan.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Avkodaren | `figures.rs` kontrollerar ingenting själv, men filen är inbyggd. Byggarens test och mitt (`the_figures_file_reads_to_its_end`) håller den: varje index är inom sin form, varje material färgas, varje form bärs och filen tar slut där den sista formen slutar. |
| Agenter mellan klienter | I lagspel ser alla samma sak: listan och lagen kommer från rummet. Undantagen står i fynd 5. |
| Speglingen | `limb` ger x = y × z, som är figurens höger på båda sidor. Därför hamnar fickan och märket utåt på båda. Determinanten är negativ för vänster lår, smalben, känga, överarm och underarm och för höger hand, både i `rig::pose` och i förstapersonen (`rig::sided`, och handen för k = 1). Klienten vänder normalen (D.7.4) och ritar båda sidorna (D.7.1). |
| Reserven innan modellerna byggts | Rätt, med två undantag: fynd 3, som är permanent, och fynd 6, som varar de första sekunderna. |
| Röken: tak, glidning, bottar, klienter, test | Mitt test följer granaten en millisekund i taget. `fuse` blir den tid den lägger sig plus 300 ms, och molnet hamnar 1,2 m över stället. På ett tak går den av på taket. En granat som aldrig ligger still går av efter 6 s. En ny runda tömmer listan. Bottarna kastar som förut (4 m mot fienden). Sidan döljer granaten vid sitt gamla `fuse` tills nästa svar kommer. Reglernas test håller bara intervallet. |
| Kostnaden | `Shape::charge` räknar på samma modell som laddas upp, och puffarna räknas som klot med full radie. Det enda som kommer under klientens räkning är fynd 4. |
| Noteringen mot koden | Stämmer, utom i fynd 3, 5 och 7. |
| CLAUDE.md | Ingen ABI ändras och inget fryst rörs, inte heller Hopp eller 3D-facit. Grindarna är gröna. |

## Fynd

**1 (måste före merge). Uttunningen gör kängan till en kon och benet under knäskyddet till en spets.**

- `figsdf.reduce` slår ihop kanter "until `target` triangles are left". Den låser varje hörn på en
  gräns mellan två material och har ingen gräns för hur långt ytan får gå från fältet. Kommentaren
  "Limit how far a corner moves" står där utan kod.
- Kängan bärs av alla sex. Där låser snörena och hålen 24 små öar. Ytnätet har 700–900 hörn i
  varje 2 cm av skaftet mellan 3 och 17 cm, men efter uttunningen finns inga kvar. Skaftet är ett
  enda hörn i toppen, 0,18 m upp. Ändå blev kängan 1 792 trianglar, över målet 1 400.
- Smalbenet med knäskydd (agent 0, 2 och 5) har några hörn på ena sidan under skyddet. 69 % av
  ytan ligger mer än 6 mm från fältet, som mest 37 mm.
- Jag mätte fältets värde i varje triangels mitt och kantmitter, för alla former. Bröstet med
  plåtar (40 mm), höften med hölster (18 mm), kepsen (23 mm) och mössan (18 mm) har också stora fel,
  men mest vid lederna, där andra delar täcker dem.
- I `runda` och `trangsel` syns svarta spetsar vid hälarna och ben som smalnar till en spets.
- Rättning: stoppa uttunningen när den billigaste kollapsen kostar mer än ungefär (cell/2)², eller
  höj målen för kängan och smalbenen. Lägg också ett prov i generatorn som kräver att fältets värde
  i varje triangels mitt är högst några mm. Bygg sedan om filen och guldbilderna.
- Test: `review_0085_every_boot_has_its_shaft_and_every_shin_its_calf`, ignorerat.

**2 (måste före merge). Röken ritas större än regelns moln, och den som står utanför ser ingenting.**

- Regeln döljer allt inom ett klot med radien 3,5 m kring molnets mitt (`nade::hidden`), också för
  bottarna. Sidans dimma kring ögat börjar vid 1,05 av den radien (`Client::smoke_over`). Den gamla
  kulan var just det klotet i ögonhöjd.
- Högen når upp till 1,2 av storleken från mitten (`cloud_reach` blandar med åttonde roten). I
  ögonhöjd når den 3,8–4,2 m ut, runt om.
- Sidan lämnar bara bort ett moln när ögat är inom 0,9 av radien. Den som står 3,8 m från mitten
  har alltså ingen dimma och ögat inne i högen, som ritas. Tittar han bort från röken är högens
  sida 0,23 m framför ögat. I 231 av 360 prövade ställen 3,7–4,1 m från mitten är den närmare än en
  meter.
- Rättning: forma högen så att den når högst till regelns klot där man står, 0–2 m över golvet, och
  låt puffarna i glas ge formen. Det andra sättet är att flytta dimman och `smoke_in_view`:s gräns
  ut till högens egen räckvidd, men då döljer röken mer för spelarna än för bottarna.
- Tester: `review_0085_outside_the_rule_s_smoke_the_eye_is_not_inside_the_heap` (geometrin) och
  `review_0085_outside_the_rule_s_smoke_the_player_sees_out` (sidan själv: dimman är full först vid
  95 m och högens sida ligger 0,23 m bort). Båda är ignorerade.

**3 (bör före merge). Agent 5 bär agent 3:s huvud under hjälmen.**

- Den rakade röda agenten bär inget på huvudet, så filen ger honom samma form för `HEAD_BARE` som
  för `HEAD` (form 31), och `other_parts` bygger den aldrig. `Three::body` letar då upp
  `HEAD_BARE` hos sidans första agent, och den finns.
- Under en hjälm ritas därför agent 3:s nakna huvud (form 3, utan skägg och med agent 3:s hud) på
  agent 5:s kropp, så länge sidan körs. Noteringen säger motsatsen ("det är huvudet").
- Rättning: i `body`, för huvudet under hjälm, ta först agentens egen `HEAD_BARE`. Saknas den, ta
  agentens egen `HEAD` om formerna är samma (`figures::shape_of`). Först därefter den förstas.
- Test: `review_0085_a_bare_headed_agent_keeps_his_own_head_under_a_helmet`, ignorerat.

**4 (bör). Sidan räknar inte en hög vars kula ligger utanför fönstret.**

- `smoke_in_view` frågar `spans(eye, mid + 0,12 r, r)` om molnet syns, och svaret nej ger kostnaden 0.
  Det stämde för kulan. Högen når 1,2 r från samma punkt, så när kulan ligger precis utanför
  fönstret är högens bucklor inne i det. Högen ritas då, och klienten tar betalt för den.
- Med klientens egen räkning blir det upp till 0,90 fönster 4 m bort (11,5 % av rökens andel, 7,81),
  0,65 på 5 m, 0,30 på 6 m och 0,10 på 8 m. Ljusen får det som blir över, så framen kan gå över
  budgeten. Då varnar klienten, och nästa frame ritas sparsamt.
- Rättning: fråga `spans` med högens egen radie (största `|p|` efter plattningen till 0,82), eller låt
  rättningen av fynd 2 hålla högen inom kulan.
- Test: `review_0085_a_heap_the_page_counts_as_out_of_the_window_costs_nothing`, ignorerat.

**5 (liten). Vilken agent en figur är beror på vilka som står före den.**

- `three::agent` räknar de närvarande av samma sida som står före figuren i listan. Går en, eller
  byter lag, byter alla efter den kläder mitt i rundan. I testet blir den tredje röda agent 4 när den
  första går.
- I Sist kvar räknas sidan från spelarens håll, så två spelare ser samma figur som olika agenter.
  Noteringen säger "alla sidor ser samma sak".
- Förslag: bestäm agenterna en gång när köptiden börjar och behåll dem rundan ut. I Sist kvar, ta
  platsen i listan (`3 + i % 3`), så att alla ser samma.
- Grönt test som visar det: `review_0085_a_figure_changes_clothes_when_one_before_it_leaves`.

**6 (liten). `hjalmar` visar reserven, inte huvudena under hjälmen.**

- Fallet finns för att visa ansiktena under hjälmarna (granskning 0062, fynd 3) och tar 67 frames.
  Då är bara varje sidas första agent byggd, och inget `HEAD_BARE`.
- Bilden visar därför agent 0:s huvud med headset under hjälmen, med bygeln utanför skalet, och
  alla blå som agent 0.
- I spelet ser det ut så de första sekunderna av köptiden, just när man ser sina lagkamrater. I
  `trangsel`, som tar 140 frames, är de andra byggda.
- Förslag: lägg de första agenternas `HEAD_BARE` i `first_parts` (två modeller till), eller låt
  fallet gå längre.

**7 (liten, text).**

- Noteringen säger "72 000 trianglar". Det är 70 730.
- `smoke_over` räknar molnets tillväxt som förut, linjärt på 500 ms. Högen rullar ut på 700 ms.
- Kommentaren i `three.rs` ("Each cloud is one ball the size the room's rule has it") stämmer inte
  längre (fynd 2).
- `models::cloud` säger att högen håller "the ball of radius 0.86 about the middle". Rakt nedåt
  når den 0,81. Den håller klotet kring den första tussen, som ligger 0,05 upp.

## Bilderna

Figurerna är tydligt bättre än förut. De har kroppar som flyter ihop, veck, fickor på lårens utsida,
knäskydd, ryggsäck, headset, märke på armen, ansikten med ögon, bryn och läppar, och händer med
fingrar. Speglingen syns rätt i `kast` och `runda`.

Felen är spetsarna vid fötterna (fynd 1), kanten vid höften (den står i noteringen) och lite kantiga
ansikten på nära håll (`hjalmar`).

Agent 1, 2, 4 och 5 syns bara i de längre fallen, till exempel agent 1 med ryggsäck i `trangsel`.

Röken i `rok` är en slät grå kupol, mörkare nertill. Puffarna syns knappt på tolv meters håll. Den
liknar mer en sten än rök. Det är en smaksak för ägaren.

## Rekommendation

Slå ihop efter fynd 1, 2 och 3. Fynd 4 följer med fynd 2 om högen hålls inom kulan. Bygg sedan om
`figurer.vyf` och guldbilderna, och ta bort `#[ignore]` från mina fem tester.

## Efter granskningen

Byggagenten har rättat fynd 1–7 på grenen. Granskarens tio tester är gröna och inget är ignorerat.

1. Uttunningen slutar där den billigaste sammanslagningen skulle flytta ytan mer än 1,6 rutor i medel
   (`figsdf.reduce`, `TOL` i `make_figures.py`). Generatorn kräver att varje triangels mitt och
   kantmitter ligger inom 12 mm från fältet. Filen har nu 81 000 trianglar (1,05 MB) och kängorna
   har sina skaft. Testet frågar nu var ytan skär varje höjd, i stället för om det finns hörn i varje
   band: en rak sida mellan två varv av hörn är lika sann mot fältet.
2. och 4. Högen når där figurer står (riktningar under 0,45 upp) högst till regelns klot och minst
   till den gamla kulan (`models::heap_reach`). Bara toppen är bucklig. Sidan frågar om högen syns
   med en kula av högens egen räckvidd (`models::HEAP_MOST`).
3. Under hjälmen tar `Three::body` först agentens eget nakna huvud, sedan agentens eget huvud när
   formerna är samma, och först därefter den förstas.
5. Vilken agent en figur är följer av dess plats i listan (`figures::agent_of`), så den behåller
   sina kläder och alla ser samma sak. Granskarens test visar nu det.
6. Varje sidas förstas nakna huvud byggs strax efter det banan behöver. `hjalmar` visar hjälmen på
   det nakna huvudet.
7. Texterna är rättade, och dimmans tillväxt följer högens (700 ms).

Större delar gjorde några frames dyrare: en del byggs nu rakt ur filen till det som laddas upp
(`figures::figure_bytes`). Dyraste frame är 90 % av budgeten, och rasteriseringen högst 66 %.
