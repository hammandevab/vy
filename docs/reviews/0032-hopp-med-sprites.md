# PR #32 – vy: Hopp med sprites, en kopia av Hopp med figurerna som sprites

Commits `50ae696..4f2730e` (tre stycken). Granskaren skrev ingen av koden. Allt är kört i en egen
arbetskopia på `4f2730e` (`/tmp/review32`, ren efteråt). Sonder, mutanter och utskrifter ligger i
`/tmp/r32work`.

**Vad ändrades.** Hopp är kopierat till en ny sida, `hoppsprite`. I kopian ritas roboten,
fienderna, mynten och hjärtana som sprites ur tre förrenderade ark i stället för som ytor. Arken
görs av ett skript (`res/generate.py`) ur Hopps egna lådor. Hopp själv är orörd.

**Spec-id som berörs.** Ingen mening ändras: `SPEC.md` och ABI-listningarna har 0 ändrade rader.
Sidan använder SPEC-D.2.1, D.2.2 och D.3.1, alltså `dl_sprite` och en `SPRITE` på 28 byte. Den
prövas mot SPEC-5.3.3 och SPEC-12.2.4 (budgeten). Påståendet om Windows vilar på SPEC-7.4.3
(begränsat läge). `tools/spec_trace.py`: 152 av 152.

**Risk.** Bara hur sidan ser ut. Ingen kod i klienten är ändrad. I `vy-cli` ändras bara
testkod: `budget_tests.rs` och testmodulen i `conformance.rs`. Prestandagrinden berörs alltså
inte. Den publika sajten får inte sidan, eftersom 1.1 inte är fryst. Det som kan gå fel syns på
skärmen: ljuset på roboten (fynd 1), färgen på fienderna (fynd 2) och hur skarp bilden blir på
en Retina-skärm (fynd 6).

**Bevis.** Det här har jag själv kört:

- **Kopian är en kopia.** I `b4c538f` är 11 av 13 filer byte för byte desamma som i `modules/hopp`.
  `Cargo.toml` och `Cargo.lock` skiljer bara i crate-namnet. Varken `modules/hopp` eller Hopps 16
  guldbilder och träd har någon ändrad rad i hela serien.
- **Konformans.** Hopps och kopians 32 fall är gröna med 0,000 % avvikelse och rätta semantiska
  träd. Fallen är Hopps, med samma händelser och arken som resurser. Hopps och kopians guldbilder
  skiljer bara där figurer, mynt och hjärtan står, på raden nederst och i kortets rubrik. Träden
  skiljer bara i raden och rubriken.
- **Budgeten.** Kopians dyraste bild i konformansen kostar 2,81 M bränsle (35 %), och
  rasteriseringen tar som mest 14 % av sin budget. I den långa körningen
  (`spec_5_3_3_hoppsprite_…`) är det 22 körningar om 784–805 bilder. Den dyraste kostar 3,10 M
  (39 %), och rasteriseringen tar som mest 11 %. Sidans egen räkning ligger som mest 1,6
  hundradelar under och 4,2 över (gränserna är 4 och 5). Hopp ligger i samma körningar som mest
  2,5 under och 4,6 över. Alla tal i anteckningen och i `gfx.rs` stämmer.
- **Ändringen av `PATH_WORK` är ärlig.** Jag körde om testet med 905. På nivå 5 räknade kopian då
  0,8–0,9 hundradelar dyrare än Hopp, på nivå 3 0,5 och på nivå 1 0,2, precis som kommentaren
  säger. Med 905 når sidan 4,9 över, alltså nästan gränsen 5. Med 840 är det 4,2.
- **`SPRITE_WORK` = 400 är inte mätt, men det spelar ingen roll.** En bild har högst omkring 25
  sprites. Även ett fel på 400 per sprite flyttar raden mindre än 0,15 hundradelar.
