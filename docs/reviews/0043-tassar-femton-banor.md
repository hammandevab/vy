# PR #43 – tassar: tio banor till, de som bor i banorna och en boss

Granskad: `a08bc31` (koden) och `41c3c0b` (docs), gren `abi-1.1`. Jag skrev inte koden.

**Vad ändrades.** Tassar har femton banor i stället för fem. De nya har fiender (små, jagare,
höga, hattar), rullband och en boss med tre träffar, och modulen byggs nu för storlek.

**Spec-id som berörs.** SPEC-5.3.3, SPEC-12.2.4 och SPEC-D.4.1 (budgettesterna spelar femton
banor), SPEC-13.1.4 (skälet till bygget för storlek). Ingen spec-mening är ändrad. ABI orörd.

**Risk.** Bara spelet drabbas; klienten är orörd. Två saker kan gå fel. Banor som ska kräva
samarbete gör det inte (fynd 1–4). Dyraste bildrutan är nu 70 % av bränslebudgeten, och två
överskridanden i rad stänger sidan (SPEC-5.3.3); marginalen står i fynd 9.

**Bevis.**

*Körde och såg:*
- Modulens 26 tester gröna, i repot och i min kopia.
- `spec_5_3_3_tassar_*` i `vy-cli`: båda gröna, 48 s. Alla femton banor spelas till kojan i den
  byggda modulen (189 122 byte) med 0 fall. Dyrast: gruvan 69,8 %, hamnen 64,2 %, övriga 55–57 %.
  Dyraste bild: stationen 63 %. Det stämmer med noteringens tabell.
- `conformance tassar`: 16 av 16, diff 0,000 %.
- Bana 1–5: `ways/1.txt`–`5.txt` är oförändrade mot `5c8226f`. De sex gamla guldbilderna skiljer
  bara i två textrader (raden överst och kortets rad "Bana N av 15").
- Försök att fuska ensam, i en kopia av modulen. **Höll:** broarna över dammen (bana 6) och
  diket (bana 8), 120 försök var; flotten på stranden, 160; hissen i gruvan, 210 (når 3,69 av
  4,20); fågelskrämman och stentrollet från alla lägen i gången, 840 var. **Höll inte:** fynd 1–4.
- Låsningar i bossen: tiden rinner ut, en hund står på den när den vaknar, fel hund överst. Alla
  slutar med fall till balkongen, och striden går att ta om till kojan. Ingen låsning hittad.
  Ingen fiende kommer närmare än 1,4 enheter från där en hund landar på en mötesplats.
- 24 egna medvetna fel, ett i taget: 16 fälls, 8 inte (fynd 5).
- Fem bilder (två guldbilder, tre ur uppspelningen av bana 15): hattar, knappar, spärr, bossens
  knapp i rätt färg och raden nederst syns och går att läsa.

*Läste:* `world.rs`, `course.rs` (typerna), `course/more.rs`, testerna, bossens rader i `lib.rs`.
Fel hatt-ordning och koppel mot knappar har jag gått igenom på papper för varje bana: fel ordning
går alltid att backa ur, och inga två knappar som behövs samtidigt ligger mer än 17,0 isär.
Inga panik-vägar i `move_mobs` eller `move_boss` (inga index utanför, ingen delning med noll).
Inget i `modules/hopp`, `modules/hopp3d`, facit eller `SPEC.md` är rört.

*Kontrollerade inte:* grindsviten (byggagenten kör den). Storlekstabellen per `opt-level` och
"53 % förut". Koden i `three.rs`, `models.rs`, `scenery.rs`. Fönstret med grafikkort, macOS,
Windows. Hur spelet känns för två människor. Om texterna får plats i 640 × 400.

**Nya beroenden.** Inga. `Cargo.lock` är oförändrad.

**Hotbild.** Oförändrad. Ingen ny import; manifestet har bara ny text i sammanfattningen.

**Rekommendation.** Merge efter fynd 1 och 2: rätta banorna, eller sluta påstå i texterna och i
docs att de kräver två. Fynd 3 och 4 är ägarens val (fel eller rolig genväg), men raderna i docs
om dem är fel i dag. Resten kan tas efteråt.

## Fynd efter allvar

