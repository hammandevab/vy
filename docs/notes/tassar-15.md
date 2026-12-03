# Tassar: tio banor till, de som bor i banorna, och en boss

Gren `abi-1.1`, 3 december 2026. Skrivet av byggagenten. Ägaren bad om tio banor till, "lite mobs"
och en bana som är en boss med full mekanik.

## Vad som finns

- **Bana 6–15** i `modules/tassar/src/course/more.rs`: Parken, Stranden, Bondgården, Tivolit,
  Skogen, Gruvan, Vinterviken, Stationen, Fabriken och Verkstaden. Bana 1–5 är orörda: deras
  inspelade tangenter (`ways/1.txt`–`5.txt`) är oförändrade, och deras sex guldbilder skiljer
  bara i texten som säger hur många banor som finns ("av 15").
- **De som bor i banorna** (`course::Mob`, `world::Critter`): små som går eller sover, jagare
  som håller sig till sin gård, och höga som bara nås från kompisens huvud. En hatt i en hunds
  färg gör den till den hundens sak.
- **Rullband** (`course::Belt`): toppen på ett block bär det som står på den, och ett hopp från
  ett band som går tar bandets fart med sig.
- **Bossen** (`course::Boss`, `world::BossNow`): Storsugaren i Verkstaden. Den siktar i 1,5 s på
  den hund som står på dess golv, kör rakt fram, och är yr i nio sekunder om den kör in i en
  spärr som var helt uppe när den började köra. Tre träffar på knappen på dess tak, 2,6 upp.
  Efter två träffar är båda spärrarna trasiga, och strömmen bryts i stället med två rosa
  knappar, i tolv sekunder efter att de släppts.
- **Godsvagnar** (`course::Kind::Wagon`): står tvärs över ett spår och rullar isär medan deras
  signal är på.
- **Två nya ljus** (skymning och gruva), åtta nya underlag, tält och parasoller.

## Mått som reglerna vilar på

| | |
| --- | --- |
| En hund hoppar | 1,72 högt, tar en kant på 2,00 och ett gap på 4,62 (mätt i spelet) |
| En liten är | 0,8 hög och 0,5 åt var sida; en studs från den når 1,8 |
| En knapp är | 0,8 åt var sida; en liten och en hund (0,34) är tillsammans bredare, så knappen någon sover på trycks inte bredvid |
| En hög är | 2,3; den tas av den vars fötter är minst 1,95 upp när den kommer ner |
| Bossen är | 2,6; från kompisens huvud når ett hopp 3,17 |
| Kanten längs bossens väggar är | 0,3, så att den går att kliva upp på; därifrån når en ensam hund 2,02 |
| Spärrarna är | 2,2 höga uppe; den som står på en spärr som är uppe är tillbaka på mötesplatsen |
| Godsvagnarna är | 2,4 höga på ett spår som ligger 0,25 ner: toppen är 2,15 över perrongen, en ensam hund når 2,02. De når 2 ut förbi perrongkanten; med 0,4 gick de att hoppa runt |
| Porten kring snögubben är | 1,2 bred som den själv, 2,3 hög, 4 lång och når 1 utanför isens kant: vägen runt är 1 ut, 4,7 fram och 1 in, ett hopp tar 4,62 |
| Skogens gläntor ligger | 6 isär; ett hopp tar 4,62 |

## Modulen byggs för storlek

Med femton banor blev modulen 276 189 byte med `opt-level = 3`. En träff i kompileringscachen
kostar i proportion till modulen (`docs/notes/cache-traff.md`), och CI-jobbet `bench` är redan
rött för Hopp 3D på 280 842 byte. Mätt på bana 1–15, samma kod:

| `opt-level` | Byte | En bildruta i spel | Dyraste bildruta som bygger |
| --- | --- | --- | --- |
| 3 | 276 189 | 0,28–0,52 M | 2,8–4,2 M |
| 2 | 251 857 | (bana 2: 0,36 M) | (bana 2: 2,9 M) |
| s | 188 400 | 0,33–0,59 M | 4,3–5,6 M |
| z | 160 460 | (bana 2: 0,48 M) | (bana 2: 6,1 M) |

Tabellen är mätt före granskning 0043. Jag valde `s`: modulen är nu 191 033 byte (189 122 före
granskningens ändringar, 188 316 med fem banor), och dyraste bildrutan är 70 % av budgetens
8 miljoner i stället för 53 %. Modulens eget test tillåter en bildruta som bygger 6,75 miljoner
(84 %), mot 4,5 förut: marginalen där är köpt för storleken, och det är `vy-cli`-testet som
håller den verkliga gränsen. Bilderna och spelet ändras inte av det: `vy-cli` spelar
upp alla femton banor mot den byggda modulen med tangenterna från den inbyggda körningen, och
kommer fram med samma tid och samma ben.

Samma grepp skulle troligen ta Hopp 3D under gränsen. Jag har inte prövat det: Hopp 3D bygger
sin värld efter bränsle, inte efter antal, så dess bilder vid ett visst bildrutenummer ändras.

## Vad testerna håller