- **Skriptet är deterministiskt.** Det ger de tre PNG-filerna byte för byte (Pillow 12.3.0,
  NumPy 2.5.3, zlib-ng 1.3.1). Mina wasm-byggen av `hopp` och `hoppsprite` har samma SHA-256 som
  byggagentens.
- **Hållet och speglingen stämmer.** Skriptets `face = (sin θ, cos θ)` och Hopps `Limbs::place` är
  samma räkning, och rad 2 i arket visar roboten vänd åt höger: ryggsäcken till vänster, ögonen åt
  höger i rad 3. `sprites::side` väljer rätt rad och spegling för alla åtta håll.
- **Animationerna följer Hopp.** Gångarens steg, vingslagen och robotens fyra steg följer Hopps
  egen räkning. Myntets påstående om symmetri håller: Hopps mynt beror bara på |cos|, |sin| och
  tecknet på cos·sin. Fienderna speglas när de går åt vänster, som Hopps pupiller.
- **Det mindre stämmer också.** Blinkningen, rutor utanför fönstret och lådorna för ritordningen
  är som i Hopp. Spritens innehåll ryms i samma lådor som Hopps figurer.
- **Modulen och Windows.** Modulens 74 tester och `cargo fmt` är gröna. På Windows får båda
  `.cmd`-filerna CRLF, och nyckeln skapas och raderas som förut. Påståendet att topplistan inte
  sparas från en fil stämmer: `vy-shell` nekar en lokal fil varje capability
  (`crates/vy-shell/src/page.rs:302`).

**Nya beroenden.** Inga. Skriptet använder Pillow och NumPy, som skripten i `modules/sprites`,
`gallery` och `shop` redan gör.

**Hotbild.** Oförändrad. Ingen ny import och ingen ny capability. Sidan läser bara sina tre
egna resurser.

**Rekommendation.** **Merge** av `50ae696..ecc5b9d`. Fynd 1–3 är rättade i `17f8cf7` och
`ecc5b9d`, se Uppföljning nedan. Det som återstår är noteringar.

## Fynd

1. **Bör rättas – Roboten lyses upp från fel håll när den springer snett åt vänster.** De tre hållen
   åt vänster är speglade bilder av hållen åt höger. Då speglas också ljuset, som i resten av
   världen kommer från vänster.
   - **Från sidan märks det inte.** Rätt ritad åt vänster och speglad åt höger skiljer i 12
     bildpunkter.
   - **Snett bakifrån och snett framifrån märks det.** Där skiljer 2 121 av 2 686 bildpunkter mer
     än 8 nivåer, som mest 70 (`/tmp/r32work/mirror.py`, bilden `diag.png`).
   - **Det syns i en guldbild.** I `hoppsprite-960x640@1.5-run` springer roboten uppåt åt vänster.
     Huvudets högra sida är ljus (206, 196, 172) och den vänstra mörk (136, 130, 114). I Hopps
     bild från samma fall är det tvärtom.
   - **Förslag.** Rita de två snedhållen åt vänster som egna rader (arket blir 480 × 672) och
     spegla bara bilden från sidan.
2. **Bör rättas – Fienderna är omkring 12 % mörkare än i Hopp.** Hopp ritar fiendernas kroppar med
   `Pen::block`. Där är ljuset en fast tabell (`gfx.rs:158`): ovansidan 1,0 och framsidan 0,84.
   Skriptets `block()` (`generate.py:265`) använder i stället robotens ljus: 0,90 och 0,74.
   - **Mätt.** Taggfiendens framsida i `course14-foes` är (63, 67, 112) i Hopp, vilket är exakt
     tabellens 0,84. I kopian är den (55, 58, 98). Gångaren i arket har framsidan
     (175, 77, 55); Hopp ger (199, 89, 63).
   - **Det motsäger dokumentationen.** `Body.box` har en parameter `shade` som aldrig används,
     och dokumenten säger "belysta av samma ljus".
   - **Förslag.** Skicka Hopps tabell till `block()`.
