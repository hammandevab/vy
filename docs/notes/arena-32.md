# Arena 32: Racet

Ägaren 17 december: "Man ska cykla runt på en bana lite likt mariokart möter daytona nascar. Man
spelar 2 spelare per cykel kör 8 varv. En styr cykeln, hoppar, åker på booost osv. Den andra sitter
på pakethållaren och plockar vapet/köper saker för pengar som hittas mm och ska skjuta dom andra i
loppet. upp till 6 cyklar totalt, först i mål efter 8 varv vinner. Gå crazy här:D"

## Vad som byggdes

- **Spelet** `mode::RACE` (4), i menyn **Racet**. Sex cyklar med två på var: plats 2k kör cykel k,
  plats 2k + 1 sitter på dess pakethållare. Åtta varv; den som först passerar mållinjen efter
  åtta varv med alla åtta portar i ordning vinner. Efter tio minuter vinner den som leder.
  Reglerna står i `rules/src/race.rs`, bottarna i `rules/src/race_bot.rs`, testerna i
  `rules/src/tests32.rs`.
  - **Föraren** styr med musen och W, hoppar med Mellanslag och boostar med V: en boost per
    tryck, 1,6 sekunder, och ett tryck under en boost förlänger den. Cykeln börjar med en boost
    och bär högst fem. En boostplatta ger 1,1 sekunder. Cykelns takt är 1,5 gånger en cykels
    fart på andra banor, 2,1 med boost och 0,45 när den slirar på olja.
  - **Passageraren** sitter på pakethållaren, ser över förarens huvud (0,35 meter bakom och 0,30
    över), siktar fritt och skjuter med pistolen eller det den köpt och köper med B. Ingen
    skjuter de första tre sekunderna efter starten.
  - **Cykelns sak** används med X, av föraren eller passageraren (granskning 0117, fynd 8): en
    människa ensam på en cykel med en bott bakom ska kunna använda den, och bottpassageraren
    använder den när den gör nytta.
  - **Byte efter varje varv** (ägarens tillägg): när cykeln går över mållinjen och ett nytt varv
    börjar byter de två plats, människor som bottar. Sidan säger "Byte! Du kör nu" eller "Byte!
    Du skjuter nu" med ett ljud, ögat glider till den nya platsen på 0,4 sekunder, och i 0,5
    sekunder skjuter, boostar och använder ingen på cykeln något. Det som följer platsen är
    kroppen och cykeln, det man har i händerna (föraren styret, passageraren vapnet), hälsan
    (cykelns liv är förarens) och cykelns pengar, köp, boostar och sak. Det som följer personen
    är namnet, om den är en bott, poängen och det dess sida har skickat. Rummets server känner
    var och en vid den plats den kom in på; reglerna räknar ut var den sitter
    (`State::seat_of`), och svaret säger det. Menyns val är var man börjar, och före varje nytt
    lopp sitter alla där de kom in.
  - **Pengarna** är cykelns: 300 vid starten, 25 per mynt (30 mynt på banan, tillbaka efter 15
    sekunder), 150 för en utslagen, 300 ur en pengasäck. Den som kör över myntet tar det.
  - **Lådorna** (16, tillbaka efter 6 sekunder) ger en sak, med större chans till de starka ju längre
    bak cykeln ligger: olja, mina, en radiostyrd drönare (flyger längs banan till cykeln före och
    spränger vid den), sköld (skydd åt föraren), nitro (två boostar), pengasäck och en störsändare
    (alla andras cyklar tappar kraften i 2,5 sekunder: de går som på olja och boosten bryts).
    Ägaren vill inte att något har Mario Kart som förebild: drönaren och störsändaren ersatte ett
    jaktskal och åska.
  - **Butiken** (B, bara passageraren): vapen, granater och skydd åt föraren, och i gruppen
    Cykeln nitro 120, olja 100, mina 150 och drönare 350.
  - **Utslagen** cykel: föraren och passageraren faller och är tillbaka vid sista porten efter
    tre sekunder. Cykelns liv är förarens; passageraren träffas aldrig.
  - Cyklarna går igenom varandra ("spökcyklar"): ingen krock mellan cyklar, bara skott, saker
    och väggar.
- **Banan Virveln** (`rules/src/virveln.rs`, skriven av `tools/virveln.py`): 160 × 80 meter, en
  oval en kväll på en marknad. Två raksträckor om 80 meter och två kurvor om 180 grader, tolv meter
  bred överallt, motsols. I kurvorna stiger yttre halvan i fyra trappsteg om en kvarts meter mot
  muren (doseringen). En mur 2,5 meter hög utanför, läktare sex meter höga bortom den; innanför
  en ring av däck och marknadens tält, sex meter höga, som ingen ser över. Nytt:
  - **Bron och tunneln** på bakrakan: yttre halvan kör upp på en bro tre meter upp, som slutar i
    luften (hoppet), inre halvan kör under den.
  - **Genvägen** genom västra kurvans insida, fem meter bred, med en vägtull under en portal:
    en bom. Den som betalar 150 av cykelns pengar kör igenom i sladdens takt i 2,3 sekunder, den
    som inte kan betala i 4,3 sekunder och tar 30 i skada. Tullen tar också däcken bredvid filen.
    Från bakrakan till port 7 tar kurvan 8,70 s, genvägen betald 8,22 s och obetald 9,60 s
    (granskning 0117, fynd 1 och 4).
  - **Fyra reklampelare** längs raksträckornas kanter, 1,2 m i fyrkant och 3,5 m höga i
    tältens ränder (granskning 0117, fynd 2): de yttre 1,6 m från muren, den inre på däcken.
    Av paren av platser 30 m eller mer isär ser 14,42 % varandra (15,0 utan dem), den längsta
    linjen är 129 m (132) och 821 linjer är över 100 m (890).
  - Fyra boostplattor, åtta portar, en startgrid för sex.
  - Utseenden: dosering, barriär, läktare (`res/stands.png`), däck, tält (`res/tents.png`) och
    bro, och ett eget kvällsljus (tema 12). Mållinjen är rutig, och gridens rutor, plattorna och
    tullens ränder är målade på asfalten.
