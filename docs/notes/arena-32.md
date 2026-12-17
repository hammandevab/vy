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
    över), siktar fritt och skjuter med pistolen eller det den köpt, använder cykelns sak med X
    och köper med B. Ingen skjuter de första tre sekunderna efter starten.
  - **Pengarna** är cykelns: 300 vid starten, 25 per mynt (30 mynt på banan, tillbaka efter 15
    sekunder), 150 för en utslagen, 300 ur en pengasäck. Den som kör över myntet tar det.
  - **Lådorna** (16, tillbaka efter 6 sekunder) ger en sak efter placeringen, som i Mario Kart:
    olja, mina, jaktskal (söker cykeln före längs linjen och spränger nära den), sköld (skydd åt
    föraren), nitro (två boostar), pengasäck och åska (alla andra slirar i 2,5 sekunder).
  - **Butiken** (B, bara passageraren): vapen, granater och skydd åt föraren, och i gruppen
    Cykeln nitro 120, olja 100, mina 150 och jaktskal 350.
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
    150 av cykelns pengar, eller om den inte har dem, slir och 30 i skada.
  - Fyra boostplattor, åtta portar, en startgrid för sex.
  - Utseenden: dosering, barriär, läktare (`res/stands.png`), däck, tält (`res/tents.png`) och
    bro, och ett eget kvällsljus (tema 12). Mållinjen är rutig, och gridens rutor, plattorna och
    tullens ränder är målade på asfalten.
- **Platser**: ett rum tar upp till tolv (`SLOTS` från 10 till 12). Den som kommer in väljer i
  menyn att köra, sitta på pakethållaren eller ta den plats som är ledig (bit 2–3 i inställningens
  fjärde byte i `join`), och får en plats där den andra på cykeln är en människa om det går.
  Bottar fyller alla tomma platser; den som går lämnar en bott på sin plats.
- **Bottarna**: en förare följer racinglinjen (37 punkter), tar bron eller tunneln på måfå,
  genvägen två gånger av tre när cykeln har 100 mer än tullen, hoppar vid brons slut och boostar där linjen säger det. En
  passagerare skjuter på de närmaste cyklarna den ser inom 35 meter, använder saken när den gör
  nytta och köper var tredje sekund. Medelsvåra bottar kör på 925 tusendelar av en cykels takt
  (lätta 870, svåra 1000).
- **Tråden**: version 30. Ett svar har en del för racet (varv, portar, boostar, saker, mynt och
  lådor som bitmaskar, olja). CI-filerna väntar på " 30 0".
- **Sidan**: menyn, HUD (placering, tid, varv, pengar, boostar och sak, ställningen med Tab),
  förarens styre, passageraren sittande med pakethållaren under sig, siktet, saker, mynt, lådor,
  olja och jaktskal i flykten, ljud och meddelanden för varv, mål, saker och tull.

## Vad det kostade

- `arena.wasm` är 7 323 887 byte (taket 7,4 MB; 7 262 682 före). Banans 595 solider ligger i en
  konstant, inte en static: det sparade 56 KB.
- Regelmodulen är 1 197 849 byte (1 101 040 före) och tar 30 sidor minne (1,9 MB).
- Rummet: det dyraste anropet i ett race är 7,5 miljoner bränsle; att komma ikapp tio sekunder
  i ett race tar högst 30 miljoner av 100 (Staden 51). Det fullaste svaret är 3 334 byte av 6 144.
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
- En spelare som kör linjen som bottarnas bästa och boostar vann 8 av 16 lopp mot fem cyklar med
  medelsvåra bottar (testet kör åtta och kräver tre). Den som faller minst vinner oftast: först
  vann spelaren 4 av 16, när bottarna sköt mer och körde fortare (955).

## Det som återstår

- Platsen väljs när man kommer in. Att byta mellan förare och passagerare mitt i ett lopp går
  bara genom att lämna och komma in igen.
- Skotten avgör mycket. Med tre till fem utslagningar per cykel och lopp vinner den som faller
  minst. Ägaren får säga om det ska vara så.
- Cyklarna krockar inte med varandra. Det är enklast för reglerna utan tick och för bottarna,
  men ägaren kanske vill att man kan knuffa.
- `stadentornettrangsel` (Staden, från före Arena 32) kostar 99 % av budgeten, som förut.
- Fallen visar banan när den just kan ritas. En figur i ett pack ritas nära tills dess delar på
  avstånd är byggda, vilket sker efter ljuden.
