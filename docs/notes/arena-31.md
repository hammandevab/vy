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
      västra dörren. Inne ligger en båt på sina bockar, och man går ut genom norra dörren mot
      mitten.
  - Hällar söder om bryggan, en meter upp, går runt båthuset till sundet öster om det.
  - Varje väg svänger innan den öppnar sig mot nästa plats. Den längsta fria siktlinjen, öga mot
    öga, med platser varannan meter, är under 32 meter som på Djungeln, och ingen linje på 20 meter
    eller mer når en hemö (`tests31::on_the_archipelago_nobody_looks_far`).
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
  - Rösena runt flaggan ritas som högar av rundade stenar av granit med lav
    (`props::shape::CAIRN`, ur `res/make_props.py`). Stenarna fyller reglernas block till några
    centimeter när, upp över huvudhöjd på skäret (2,1 meter), och de gamla formerna i `ting.vyp`
    är byte för byte som förut.
  - Ljuset (tema 11) är en sommarkväll med solen i nordväst och varmt ljus.
- **Tråden** har version 29, eftersom bana 7 är ny.

## Vad det kostade

- `arena.wasm` är 7 284 778 byte (taket 7,4 MB) och regelmodulen 1 100 025 byte. Rösets form
  är 2 622 trianglar nära och 952 på håll.
- Halvan har 138 solider av 240, och banan 276 av de 512 bottarnas rutnät tar.
- Fem nya fall: `skargarden`, `skargardengrottan`, `skargardenflaggan`, `skargardenboden` och
  `skargardenstugan`. De kostar 73 % av en bilds budget.
- Solen står högre än en verklig kväll, 34 grader i stället för 20. Med den lägre solen gick
  ljuset in genom tallarna och åsen och ut genom banans kant, där sidan inte ritar någon yta
  (`tests18`, `review_0087`).
- Ändrade tester:
  - Listorna över banor, ljus, gårdar och menyns banor räknar med Skärgården, och Flaggan har två
    banor.
  - Testet av hoppet i frystiden och testet av gårdarna står på marken där laget börjar, en meter
    upp på Skärgården, i stället för på golvet.
  - Testet av sidans modeller hoppar över tallkronorna.

## Det som återstår

- Havet har inget eget ljud. Man hör gräs när man går i det.
- Öarnas kanter är raka. Rundade hällar ner i vattnet vore vackrare.
- Bottarna har ett rutnät med en höjd per punkt. Över grottan räknar det golvet under taket, så
  bottarna går genom grottan och upp på åsen på båda sidor om den, men inte över den.
