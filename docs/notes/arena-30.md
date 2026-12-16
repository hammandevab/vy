# Arena 30: Fjället

Ägaren 15 december om banorna: nya banor ska vara stora och inte återanvända tegel och containrar,
till exempel "en större is/bergbana med skidelement och linbana". Planen han fick: Fabriken för
Utslagning, Djungeln för Zoner, Fjället för Sist kvar och Skärgården för Flaggan.

Om det första utkastet sa han 16 december: "Som du nog förstår så är fjället alldeles för öppen...
Sen kan du lägga till skidor som element, motsvarigheten till cyklar på andra banan." Och: "Gör
gärna så det är någon tydlig pist som är lite öppen som ett stråk, likt huvudgatan i andra banan:)
Sen kanske du kan lägga till något över under element som en tunnel här också."

## Vad som byggdes

- **Banan** (`fjallet::FJALLET`, nummer 6, tema 10): Sist kvar, 120 × 120 meter, ett fjäll i snö i
  tre steg. Dalen ligger i söder. Platån står tre och en halv meter upp bakom en klippa vid y = 6.
  Toppen står sju meter upp i nordost (x 6 och uppåt, y 30 och uppåt). Banan har 765 solider av 2 304.
  - **Granskog.** Varje steg är tät granskog, sex meter hög, utom där stigar och gläntor är huggna
    genom den (`look::FIRS`, inget skott går igenom).
    - Planlösningen står i `tools/fjallet.py` som ett rutnät med en ruta var sjätte meter. Mitt i
      varje ruta ligger en av bottarnas platser, så varje stig går genom deras gitter.
    - `python3 tools/fjallet.py rust` skriver marken och skogen till `fjallet.rs` mellan två
      märken. `plan a.png` ritar en karta.
    - Det som står i gläntorna (hus, vallar, linbanan, trappor) skrivs för hand efter det.
  - **Pisten** är tolv meter bred (x 12–24). Den går rakt från starthuset på toppen, nerför en
    backe till platån, över platån och nerför en backe till dalen, öppen som en huvudgata. Snövallar
    står i den att ta skydd bakom, alla mitt mellan bottarnas platser så att de inte står i vägen
    för deras vägar.
  - **Gångbron** av trä går över pisten i dalen. Däcket ligger tre meter upp, med en trappa i var
    ände och ett räcke av stolpar och ledstång längs sidorna. Pelarna är två stolpar var vid däckets
    kanter, så vägen under bron går fri mellan dem.
  - **Tunneln** går in i klippan från dalen. Den är fyra meter bred med taket tre meter upp. Den
    svänger tolv meter västerut under platån och kommer upp i en nedsänkt gård, 18 × 12 meter, med
    en trappa upp till platån. Svängen gör att ingen ser igenom, inte ens på snedden (granskning
    0108, fynd 2). Ovanpå tunneln står skog.
  - **Tornet** på platån har ett räcke mellan utsiktens pelare, en meter över bröstvärnet. Ögat ser
    ut under det, men ingen klättrar upp på bröstvärnet och hoppar ner på skogen (granskning 0108,
    fynd 1).
  - **Dalen:** en frusen sjö med två fiskebodar och vallar på isen, tre stugor längs en bygata, ett
    värdshus i tre hus mot dalstationens plan, dalstationen och en bil.
  - **Platån:** hotellet i fyra hus med gårdsplan, utsiktstornet, skiduthyrningen och två
    fjällstugor öster om pisten.
  - **Toppen:** bergstationen, starthuset vid pistens början och ett röse.
  - **Linbanans vajer** går från dalstationen till bergstationen över två stolpar, med tre
    gondoler. Den ligger över gläntor och lägre skog hela vägen. Dess nedre ände ligger 6,5 meter
    upp, en halv meter över skogen.
  - **Vägarna upp:**
    - Till platån leder pisten, en backe i väster, en trappa under linbanan och tunneln med gårdens
      trappa.
    - Till toppen leder pisten, en backe på västra sidan och en trappa i öster.
  - **Siktlinjer.** Av alla par av platser var tredje meter, på dalen, platån och toppen, är
    1,14 % trettio meter eller mer från varandra och ser varandra öga mot öga. Utanför pisten är
    det 0,28 %. Det första utkastet hade 13,5 % och Staden har 5,5 %, mätt på samma sätt. Testet
    `tests30::the_mountain_is_closed_but_for_its_piste` håller det under 2 % och 0,5 %. Den längsta
    linjen är pisten själv.
  - **Bottarna** har 339 platser och vägar mellan dem (`src/ways_fjallet.rs`, skrivna av
    `examples/ways.rs`). Varje plats leder till varje annan (`tests7`).
  - **Ringen.** Den sista ringen, sex meter, hamnar alltid där man kan stå. Där den inte skulle
    göra det flyttas dess mitt till närmaste av bottarnas platser, och vid behov ringen före den
    också (`Storm::with_room`, granskning 0108, fynd 4). Det händer i 38 av 2 000 planer på Fjället
    och aldrig på Staden (`tests30`).
