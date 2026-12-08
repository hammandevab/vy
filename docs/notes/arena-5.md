# Arena 5 – byggagentens noteringar

Grenen `arena-5`. Ägarens beställning, i sammandrag: banor så trånga att man inte kommer fram på
sina ställen och balkar som svävar (bara zonerna skulle vara trånga); Ctrl+D+W stänger hela Arena;
fler vapen; granska ett vapen eller en kniv; en liten bild i butiken av vapnet pekaren står på; tre
snyggare knivar för 1–400 $ som man har kvar hela rundan; plocka upp vapen som tappas när en
spelare dör, som i spelet Arena följer; granatskadan i tabellen.

Det jag sa till ägaren innan jag började: banorna får två tester, inget får sväva och ingen passage
får vara smalare än ungefär en och en halv meter; fyra nya vapen (revolver, automatkarbin, lätt
kulspruta, jaktgevär med kikare); granska på F; tre knivar för 100, 250 och 400 $, samma skada,
kvar rundan ut även om man dör; den som dör tappar sitt bästa vapen, man går över det för att ta
det om platsen är tom, E byter och G släpper; granatskadan i en egen kolumn. Ctrl+D+W gick inte att
återskapa headless, och jag frågade vad som syns (se nedan).

## Banorna

- **`tests4.rs`.** `nothing_on_a_map_hangs_in_the_air`: varje sak över golvet har något under sig
  (eller som går in i den) eller en sida mot sin sida, inom en meter från båda ändarna av sin
  längre sida. `no_way_is_too_narrow_to_go_through`: två saker i vägen (från under ett steg till
  över ett huvud), lika höga någonstans, står ihop (högst 5 cm isär) eller minst 1,5 m isär; två
  hörn mäts som den större av de två gliporna, för en figur är fyrkantig. En glipa där något annat
  står räknas inte, och inte heller en mellan två saker som ett hopp tar en upp på (högst 1,25 m).
  Samma sak gäller mot golvets kant. Ett tredje test visar att de två hittar det de är till för.
- **Det de hittade**, rättat: balken på Bangården hängde på en mast som inte stod under den (nu en
  portal mot muren, en mast i var ände); överliggarna i Ruinens mur låg 20 och 40 cm över den lägre
  murbiten; lyktornas armar på Hamnen stack ut 1,7 m; röret i Lagrets hall satt 20 cm från väggen;
  på Borgen var det en springa på en meter mellan muren norr och söder om borgen och borgens hörn
  (muren står nu mot hörnet: att flytta den utåt öppnade en siktlinje mellan startgårdarna, som
  granskningstestet för gårdarna fångade); ställverket på Bangården stod en halv meter från det
  andra spåret längs hela trappan; och ett femtiotal lådor, kärror, block, bänkar och lyktor stod
  20–140 cm från en vägg. Det som stod nära en vägg står nu intill den.
- **Bangården** låg på gränsen för hur korta botarnas rundor får vara (17–36 av 120 under 15 s
  med olika slump, gränsen är 24). Nästan alla snabba första träffar kom mitt på banan, där
  luckorna i det andra spåret, här och vänt, ser in i varandra. Sliprar staplade två meter höga
  mitt emellan tar bort det: 11–23 med fem olika slumpar. Exemplet `rounds` tar en tredje siffra
  för en annan slump.

## Reglerna

- **Vapnen.** Nummer 7–10: revolver (pistol, 600 $, 86 i skada, 400 ms mellan skotten),
  automatkarbin (3 100 $, 33, 90 ms, mindre spridning och rekyl än karbinen), lätt kulspruta
  (5 200 $, 32, 80 ms, 100 skott, 3,8 m/s), jaktgevär (1 700 $, 88, 1 250 ms, 4,7 m/s, kikare med
  spridningen 10). Kikaren är ett mått på varje vapen (`Weapon::scope`, `weapons::scoped`);
  granaten är vapen nummer 11.
- **Knivarna.** `weapons::blade`, köps som `gear::BLADE + 1..=3`. `Figure::blade` sätts till 0 när
  en runda börjar och inte annars; den skär som kniven.
- **Vapen på marken** (`drops.rs`). Tolv platser; det som legat längst ger plats. Den som slås ut
  tappar sitt långa vapen, eller pistolen; ett köpt vapen lägger det gamla på marken; `Input::Drop`
  släpper vapnet i handen 0,9 m framför figuren om där är plats och fritt, annars vid fötterna;
  `Input::Pick { id }` tar ett vapen inom 1,2 m (och en meter upp eller ner), till en tom plats eller
  i utbyte. Rummet har inga tick och ser inte figuren gå över vapnet: sidan frågar av sig själv när
  figuren står vid ett vapen den inte har något av (inte ett den själv släppt), och botarna tar ett
  när de tänker. En figur som överlever rundan behåller det den har, också när den släppt pistolen,
  som i spelet Arena följer.
- **Granatskadan.** `nade_round` och `nade_match`, räknade av `State::dealt_by_nade`; de ingår i
  `dmg_*` som förut.
- **Botarna** köper automatkarbinen i stället för karbinen var tredje gång de har råd, och höjer
  kikaren på båda gevären med kikare.