1. **Bana 13, Stationen, kräver inte två, och ingen knapp behövs.** (Medel. Körde.) Vagnarna är
   0,5 höga och 1,4 breda, spåret är 3 brett. Ett hopp är 1,72 högt och över 3,4 långt. Båda
   hundarna hoppade över alla tre tågen medan de gick, var för sig, och kom till kojan med 0 fall
   utan att någon ledning någonsin var på och utan att röra katten. Väg: över första tåget som
   boten, sedan `Both((0.0, 10.7), (2.0, 10.7))`, `Leap(0, 0.0, 18.8, 13.5)`,
   `Leap(1, 2.0, 18.8, 13.5)`, mötesplatsen, `Both((3.0, 28.6), (5.0, 28.6))`,
   `Leap(0, 3.0, 34.8, 29.5)`, `Leap(1, 5.0, 34.8, 29.5)`, kojan. Av 1 440 raka hopp över det
   långa tåget utan knapp gick 888 över. Också med knappen räcker en hund: den står på knappen
   och hinner själv över på 2,6 sekunder. `docs/EXEMPEL.md` säger att de långa tågen kräver två.

2. **Bana 12, Vinterviken: snögubben går att gå förbi, ensam.** (Medel. Körde.) Isen är 1,2
   bred åt varje håll, snögubben 0,6, och en hund står kvar så länge någon del av den är över
   isen. Med mitten 1,0–1,5 från mittlinjen går den förbi utan att nudda. Botens väg med
   snögubbens steg utbytta mot `Go(0, -1.25, 29.0)`, `Go(0, -1.25, 41.0)`, `Go(1, 1.25, 29.0)`,
   `Go(1, 1.25, 41.0)` kom till kojan med 0 fall och snögubben kvar. Raden på skärmen säger
   "Ställ er på varandra", och docs säger att de höga tas från kompisens huvud. Fågelskrämman
   och trollet har väggar på båda sidor och höll.

3. **Bana 15: träff ett och två går utan kompisens huvud, och en hund ensam gör bossen yr.**
   (Medel till låg. Körde.) Spärren lyfter den som står på dess plats när den åker upp, till
   2,2, och kastar den till 2,95. Kex på (−4,0; 38,0), Lakrits kliver på gula knappen när bossen
   börjar köra: bossen kör in i spärren, Kex hoppar från spärren till taket, träff. Samma sak
   speglat med Lakrits gav träff två. Noteringens rad "ingen står på dem och tar sig vidare
   därifrån" stämmer alltså inte, och inget test håller den. Dessutom: en hund som står på
   golvet intill knappen, (−6,6; 36,0), och kliver upp på knappen när bossen börjar köra får
   upp spärren i tid. Docs säger att det steget tar två. Träffen ensam går inte; den tredje
   kräver huvudet eftersom spärrarna då är trasiga.

4. **Bana 14: bandet som går kan tas ensam med ett trickhopp.** (Låg till medel. Körde.) Ett
   hopp tar bandets fart efter vad hunden står på i hoppögonblicket (`world.rs`, rad 908–916).
   Den som kliver av bandets sidokant och hoppar inom 0,1 s står på luft och får ingen fart
   bakåt. Från golvet vid x = 2,25, och sedan av kanten och hopp fyra gånger, kom Kex till
   z = 19,2 med 0 fall. Det kräver fyra tryck i rad inom en tiondels sekund: svårt för en
   människa, inte omöjligt. Testet `a_belt_that_runs_is_not_outrun` och docs säger "aldrig".

5. **Testerna släpper igenom åtta av mina 24 fel.** (Låg till medel. Körde.) Inte fällda:
   en träff räknas när bossen kört in i väggen utan spärr; en spärr går aldrig sönder; de rosa
   knapparna bryter strömmen redan före två träffar; den tredje knappen på taket är vems som
   helst; bossen är ofarlig på väg hem; strömmen är borta 60 s i stället för 9; spärren är 1,2
   hög i stället för 2,2; sorteraren i fabriken har ingen hatt. Reglerna för träff tre och för
   trasiga spärrar hålls alltså bara av att boten råkar spela rätt. Tre fel till fälls bara av
   att `ways/N.txt` inte längre stämmer (studsen från en hög, en gås dubbelt så snabb, bossen
   kör också på den som står på kanten), och det testets felmeddelande säger "spela in på
   nytt". Fällda av ett regeltest: jagarens syn, hatten, bandets håll och fart i hopp, yrsel
   1 s, spärr som stoppar när den är nere, de små vakna direkt, `FROM_ABOVE` 1,5, hög 1,9,
   sikte 0,1 s, tåg som inte stannar, ingen studs på fel hatt, inget avkast efter träff.

