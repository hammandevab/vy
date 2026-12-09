# PR #60 – Grafik 2: vapen, flammor och det skotten lämnar

Granskad: `c490f64..4e3b28f` på grenen `grafik2`, ett commit. Jag skrev inte koden och har inte ändrat
i den. Mina tester ligger sist i `modules/arena/src/tests.rs` och ändrar inte sidan.

**Kort.** Grenen gör det noteringen säger, och allt är sidans eget: inget fryst är rört. Vapnen med
slipade kanter, mynningsflamman och hylsorna ser bra ut och kostar nästan inget mer att rita. Men
fyra saker bör rättas före merge:

- **Grind röd.** Sidans tester i grindens vanliga bygge (`tools/test_modules.sh`) kraschar: 20 av
  dem är röda (fynd 1). En rad rättar det.
- **Nya skott syns inte.** Nära en vägg syns inte de senaste skotten alls, eftersom hålen räknas
  omkring 40 gånger för dyra och de äldsta tar platsen först (fynd 2).
- **Hål i luften.** Ett skott som slutar i luften lämnar hål och damm där. Det gäller varje
  knivhugg som inte träffar (fynd 3).
- **Hål som inte syns.** Hål i marken nära väggar och lådor, och på målade linjer, ligger under
  skuggan och färgen (fynd 4).

**Vad ändrades.** Bara sidan Arena, dess bilder och ett exempel i reglerna:

- Vapnens lådor, och alla lådor i figurerna och granaterna, har slipade kanter.
- En ny mynningsflamma som vrids och skalas olika för varje skott. Vapnet lyses upp varmt medan
  flamman brinner.
- Tomhylsor ur spelarens eget vapen.
- Hål där skotten tar, vända efter ytan och tonade efter vad den är av, med damm, flisor och mot
  metall gnistor.
- Exemplet `moment` har fått två nya val, `shot:` och `holes:`.
- 32 av Arenas 36 guldbilder är ritade om.

**Spec-id som berörs.** Inga ändras. Utanför `modules/arena` ändras bara Arenas guldbilder,
`docs/EXEMPEL.md` och noteringen. Mätt mot:

- SPEC-5.3.3, SPEC-9.3.3 och SPEC-D.7.1: vad en bild får kosta att rita.
- SPEC-12.2.4: bränslet i en bild.
- SPEC-D.7.2: av två ytor på samma djup vinner den som ritades först.

**Risk.**

- Fynd 1 stoppar grinden Modul men inte sidan: i det riktiga bygget räknas talet runt utan att
  något märks.
- Fynd 2 till 5 ser varje spelare som skjuter nära en vägg, hugger med kniven eller skjuter mot
  marken.
- Ingen bild jag provat kostar för mycket att rita.

**Bevis.** I `modules/arena`, med mina tester:

- fmt och clippy, nativt med `--all-targets` och för wasm32, ger ingen anmärkning.
- Sidan med `--release`: 102 gröna och 5 röda som är ignorerade, alla fem mina. Reglerna: 139 gröna.
- Sidan i grindens bygge (`cargo test --workspace`, utan `--release`): 21 röda, 20 av sidans
  egna och ett av mina, alla av fynd 1.