Modulens egna tester är 36 (19 före de tio banorna, 26 vid första granskningen, 32 vid andra). De nya står i `docs/EXEMPEL.md` under Testerna. Alla
tester som gick igenom fem banor går nu igenom femton, också de två som håller att varje knapp
syns och att ingen plats att stå på är en gömd grop.

`vy-cli`: `spec_5_3_3_tassar_is_played_through_within_the_budget` spelar alla femton banor i
den byggda modulen, och `spec_5_3_3_tassar_keeps_the_budget_on_every_course` kör alla femton i
1280 × 800 och sex av dem i en liten och en bred ruta. Tillsammans tar de 51 s här.

| Bana | Bildrutor | Tid | Dyraste bildruta | Dyraste bild |
| --- | --- | --- | --- | --- |
| 6 Parken | 2 232 | 0:35 | 55 % | 34 % |
| 7 Stranden | 2 945 | 0:47 | 55 % | 28 % |
| 8 Bondgården | 3 005 | 0:48 | 55 % | 24 % |
| 9 Tivolit | 1 841 | 0:29 | 55 % | 40 % |
| 10 Skogen | 3 557 | 0:56 | 55 % | 21 % |
| 11 Gruvan | 2 945 | 0:47 | 70 % | 26 % |
| 12 Vinterviken | 2 441 | 0:39 | 57 % | 23 % |
| 13 Stationen | 1 462 | 0:23 | 59 % | 72 % |
| 14 Fabriken | 2 390 | 0:38 | 55 % | 29 % |
| 15 Verkstaden | 3 608 | 0:57 | 55 % | 26 % |

Tio nya konformansfall, ett per bana, i 800 × 600 strax efter start.

## Det som inte kräver två

Radiobilarna på tivolit, trallorna på stationen och banden i sidled i fabriken är att passa
tiden eller hålla emot, var för sig. Stationens sista godsvagnar står isär 2,6 sekunder efter
att knappen släppts, så den som höll den hinner igenom själv. De små och jagarna utan hatt kan
en hund ta ensam.

## Efter granskning 0043

Granskaren kom fram ensam på stationen, förbi snögubben, upp på bossen via en spärr och upp för
bandet med ett trickhopp (`docs/reviews/0043-tassar-femton-banor.md`). Det som ändrades:

- **Stationen** har inga långa tåg längre. De gick att hoppa över medan de gick. I stället står
  godsvagnar tvärs över spåret, högre än en hund når och ut förbi perrongkanterna. De gula
  knapparna ligger 6 från mitten: med knappen 3 från mitten hann den som höll den igenom ensam
  (testet fann det innan jag flyttade dem).
- **Vinterviken:** snögubben står i en port av isblock, som fågelskrämman mellan höbalarna.
  Bara smalare is räckte inte: det gick att hoppa ut runt snögubben och in igen.
- **En vägg vid markens kant gick att hänga på.** När jag skrev testet som hoppar runt de
  högas portar kom en hund förbi fågelskrämman: den hoppade ut förbi höbalarnas ände, tryckte
  sig in mot deras utsida och blev hängande där, och gick längs väggen till andra sidan. Felet
  låg i spelets regler och fanns i alla femton banor: ett steg upp på 0,3 togs också när en
  vägg på steget genast knuffade av hunden igen. Nu tas steget bara om hunden blir stående på
  det (`world.rs`, `a_wall_at_the_grounds_edge_is_not_hung_on`). Bana 1–5 spelas med samma
  tangenter som förut.
- **Skogen:** gläntorna ligger 6 isär i stället för 3, så raden om att bära varandra stämmer.
- **Bossen:** en spärr räknas bara om den var helt uppe när Storsugaren började köra, och den
  som står på en spärr som är uppe är tillbaka på mötesplatsen. Knappen på taket trycks av den
  hund vars den är, vem som än står bredvid. Yr i nio sekunder i stället för sju, och strömmen
  borta i tolv i stället för nio: boten behövde 3,8–4,0 och 5,3.
- **Banden:** ett hopp strax efter att ha klivit av bandets kant tar bandets fart med sig.
- **De som sover på en knapp** är 0,5 åt var sida i stället för 0,45. Med 0,45 fanns en
  centimeterbred remsa längs knappens kant där fel hund tryckte knappen utan att nudda den som
  sov. Granskaren fann den inte; det nya testet gjorde det.
- **Raderna** på stranden och i fabriken säger nu vem som går först innan någon har gått.

## Efter den andra granskningen

Den andra granskaren fann att rättelserna höll för allt den första kom igenom, och fyra saker
till (`docs/reviews/0043-tassar-femton-banor.md`). Det som ändrades:

- **Bandet** togs fortfarande ensam av en maskin: av bandets sidokant och på igen 32 gånger,
  med tangentbyten varje bildruta. Nu tar den som lämnar ett band som går bandets fart med sig,
  också utan hopp. Granskarens recept är ett test, `a_belt_is_not_got_up_along_its_edge`.