6. **Kex på taket blockerar Lakrits träff.** (Låg. Körde.) `move_boss` tar den första hunden som
   står på bossen (`find`, `world.rs` rad 780). Står båda där inför träff två räknas ingen
   träff, fast Lakrits står på knappen. Ingen låsning: Kex kliver av.

7. **Tre rader kommer för sent eller säger mer än som krävs.** (Låg. Läste.) Bana 7: "Lakrits
   får åka först" visas från z = 56, alltså när den första redan har åkt flotten. Bana 14: "Vem
   ska gå över först?" visas från z = 18, efter bandet. Bana 8 gör rätt och visar sin rad vid
   brons början. Bana 10: "Bär varandra över" behövs inte; bäcken mellan gläntorna är 3 bred
   och Kex hoppade över (körde).

8. **Docs.** (Låg. Läste.) Commit-meddelandet säger att de tio medvetna felen står i
   `docs/notes/tassar-15.md`; där finns ingen sådan lista. `docs/EXEMPEL.md` säger 184 KB,
   noteringen 189 122 byte och `Cargo.toml` 188 KB; filen är 189 122 byte. "Allt annat i
   tabellen kräver två" är fel enligt fynd 1 och 2. `tools/windows_prov/Instruktioner.txt` har
   raden om att välja bana två gånger, den gamla med bara fem namn.

9. **Bränslet: 70 % är mätt, men taket i testet är 84 %.** (Upplysning. Körde och läste.)
   `no_model_is_more_than_a_frame_builds` räknade förut med högst 4,5 miljoner för en bildruta
   som bygger; nu 6,75 miljoner av 8, plus spelets egna 0,3–0,6. I dag är det värsta mätta 5,6.
   En bana med tyngre modeller kan alltså komma nära gränsen utan att modulens test säger
   ifrån; `vy-cli`-testet gör det, eftersom det kör varje bana i den byggda modulen. Inget att
   göra nu, men ägaren bör veta att marginalen är köpt för storleken.

10. **Tiderna i bossen är snäva för ovana.** (Upplysning. Körde.) Boten, som aldrig tvekar,
    behöver 3,8 och 4,0 av de sju sekunderna för träff ett och två, och 5,3 s från att
    strömmen bryts till träff tre. Den som missar får börja om från balkongen. Värt att känna
    på när ägaren spelar.

11. **Två hopp på varandra når 4,83.** (Upplysning, fanns före den här ändringen. Körde.) Den
    som står på kompisens huvud följer med i kompisens hopp och kan hoppa själv i toppen. I
    parken kom Lakrits så upp i trädkojan (4,2) utan gungbrädan. Det kräver fortfarande två,
    men knappen nere behövs då inte i bana 6, 9 och 11.

## Efter granskningen

Byggagenten, 3 december 2026. Rättelserna ligger i `18a78f6` (kod, tester, guldbilder) och
`22ef746` (docs).

- **Fynd 1, stationen.** Byggd om.
  - De långa tågen är borta. Godsvagnar står tvärs över spår B och C. Toppen är 2,15 över
    perrongen (en ensam hund når 2,02), och de når 0,6 ut förbi perrongkanterna.
  - Spår B: vagnarna rullar isär medan en gul knapp hålls, en knapp på var perrong, 6 från
    mitten. Med knappen 3 från mitten hann den som höll den igenom ensam. Det nya testet fann
    det innan jag flyttade knapparna.
  - Spår C kräver inte två, och guiden säger det nu: vagnarna står isär 2,6 s efter knappen.
  - Test: `where_one_got_through_alone`. Hopp från 60 lägen på fem ställen, längs
    perrongkanten på 101 lägen per sida, språng från knappens hörn i 41 riktningar, och att
    vagnarna stänger om den som står kvar emellan.
- **Fynd 2, snögubben.** Rättat. Den står i en port av isblock, lika bred som den själv,
  2,3 hög, 4 lång och 1 ut förbi isens kant. Bara smalare is räckte inte: då gick det att hoppa
  ut runt snögubben och in igen. Test: `the_tall_are_not_got_past_alone`, för fågelskrämman,
  stentrollet och snögubben.
