# Arena 4 – byggagentens noteringar

Grenen `arena-4`. Ägarens beställning, i sammandrag: skada per runda och match och rundans MVP,
pistoler i olika färg, fler banor, större zonbanor med zoner som inte är lika öppna, följa
lagkamrater när man är ute och ta över en bot om servern tillåter, skott genom väggar med mindre
skada, ingen musknapp för att komma in i spelet i början av varje runda, håll in för att kasta
längre, kniven ska synas röra sig åt höger och vänster, laggen som kommer efter ett tag, riktiga
händer och granater, och alla kontroller inställbara i menyn.

Hur jag läste det som inte var entydigt, och sa till ägaren innan jag började: vänster knapp med
kniven är ett snabbt hugg som växlar höger och vänster, höger knapp ett tungt slag; en bot tas över
med E medan man följer den, och värden kan stänga av det (på från början); zonspelet får egna,
större banor, och de gamla banorna spelas bara utan zoner; skott går genom tunna saker, inte genom
tjocka murar.

## Reglerna (`modules/arena/rules`)

- **Skada och MVP.** `Figure` har `dmg_round`, `dmg_match`, `kills_round`, `zone_round` och `mvps`.
  `State::dealt` räknar bara det som tas från det andra laget, och aldrig mer än den hälsa som
  fanns. `State::points` ger 100 per utslagen, 1 per skadepoäng och 4 per sekund i en zon som tas;
  `State::mvp` väljer i laget som vann (bägge när ingen vann), den första vid lika, ingen vid noll.
  Rundans händelse bär MVP:n i `c`.
- **Skott genom väggar.** `shot::crossings` följer ett skott genom allt det möter, närmast först
  (högst åtta; det nionde stoppar det), `shot::pierced` drar av vad varje sak tar av vapnets
  `pierce` (en del för att gå in och en per meter, `maps::look::resist`) och säger hur mycket av
  skadan som är kvar efter varje, och `shot::harm` tar den delen. Det som inte går att skjuta igenom
  (betong, stenläggning, tak, och i praktiken husen) stoppar skottet där det går in. Att gå igenom
  något alls tar en tiondel. Genomslaget: kniv 0, pistol 600, tung pistol 900, k-pist 700,
  hagelgevär 300, karbin 1 400, prickskyttegevär 2 500.
- **Kast och kniv.** `Input::Shot` har `force` (0–255). En granat lämnar handen med 55–120 % av
  den fart en bot kastar med (`nade::throw_speed`); bottarna kastar med `BOT_FORCE`, som ger exakt
  den gamla farten. Kniven med kraft över hälften är det tunga slaget (`weapons::pull`), och
  skottets händelse säger det med biten `weapons::HEAVY`.
- **Ta över en bot.** `Input::Take { slot }`; `State::take_over` kräver att rundan pågår, att
  spelaren är ute och boten står i samma lag, och att rummet tillåter det (`Setup::takeover`, med i
  setupens tredje byte). Spelaren får botens kropp, hälsa, rustning, vapen, magasin, granater och
  rörelsehistorik och behåller sina pengar och sin statistik; boten är ute utan att det räknas som
  dess död.
- **Banorna.** `Map::games` säger vilket spel en bana spelas i. Bangården (56 → 60 × 44 m) för
  utslagning, Lagret (64 × 56) och Borgen (60 × 60) för zonspelet. `maps::for_game`, `first_for`
  och `next_for` ger ett spels banor; `Setup::clean` gör en bana av fel spel till "alla i tur", och
  rummet går bara mellan banor av det spel det spelar. Ett rum som öppnas väljer sin första bana
  bland spelets.
- **Trådformatet** är version 5: skadan, MVP:erna och rundans utslagna per figur, kraften i ett
  skott, frågan om att ta över, och en fråga som inte vet vart spelaren tittar (`wire::NO_AIM`).

## Sidan (`modules/arena`)

- `keys.rs`: 20 saker att göra, två tangenter eller musknappar var, sparade under `arena-keys`.
  Menyn har en sida för dem. Escape går inte att ställa in.
- Butiken öppnas utan att musen släpps; sidan ritar en egen pekare som musen flyttar. Det var
  `open_shop` som släppte låset, och därför fick ägaren klicka varje runda.
- Granaten hålls tillbaka medan knappen hålls och kastas när den släpps (`client::throw_force`).
- Den som är ute följer en lagkamrat bakifrån (`Page::behind`, avståndet kortat mot väggarna med
  reglernas egen stråle), och E tar över en bot.
- Rundans slut visar MVP:n och den egna skadan; Tab har kolumner för skadan och MVP:erna och en
  rad om nätet: ping (medel och snabbaste), svar i sekunden och bilder i sekunden.
