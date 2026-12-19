# Arena 34: två på var sin cykel åker ihop, och Fjällets skidor låter som snö

Ägarens ombud 18 december, efter granskning 0121 (fynd 1 och 2) och 0123 (fynd 4): två människor
som hamnat på var sin cykel i Racet, med var sin bott, ska fylla samma cykel först, som när någon
kommer in; och Fjällets skidor ska låta som Lavinens, utan att något annat läge låter annorlunda.

## Vad som byggdes

- **Platserna kartläggs till säten** (`Race::seat`). Rummets server känner varje människa vid
  platsen den kom in på. I ett lopp säger kartan var den sitter: i den andra platsen på sin cykel
  efter ett byte, som förut, eller på en annan cykel. `State::seat_of` och `State::slot_of` är
  kartans två håll. Förut var det en bit per cykel (`swapped`), som bara kunde byta inom cykeln.
  - `race_trade` byter vem som sitter i två platser, som bytet på en cykel alltid har gjort: namn,
    bott eller inte, poäng och vad sidan har skickat går över; kroppen, cykeln, händerna, hälsan
    och pengarna stannar med platsen. Bytet på en cykel efter varje varv är samma byte som förut.
  - `race_unswap` sätter alla tillbaka i platsen de kom in på, före ett lopp och när rummet lämnar
    Racet, också den som har gått över till en annan cykel.
- **Vid loppets start** åker två som annars skulle ha åkt med var sin bott på en cykel: den på
  cykeln med högre nummer går till den andras cykel, i bottens plats (fynd 1 och 2). Startplatserna
  delas ut efteråt, så vem som går spelar ingen roll. Ett rum som byter till Racet från ett annat
  spel, där människorna har lagens platser, får alltså människorna två och två.
- **Vid en mållinje i loppet**: när en cykel där en människa åker med en bott kommer över linjen,
  och dess två har bytt plats, och en människa åker med en bott på en annan cykel, går den av de
  två vars cykel ligger efter i loppet (`race_order`) över till cykeln som ligger före, i bottens
  plats, och botten åker på cykeln den lämnade (`race_pair`, granskning 0136, fynd 1). Den som
  ledde behåller alltså sin plats i loppet, vems linje det än var. Det sker bara när båda cyklarna
  står på marken, och inte med en cykel som har gått i mål; annars vid nästa linje, av någon av
  de två cyklarna. Den som blir kvar rörs inte: den skjuter vidare om den sköt, och dess cykel får
  ingen halv sekund utan skott och boost som vid ett byte. Den som går över kommer utan att hålla
  avtryckaren, som vid ett byte. Det var och en bad om av sin cykels boost följer med den: bottens
  från cykeln före när botten körde, och människans från cykeln den lämnar när den körde; den som
  stannar och kör behåller sitt (granskning 0136, fynd 2).
- **Händelse 8 i loppet** (`race::what::PAIR`): cykel `a` har fått en människa från cykel `c`.
  Sidan säger "Nu åker du med <namn>" till båda på cykeln.
- **Sidan** tar en ny plats i samma lopp som ett byte, inte som ett nytt rum: ögat glider från
  den gamla platsens höjd till den nya, och det som hänt spelas som vanligt.
- **Tråden är version 32**: ett lopps del av svaret har kartan, tolv byte, där den hade en byte för
  bytena. En sida som läser ett säte över elva läser inget svar. `ci.yml` och `windows-prov.yml`
  väntar på " 32 0".
- **Fjällets skidor** (granskning 0123, fynd 4): ett par skidor på Fjället hörs som skidorna på
  Lavinen, snön varje stavtag (`cue::SKID + ground::SAND`), och aldrig som cykeldäck. En cykel
  på Staden och Virveln rullar som förut, och skidornas glid åt sidan är som förut.

## Prövat

- Reglerna: sex nya tester i `rules/src/tests34.rs`:
  - de två åker ihop vid den första linjen på marken, i sex frön, högst tolv linjer;
  - aldrig till eller från en cykel i luften, och den som stannar skjuter vidare;
  - två till fem människor vid starten blir cyklar med två och en ensam, och ut ur Racet sitter
    alla i sin egen plats;
  - svaret bär kartan, och ett säte utanför rummet är inget svar;
  - ett lopp där två går ihop är detsamma hoppat och tickat;
  - människor som kommer och går genom hela lopp, åtta frön: ingen plats ges två gånger, vid
    varje start åker högst en med en bott, och två som åker med var sin bott kommer aldrig över
    mer än tre linjer på marken utan att gå ihop.
- Granskning 0121:s två ignorerade tester (`review_0121_two_left_apart_ride_together_by_the_next_race`
  och `review_0121_a_room_turned_to_the_race_seats_two_together`) är gröna och inte ignorerade.