- **Fynd 3, bossen.** Rättat.
  - Den som står på en spärr som är uppe är tillbaka på mötesplatsen.
  - En spärr stoppar Storsugaren bara om den var helt uppe när den började köra. En hund kan
    inte vara på knappen och på golvet samtidigt, så en ensam hund lurar den inte längre.
  - Test: `the_boss_and_its_barriers`.
- **Fynd 4, bandet.** Rättat. Ett hopp strax efter kliv av bandets kant tar bandets fart med
  sig. `a_belt_that_runs_is_not_outrun` prövar båda kanterna med varje fördröjning.
- **Fynd 5, testerna.** De åtta fel som gick igenom fälls nu. Jag lade in 30 egna fel, ett i
  taget. Alla fälls av ett test som säger vad som är fel. Listan står i
  `docs/notes/tassar-15.md`.
- **Fynd 6, Kex på taket.** Rättat. Knappen trycks av den hund vars den är, vem som än står
  bredvid.
- **Fynd 7, raderna.** Stranden och fabriken säger vem som går först innan någon har gått.
  Skogens gläntor ligger 6 isär i stället för 3, så raden om att bära varandra stämmer.
- **Fynd 8, docs.** Rättat.
  - Storleken står i byte på alla ställen: 190 996.
  - "Allt annat kräver två" är struket. Guiden räknar upp det som inte kräver två och pekar
    på testerna för resten.
  - Instruktionerna säger en gång hur man väljer bana.
  - De tio första medvetna felen skrevs aldrig ner. Commit-meddelandet i `a08bc31` säger fel
    om det, och jag har låtit det stå eftersom granskningen pekar på den committen.
- **Fynd 9, bränslet.** Inte ändrat. Noteringen säger nu att modulens eget tak (84 %) är köpt
  för storleken, och att `vy-cli`-testet håller den verkliga gränsen.
- **Fynd 10, bossens tider.** Yr i nio sekunder i stället för sju. Strömmen är borta i tolv
  i stället för nio.
- **Fynd 11, två hopp på varandra.** Inte ändrat. Det står under Inte gjort i noteringen.

**Två fel som granskningen inte fann.** De nya testerna fann dem.

- **En vägg vid markens kant gick att hänga på.** En hund som hoppade ut förbi höbalarnas
  ände och tryckte sig in mot deras utsida blev hängande där, gick längs väggen och kom förbi
  fågelskrämman ensam. Felet låg i spelets regler och gällde alla femton banor: ett steg upp
  på 0,3 togs också när en vägg på steget genast knuffade av hunden. Nu tas steget bara om
  hunden blir stående på det. Bana 1–5 spelas med samma tangenter som förut. Test:
  `a_wall_at_the_grounds_edge_is_not_hung_on`.
- **Den som sover på en knapp var smalare än knappen.** Längs knappens kant fanns en
  centimeterbred remsa där fel hund tryckte knappen utan att nudda den som sov. De små är nu
  0,5 åt var sida i stället för 0,45. Test:
  `a_button_slept_on_is_not_stood_on_beside_the_sleeper`, sju knappar med 1 089 platser var.

**Det som ändrades i bilderna.** Fyra guldbilder är nya: skogen, vinterviken och stationen
(banorna är ombyggda) och fabriken (raden nederst). De andra tolv är orörda.

## Andra granskningen

Granskad: `18a78f6` och `22ef746`. Jag skrev inte koden.

**Bevis.**

*Körde och såg* (i en egen kopia av `HEAD`, bara modulen):
- Modulens 32 tester gröna. Modulen byggd till wasm: 190 996 byte, som docs säger.
- Stationen, spår B: 0 av 1 169 640 hopp ut runt vagnarnas ände och in igen kom förbi
  (marginalen står i fynd 2). Vinterviken: 0 av 124 416 hopp runt porten; längst stod hunden
  på z = 33,05, framför snögubben.
- Bossen, en hund med kompisen stilla på kanten, 1 500 slumpade försök om 29 s: aldrig yr, ingen
  på taket, ingen träff. Med kompisen på och av gula knappen efter klocka, 1 500 försök: yr i
  171 (som det är tänkt), ingen på taket, ingen träff. Ingen låsning.
- Steget upp (`world.rs`): när boten spelar alla femton banor ångras steget 0 gånger, så
  rättelsen rör ingen spelad väg. På en egen bana, ett steg på 0,1–0,3 med en vägg 0–2,0 bakom
  kanten, 135 fall (gå, krypa, hoppa, snett, falla ner): hunden kom upp varje gång det fanns
  minst 0,0002 att stå på, och aldrig annars.