- **Trådformatet** är version 6: varje figur bär sin granatskada i matchen och sitt knivslag,
  svaret vapnen på marken, frågan Drop och Pick. CI:s två rumsprov väntar sig 6.

## Sidan

- `arms.rs`: varje vapen och kniv som lådor och runda stänger, också vridna lådor. Modellerna
  byggs av dem, och butikens bild är samma bitar sedda från sidan, så de kan inte skilja sig. De
  gamla vapnen är exakt som förut. De nya vapnen och knivarna byggs efter det den första banan
  behöver, med granaterna, så sidan ber om sitt rum lika tidigt som förut.
- `shop.rs`: sex grupper i ett rutnät; en siffra väljer grupp, en till köper, 0 går tillbaka;
  klick köper; det som redan finns står som "har". Butiken ryms under raden mitt på skärmen.
- `keys.rs`: två nya saker, Granska vapnet (F) och Släpp vapnet (G), sist i listan så att
  tangenter sparade förut kommer tillbaka till sina saker. F var tidigare en andra knapp för att
  skjuta: i en sparad uppsättning där den står kvar där granskar den nu i stället.
- Granskningen (`three::inspected`, 2,6 s): vapnet förs upp och vrids så att vänster och sedan
  höger sida syns; kniven snurras två varv. Ett skott, en omladdning, ett byte, siktet eller ett
  släpp avbryter.
- Vapen på marken ritas på sidan, vart och ett åt sitt håll. Står figuren vid ett vapen av ett
  slag den har står det på skärmen vilken tangent som byter.
- Tabellen har kolumnen granatskada; vapnets namn i handen står efter skotten hur många siffror
  de än har (100 / 200 sköt förut över namnet), och kniven heter efter sitt slag.
- Ljud: ett skott för vart och ett av de fyra nya vapnen, och ett för att ta upp och släppa ett
  vapen. Ljuden räknas nu från vapnen (`cue::STEP = SHOT + WEAPONS.len()`).
- Fem nya konformansfall: butiken med bilden, vapen på marken, kulsprutan i handen, granskningen
  och den böjda kniven.

## Ctrl+D+W

Headless gick det inte att få sidan att stanna med Ctrl, D och W nedtryckta i 420 frames på alla
sex banorna och i tre fönsterstorlekar (största frame 66 % av budgeten). Medan musen är låst är en
tangent med Ctrl sidans (SPEC-F.3.1), så Ctrl+W ska inte stänga fliken. Det som återstår är att
låset inte hölls i det ögonblicket, eller att något stannade i fönstret. Jag har frågat ägaren vad
som syns; en rättning i klienten är en egen granskning och en ny release med hans ja.

## Efter granskningen (`docs/reviews/0055-arena-5.md`)

- **Fynd 1.** Rummets prov `the_module_and_the_rules_give_the_same_bytes_with_zones_grenades_and_a_host`
  spelar fem minuter i stället för fyra: zonrundan på Lagret går de två minuterna tills värden byter
  spel, och med Arena 5:s banor och vapen tog den andra rundan av det andra spelet slut strax efter
  fyra. Proven ger samma bytes som förut; bara längden är ändrad.
- **Fynd 2.** Skottljudet kläms till det sista vapnet i stället för till nummer 6, för spelarens egna
  skott och för de andras: de fyra nya vapnen hörs med sina egna ljud.
- **Fynd 3.** `Figure::armed_hand`: när det handen höll är borta tar figuren det långa vapnet, annars
  pistolen, annars kniven, efter ett kast, när en runda börjar och när ett vapen faller. Sidan gör
  samma efter ett kast, och ritar ingenting för det som inte är ett vapen.
- **Fynd 4.** Kartprovet räknar bara det som står på den höjd två saker delar som något som fyller
  glipan mellan dem; vagnen under två containrar gör det inte. Det hittade tre ställen, nu rättade:
  containrarna på två hopkopplade vagnar på Bangården står ihop, lådan vid den täckta vagnen räcker
  fram till den, och kiosken på Kvarterets torg står en och en halv meter från den låga muren.
- **Fynd 5** är ägarens beslut: sidan är 9 % större och kompileras 9–10 % långsammare än förut.
- **Fynd 6.** Med fynd 4:s ändringar på Bangården klarar banan provets gränser med alla trettio
  slumpar, och granskarens prov körs nu som de andra.
- **Fynd 7.** I ett fönster som är minst 1 000 bildpunkter brett står bilden bredvid grupperna, och
  butiken står under raden mitt på skärmen från 720 bildpunkters höjd. I ett smalt fönster är
  grupperna två i bredd under 720, och bilden faller bort där den inte ryms.
- **Fynd 8.** Bara F på skjutandets andra plats, där ett nytt spel hade den, blir granskning; den som
  själv lagt F först behåller den.
- **Smått.** Står spelaren på sitt eget släppta vapen säger skärmen att E tar upp det igen.
  Butikens ord står en sak per rad, med decimalkomma. Testhjälpen `is_shot` räknar alla vapnens
  skott.

Granskarens tester är alla gröna och inga ignoreras.
