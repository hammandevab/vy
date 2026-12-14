# Arena 19: cyklarna på Staden

Gren `cyklar`. Ägarens önskemål (13 december): "Man kanske kan i sist kvar ta en cykel och cykla
genom banan?" Det sista av det som skulle göras med Sist kvar innan spelet vrids vidare (14
december: banorna rensas, knivarna, nya rörelser, förstörbara väggar, fraktioner).

## Vad som är gjort

- **Cyklar i reglerna.** En cykel är något som ligger på marken, som ett vapen
  (`weapons::gear::BIKE`, `drops::Drop`): `mag` säger åt vilket håll den står (256 på ett varv),
  `spare` vilken av sex färger den har (`weapons::BIKE_PAINTS`). Staden har åtta
  (`staden::STADEN_BIKES`, `maps::Map::bikes`): två på huvudgatan, två på gatan i söder, en på
  torget nedanför höjden och tre uppe på höjden. De läggs ut efter vapnen när ett spel börjar, på
  det som står under dem.
- **Att cykla.** En figur tar en cykel bara när dess spelare ber om det (`Input::Pick` med
  cykelns id): ingen tar en genom att gå över den, och ingen bot cyklar. Den som cyklar har cykeln i
  handen (`Figure::hand` från `weapons::BIKE_HAND`, en hand för varje färg, `weapons::rides`), och
  det den håller är `weapons::BIKE`, inget vapen i tabellen. Den åker 512 i stället för knivens
  320 (8 m/s, tre femtedelar fortare; gående hälften), duckar inte, skjuter inget, kastar inget och
  tar inte upp några vapen. Den kliver av med `Input::Drop`, eller när den tar ett vapen i handen
  (`State::alight`): cykeln blir stående vid fötterna åt det håll figuren tittade, i sin färg, och
  figuren har sitt långa vapen i handen, annars pistolen, annars kniven. Den som slås ut på en
  cykel lämnar den där den föll (`State::fall_from`), och den som lämnar rummet på en cykel lämnar
  den där den var (`State::unseat`, fynd 3). Den som cyklar tar inte upp något alls, inte heller
  väst eller granater, som sidan inte heller erbjuder (fynd 5).
- **Tråden.** Ett svar kan bära 80 saker på marken (förut 64), och ett svar får vara 6 144 byte
  (förut 4 096). Varje sak på marken har med sig sitt `mag` och `spare`, för en cykel åt vilket
  håll den står och dess färg (granskning 0088, fynd 1). Det fullaste svaret är 4 053 byte.
  `wire::VERSION` är 15. Att en figur cyklar och i vilken färg står i dess hand, som redan gick
  över tråden.
- **Cykeln.** Formad som tingen (`res/make_props.py`): ramen ur ett avståndsfält, en egen form som
  färgas; styret svängt bakåt mot den som sitter, sadeln, kedjekransen; hjulen (däck, fälg, nav,
  sexton ekrar) lagda som polygoner, eftersom en yta ur fältet av något så runt och tunt blev sex
  tusen trianglar; vevarna med pedalerna en egen form som vrids kring vevaxeln. Nära 2 976
  trianglar, långt ifrån (över 18 m) 454 av några få stänger. Den står lutad lite åt sidan.
- **Den som cyklar** (`rig::ride`). Sitter på sadeln, lutar sig 0,5 radianer fram mot styret, har
  händerna på handtagen och fötterna på pedalerna, som går runt ett varv på 4,4 meter
  (`rig::bike::TURN`); vevarna ritas vridna lika mycket (`rig::crank`), och huvudet följer siktet.
  Steget hörs inte på cykel, och blicken guppar inte. Huvudet är inom 12 cm från där reglerna har
  det (1,62 m).
- **I förstaperson** (`Three::ridden`). Styret och händerna runt handtagen nederst i bilden, en bit
  av ramen under, som svajar lite med trampet. Rutan nere till höger säger "cyklar". Vid en cykel
  visas tangenten som sätter en på den ("E – cykla"), och de första fyra sekunderna på den
  tangenten som tar en av.
- **Byggordningen.** Cykelns sex former byggs efter det banan behöver för att spelas och det alla
  banor behöver, före Stadens kjolar, och inte i en frame efter en som ritade mycket
  (`Three::hold`), utom när någon cyklar (`Three::ridden`, granskning 0088, fynd 6): annars satt den
  som cyklar i tornet på ingenting. Lades de bland banans egna flyttades allt efter dem sex frames,
  och tornets dyraste frame hamnade där bilden var dyrare (100 %).

## Knivarna (gren `knivar`)

Ägarens önskemål (14 december): knivarna kan inte flyga ur handen när man granskar dem, och ett
hugg ska höras olika i luften, mot en vägg och mot en fiende.

- **I handen.** Inget trick kastar upp kniven eller vrider den i fingrarna längre
  (`three::Trick`: `Toss` och `Spin` är borta). Nya är `Roll`, där underarmen rullar näven till
  knivens rygg och tillbaka två gånger, och `Flick`, som nu är handleden som knycker spetsen ner
  framför ögat och upp igen; kniven ligger fast i näven i båda. Den böjda kniven snurrar som förut
  runt fingret i ringen, och fjärilsknivens handtag går som förut högst 6 cm ut längs näven när
  bladet slås runt. `no_knife_leaves_the_hand_when_looked_over` prövar varje trick för varje kniv
  i varje hundradel. Macheten granskas i tre trick, så att ingen kniv granskas som en annan
  (fynd 3). Handleden böjer som mest 104 grader, som förut (granskning 0079).