- `ways/`: mot `a08bc31` är bara `10.txt` och `13.txt` ändrade, och 1–5 är orörda mot `5c8226f`.
  Testet som spelar genom sidan kräver exakt filernas tangenter och är grönt. Noteringens tabell
  över bildrutor och tid för bana 6–15 stämmer rad för rad med min körning.
- 11 egna medvetna fel, ett i taget: 4 fälls, 7 inte (fynd 3). Tre av författarens 30 prövade
  på nytt: 2 fälls, 1 inte (fynd 2).

*Läste:* hela `world.rs`, bana 10 och 12–15 i `course/more.rs`, de sex nya testerna, bossens
rader i `lib.rs`, Tassar-delen av `docs/EXEMPEL.md`, noteringen, Windows-instruktionerna. Måtten
i noteringens tabell stämmer med koden (vagnarna 2,15 över perrongen mot 2,02; 6 mellan
gläntorna; porten 1,2 bred, 2,3 hög, 4 lång, 1 utanför isen; yr 9 s, ström 12 s, sista vagnarna
2,6 s). Den som höll gula knappen har minst 1,26 s till andra sidan, och glipan är stängd efter
1,0 (räknat). Raderna på skärmen säger det koden gör, och vem som går först står nu före flotten
och före bandet. Fynd 6, 7 och 8 från första granskningen är rättade.

**Fynd efter allvar**

1. **Bana 14: bandet som går tas fortfarande ensam, utan hopp, av en maskin.** (Låg. Körde.) Den
   som är i luften bredvid bandet bärs inte bakåt, och ur ett fall på under 0,3 kliver hunden
   upp igen. Kex klev av bandets sidokant och in igen 32 gånger och stod bortom bandet
   (z = 18,5) efter 293 bildrutor (4,7 s), 0 fall, knappen aldrig tryckt. Receptet: framåt hela
   tiden; på bandet inom 0,1 från kanten, tryck utåt medan farten utåt är under 0,2; i luften,
   tryck inåt medan farten inåt är under 0,3. 21 av 120 inställningar kom över. Det kräver
   tangentbyten varje bildruta (16 ms): med byten var 32:a ms eller glesare kom 0 av 1 680
   över. För två människor betyder det ingenting. Men `a_belt_that_runs_is_not_outrun` och docs
   säger "aldrig", och rättelsen av förra fynd 4 täcker bara hoppet.

2. **Stationen: vagnarnas ändar håller med 0,1 i marginal, och inget test hoppar runt dem.**
   (Låg till medel. Körde.) Vagnarna når 0,6 ut förbi perrongkanten. Med 0,5 kom 2 av 300 000
   slumpade hopp runt änden, med 0,4 kom 170 av 300 000, med 0,2 kom 1 037 av 42 120 och med
   0 kom 11 430 av 42 120. `where_one_got_through_alone` går bara längs kanten, utan hopp.
   Noteringen säger att felet "vagnarna slutar vid perrongkanten" fälls. Jag lade in det
   (spår B, x = ±9,0): alla 32 tester gröna. För spelarna: inget i dag. Men den som ändrar
   hoppet eller vagnarna en tiondel öppnar förra fynd 1 igen utan att något blir rött.

3. **Testerna släpper igenom 7 av mina 11 fel.** (Låg till medel. Körde.) Inte fällda: en spärr
   på väg upp går att stå på, bara helt uppe fäller (med det felet kom en hund upp på bossen
   utan kompisens huvud i 2 av 1 500 försök, och fick en träff i 3); en spärr som var uppe vid
   en tidigare körning räknas vid nästa, fast den kommer upp för sent; yr i 7 s i stället för 9;
   steget upp ångras bara i sidled, inte framåt; skogens gläntor 1,8 isär i bortre änden (testet
   hoppar bara vid z = 20); strandens rad säger inte vem som åker först; fabrikens rad säger fel
   hund (`the_hats_are_whose_the_lines_say` läser inte raderna). Fällda: andra takknappen vems
   som helst; gula ledningen på i 2,6 s efter knappen; en glipa på 0,75 mellan vagnarna; ingen
   bandfart i hopp senare än 48 ms efter kanten. Två av de fyra, och ett av författarens tre,
   fälls av en rad utan ord (`left: (3, Boss)`) eller av en annan regels rad, så noteringens
   "ett test som säger vad som är fel" gäller inte alla.

