# Arena 31: Skärgården

Ägaren 15 december om nya banor: stora, inte tegel och containrar, ingen enda stor öppen yta att
skjuta över, "lite mer labyrintig hantering med öppna ytor som komplement". Planen han fick:
Fabriken för Utslagning, Djungeln för Zoner, Fjället för Sist kvar och Skärgården för Flaggan. Om
Fjället ville han ha något som går över och under, som en tunnel; Skärgården har en grotta under en
ås som man också går uppe på.

## Vad som byggdes

- **Banan** (`maps::ARCHIPELAGO`, nummer 7): Flaggan, 88 × 60 meter, turas om med Gården match för
  match. Ett rum öppnar på den ena eller den andra efter sitt frö, och Eget rum kan välja den.
  - Havet är golvet, en hand djupt överallt, och man går i det. Öarna är granit en, två och tre
    meter upp, och det mesta av dem är tät tallskog sex meter hög, med tallkronor över kanterna.
    Planlösningen skrivs i `tools/skargarden.py` på ett rutnät om två meter, och halvan skrivs in
    i `maps.rs` mellan två märken (`python3 tools/skargarden.py rust`). `check` söker springor
    och siktlinjer, och `lines a.png` ritar en plan med de längsta linjerna.
  - Var och en börjar på sin hemö i väster, en meter upp, och bär hem flaggan dit. Flaggan står
    mitt på banan på ett skär trettio centimeter upp (ett steg, så att flaggan står på det), med
    en lägre kant om femton centimeter runt det, och fyra rösen 2,4 meter höga i en ring runt
    flaggan. Rösena stänger de diagonala linjerna genom mitten.
  - Tre vägar går från hemön till flaggan:
    - Sundet i norr: nerför en häll från hemöns nordöstra hörn, runt en klippa i vattnet, och
      genom en grotta under åsen på mellanön, åtta meter lång med taket 2,2 meter upp. Den
      kommer ut i viken norr om mitten.
    - Över mellanön: uppför en häll till granithällen två meter upp. Där står en röd stuga med
      vita knutar och dörrar i norr och söder, en klippa framför där man kommer upp, och tallar.
      En slänt går upp på åsen över grottan, tre meter upp, och från åsen går en trappa ner till
      viken. En trappa går också från mellanön ner till viken.
    - Bryggan i söder: två steg ner från hemön, längs bryggan in i ett rött båthus genom
      västra dörren. Inne ligger en båt på golvet, ett steg hög, och lådor med fisk står staplade
      vid norra dörren, där man går ut mot mitten. Över dörrarna, två meter upp, går väggen
      vidare till taket.
  - Hällar söder om bryggan, en meter upp, går runt båthuset till sundet öster om det.
  - Varje väg svänger innan den öppnar sig mot nästa plats. Den längsta fria siktlinjen, öga mot
    öga, är 31,4 meter med platser en halv meter isär, under 32 som på Djungeln
    (`review_0110_the_longest_line_is_under_32_metres`). Ingen linje på 20 meter eller mer når en
    hemö (`tests31::on_the_archipelago_nobody_looks_far`). En klippa står i vikens väg ner till
    mitten, en tallholme mitt i viken, och fisklådorna i båthuset, så att ingen ser snett över
    mitten eller genom båthusets båda dörrar.
  - Ingen kommer upp på klipporna, tallarna eller taken. Den högsta plats man står på är åsen,
    tre meter upp. Klipporna vid åsen blev tallar: från en klippa 4,5 meter hög kom man upp på
    tallarna och gick över hela banan.
- **Bottarna.** Från varje start når de varje plats, flaggan och båda starterna
  (`tests31::the_bots_walk_every_way_of_the_archipelago`). De tar flaggan i mitten och vid var och
  en av vägarnas tolv platser och bär hem den: på 2–20 sekunder och hem på högst 19
  (`tests31::a_bot_brings_the_flag_home_across_the_archipelago`). Från varje plats en figur når,
  med hopp och klättring, kommer den till flaggan och till båda starterna, så ingen fastnar i
  vattnet mellan klipporna (`tests31::from_every_place_of_the_archipelago_...`, med granskning
  0103:s `reach`).