- **Skidorna.** Där cyklarna står på Staden står tio par skidor på Fjället.
  - Två står vid skiduthyrningen och två vid starthuset. Ett par står vid var och en av
    dalstationen, pistens fot, bergstationen, platåns östra del, hotellet och bygatan.
  - I reglerna är skidorna en cykels två sista färger: `weapons::SKIS` = 6 av
    `weapons::BIKE_PAINTS` = 8. På en bana med tema `maps::SNOW_THEME` läggs de i stället för
    cyklar, och `weapons::skis` säger vilka händer som åker skidor.
  - Man tar dem, åker och hoppar av som med en cykel, i samma fart.
  - Sidan har två nya former ur `res/make_props.py`: en skida och en stav. De gamla formerna i
    `ting.vyp` är byte för byte desamma.
  - Den som åker står lite framåtlutad med stavarna i händerna. Stavarna stakar båda samtidigt, ett
    tag var 3,2 meter (`rig::ski`). Skidorna är orange eller ljusblå.
  - I första person syns händerna med stavarna nederst, och skidorna när man ser ner. Liggande
    skidor har stavarna över sig, och skidor som glider vidare när man hoppar av i fart ligger
    platt.
  - Vid ett par säger tangenten "åk skidor". Panelen säger "åker" och "Skidor", och flödet
    "Skidor" för den som körs på.
- **Nya utseenden:** snö (`look::SNOW`), is (`look::ICE`), vajern (`look::CABLE`, ritas som en
  stång och döljer inget), gondolerna (`look::GONDOLA`) och granskogen (`look::FIRS`).
- **Sidan ritar granskogen** med en egen bild: granar i tre rader, var och en i våningar av grenar
  som hänger ner mot spetsarna, med snö i klumpar längs ovansidorna.
  - Längs de kanter som möter öppen mark står var femte meter en grantopp, tre koner, ibland högre
    med stammen synlig (`models::fir_top`). Den lutar ut högst en halv meter över vägen, och dess
    lägsta del är 0,4 meter under skogens topp, över varje huvud på marken bredvid.
  - Bortom banan står vita kullar och granar (`models::horizon`, variant 5).
- **Tre nya bilder** ur `res/make_textures.py`: `snow.png`, `ice.png` och `firs.png`.
- **Ljuset** (tema 10): en låg vintersol, snö på marken.
- **Tråden** har version 28, eftersom bana 6 är ny.

## Vad det kostade

- `arena.wasm` är 7 224 886 byte (taket 7,4 MB) och regelmodulen 1 079 576 byte.
- Grantopparna gjorde först att en del av skogen tog 132 % av en bilds budget att bygga. Nu har en
  topp 40 trianglar i stället för 72, och den väger 19 per meter kant i `models::look_weights` i
  stället för djungelns 14. Skogen byggs därför i fem delar, och de sju fallen kostar 81–83 %.
- **Tornfallen på Staden.** Med fem nya utseenden letade sidan igenom alla en banas solider för
  varje del av ett utseende som banan inte har, och de sökningarna kom samtidigt i en bild.
  `stadentornet` gick då till 84 % och `stadentornettrangsel` till 105 %. Nu har sidan för varje bana
  en mask över vilka utseenden den har (`Three::look_mask`), uträknad en gång, och fallen kostar
  som förut, 76 och 99 %.
- Sju nya fall: `fjallet`, `fjalletlinbanan`, `fjallettoppen`, `fjallettunneln`, `fjalletskidor`,
  `fjalletskidakare` och `fjalletuthyrning`.
- Ändrade tester:
  - Testerna av cyklarna räknar cyklarnas färger som de sex före skidorna. Testet av var de står
    gäller också Fjällets skidor.
  - Testet av sidans modeller hoppar över grantopparna, som djungelns kronor, och låter vajern
    dölja inget.
  - Formtestet har ramar för skidan och staven.
- `vy-room` prövar att modulen och reglerna ger samma byte i ett rum på Fjället, som på Staden.
- Granaterna i testerna kastas från lagens startplatser och zoner, också på banor där de inte
  används. På Fjället ligger de nu på pisten och framför tunneln, i stället för i mitten av
  banan, som är skog.

## Det som återstår

- Snövallarna är raka block. Rundade drivor vore vackrare.
- Skidorna går lika fort som en cykel överallt. Snabbare nerför och långsammare uppför vore en
  idé.
- Bottarna tar inga skidor, precis som de inte tar cyklar.
- De tre gondolerna hänger stilla.