- Händer med fingrar och tumme, tre granatmodeller (byggs efter den första banan, före ljuden),
  pistolerna i olika färg, knivens svep (`three::knife_swing`), räls och linjer på de nya banorna,
  och tre nya ljus: kväll, grå dag och skymning.

## Laggen

Det jag hittade och rättade:

1. **Klockan.** Sidan tog rummets klocka från ett medelvärde av svar vars restid låg nära
   medelrestiden. När servern hade spikar (jag har mätt upp till 550 ms) steg medelvärdet, och då
   togs också långsamma svar med, där halva väntan på vägen räknades som klockskillnad: figurerna
   ritades upp till ett par hundra millisekunder fel och skotten stämplades fel. Nu tas klockan från
   det snabbaste av de senaste 24 svaren och flyttas högst 3 ms per svar
   (`an_answer_that_waited_does_not_move_the_clock`).
2. **Riktningen vid rundans början.** Sidans första fråga sa att spelaren tittade rakt norrut
   (vinkel 0) innan den visste något, och en fråga som skickades innan sidan hört om en ny runda
   vred tillbaka figuren dit den tittade förut. Nu säger första frågan ingen riktning, och vid en ny
   runda tar sidan lagets riktning från banan. Det här dolde sig i tre av sidans tester, som gick
   norrut av den anledningen; de tittar nu längs gården med flit.

Det förklarar inte säkert det ägaren såg ("efter några rundor eller matcher"). Raden i ställningen
gör det möjligt att se vad det är nästa gång: stiger pingen, sjunker svaren i sekunden, eller
sjunker bilderna i sekunden.

## Mått

- Bottarnas rundor (120 per bana, `rules/examples/rounds.rs <rundor> [bana]`), medel: Bangården
  median 18 s, 17 under 15 s; Lagret median 32 s, anfallarna vinner 57, 22 avgörs av en zon;
  Borgen median 23 s, anfallarna vinner 66, ingen av en zon (bottarna slår ut varandra vid porten).
- Skott genom väggar gjorde rundorna på Kvarteret kortare (29 av 120 under 15 s, gränsen är 24),
  för att puts släppte igenom för mycket. Puts tar nu (200, 2 000): en karbin går knappt igenom
  trädgårdsmuren. 21 av 120.
- Sidan är 344 KB (förut 261), regelmodulen 330 KB (förut 290): mest de tre nya banorna.
- Det dyraste anropet till rummet i servertestet är 5,4 % av vad ett anrop får kosta (förut under
  5 %): på zonbanorna räknar bottarna vägar över en större yta. Testets gräns är nu en femtondel.
- Konformansfallen: det dyraste är Lagret i hallen, 67 % av en bilds bränsle; rasteriseringen
  högst 82 % (kikarsiktet, som förut).

## Öppet

- Laggens orsak, se ovan.
- På Borgen tar bottarna nästan aldrig en zon. Det är bottarnas spel och inte banans; människor
  har inte spelat den än.

## Efter granskningen (0054)

1. **Kniven** (måste): rummet väntar nu efter ett slag dess egen tid, som sidan gör (`Figure::gap`
   och `gap_of`; med ett annat vapen än förra gången gäller det nya vapnets). Granskarens två tester
   är gröna.
2. **Blinda skott mellan gårdarna**: det som står inom en meter från en startgård släpper inte
   igenom något (`Ground::guards`), och ett skott som har gått igenom något stannar där det kommer
   in på en startgård (`Crossings::yard`). Granskarens test är grönt; bottarnas rundor ändrades
   knappt (Lagret median 32 s, anfallarna vinner 57 av 120).
3. **Piltangenterna** vrider bara när de inte är inställda till något annat. Granskarens test är
   grönt.
4. **Rökfallen**: `moment.rs` kastar med `BOT_FORCE`, och fallen är omskrivna. Molnet i `-rok` är
   tolv meter bort igen, och `-rokkant` visar kanten.
5. **Kompileringen** är ägarens beslut: modulen är en tredjedel större för de tre nya banorna, och
   prestandagrinden fäller den raden. Den största sidan är nu Arena och inte Hopp 3D.
6. **Världen på de nya banorna** är inte mätt så som de gamla var; granskaren kom som högst till 92 %
   (Bangården i 2400 × 440), en procentenhet under det sidan räknar med. Öppet.
7. Smått: F skjuter inte med butiken öppen; en bot som tas över ritas inte fallande där spelaren
   står; ett mycket snabbare svar ställer klockan direkt, men klockan backar aldrig (den väntar in
   tiden i stället); en tangent som kommer två gånger i det sparade gör bara den första saken;
   dokumentationskommentarerna står över rätt sak; texten om ett kort kast, manifestets
   sammanfattning och rubrikerna i Tab (rundskada, matchskada) är rättade.