- **Platser**: ett rum tar upp till tolv (`SLOTS` från 10 till 12). Den som kommer in väljer i
  menyn att börja som förare, som passagerare eller på den plats som är ledig (bit 2–3 i inställningens
  fjärde byte i `join`). Först fyller människor cyklarna tillsammans: den som kommer in får en
  plats där den andra på cykeln är en människa om det går, vilken plats den än bad om (ägaren den
  17 december; de byter plats varje varv ändå). Därefter gäller platsen den bad om.
  Bottar fyller alla tomma platser; den som går lämnar en bott på sin plats.
- **Bottarna**: en förare följer racinglinjen (37 punkter), tar bron eller tunneln på måfå,
  genvägen två gånger av tre när cykeln har 100 mer än tullen, hoppar vid brons slut och boostar där linjen säger det. En
  passagerare skjuter på de närmaste cyklarna den ser inom 35 meter, använder saken när den gör
  nytta och köper var tredje sekund. Medelsvåra bottar kör på 925 tusendelar av en cykels takt
  (lätta 870, svåra 1000).
- **Tråden**: version 30. Ett svar har en del för racet (varv, portar, boostar, saker, när
  cykelns två senast bytte plats och vilka som har bytt, mynt och lådor som bitmaskar, olja).
  `you` i svaret är platsen personen sitter på. CI-filerna väntar på " 30 0".
- **Sidan**: menyn, HUD (placering, tid, varv, pengar, boostar och sak, ställningen med Tab),
  förarens styre, passageraren sittande med pakethållaren under sig, siktet, saker, mynt, lådor,
  olja och drönare i flykten, ljud och meddelanden för varv, mål, saker och tull.

## Vad det kostade

- `arena.wasm` är 7 326 817 byte (taket 7,4 MB; 7 262 682 före). Banans 599 solider ligger i en
  konstant, inte en static: det sparade 56 KB.
- Regelmodulen är 1 202 614 byte (1 101 040 före) och tar 30 sidor minne (1,9 MB).
- Rummet: det dyraste anropet i ett race är 7,6 miljoner bränsle; att komma ikapp tio sekunder
  i ett race tar högst 32 miljoner av 100 (Staden 51). Det fullaste svaret är 3 359 byte av 6 144.
- Ett lopp med bara bottar tar 3,6 minuter (ungefär 27 sekunder per varv) och räknas på 52 ms.
- Nio nya konformansfall (`virveln`, `virvelnkurvan`, `virvelnbron`, `virvelntunneln`,
  `virvelnpassagerare`, `virvelngenvagen`, `virvelnsaker`, `virvelncyklar`, `virvelnbutik`).
  Den dyraste bilden kostar 84 % av budgeten. Först kostade de 95–107 %: bildrutorna efter att
  banan kunde ritas byggde skuggkjolar runt doseringens 324 trappsteg. Nu har trappstegen inga
  kjolar, och en figur i racet ritas som på avstånd från 7 meter och en cykel från 9.
- Cyklarna byggdes inte: en bana utan cyklar som rekvisita räknade cykelns former som klara, och
  i spel byggs resten först efter ljuden. Nu byggs de med banan på en racebana.
- Sex av menyns bilder är nya, för att Racet står i den (`arena`, `rumslista`, `800x600 meny`,
  `egetrum`, `musik`, `paus`), och de semantiska träden `arena` och `arena-paus`. Spelens rader
  är 18 px i stället för 21 i fliken Spela.
- Mot fem cyklar med medelsvåra bottar, frö 20–35 (granskarens test
  `review_0117_who_wins_against_the_bots`):
  - Före bytet vann en förare som kör linjen som bottarnas bästa, med en bott bakom, 7 av 16
    (granskningens mätning; anteckningen sade 8), och 8 av 16 efter rättningen av tullen.
  - Med bytet sitter människan bakom varannat varv och bottpartnern kör då på 925. En människa
    som kör som bottarnas bästa och skjuter utan att missa när den sitter bak vinner 9 av 16;
    tar den genvägen varje varv 4 av 16; en som börjar bak och skjuter utan att missa, och kör
    som en bott varannat varv, 13 av 16. `tests32` kör åtta lopp och kräver tre: 5 av 8.
  - Antalet fall räknas nu per person, inte per cykel, eftersom de två byter plats.

## Det som återstår

- Skotten avgör mycket. Med tre till fem utslagningar per cykel och lopp vinner den som faller
  minst. Ägaren får säga om det ska vara så.
- Cyklarna krockar inte med varandra. Det är enklast för reglerna utan tick och för bottarna,
  men ägaren kanske vill att man kan knuffa.
- `stadentornettrangsel` (Staden, från före Arena 32) kostar 99 % av budgeten, som förut.
- Fallen visar banan när den just kan ritas. En figur i ett pack ritas nära tills dess delar på
  avstånd är byggda, vilket sker efter ljuden.
