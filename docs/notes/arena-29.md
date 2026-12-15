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
    trappa och gångar mellan dem), söderut till ett tempel (en pyramid i tre avsatser om 1,2 m och
    två rasade murar), och österut till en ficka med en klippa framför mitten.
  - Mitten är en glänta, 22 × 18 meter, med en klippa i hjärtat och en mur av en ruin på var sida
    om den, tvärs över vägarna norrut och söderut.
  - Norr om mitten finns floden med en bäck, en spång och stenar. Söder om den slingrar sig en
    ravin. På den andra halvan är det tvärtom, eftersom banan är vriden ett halvt varv.
  - Varje stig svänger innan den öppnar sig mot nästa plats. Den längsta fria siktlinjen, öga mot
    öga, är 30,6 meter, och ingen linje på 20 meter eller mer når in i ett läger
    (`tests29::on_the_jungle_nobody_looks_far`).
  - Zonerna ligger på försvararnas halva: A på gården framför templet, B i byn. Bottarnas vägar dit
    är 29 och 33 rutor för försvararna och 99 och 89 för anfallarna
    (`tests29::the_defenders_reach_the_zones_first_and_both_are_as_far`).
- **Nya utseenden:** djungelns täta block (`look::JUNGLE`, inget skott går igenom) och vatten en
  hand djupt (`look::WATER`, fem centimeter, man går i det). Hyddorna är trä med halmtak, templet
  sandsten.
- **Sidan** ritar djungelns block med en egen bild, blad i tre lager, och trädkronor längs de
  kanter som möter öppen mark: var femte meter en rund krona som lutar ut över stigen, ibland en
  på en stam, högre (`models::canopy`). Kronorna står över sex meter, där ingen står i reglerna.
  Bortom banan står höga lövträd och låga kullar (`models::horizon`, variant 4).
- **Tre nya bilder** ur `res/make_textures.py`: `jungle.png` (bladen), `forest.png` (jord och
  fallna löv, golvet) och `water.png` (bäcken).
- **Ljuset** (tema 9): solen högt i en fuktig dis, varmt ljus och gröna skuggor, strålar genom
  bladen.
- **Tråden** har version 27, eftersom bana 5 är ny.

## Vad det kostade

- `arena.wasm` är 7,12 MB (taket 7,4) och regelmodulen 967 kB.
- Halvan har 102 solider av 240.
- Kronorna gjorde att en del av djungeln tog 102 % av en bilds budget att bygga. Nu är de färre (var
  femte meter i stället för var fjärde, fem sidor i stället för sex) och väger mer i
  `models::look_weights`, så djungeln byggs i fem delar. De tre fallen kostar 72–74 %.
- Tre nya fall (`djungeln`, `djungelntemplet`, `djungelnbyn`), och alla fall om för trådens version.
- Testerna för en karta per spel, ljusen, gårdarna och menyns banor räknar med Djungeln. Testet av
  sidans modeller hoppar över kronorna, som inte ligger längs axlarna.

## Det som återstår

- Vatten har inget eget ljud. Man hör gräs när man går i bäcken.
- Buskarna är `look::LEAVES`, granbarr, som på Gården. Breda blad passar djungeln bättre.
- Mer detaljerade föremål (lianer, stockar, statyer i templet), som ägaren sa kommer senare.
- Bottarna har ett rutnät med en höjd per punkt, så de går inte upp på hyddorna och avsatserna (som
  balkongerna på Fabriken).