- Alla 36 konformansfall för Arena går igenom (0,000 % skillnad).

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Inget fryst rört | Ja. `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*.md`, `crates/`, `tools/`, `modules/hopp`, `docs/3d-lager` och `conformance/cases.toml` är orörda. |
| De slipade lådorna | Rätt. Varje låda är sluten och har inga dubbla eller saknade bitar. Kanterna har rätt normaler, också på lutande lådor och på lådor tunnare än fasen. Mitt gröna test prövar det. Bytet ändrade också något som noteringen inte nämner (fynd 7). |
| Ytan ett märke ligger på (`surface`) | Rätt för väggar, containrar, golv ovan mark, tak, Byns stenläggning och ytor som döljs av en annan låda. Jag prövade ytorna på varje låda på alla sju banor. Reglerna stoppar aldrig ett skott inne i en låda, bara där det går in. Fel blir det i luften (fynd 3), på marken nära väggar (fynd 4) och vid kanter (fynd 5). |
| Vad det kostar att rita | Allt nytt kring märkena ryms i samma del av budgeten, och sidans räkning är aldrig för låg. Men den är omkring 40 gånger för hög för hålen (fynd 2). Flamman och hylsorna har ingen del av budgeten, men det håller (se "Smått"). I konformansfallen kostar en bild högst en procentenhet mer att rita. |
| Bränslet | Inom budget. Den dyraste bilden i fallen kostar 70 % (förut 68 %). Den första banan är klar i tid, och testet för det är grönt. Många färska träffar på en gång kostar mycket (se "Smått"). |
| Hur det ser ut | Vapnens kanter, flamman och hylsorna ser bra ut. Hålen på väggar ser bra ut på håll. Dammet ser ut som klumpar (fynd 6). |
| Testerna | Meningsfulla men smala. Inget prövar en kant, luften, marken nära en vägg eller kniven. Hålets test visar själv hur grov räkningen är: det kräver bara att den någon gång är under 30 gånger det klienten tar. |
| Dokumenten | Nästan rätt (se "Smått"). |

**Hur jag såg hålen.** Jag gjorde som författaren: jag ändrade tillfälligt raden i
`Client::answer` så att sidan läser händelserna i rummets första svar. Sedan ritade jag fall
som jag gjort med `moment`:

- skott mot marken 0,2–2,5 m från en mur;
- skott mot en containers hörn;
- skott mot överkanten av en låda;
- skott som slutar i luften;
- 24 skott på en gång, 1,5 m och 3,5 m från en container.

Efteråt återställde jag filen och byggde om. Modulen är byte för byte som grenens.

## Fynd

**1 (bör). Sidans tester kraschar i grindens bygge.**

- Hylsornas tider börjar på det minsta tal som finns (`cases: [i64::MIN; CASES]`).
- `Three::held` drar den tiden från sidans klocka, och skillnaden ryms inte i talet.
- I det bygge som grinden kör (`cargo test --workspace` i `tools/test_modules.sh`) kontrolleras det.
  Då kraschar varje bild som ritar ett vapen i händerna, tills spelaren har skjutit tre skott.
- 20 av sidans egna tester blir röda. Med `--release` märks det inte.
- I klienten räknas talet runt och hylsan ritas inte, så spelaren märker inget.

Rättning: börja på `i64::MIN / 2`, eller räkna med `saturating_sub`. Jag har provat den första, och
då är alla tester gröna också utan `--release`. Rött test: `review_0060_a_case_never_thrown_can_be_aged`.

**2 (bör). Nära en vägg syns inte de senaste skotten.** Det går till så här:

- Hål, damm, flisor, gnistor och skottens ljusspår delar en del av bildens budget
  (`Shares::sparks`, omkring 1,9 fönster i 1280 × 800).
- Märkena gås igenom **äldst först**, och det som inte ryms hoppas över.
- Hålet räknas mycket för dyrt. Var och en av dess 21 trianglar räknas som hela rutan kring en kub
  som är bredare än hålet. Klienten tar 0,002–0,003 fönster för ett hål 1,2–1,5 m bort. Sidan
  räknar med 0,085–0,13, omkring 40 gånger så mycket.
- Dammet räknas ungefär dubbelt så dyrt som det är.

Mätt i mitt test, med 24 skott som just tagit en vägg:

| Avstånd | Hål som ritas |
| --- | --- |
| 1,5 m | 7–8 av 24, de äldsta |
| 2 m | 11 av 24 |
| 3 m | 21 av 24 |

Det ritade dammet kostade klienten 0,5 fönster av de 1,9. Med 24 hål från de senaste sekunderna
1,2 m bort ritas 13.