- **Vagnarnas ändar** höll med 0,1 i marginal mot ett hopp ut runt änden och in igen, och inget
  test hoppade. Vagnarna når nu 2 utanför perrongkanten i stället för 0,6, och
  `the_wagons_are_not_jumped_round` hoppar runt dem. Samma test finner en väg när vagnarna
  slutar 0, 0,2 eller 0,4 utanför kanten.
- **Sju fel som testerna släppte igenom** fälls nu: en spärr på väg upp lyfter ingen; en spärr
  som var uppe förra gången räknas inte den här; yr i nio sekunder; steget upp ångras åt alla
  håll; gläntorna prövas längs hela sin längd; strandens, gårdens och fabrikens rader läses av
  ett test.
- **Gårdens rad** säger nu att Lakrits går över bron först, och kommer innan någon står på bron.
- **Testernas rader** säger i ord vad som är fel, också de som förut bara skrev två värden.

## Medvetna fel

De tio felen från första omgången skrevs aldrig ner. De här 47 lades in ett i taget, mina 32
och den andra granskarens 12 med tre till för det som ändrades sist. Alla fälls av ett test
som säger vad som är fel (inte bara av att de inspelade tangenterna slutar stämma). Mina 32:

| Fel | Fälls av |
| --- | --- |
| en vägg gör bossen yr som en spärr gör | `the_boss_and_its_barriers`, `the_boss_takes_two` |
| en spärr går aldrig sönder | `the_boss_and_its_barriers` |
| rosa knapparna bryter strömmen före två träffar | samma |
| tredje takknappen är vems som helst | samma |
| bossen är ofarlig på väg hem | samma |
| strömmen är borta 60 s; 9 s | samma |
| en spärr som kommer upp under körningen stoppar den | samma |
| en spärr som är halvvägs upp när den börjar köra stoppar den | samma |
| en spärr som är uppe går att stå på | samma |
| bara den första på taket räknas | samma |
| högra spärren är 1,2 hög | samma |
| yr i 3 s | samma |
| bossen går på den som står på kanten | samma |
| sorteraren har ingen hatt | `the_hats_are_whose_the_lines_say` |
| den som sover är smalare än sin knapp (0,45) | `a_button_slept_on_is_not_stood_on_beside_the_sleeper` |
| ingen bandfart efter kliv av kanten | `a_belt_that_runs_is_not_outrun` |
| ett steg upp tas fast väggen knuffar av hunden | `a_wall_at_the_grounds_edge_is_not_hung_on`, `the_tall_are_not_got_past_alone` |
| ingen port kring snögubben | `the_tall_are_not_got_past_alone` |
| porten slutar innanför isens kant | samma |
| porten är bredare än snögubben | samma |
| porten är 1,9 hög | samma |
| höbalarna lämnar en väg vid kanten | samma |
| trollets gång är bredare än trollet | samma |
| gläntorna ligger 4,4 isär | `where_one_got_through_alone` |
| vagnarna slutar före, vid eller 0,6 utanför perrongkanten | `the_wagons_are_not_jumped_round` |
| vagnarna är 1,9 höga | samma |
| vagnarna stänger långsamt | samma |
| de gula knapparna ligger 3 från mitten | samma |
| de sista vagnarna står isär 6 s | samma |

Den andra granskarens tolv, och tre till:

| Fel | Fälls av |
| --- | --- |
| en spärr på väg upp går att stå på | `the_boss_and_its_barriers` |
| en spärr som var uppe vid förra körningen räknas | samma |
| yr i 7 s | samma |
| andra takknappen är vems som helst | samma |
| gula ledningen på stationen är på 2,6 s efter knappen | `where_one_got_through_alone` |
| en glipa på 0,75 mellan vagnarna | samma |
| gläntorna är 1,8 isär i bortre änden | samma |
| portens ena isblock är 1,6 långt | `the_tall_are_not_got_past_alone` |
| steget upp ångras bara i sidled | `a_step_up_is_the_same_on_every_side` |
| ett hopp senare än 48 ms efter bandets kant har ingen bandfart | `a_belt_that_runs_is_not_outrun` |
| den som går av ett band tar ingen fart med sig | `a_belt_is_not_got_up_along_its_edge` |
| strandens rad säger inte vem som åker först | `the_lines_say_who_goes_first` |
| fabrikens rad säger fel hund | samma |
| gårdens rad säger fel hund | samma |
| gårdens rad kommer först när någon står på bron | samma |

## Inte gjort

- **Ljud** och **sparade tider** finns fortfarande inte.
- **De som är tagna kommer inte tillbaka** förrän banan börjas om. En som faller efter att ha
  tagit en igelkott möter den alltså inte igen.
- **Bossen har ingen egen musik eller scen** när den är besegrad: den står still, lutar och
  släcker lamporna, och bron åker ut.
- **Stationens bild** är den dyraste för rasteriseringen, 72 % av budgeten (63 % före
  godsvagnarna). Jag har inte letat efter varför den är dyrare än de andra.
- **Två hopp på varandra** når 4,83: den som hoppar från kompisens huvud när kompisen är högst
  upp. Det fanns före de tio banorna och kräver fortfarande två, men det går förbi gungbrädan
  i parken.
- **En tangent till för Lakrits hopp** (tangentbord utan höger Ctrl) finns inte.