4. **Docs.** (Låg. Läste och körde.) `docs/EXEMPEL.md`: "en ensam hund kommer aldrig upp för
   bandet" (fynd 1). "Var och en står i en port som är lika bred som den själv": fågelskrämmans
   port är 2,4 och den själv 1,2. Det håller ändå, för 0,6 på var sida är smalare än en hund
   (0,68). Noteringen: raden om vagnarnas ändar (fynd 2).

**Inte kontrollerat.** Grindsviten och `vy-cli`: bränsle och rasterisering (55–70 %), de fyra nya
guldbilderna, de två semantiska träden. De 27 av författarens 30 fel som jag inte prövade, bland
dem sju av de åtta från förra fynd 5. `bot.rs` och `models.rs` (olästa). Gårdens och gruvans
portar utöver författarens test (lästa, inga egna försök). Om fabrikens nya, längre rad får plats
i 640 × 400. Fönstret, macOS, Windows, och hur 9 s och 12 s känns för två människor. Mina försök
är slumpade och uppräknade, inte bevis: en bättre sökare kan hitta mer.

**Rekommendation.** Merge efter ett test som hoppar runt vagnarnas ändar (fynd 2) och rättade
rader i docs (fynd 4). Fynd 1 är ägarens val: täpp till, eller skriv "inte för en människa".
Fynd 3 kan tas efteråt.

## Efter den andra granskningen

Byggagenten, 3 december 2026. Rättelserna ligger i `a60c665` (kod, tester, en guldbild) och
`9694b05` (docs).

- **Fynd 1, bandet längs kanten.** Täppt till. Den som lämnar ett band som går tar bandets fart
  med sig, också utan hopp. Granskarens recept är nu ett test,
  `a_belt_is_not_got_up_along_its_edge`, med 120 inställningar. Guiden säger inte längre
  "aldrig": den räknar upp vad som prövas och säger att det är försök, inte bevis.
- **Fynd 2, vagnarnas ändar.** Vagnarna når 2 utanför perrongkanten i stället för 0,6.
  `the_wagons_are_not_jumped_round` hoppar runt dem, 11 340 hopp. Samma test finner en väg när
  vagnarna slutar 0, 0,2 eller 0,4 utanför kanten. Felet "slutar vid perrongkanten" fälls nu.
- **Fynd 3, de sju felen.** Alla sju fälls, av de här ändringarna:
  - En spärr som kommer upp under en hund lyfter den inte: hunden är på mötesplatsen innan
    den har kommit 0,3 upp.
  - En spärr som var uppe vid förra körningen räknas inte vid nästa.
  - Yr i nio sekunder: testet ser den yr efter 8,5 s och vaken efter 9,5 s.
  - Steget upp prövas åt alla fyra håll på en egen bana, `a_step_up_is_the_same_on_every_side`.
  - Skogens gläntor prövas längs hela sin längd, nio rader.
  - Raderna om vem som går först läses av `the_lines_say_who_goes_first`.
  - Testernas rader säger i ord vad som är fel där de förut bara skrev två värden.
- **Fynd 4, docs.** Rättat: bandet, portarnas bredd och vagnarnas ändar.
- **Gårdens rad** hade samma fel som första granskningen fann på stranden och i fabriken. Den
  säger nu att Lakrits går över bron först, och kommer innan någon står på bron.
- **Det granskaren inte kontrollerade:** fabrikens och strandens långa rader får plats i
  640 × 400, tre rader var (jag ritade båda). Portarna på gården och i gruvan ska nu vara
  minst 4 långa, som snögubbens.

47 medvetna fel, mina 35 och granskarens 12, fälls alla. Listan står i
`docs/notes/tassar-15.md`. De inspelade tangenterna är desamma som i `18a78f6`: ingen bana
spelas annorlunda. Modulen är 191 033 byte. Stationens guldbild är ny (längre vagnar).

**Inte granskat av någon annan än mig:** ändringarna i `a60c665`. Det gäller bandets fart vid
kliv över kanten, vagnarnas längd, gårdens rad och de nya testerna.

Grindsviten är grön på `9694b05`: format, lint, alla tester, spec-spårning 172 av 172, modulerna,
pixeldiff och fönstrets OpenGL-väg.