I bilden med 24 skott 1,5 m från en container syns damm och gnistor bara vid de sex skotten längst
till vänster. Där spelaren siktar syns ingenting. Den som sprejar en vägg på nära håll ser alltså
nya hål sluta komma. Vilka hål som får plats ändras när man rör sig, så de kan blinka. Det har jag
inte kunnat se utan fönster.

Ljusspåren klarar sig. En bit av ett spår kostar lite och ryms i det som hålen lämnar över
(grönt test).

Rättning:

- gå igenom märkena nyast först;
- räkna hålet som klienten gör (`Shape::charge`, som sidan redan använder för röken), eller
  åtminstone med hålets verkliga mått, 4,6 cm från mitten i stället för 7,8;
- gör dammet billigare, eller rita det bara för de nyaste märkena.

Rött test: `review_0060_the_newest_shot_is_drawn_however_many_marks_are_fresh`.

**3 (bör). Ett skott som slutar i luften lämnar ett hål och damm i luften.**

- När `surface` inte hittar någon yta lägger `Client::mark` märket som om det låg på marken.
  Då ritas ett platt hål i luften, och damm och flisor kastas ut ur ingenting.
- Varje knivhugg som inte träffar slutar så, 1,7 m framför spelaren. Det gör också hagelgevärets
  skott som når hela vägen ut (40 m), och ett skott genom en vägg som stoppas vid kanten av ett
  lags gård.
- I mina bilder syns damm och flisor mitt i luften, och sedan ett hål som svävar.
- Förut hängde en liten mörk kub där, ett äldre fel, men nu syns det mycket mer.
- Ett knivhugg mot en vägg lämnar dessutom ett kulhål.

Rättning: rita inget hål när ingen yta finns, och inget hål för kniven. Rött test:
`review_0060_a_shot_that_ends_in_the_air_leaves_nothing_there`. Ett hugg lämnar där tio saker ritade.

**4 (bör). Hål i marken ligger under skuggan vid foten och under färgen.**

- Hålet ligger 3 mm över golvet.
- Skuggan vid foten av allt som står på marken (från Grafik 1) ligger 15 mm över golvet och är
  0,3–0,75 m bred. Målade linjer ligger 20 mm över.
- Två skott 0,2 och 0,5 m från en mur kastar upp damm men lämnar inget hål som syns. Två skott 1,5
  och 2,5 m ut lämnar hål.
- Benen på den som står bakom en låda är just där man missar.

Rättning: lägg hål i marken över färgen, till exempel 2,3 cm upp. Rött test:
`review_0060_a_hole_in_the_ground_lies_over_the_shade_and_the_paint`.

**5 (kan). Hål vid en kant hänger ut i luften.**

- Hålet är en skiva, upp till 4,5 cm från punkten, lagd som om ytan fortsatte.
- Där ett skott tar nära en kant står en del av hålet ut i luften. Det gäller överkanten av en låda
  man duckar bakom och hörnet av en container man tittar runt, alltså där skotten mot någon som
  tittar fram hamnar.
- I bilden står en mörk halv skiva upp ovanför lådans framkant. Vid lådans övre hörn står två smala
  bågar ut åt sidorna.

Rättning: låt `surface` säga hur långt punkten är från ytans kanter, och gör hålet inte större än
så, eller flytta in det. Rött test: `review_0060_a_hole_at_an_edge_keeps_to_its_face`. Där står
hålet ut 3,7 cm.

**6 (kan). Dammet ser ut som klumpar.**

- Varje träff ger tre täta, belysta bollar, upp till 20 cm breda, kring ett hål som är 9 cm.
- 3D-lagret har ingen genomskinlighet, så dammet måste vara täta bollar.
- I bilderna ser de ut som ljusa stenar eller bomullstussar, särskilt på den mörka asfalten. Där
  är dammet nästan vitt.

Förslag: mindre och fler bollar, i ytans egen färg, som försvinner fortare, eller bara flisorna.
Det är en smakfråga för ägaren.

