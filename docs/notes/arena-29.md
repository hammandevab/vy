# Arena 29: Djungeln

Ägaren 15 december: nya banor ska vara stora och inte återanvända miljön med tegel och containrar,
utan till exempel "en djungelmiljö". Och om Fabriken: "vi inte kan ha en enda stor öppen sniperyta
... lite mer labyrintig hantering med öppna ytor som komplement likt hur alla andra spel bygger
banor". Planen han fick: Fabriken för Utslagning, Djungeln för Zoner, Fjället för Sist kvar och
Skärgården för Flaggan.

## Vad som byggdes

- **Banan** (`maps::JUNGLE_MAP`, nummer 5): Zoner, 96 × 80 meter, turas om med Varvet match för
  match. Ett rum öppnar på den ena eller den andra efter sitt frö, och Eget rum kan välja den.
  - Djungeln är ett block sex meter högt överallt utom där stigar och gläntor är huggna genom den.
    Planlösningen skrivs i `tools/djungeln.py` på ett rutnät om en meter (`cut` hugger, `fill`
    låter stå kvar). `python3 tools/djungeln.py plan.png` ritar den, `check` söker springor som
    testet, och `rust` skriver halvan till `maps.rs`.
  - Från varje läger går tre stigar: norrut till en by med tre hyddor på pålar (golv 2,5 m upp, en
    trappa och gångar mellan dem; hyddan vid trappan har en dörr i bakväggen mot gången), söderut till ett tempel (en pyramid i tre avsatser om 1,2 m och
    två rasade murar), och österut till en ficka med en klippa framför mitten.
  - Mitten är en glänta, 22 × 18 meter, med en klippa i hjärtat och en mur av en ruin på var sida
    om den, tvärs över vägarna norrut och söderut.
  - Norr om mitten finns floden med en bäck, en spång och stenar. Bäcken svänger norrut in i
    djungeln innan halvans kant. Söder om mitten slingrar sig en ravin, och stigen österut från
    templet går ner i den. På den andra halvan är det tvärtom, eftersom banan är vriden ett halvt
    varv.
  - Varje stig svänger innan den öppnar sig mot nästa plats. Den längsta fria siktlinjen, öga mot
    öga, med ändarna flyttade en kvarts meter åt gången, är 32,0 meter
    (`review_0107_the_longest_sightlines`), och ingen linje på 20 meter eller mer når in i ett läger
    (`tests29::on_the_jungle_nobody_looks_far`).
  - Zonerna ligger på försvararnas halva: A på gården framför templet, B i byn. I A står två
    rasade murar, en staty och en fallen pelare, i B en trave lådor och en vedtrave. Försvararna går
    28 meter till var zon, anfallarna 99 till A (norrut genom ravinen) och 101 till B
    (`review_0107_the_ways_to_the_zones`).
- **Nya utseenden:** djungelns täta block (`look::JUNGLE`, inget skott går igenom) och vatten en
  hand djupt (`look::WATER`, fem centimeter, man går i det). Hyddorna är trä med halmtak, templet
  sandsten.
- **Sidan** ritar djungelns block med en egen bild, blad i tre lager, och trädkronor längs de
  kanter som möter öppen mark: var femte meter en rund krona som lutar ut över stigen, ibland en
  på en stam, högre (`models::canopy`). Kronorna går ner till 5,5 meter, över det högsta huvudet
  som står (5,4 meter, på templets topp), så de döljer inget som reglerna visar.
  Bortom banan står höga lövträd och låga kullar (`models::horizon`, variant 4).
- **Tre nya bilder** ur `res/make_textures.py`: `jungle.png` (bladen), `forest.png` (jord och
  fallna löv, golvet) och `water.png` (bäcken).
- **Ljuset** (tema 9): solen högt i en fuktig dis, varmt ljus och gröna skuggor, strålar genom
  bladen.
- **Tråden** har version 27, eftersom bana 5 är ny.

## Vad det kostade

- `arena.wasm` är 7,12 MB (taket 7,4) och regelmodulen 968 kB.
- Halvan har 111 solider av 240.
- Kronorna gjorde att en del av djungeln tog 102 % av en bilds budget att bygga. Nu är de färre (var
  femte meter i stället för var fjärde, fem sidor i stället för sex) och väger mer i
  `models::look_weights`, så djungeln byggs i fem delar. De tre fallen kostar 72–74 %.
- Tre nya fall (`djungeln`, `djungelntemplet`, `djungelnbyn`), och alla fall om för trådens version.
- Testerna för en karta per spel, ljusen, gårdarna och menyns banor räknar med Djungeln. Testet av
  sidans modeller hoppar över kronorna, som inte ligger längs axlarna.

## Det som återstår

- Bottarna tog sällan en zon på Djungeln, i 3–12 rundor av 360 i granskningens prov mot 52 på
  Varvet (granskning 0107, fynd 2). Det är rättat; se sist.

- Vatten har inget eget ljud. Man hör gräs när man går i bäcken.
- Buskarna är `look::LEAVES`, granbarr, som på Gården. Breda blad passar djungeln bättre.
- Mer detaljerade föremål (lianer, stockar, statyer i templet), som ägaren sa kommer senare.
- Bottarna har ett rutnät med en höjd per punkt, så de går inte upp på hyddorna och avsatserna (som
  balkongerna på Fabriken).

## Efter Arena 31: zonerna på Djungeln

När en zon togs gick alla försvarare dit längs Djungelns långa stigar och kom fram en och en.
Anfallarna slog ut dem och vann på att alla var ute, aldrig på zonen (granskning 0107, fynd 2).
Nu (`bot::zone_post`, granskning 0112):

- **Försvararna:**
  - De som står vid zonen som tas försvarar den.
  - Av de andra går varannan över, räknat efter platsen i laget. Det är en verklig hälft vid båda
    zonerna och i varje match, inte alla eller ingen.
  - Den siste i laget går alltid.
  - Resten håller sin egen zon, också när två anfallare kommer.
  - Tas båda zonerna på en gång håller var och en sin egen.
- **Anfallarna** går till zonen laget håller på att ta och hjälper till att hålla den.

**Mätningen**, i granskningens prov över tio frön:

- **Tagna zoner:** anfallarna tar en zon i 42 rundor av 360 på Djungeln (förut 7) och i 75 på
  Varvet (förut 52), vid mellersta skickligheten och testets tre frön.
- **Vunna rundor:** anfallarna vinner 37–42 % av rundorna på Djungeln och 50–55 % på Varvet.
- **Testerna:** `review_0107_the_zone_game_of_bots_against_varvet` är grönt, och
  `review_0112_the_zone_game_over_ten_seeds` håller att varje tre frön i rad ger minst 18.
- **Prövat och borttaget:** att räkna anfallarna längs vägen i stället för fågelvägen ändrade
  ingenting.
