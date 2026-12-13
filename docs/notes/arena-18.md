# Arena 18: agenterna och röken

Gren `agenter`, och `granatkastare` för granatkastaren. Ägarens önskemål (13 december): gubbar, armar, händer och vapen som ser
modellerade ut i stället för ett hopplock av sfärer och cylindrar, kanske tre olika agenter på
varje sida; rökgranater som inte briserar i luften, och rök som är utsmält i stället för sfärisk.
Sist kvar (en tätare stad, höjder, växter, fordon, en cykel) kommer i en egen gren.

## Vad som är gjort

- **Sex agenter.** Tre på varje sida, med egna kläder, huvuden och utrustning
  (`figures::PALETTES`, `res/make_figures.py`, `AGENTS`). Blå: plåtväst med magasinfickor, radio
  och headset; mössa, skägg, softshell, slät bröstsele och liten ryggsäck; keps, glasögon, lätt
  väst och vattenblåsa. Röd: stickmössa, bröstsele med fyra fickor och halsduk, uppkavlade ärmar;
  sjal lindad om huvud och hals, tunika med skärp och patronbälte; rakad och skäggig, t-tröja,
  öppen väst, nakna underarmar med klocka och fingerlösa handskar. Vilken agent en figur är följer
  av dess plats i rummets lista (`figures::agent_of`, granskning 0085, fynd 5): den behåller sina
  kläder när andra kommer och går, och alla sidor ser samma sak utan att något nytt går över tråden.
- **Skulpterade delar.** Varje del är ett avståndsfält (`res/figsdf.py`): kroppen under kläderna av
  rundade former som flyter ihop (axlar, bröst, skulderblad, biceps, vader, käke, kindben, ögonlock,
  näsvingar, läppar, öron), och kläderna som lager på den med veck, rynkor vid armbågar och knän,
  sömmar, fickor och lock, remmar och knappar. Fältet blir en fin yta (surface nets), som tunnas ut
  där den är plan (kvadratiskt fel, Garland–Heckbert) utan att en gräns mellan två material flyttas,
  och hörnen läggs på fältet igen med fältets normaler. Uttunningen slutar där den billigaste
  sammanslagningen skulle flytta ytan mer än 1,6 rutor i medel, och generatorn kräver att varje
  triangel ligger inom 12 mm från fältet (granskning 0085, fynd 1: utan det blev kängans skaft en spets). Varje hörn bär sitt material och hur mycket
  av himlen en fördjupning släpper in; sidan färgar det per agent. 36 former, 81 000 trianglar, 1,05 MB
  i `res/figurer.vyf` (sidan växer från 3,1 till 4,1 MB, gränsen är 8 MB, SPEC-4.1.4). En del skrivs ur
  filen rakt till det som laddas upp (`figures::figure_bytes`), utan en `Model` emellan.
- **Speglade lemmar.** En arm eller ett ben är modellerat som det högra, med fickan och märket på
  utsidan, och det vänstra ritas speglat (`rig::sided`), som handen redan var.
- **Hjälmen.** Under en hjälm ritas huvudet utan det agenten bär på det (`part::HEAD_BARE`), eller
  agentens eget huvud när det är samma form (granskning 0085, fynd 3). Varje sidas förstas sådana
  huvuden byggs strax efter det banan behöver (fynd 6).
- **Byggordningen.** Varje sidas första agent byggs med det banan behöver (lika många modeller som
  förut), de andra fyra efter, en del per frame; till dess ritas en agent som sidans första.
- **Röken.** En rökgranat går av där den blir liggande, 0,3 s efter (`nade::SETTLE`), senast sex
  sekunder efter kastet (`SMOKE_LATEST`): röken väller upp ur marken i stället för att brisera där
  granaten flög. Molnet är en hög av fjorton tussar som rullar in i varandra (`models::cloud`,
  `cloud_reach`), mörkare nertill och ljusare upptill, ritad där kulan var och lika ogenomskinlig; där figurer står når den inte längre än regelns klot
  (`models::heap_reach`, granskning 0085, fynd 2), bara toppen är bucklig,
  och runt den tolv mjuka tussar i glas: fem låga och breda längs marken, fyra kring mitten och tre
  överst, som vrider sig sakta. Det rullar ut snabbt och avtar mot slutet.

- **Granatkastaren** (`weapons::LAUNCHER`, gren `granatkastare`). Ett långt vapen för 3 200 i
  gruppen Tunga, med en trumma om fyra och åtta i reserv. Ett skott lägger en granat i luften
  (`nade::SHELL`, ingen sort en figur bär) längs siktet med 2 000 enheter per ms. Den faller som en
  kastad och smäller där den först träffar golv, vägg eller figur (`nade::flight` med `stop`,
  `State::shell_hits`), med upp till 115 inom fem meter, och skytten står som den som slog ut. Den
  passerar skytten de första 150 ms, och en lagkamrat som skytten står i (`MATE_ROOM`), som skotten
  gör. Den avviker som ett skott, så mycket som siktet har öppnat sig. Skadan räknas från en punkt
  15 cm bakåt längs banan från där den stannade, så att den smäller på rätt sida av det den mötte,
  också ett tak underifrån. Sidan ritar den nosen först, utan ljusstreck, och låter den smälla som
  en spränggranat. Ljudet är en dov duns utan smäll (`make_sounds.py`, `shot/launcher`), också på
  långt håll, omladdningen trumman. Den andra handen håller om ett framstycke längs pipan. Bottarna
  köper den inte och tar inte upp den. `wire::VERSION` är 13. Fallet `granatkastare` visar den i
  handen.