- Ändrade tester: `tests32::the_two_on_every_bike_change_places_after_every_lap` och
  `tests32::nobody_gets_two_places_or_loses_one` frågar kartan i stället för biten, och det senare
  prövar kartans andra håll med `slot_of`, eftersom en människa nu kan gå till en annan cykel.
  `review_0121`:s räkning av den som kommer in där kartan inte är rak frågar `seat_of`.
  Versionen är 32 i `tests2` och sidans `review_0103`.
- Sidan: `tests::the_page_goes_over_to_ride_with_another` (sidans spelare kommer över sin linje
  och går över till en annan cykel, sidan säger vem den åker med, samma match) och
  `tests34::fjallet_s_skis_glide_over_the_snow` (snö och inga däck på Fjällets skidor, däck och
  ingen snö på Staden). Båda faller utan ändringen.
- Rummet: ett nytt test i `crates/vy-room/tests/arena.rs`
  (`two_left_apart_in_a_race_ride_one_bike_through_the_server`): tre kommer in genom servern,
  den förste går före start, och de två kvar åker ihop vid den första linjen; varje svar från den
  byggda modulen är reglernas byte, och rummet stängs inte.
- Storlek: `arena.wasm` är 7 351 977 byte (main 7 351 649, taket 7 400 000). Regelmodulen är
  1 241 289 byte (main 1 237 316).
- Rummets bränsle: det dyraste anropet 7,65 miljoner på Virveln och 7,50 på Lavinen (gränsen i
  testet är 10). Att komma ikapp 10 s: 27,8–32,0 miljoner på Virveln och 27,6–31,1 på Lavinen, av
  100 (testet kräver under 40).
- Konformans: alla 120 Arenas fall går igenom med en `vy-cli` byggd från grenen, i en tillfällig rot
  med bara Arenas fall. Inga bilder har ritats om. Rummets svar i `cases.toml` är omskrivna med
  `tools/arena_cases.py`: i alla 112 fall med svar skiljer bara versionens byte, och i Racets 21
  fall dessutom kartan, tolv byte där det var en, med var och en i sin egen plats. Fyra fall avviker
  0,017–0,042 % (`nekad`, `staden`, `stadentornet`, `stadencyklar`) och lika mycket med mains modul
  och svar.

## Det som behöver ägarens beslut

- **Bilden hoppar** till den nya cykeln när man går över, som ett byte utan glid över banan; sidan
  säger vem man åker med.
- **Utanför den här grenen:** fallet `stadentornettrangsel` kostar 99 % av en bilds budget i
  bild 132, på main också (7 951 433 bränsle av 8 000 000; grenen 7 951 451). Nästa ändring av
  Staden eller sidans ritning kan ta det över budgeten.

## Efter granskning 0136

- **Fynd 1 (rättat, ombudets beslut).** Förut gick den vars cykel först kom till sin linje över,
  oftast den som ledde, och paret fortsatte på cykeln som låg efter: i granskarens prov 15 gånger av
  24, en gång från första plats till sjätte. Nu går den på cykeln som ligger efter över till cykeln
  som ligger före, vid en linje för någon av de två, och tar bottens plats som förut. Testet
  `tests34::the_pair_rides_the_bike_further_ahead` kör granskarens prov, 24 frön med tre som åker
  och en som går efter 40–100 s: paret åker aldrig på cykeln som låg efter, och den som ledde
  behåller ledningen. Sidans test av en flytt låter den andra ligga ett varv före.
- **Fynd 2 (rättat).** `race_pair` strök cykelns begärda boost också när den som stannar körde. Nu
  stryks bottens bara när botten körde cykeln före, och människans bara när den körde cykeln den
  lämnar (`tests34::the_one_who_stays_keeps_its_boost`).
- **Fynd 3 (rättat).** Vid starten går den på cykeln med högre nummer, inte den som kom senare;
  texten säger nu det, i anteckningen och i `race_start`.
- **Fynd 4.** Frågan om lopp utan bottar är struken: `Setup::clean` fyller alltid Racet.
- **Fynd 5** står som det var: bilden hoppar till den nya cykeln.
- **Prövat efter rättningen:** reglerna 534 gröna och 6 ignorerade, sidan 362 gröna och 2
  ignorerade; fmt och båda clippy-körningarna rena. `arena.wasm` är oförändrad, 7 351 977 byte;
  regelmodulen är 1 241 739. Rummets svar i `cases.toml` är oförändrade (`tools/arena_cases.py`
  ger samma fil). `vy-room`s Arena-tester 25 av 25, byggda i en egen byggmapp: det dyraste anropet
  7,65 miljoner bränsle på Virveln och 7,50 på Lavinen, ikappkörning 10 s 27,8–32,0 respektive
  27,6–31,1 miljoner. Konformansen: alla 120 Arenas fall går igenom med en `vy-cli` byggd från
  grenen, med samma fyra små avvikelser som på main.