**7 (kan). Bytet av `block` tog bort en skuggning som noteringen inte nämner.**

- Den gamla lådan (`cuboid`) gjorde sidorna mörkare nedtill, 60 % av färgen, när lådan nådde under
  sin egen nollpunkt.
- Det gällde många av figurernas och vapnens lådor: kängor, sulor, bälte, handskar, magasin och
  grepp. Nu är de jämna.
- Bilden ligger också vriden ett kvarts varv på sidorna mot ±x och på ovan- och undersidan.
- Inget av det är fel, men det syns lite i guldbilderna. Noteringen säger att bara fingrarna,
  hölstret och granaterna fick de nya lådorna, men det gäller alla lådor i figurerna.

**Smått.**

- **Flamman och hylsorna utan del av budgeten.** Hylsorna kostar under 0,1 fönster. En figur som
  skjuter rakt mot ögat från 0,2 m bort kostar upp till 3,5 fönster med den nya flamman (förut
  1,9). Vapnen kostar omkring 25 % mer att rita med de slipade kanterna (en figurs vapen
  1,2 m bort: 0,25 → 0,30 fönster). Det ryms, men ingen räkning håller det.
- **Bränsle för färska träffar.** 24 träffar som ritas med damm, flisor och gnistor kostade 1,3
  miljoner bränsle mer, 16 % av en bild. 48 skulle kosta omkring dubbelt så mycket. Tillsammans med
  den dyraste bild där sidan bygger modeller (70 %) skulle det kunna gå över. Jag har inte sett det
  hända.
- **Noteringen** säger att modulen är 448 142 byte. Den är 448 173.
- **`models::hole`** säger "a unit across", men hålet är en enhet från mitten.
- **`every_shot_throws_out_its_case`** säger att kniven inte kastar ut någon hylsa, men prövar det
  inte.
- **`docs/EXEMPEL.md`** stämmer, om fynd 3 och 4 rättas.

## Vad jag inte kunde pröva

- **Fönstret och grafikkortet.** Jag har bara sett bilder utan fönster. Om hålen blinkar (fynd 2)
  och om hål långt bort flimrar mot väggen vet du när du har spelat. På ett grafikkort är 3 mm
  under djupets upplösning från omkring 40 m.
- **Grindarna i roten** och de andra sidornas konformansfall, och `bench`.
- **Bränslet i en verklig strid** där sidan bygger modeller samtidigt. Jag mätte delarna var för sig.

## Mina tester

| Test | |
| --- | --- |
| `review_0060_a_case_never_thrown_can_be_aged` | röd, ignorerad, fynd 1 |
| `review_0060_the_newest_shot_is_drawn_however_many_marks_are_fresh` | röd, ignorerad, fynd 2 |
| `review_0060_a_line_of_light_is_drawn_with_holes_close_by` | grön med `--release` (fynd 2), röd i grindens bygge tills fynd 1 är rättat |
| `review_0060_a_shot_that_ends_in_the_air_leaves_nothing_there` | röd, ignorerad, fynd 3 |
| `review_0060_a_hole_in_the_ground_lies_over_the_shade_and_the_paint` | röd, ignorerad, fynd 4 |
| `review_0060_a_hole_at_an_edge_keeps_to_its_face` | röd, ignorerad, fynd 5 |
| `review_0060_a_worked_box_is_closed_and_lies_on_its_box` | grön |

**Rekommendation.** Merge efter fynd 1–4. Fynd 1 är en rad och stoppar annars grinden Modul. Fynd 2–4
gäller grenens nya sak, det skotten lämnar, och syns för den som skjuter nära en vägg, hugger med
kniven eller skjuter mot marken. Fynd 3 och 4 är några rader i `Client::mark` och `Three::draw`.
Fynd 2 kräver att märkena gås igenom i omvänd ordning och att hålets kostnad räknas om. Fynd 5–7
kan vänta till nästa steg.