- **Staden** (`staden.rs`, bana 10, gren `staden`). En tredje bana för Sist kvar, 120 × 120 m,
  byggd med `byn::Free` som Byn: radhus i rader vägg i vägg (`Free::terrace`, 6 × 9 m och två
  våningar, en trappa i var tredje och en gång genom raden på första våningen), en höjd 3,5 m upp i
  norr med trappa, ramper (`Free::ramp`), tunnel, nedsänkt gård och gångbro, och på höjden torg,
  kyrka, klocktorn och fler rader. `byn::At` har en höjd (`at_z`), och vakenplatserna står på sin
  höjd (`State::place_on`). Gränserna för en bana: 2 304 solider, 512 märken, 64 ting
  (`byn::MOST`, `MARKS`, `PROPS`). Bottarnas vägar är utskrivna av `examples/ways.rs` med två
  höjder (`ways::levels`).
- **Ting** (`maps::Prop`, `props.rs`, `res/make_props.py` och `res/ting.vyp`). Stadens träd, bilar,
  buss, skåpbil, planteringar och häckar är formade som agenterna, ur avståndsfält, och ritas över
  soliderna de är gjorda av i reglerna, som inte ritas som lådor och inte skär bort något av det
  som står intill (`props::hidden`, `models::Grid::of`). En bils, bussens och skåpbilens lack är en
  egen form som färgas som karossens utseende. En häck läggs av bitar om 1,25 m. Bilens kaross
  är plan till 0,9 m där man står på den, och hytten i reglerna är i två steg under den ritade
  rutan (granskning 0087, fynd 3). Ett ting ritas när det eller dess skugga kan synas
  (`props::reach`, fynd 2), och längre bort än 18 m med en grövre form om en tredjedel till en
  femtedel av trianglarna (`props::FAR`).
- **Billigare skuggor.** Klienten tar betalt för varje triangel i en modell som kastar skugga med
  rutan kring den i skuggkartan (SPEC-9.3.3), och i en tät stad är det mer än hälften av bilden.
  Varje del av ett utseende byggs nu som två modeller (`models::solids_by`): sidorna mot solen, som
  kastar skugga, och de andra, som inte gör det; skuggan blir densamma. Där en sida vid golvets
  kant, som inte ritas, vetter mot solen kastar alla sidor av den soliden och det som rör den, så
  att inget ljus kommer in den vägen (`the_faces_towards_the_sun_cast_every_shadow` strålar mot
  solen från golvet på alla banor). Gränden kostade 100 % av rasteriseringen och kostar nu 78 %;
  de andra banornas bilder skiljer sig i högst några få pixlar, inom grinden.
- **Utseendets delar efter tyngd.** Ett utseende delas i upp till fem modeller efter hur trångt det
  står kring soliderna (`Grid::crowd`), i stället för hur många de är, och kartans rutnät och
  tyngderna byggs en gång och behålls mellan delarna. Kjolarna delas i upp till 40 delar. Ett
  utseende som banan inte har kostar ingenting att hoppa över.
- **Det som syns från tornet** (granskning 0087, fynd 1). Från Stadens torn syns nästan hela
  staden, och med tre andra intill gick en frame över budgeten. Nu ritas figurer, granater och
  vapen på marken bara när de eller deras skuggor kan synas, vapen på marken bara inom 45 m, och
  agenternas delar finns också grövre för figurer längre bort än 12 m (`figures::far_of`,
  `three::FIGURE_FAR`, `make_figures.py` skriver "VYF2" med en grov form efter varje), byggda sist
  av det varje bana behöver. Sidan räknar trianglarna den ritar (`three::drawn`), och i Sist kvar
  bygger den inget dyrt (kjolar, rökens hög, vapen, grova delar) i en frame efter en som ritade
  mer än 260 000 (`Three::hold`). Fallen `stadentornet` och `stadentornettrangsel` står där.

## Mått

- Konformansfallen: dyraste frame 98 % av budgeten (tornet på Staden med tre andra intill),
  rasteriseringen högst 78 % (gränden). Stadens övriga fall kostar högst 86 % (tornet utan andra),
  och Byns `fonsterhopp` nu 61 %: figurer och vapen utanför bilden ritas inte längre. Står spelaren kvar i tornet medan bottarna samlas runt det kan en enstaka
  frame efter några sekunder gå över (107 % i ett försök på 400 frames); klienten varnar då, och
  sidan ritar en stund utan det den kan vara utan (`View::spare`).
- Rummet: tio sekunder ikapp på Staden kostar högst 54 miljoner bränsle (fem rum, varav det
  dyraste av 104 som granskaren prövade). Testet kräver under tre femtedelar av ett anrop, inte
  hälften som på Byn och Bruket (granskning 0087, fynd 4). En del av en agent kostar en frame mycket att läsa och ladda upp: tre delar per frame gick
  upp till 137 %, så det är en per frame.
- Musiken blir klar efter högst 460 frames (`review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice`):
  agenternas delar kommer före den, och därför byggs inte huvudet under hjälmen för den agent som
  inte bär något på huvudet: hans huvud är samma form.
- Röken: med sex moln i synfältet höll den första skissen (en hög i 32 × 16 rutor) inte budgeten,
  för sidans egen räkning av vad molnen kostar går triangel för triangel. Högen är nu 24 × 12.

## Öppet

- Cyklar att ta och cykla genom Staden, som ägaren föreslog: nästa steg.
- Vapnen i handen och tingen på Byn och Bruket (deras träd och höbalar) är fortfarande lådor.

- Vapnen är fortfarande lådor och stänger (`arms.rs`); butikens bild av ett vapen ritas ur samma
  delar, så att de inte kan skilja sig. Att skulptera dem kräver att butikens bild ritas ur något
  annat.
- Höften syns som en kant mot låren framifrån i ljust ljus.