3. **Bör rättas – Testerna håller inte fiendernas steg, plats eller vad bilderna föreställer.**
   Roboten är väl prövad: rad, spegling, steg, ankare och storlek på en tusendel när. Ett fel på
   0,4 % i robotens storlek fälls. Men de här mutanterna klarar alla 74 tester i modulen:
   - **Gångarens steg baklänges** (`actors.rs:100`, `-swing`). Den klarar också konformansen
     (0,000 % och 0,001 %), alltså fälls den av ingenting.
   - **Fienderna en bildpunkt för lågt.** Bara `course14-foes` fäller den, med 0,116 % mot
     gränsen 0,1 %.
   - **Myntet vrider sig åt fel håll** (`coin_step(cos, -sin)`). Bara `jump` fäller den, med
     0,105 %.
   - **Fienderna 0,9 % för stora.** Testet tillåter 1 %, men den flygande fiendens guppande
     ändrar storleken högst 0,15 % (`tests.rs:3958`).
   - **Skriptet ritar roboten åt fel håll** (`-math.sin(t)`, arken ritade om). Bara guldbilderna
     märker det, och `--update` skulle ta emot dem.
   - **Förslag.** Pröva fiendens steg och plats som robotens prövas. Låt testet som redan läser
     PNG-huvudet också läsa några bildpunkter, till exempel att ryggsäcken står till vänster i
     rad 2. Sänk toleransen till 0,2 %.
4. **Notering – Roboten trycks ihop två till tre gånger så mycket som i Hopp.** Hopp trycker bara
   ihop kroppen: huvud och fötter behåller sin höjd. Kopian trycker ihop hela bilden
   (`actors.rs:146`).
   - **Vid en fjäder (0,7):** huvudet sjunker 13 % i Hopp och 30 % i kopian.
   - **Vid ett hopp (1,15):** huvudet stiger 6 % i Hopp och 15 % i kopian.
   - Det varar en tiondel till två tiondelar av en sekund. Dokumenten och testets beskrivning
     (`tests.rs:3837`, `EXEMPEL.md:406`) säger "som Hopp".
   - **Förslag.** Sätt höjden till `k·(0,70 + 0,38·tall)/1,08`.
5. **Notering – Arket är ritat från kamerans lutning, men roboten ses brantare.** Kameran följer
   roboten, så den står alltid omkring 8,6° under siktlinjen. Hopp ser den alltså från 36,6° och
   arket från 28,1°.
   - **I startbilden** hamnar huvudets topp på samma rad, 468. Men ovansidan är 15 bildpunkter
     hög i stället för 19, huvudets underkant ligger 6 bildpunkter högre och fötterna 3 högre.
   - **Storleken är nästan densamma.** Huvudet är 38 bildpunkter brett mot 40 i Hopp. Omkring
     5 % kommer av att skalan tas vid fötterna, och resten av att Hopp gör varje yta 0,7
     bildpunkter större åt varje håll (`GROW`).
   - **Förslag.** Rita arket från den vinkel roboten faktiskt ses från.
6. **Notering – På en Retina-skärm förstoras arken 2,5 gånger utan utjämning.** Arken har 72
   bildpunkter per enhet. I ett fönster på 1280 × 800 med skala 2 blir en enhet omkring 178
   bildpunkter, och SPEC-D.3.2 förstorar med närmaste granne.
   - **Det syns.** Kanterna blir trappsteg, och antennens knopp blir ett kors. Hopp är skarp.
     Jag ritade båda med `vy-cli render --scale 2` (`/tmp/r32work/s2crop.png`).
   - **Förslag.** Rita arken med 144 bildpunkter per enhet. Det blir omkring 130 KB.
7. **Notering – Utan arken slutar sidan rita mitt i bilden.** `vy-cli render` utan `--resource`
   ger `dl_sprite: E_RESOURCE`. Bilden slutar vid första sprite: ingen robot, ingen rad och inget
   kort, och bara 1 av 3 bilder ritas. Det händer bara när sidan körs som en lös `.wasm`.
   - **Förslag.** Låt `Pen::sprite` behandla `E_RESOURCE` som att inget ritades.
