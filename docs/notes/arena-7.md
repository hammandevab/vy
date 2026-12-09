# Arena 7 – byggagentens noteringar

Grenen `arena-7`. Ägarens beställning, i sammandrag: ett läge med mycket större och öppnare banor,
där man vaknar på olika ställen med en kniv, letar vapen och den som står kvar sist vinner, gärna
med höjd och hus att gå in i och upp i. (Snyggare grafik kommer i en egen gren.)

## Reglerna

- **Spelet** är `mode::LAST`, "Sist kvar". Alla är allas fiender (`State::alone`, `State::foes`):
  skott, granater och assists gäller vem som helst. Ingen butik (`price` och `may_buy` säger nej),
  inga pengar, inget övertagande av bottar. Alla vaknar (`State::wake`) med kniven och full hälsa
  på var sin plats ur banans lista, minst tjugo meter isär. När en enda står kvar är rundan slut
  (`end_alone`), den räknas som en seger (`mvps`) och nästa spel börjar efter tiden mellan matcher.
- **Byn** (`byn.rs`): 144 × 144 meter, byggd med `Free` av färdiga hus (`house`, `cottage`,
  `tower`, `barn`, `warehouse`, `rock`, `fir`), 757 lådor. 16 platser att vakna på och 48 där
  något ligger när spelet börjar, 10 av dem bättre och 29 inne i husen eller uppe. De två på
  torget ligger på stenläggningen (som är fem centimeter hög).
- **Det som ligger** (`drops.rs`): `DROPS` är 48. `loot` väljer ur två tabeller (vanlig och
  bättre); en väst med hjälm och granaterna ligger som vapnen gör och tas bara av den som inte
  har en (`wants_gear`).
- **Ringen** (`storm.rs`): hela planen görs när spelet börjar ur rummets slump: fem steg, var och
  ett står och krymper sedan mot en ny mitt inne i den förra, till 55, 30, 15 och 6 meter och till
  ingenting. Varje sekund skadar den den som står utanför (1, 2, 4, 7, 10, 15) rakt igenom västen;
  vapnet heter `weapons::STORM` och ingen har slagit ut den det slår ut.
- **Vägarna** (`ways.rs`, `ways_byn.rs`): 653 platser och 4 109 vägar mellan dem, skrivna av
  `examples/ways.rs` och prövade av testerna (filen är vad banan ger, varje plats når varje annan,
  längderna står bredvid vägarna). Hur långt varje plats är från ett mål räknas med hinkar per
  decimeter (`fill`); rummet minns tolv mål.
- **Bottarna** (`go_alone`, `wanted_drop`, `step_alone`): går in i ringen, efter den de nyss
  tappade ur sikte, till det de vill ha inom fyrtio meter, annars runt i ringen. En bot med bara
  kniv går inte efter någon längre bort än sex meter. Att gå rakt mot något prövas med en linje
  strax över knäna och en vid huvudet (en linje vid midjan gick genom fönster), och en plats en bot
  fastnar på väg mot hoppas över tills den står vid en plats. En bot ser ingen längre bort än
  sjuttio meter och ser sig om mer sällan ju längre bort den närmaste står.
- **Trådformatet** är version 8: huvudet bär ringens plan och hur många som vaknade. CI:s två
  rumsprov väntar sig 8.

## Vad ett rum kostar på servern

Det första provet av ett rum med Sist kvar (`crates/vy-room/tests/arena.rs`, tio sekunder i taget
som när alla spelare har varit borta) tog alla 100 miljoner bränsle i en begäran: rummet gick
sönder. Byn har fem gånger så många lådor som de andra banorna och vägar genom husen. Det som är
ändrat för att det ska rymmas, och testet som håller att svaren är desamma:

| Ändring | Gäller | Test |
| --- | --- | --- |
| Heltalsroten börjar från en gissning ur antalet bitar i stället för från talet | alla banor | `isqrt_is_the_root_rounded_down` |
| En siktlinje frågar bara lådorna i de rutor av registret den går genom | alla banor | `a_line_of_sight_through_the_index_is_what_asking_every_solid_says` |
| Ett skott likaså, i listans ordning | alla banor | `a_shot_through_the_index_crosses_what_asking_every_solid_crossed` |
| En granat i luften frågar sin rutas lista | alla banor | `a_grenade_through_the_index_flies_as_asking_every_solid_had_it` |
| En sträcka (`run`) frågar bara de lådor dess linje kan komma nära | alla banor | `a_run_asks_few_solids_and_finds_what_asking_all_found` |
| Ett finare register (tre meter) för frågor om en enda plats | rummet (`fine`) | `the_fine_index_changes_no_answer` |
| Vägarnas avstånd med hinkar och färdiga längder | Byn | `the_ways_to_each_goal_are_as_asking_every_place_found_them` |
| Rummet byggs med profilen `room`, för fart | rummet | samma bytes som reglerna hemma |