- **Nya utseenden:**
  - Granit (`look::GRANITE`), inget skott går igenom.
  - Tallar (`look::PINES`), som Fjällets granar.
  - Röda bräder (`look::FALU`), som trä för skott och steg.
- **Sidan:**
  - Granit, tallar och stående röda bräder med läkt har egna bilder ur `res/make_textures.py`:
    `granite.png`, `pines.png` och `falu.png`. Havet har `sea.png`.
  - Golvet är havet och blänker. Slänterna ritas som granit.
  - Längs tallarnas kanter mot öppen mark står var femte meter en tallkrona, platt som ett paraply
    i två klungor, ofta på en bit orange stam (`models::pine_top`).
  - Bortom banan ligger låga öar med tallar, ibland en röd stuga och ett vitt sjömärke
    (`models::horizon`, variant 6).
  - Rösena runt flaggan ritas som stenhällar lagda i fyrkant, två i varje varv och varje varv
    på tvären mot det under, med avfasade kanter och en mindre sten överst
    (`props::shape::CAIRN`, polygoner i `res/make_props.py`). De fyller reglernas block till
    högst tio centimeter upp till 2,1 meter, så det som stoppar en figur eller ett skott är det
    som syns (`review_0110_the_cairn_s_stones_fill_its_block`). De gamla formerna i `ting.vyp`
    är byte för byte som förut.
  - Ljuset (tema 11) är en sommarkväll med solen tjugo grader upp i nordväst och varmt ljus.
  - Lilla kartan ritar klipporna och rösena mörka, graniten man går på ljusare ju högre den är,
    och bryggan, trapporna och golven av trä bruna.
- **Tråden** har version 29, eftersom bana 7 är ny.

## Vad det kostade

- `arena.wasm` är 7 262 682 byte (taket 7,4 MB) och regelmodulen 1 101 040 byte. Rösets form
  är 484 trianglar nära och 132 på håll.
- Halvan har 141 solider av 240, och banan 282 av de 512 bottarnas rutnät tar.
- Fem nya fall: `skargarden`, `skargardengrottan`, `skargardenflaggan`, `skargardenboden` och
  `skargardenstugan`. De kostar 73 % av en bilds budget.
- Tallarna längs norra och södra kanten är 3,6 meter höga, inte sex. Med kvällssolen gick ljuset
  annars in genom tallarna och åsen och ut genom banans kant, där sidan inte ritar någon yta
  (`tests18`, `review_0087`). Nu går det ut genom de lägre tallarnas topp, som kastar skugga.
  Ingen kommer upp på dem: åsen rör dem inte.
- I Flaggan följer en bott den andra som bär flaggan bara när den ser den inom 15 meter. Annars
  går den till dennes start för att möta den där. Förut följde den efter runt svängarna utan att
  se den.
- Ändrade tester:
  - Listorna över banor, ljus, gårdar och menyns banor räknar med Skärgården, och Flaggan har två
    banor.
  - Testet av hoppet i frystiden och testerna av gårdarna (`tests`, `review`, `review_0092`)
    står på marken där laget börjar, en meter upp på Skärgården, i stället för på golvet.
  - Testet av sidans modeller hoppar över tallkronorna.

## Det som återstår

- Mot en människa som spelar bra vinner boten sällan på Skärgården: en runda av 25 i granskningens
  prov, mot elva av 32 på Gården (granskning 0110, fynd 2, testet ignorerat). Banan är lång och
  krokig, spelaren är framme vid flaggan en sekund före boten, och boten träffar sämre. Att den nu
  möter bäraren vid dennes start ändrade inte talen.
- En flagga som fallit på åsen över grottan eller i stugans sydöstra hörn når bottarna inte förrän
  den har gått tillbaka till mitten, efter 15 sekunder (fynd 3, testet ignorerat). Båten är nu ett
  steg hög, så den når de.

- Havet har inget eget ljud. Man hör gräs när man går i det.
- Öarnas kanter är raka. Rundade hällar ner i vattnet vore vackrare.
- Bottarna har ett rutnät med en höjd per punkt. Över grottan räknar det golvet under taket, så
  bottarna går genom grottan och upp på åsen på båda sidor om den, men inte över den.