8. **Notering – `publish_site.sh` hoppar över ett utkast utan att säga något.**
   - **I dag fungerar det.** Raden läser alla 23 utkast rätt, och mot förut ändras bara att
     `hoppsprite` hoppas över.
   - **Men en tabb tystar en sida.** Med `"abi":<tabb>"1.0"`, som är giltig JSON, blir värdet
     tomt och sidan försvinner tyst från sajten.
   - **Förslag.** Skriv ut namnet på varje utkast som hoppas över, eller stanna när värdet är
     tomt.
9. **Notering – Små fel i texterna.**
   - `RELEASING.md:15` och `release.yml:8` nämner bara `sprites` bland sidorna som väntar.
     Antalet "tjugo" stämmer fortfarande: 23 utkast minus 3.
   - `windows-prov.yml:73` säger att sidan inte begär något, men `hoppsprite` begär `storage`.
   - Anteckningen säger att ryggens lampa saknas. Den finns; den slår bara inte, vilket
     `EXEMPEL.md` säger rätt.
   - "Tre ark om 32 KB" är tillsammans 32 KB.
   - `generate.py` nämner inga versioner av Pillow, NumPy och zlib.
   - `generate.py` har död kod: `or out[1] == 0` på rad 303 gör sidtestet verkningslöst, och
     `skip_bottom` används inte.
10. **Notering – `five_levels` tillåter nu 3,0 i stället för 2,8.** Kvoten från nivå 1 till 2 är
    2,806 (7 531 mot 21 136 byte; i Hopp 2,29). Ändringen är ärlig, men 2,85 hade räckt.

## Det jag inte kunde pröva

- Hur sidan ser ut och känns i ett riktigt fönster, och GL-vägen. Guldbilderna kommer från
  referensens rasterisering.
- Windows-flödet. Jag har inte kört det. Jag har bara läst det och kontrollerat radslut och
  filnamn.
- Hur skriptet beter sig med andra versioner av Pillow, NumPy eller zlib.

## Uppföljning: rättningarna i 17f8cf7 och ecc5b9d

Kört i `/tmp/review32` på `ecc5b9d`. Det här ingår i rättningarna:

- **Bara sidan och testkod är ändrad.** Klienten, `SPEC.md` och Hopp har 0 ändrade rader. I
  `vy-cli` är det bara testmodulen. `ecc5b9d` ändrar bara de 16 guldbilderna; träden är
  desamma.
- **Arken och modulen byggs om exakt.** Skriptet ger arken byte för byte. Min wasm har samma
  SHA-256 som byggagentens.
- **Allt är grönt.** Modulens 76 tester, de 16 fallen med 0,000 % avvikelse och `spec_trace`
  (152 av 152) är gröna.
- **Budgeten är oförändrad.** Dyraste bild 3,10 M, 1,6 under och 4,2 över, rasteriseringen 11 %.
  I konformansen är det 2,81 M (35 %) och 14 %.

1. **Rättat.** Raderna 5–7 är egna bilder.
   - Varje rad i arket är byte för byte skriptets egen bild av det hållet.
   - I alla fyra snedhållen ligger huvudets ljusa sida till vänster, som i resten av världen.
   - I `hoppsprite-960x640@1.5-run` är huvudets högra halva nu mörk (136, 130, 114), som i Hopp.
2. **Rättat.** Fienderna har nu Hopps färger exakt: gångaren (199, 89, 63) och (238, 106, 76),
   taggfienden (63, 67, 112) och den som flyger (119, 89, 188). Skriptets ordning för `SHADE`
   motsvarar Hopps sida för sida.
3. **Rättat.** Alla fem mutanter som klarade sig fälls nu.
   - **I modulen** fälls gångarens steg baklänges, myntet åt fel håll, fienden en bildpunkt för
     lågt och fienderna 0,9 % för stora.
   - **I `vy-cli`** fäller `hoppsprite_faces_the_way_its_rows_say` ett ark ritat spegelvänt och
     ett ark med raderna ett steg förskjutna.
   - **Två nya mutanter fälls också:** vingslagen baklänges och den gamla ihoptryckningen.
   - Om luckan som är kvar, se fynd 12.