Bottarnas ändringar ovan (siktgränsen, takten, att fastna mindre) gäller bara Sist kvar; de andra
spelens bottar och guldbilder är som förut. Efteråt, och med granskningens fynd 3 rättat: tio
sekunder på Byn kostar 22,1–28,6 miljoner i tio rum med olika slump (gränsen är en tredjedel,
33,3), och i de andra spelen 19,1 miljoner (23,4 förut). Reglernas tester tar 17 sekunder i
stället för 45.

## Sidan

- Menyn har tre spel; öppna rum för Sist kvar heter `SIST`. Byn spelas bara i Sist kvar.
- `alone_hud`: kartan uppe till vänster med ringen och nästa ring, hur många som står kvar, när
  ringen krymper och hur många spelaren har slagit ut, och utanför ringen en lysande kant och en
  rad om hur långt in den är med en pil. `table_alone`: en lista, de som står först. Butiken öppnas
  inte, och den som är ute följer vem som helst och tar inte över någon.
- `three.rs`: bilderna gräs, löv, hö och sten (`res/make_textures.py`), Byns ljus (en klar
  sommardag), kullar och granar bortom muren (två granar om två lådor där det var tre om fyra, för
  bildens kostnad), ringen som violetta stavar (dold när den är vidare än banan), västar och
  granater på marken. Stora utseenden delas i två modeller (`LOOK_PARTS`) så att ingen bild går över
  det en bild får kosta.
- Fem nya konformansfall: torget, tornets utsiktsplats åt två håll (det ena med blicken ner, efter
  granskningen), utanför ringen och ställningen. De kostar 59–60 % av en bilds bränsle och 24–52 %
  av vad den får kosta att rita. Startmenyns fall är ändrade (tre spel).

## Storlek

- Sidan: 385 309 → 427 458 byte (+11 %). SPEC-13.1.4 (kall start) är redan öppen; det är ägarens
  beslut, som för Arena 5.
- Rummet: 338 319 → 506 306 byte. Det körs bara på servern, där gränsen är 4 MiB.

## Efter granskningen (0058)

- **Fynd 1, bilden från utkiken.** Nästan allt det kostade var skuggkartan: Byns sol stod snett
  (azimut 48 grader), så varje lång vägg, väg och tak låg snett i kartan och fick en ruta över en
  stor del av den (SPEC-9.3.3). Med solen nästan rakt i söder (`sun_dir` 0,05; 0,84; −0,54 i
  `three::weather`) ligger byns ytor längs kartans axlar. Från utkiken, åtta håll med blicken ner,
  kostar bilden nu 22–54 % i sju fönster (förut 84–100 %, och tre av åtta kapade i 1280 × 800).
  Granskarens test håller de nya mätningarna, och det nya fallet `arena-1366x768@1-utkik` är den
  dyraste utsikten (52 %). Bilderna ser ut som förut, med skuggorna mot norr.
- **Fynd 2.** Ringens skada (en träff av figuren på sig själv) ger inte märket för en egen träff, och
  ingen röd prick visar en riktning för den (`Client::hurt_self`).
- **Fynd 3.** `next_event` frågar inte efter lagen där var och en är för sig, och svarar med nästa
  millisekund när högst en står kvar, som `tick`.
- **Fynd 4.** En nykomling under utdelningen vaknar på den plats som ligger längst från alla som står
  (`home`), och den vars plats den tar räknas bort ur `woke` (`unseat`).
- **Fynd 5.** Varje hus har en plats vid bordet i rummet nere (`mark(a, -24, 28, 0)`); vägarna är
  skrivna om (653 platser, 4 109 vägar). Alla ställen nås från sin närmaste plats.
- **Fynd 6.** Ett spel med en enda slutar, vunnet av ingen, när någon mer finns i rummet.
- **Fynd 7.** Segrarna räknas över rummets spel; de nollas när värden byter spel.
- **Smått.** Texten om västen säger vad reglerna gör; mellan spelen står "nästa spel om" och tiden;
  utkiken står nio meter upp i `byn.rs`; menyn sparar banan för Sist kvar (version 3 av det som
  sparas) och visar inte rutan för att ta över bottar där; byggskriptets kommentar är rättad; och
  `tools/test_modules.sh` prövar reglerna också utan `fine`, som sidan har dem.