- **Ljuden.** Sex nya ljud, två tagningar var (`res/make_sounds.py`, `blade/...`,
  `sound::cue::BLADE` och `FLESH`): kniven mot sten och betong (ett knäpp och ett skrap), metall
  (en klang och klingan som ringer), trä (en knackning), gräs och sand (en dov duns), och mot en
  kropp (en dov, blöt stöt och tyg som rivs, utan klingans ring). Trä är en hård, ihålig knackning
  med flisor och mycket ljusare än en kropp (granskning 0089, fynd 4). Spelarens eget hugg hörs mot
  det det når inom räckhåll när slaget kommer fram, 90 ms in i ett snabbt hugg och 250 ms in i det
  tunga (fynd 2); står någon i svepet gissar sidan ingen vägg bakom, och att hugget träffade en kropp
  hörs när rummet säger det (fynd 1). Ett annats hugg hörs där det slutade, mot det det slutade i.
  Ljuden som lämnas till klienten är 12,5 MB av de 16 MiB en sida får ha (förut 12,2). Musiken blir
  klar efter 473 frames i menyn (464 före grenen; "460" i noteringen för Arena 18 var redan fel).

## Banorna som togs bort (gren `banor`)

Ägarens beslut (14 december): bara de nya banorna med höjd, trappor och ramper blir kvar, en i
varje spel: Kanalen i Utslagning, Varvet i Zoner och Staden i Sist kvar. Två nya banor i varje
spel kommer senare.

- **Reglerna.** `maps::MAPS` har tre banor: Kanalen (0), Varvet (1) och Staden (2). Hamnen,
  Kvarteret, Ruinen, Bangården, Lagret, Borgen, Byn och Bruket är borta, liksom `bruket.rs` och
  bottarnas vägar på Byn och Bruket (`ways_byn.rs`, `ways_bruket.rs`). `byn.rs` behåller bara det
  som Staden byggs med. Stadens vägar är räknade om (`ways_staden.rs`, 717 platser i stället för
  699): de arton borden med något på fick var sin plats, så att bottarna hittar dit.
- **Testerna** som prövade varje bana prövar de tre; de som bara gällde en borttagen bana är
  borttagna, och de som prövade något särskilt på Byn (fönster, takhopp, trappor, ljud mot
  marken, bottarnas väg till saker) prövar samma sak på Staden. En bot som skickas till platsen
  för sak 17 på Staden från söder blir stående; testet säger det och hoppar över just den
  (`review_0074`). Rummets tester (`crates/vy-room/tests/arena.rs`) kör sju minuter i stället för
  fem: en runda Sist kvar på Staden varar längre än de två minuterna innan värden byter spel, och
  en runda på Kanalen en och en halv till två.
- **Trådens version** är 16 (`wire::VERSION`): banornas nummer har bytt mening, och en sida av
  version 15 skulle rita en annan bana än den rummet spelar. Den lämnar rummet som en sida av en
  annan version, som när en bana kom till i Arena 18.
- **Sidan.** Ringens vägg byggs före kjolarna (`three::Job::Wall`), så att den finns när
  Staden visas första gången; förut kom den sist och syntes inte i fallen.
- **Fallen.** Nio fall på de borttagna banorna är borta. De andra står på Kanalen, Varvet och
  Staden med nya platser; ett fall som börjar med Enter väntar tio frames till, för Kanalen tar
  56 frames att bygga. Rökmolnen står norr om spelaren, så att solen inte lyser rakt igenom dem
  mot ögat. Alla 51 Arena-bilder är ritade om.
- **Bottarna på Varvet** (`rules/examples/rounds.rs`, 120 rundor, nivån medel): anfallarna vinner
  48 %, en runda tar i median 44 sekunder och var trettonde avgörs av en zon. På Kanalen: median 34
  sekunder, och det första laget vinner 58 av 120.

## Mått

- Konformansfallen: tornet med tre andra intill 99 % av budgeten (frame 120 som förut; 98 %
  före grenen, skillnaden är att svaret är större och att sidan ser efter cyklar). De tre nya
  fallen 65–69 %. Rasteriseringen som förut, högst 78 % (gränden).
- Bilderna `hojden`, `stadentrangsel` och `staden` har ändrats: där syns en cykel. `granden` har
  ändrats utan att en cykel syns: Stadens kjolar (skuggan längs väggarnas fot) byggs sex frames
  senare än förut, och nya `granden` efter 135 frames är pixel för pixel den gamla efter 129
  (granskning 0088, fynd 7; min första förklaring, att rummet gjorde annat, var fel).
- `res/ting.vyp` växer från 391 till 433 kB, och sidan till 5,19 MB (gränsen är 8 MB). De tio
  tingens former är byte för byte som förut.

## Att pröva

- `cargo run -p arena-rules --example moment -- 3 8000 map:2 at:-575,10,15500 ride` och
  `... crowd riders ...` är fallen `stadencyklar` och `stadencyklister`.