4. **Rättat i höjd.** Roboten blir nu exakt lika låg som i Hopp, med formeln
   (0,755 + 0,38·tall)/1,135. Men hela bilden trycks ihop jämnt: vid 0,7 blir huvud och fötter
   omkring 10 % lägre. Texterna säger att "bara kroppen blir lägre", vilket är lite för mycket
   sagt.
5. **Delvis.** Robotens form stämmer nu bättre med Hopps, men den har blivit lite mindre.
   - **Formen.** Huvudets ovansida är 20 bildpunkter hög mot Hopps 19; förut var den 15.
     Underkanten ligger på 517 mot Hopps 516; förut låg den 6 bildpunkter för högt.
   - **Men toppen ligger nu lägre.** Huvudets topp är 4 bildpunkter lägre än Hopps: 472 mot 468
     i startbilden och 547 mot 543 i `run`.
   - Se fynd 11.
6. **Inte rättat, men beskrivet.** Trappstegen vid skala 2 står nu i `EXEMPEL.md` och i
   anteckningen.
7. **Rättat.** En sprite som värden nekar med `Resource` ger nu ingenting, och resten av bilden
   ritas. Men se fynd 12.
8. **Rättat.** Tabbar läses rätt, och bara `sprites` och `hoppsprite` hoppas över. Skriptet säger
   fortfarande inte vilka den hoppar över.
9. **Rättat.** Texterna i `RELEASING.md`, `release.yml`, `windows-prov.yml` och om lampan är
   rättade. Skriptet nämner sina biblioteksversioner, och den döda koden är borta.
10. **Rättat.** Gränsen i `five_levels` är 2,85; kvoten är 2,806.

**Ankaret är detsamma överallt.** Skriptet och `sprites.rs` säger båda (40, 77). Ett test håller
dem lika, och robotens test räknar med 77. Den lägsta bildpunkten i någon av de 48 rutorna ligger
på rad 92 av 96, och den högsta på rad 8.

**Nya fynd:**

11. **Notering – Roboten är nu omkring 5 % mindre än Hopps.** Huvudet är 38 bildpunkter brett mot
    40. Toppen ligger 4 bildpunkter lägre och fötterna 1–2 högre.
    - **Varför.** Skalan tas vid fötterna, men huvudet står närmare ögat och blir därför större
      i Hopp, omkring 3,5 %. Dessutom saknar bilden den sträckning på 1,1 % som perspektivet ger
      när roboten ses snett nedifrån bildens mitt.
    - **Förut** dolde den flackare vinkeln felet vid toppen.
    - **Förslag.** Ta skalan på ungefär 0,6 enheter över fötterna, men behåll ankaret vid
      fötterna.
12. **Notering – Att `Resource` sväljs kan dölja ett felnumrerat ark.**
    - **Mutanten.** Jag satte `FOE_SHEET` till `ResourceId(4)`. Den klarar alla 76 tester i
      modulen, eftersom testvärden tar emot vilket positivt nummer som helst.
    - **Bara två fall fäller den.** `course14-foes` fäller den med 0,319 % och `course8` på sitt
      semantiska träd. Förut stannade bilden, och då hade alla fall fällt den.
    - **Det märks ändå i loggen.** Värden skriver varje nekad sprite i sin logg.
    - **Sidan räknar fel.** Sidan räknar kostnaden för en sprite också när den nekas, eftersom
      `spent_sprite` anropas före anropet.
    - **Fel storlek fångas redan.** Ett ark vars storlek inte stämmer stoppas av paketets
      kontroll, oavsett.
    - **Förslag.** Ett test som håller de tre `*_SHEET` mot ordningen av resurserna i utkastet.

**Rekommendation efter uppföljningen:** **Merge.**
