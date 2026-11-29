# Granskning 0022 – Hopp: hela spelet

Commit `9de0029`, `0bb2109`, `700de2d`, `ca39826`, `4c3793e`, `858d3e9`, `649015a` och `d2f4beb`
ovanpå `d08608e`. Granskat: `modules/hopp/src/` (`course.rs`, `world.rs`, `lib.rs`, `board.rs`,
`look.rs`, `actors.rs`, `gfx.rs`, diffen i `scene.rs` och `fx.rs`, `tests.rs`), de två
`spec_5_3_3_hopp_*`-testerna i `crates/vy-cli/src/budget_tests.rs`, de sexton `hopp-*`-fallen med
guldbilder och träd, `conformance/manifests/hopp.json`, avsnittet "Hopp" i `docs/EXEMPEL.md` och
`docs/notes/hopp-spel.md`. Granskaren skrev ingen av koden.

Allt är kört i en egen arbetskopia på `d2f4beb` (`/tmp/review22`, återställd och ren) med de
färdigbyggda `vy-cli`-binärerna. Modulen byggd om där: 153 432 byte, byte för byte den i
`target/wasm/`. Mina skript, fall och resultat ligger i `/tmp/review22-tools` (resultaten i
`out/`). Så körs de om:

- Egna tester i modulen: lägg `#[path = "/tmp/review22-tools/scratch.rs"] mod scratch;` sist i
  `modules/hopp/src/tests.rs`, sedan `cargo test r22_<namn> -- --nocapture`.
- Egna tester med riktigt bränsle: lägg `#[path = "/tmp/review22-tools/cli_scratch.rs"] mod r22;`
  sist i `crates/vy-cli/src/budget_tests.rs`, sedan `cargo test -p vy-cli r22_<namn>`.
- Egna konformansfall: `python3 /tmp/review22-tools/gen_budget.py <familj>` (eller `gen_ui.py`,
  `gen_ui2.py`, `gen_ui3.py`, `gen_cap.py <tak>`, `gen_strip.py`) skriver
  `/tmp/review22-tools/root-<familj>/conformance/cases.toml`; kör med
  `vy-cli conformance --update --stats --root /tmp/review22-tools/root-<familj> [fallprefix]`.
  `gen_det.py`, `gen_det2.py` och `gen_q.py` skriver till `root/`. Botens tangenter för alla 24
  banor ligger i `scripts/` (gjorda av `r22_scripts`). `README.txt` där säger resten.
- Inlagda fel: `python3 /tmp/review22-tools/mutate.py [namn]`; resultat i `out/mutants.txt`.

Obs: i `/home/claude/vy` ligger ändringar som inte är incheckade i `modules/hopp/src/lib.rs` och
`tests.rs` (kortets höjd räknas ur radernas längd; testet `the_card_holds_its_lines`). De är
varken granskade eller mätta här; allt nedan gäller `d2f4beb`.

**Rekommendation.** **Klar.** Ändrad efter uppföljningen sist på sidan: 0022:1, 0022:2, 0022:3,
0022:5, 0022:6, 0022:7, 0022:8 och 0022:10 är rättade i `b766047`, 0022:9 delvis. Kvar är ägarens
beslut i 0022:4 (prestandagrinden) och sex små fynd som inte hindrar (U1–U6). Ingen har ännu
sett bilden röra sig, och ingen människa har spelat. Den första rekommendationen var **klar
efter 0022:1, 0022:2, 0022:5 och texträttningarna i 0022:10**; testerna i 0022:3 bör följa med
(fem korta), och 0022:4 är ägarens beslut. Det stora håller:
alla 24 banor går att klara, native och wasm räknar lika på alla 24, ingen bild jag fick fram
kostar över 6,32 M av 8 M, och takets räkning håller när jag tvingar fram det. Det som brister:

1. Efter ett klick på "Nästa", "Förra" eller "Grafik" startar varken mellanslag eller Enter
   loppet; de trycker knappen igen (0022:1).
2. Botens bevis håller i 4 ms-steg och 16 ms-bilder, men i de bildtider testerna själva spelar
   med (16, 17, 17 ms) träffas boten på bana 17, och inget test märker det. En rad rättar (0022:2).
3. Fem av 52 inlagda fel fångas av ingenting, bland dem två i poängräkningen (0022:3).
4. Prestandagrinden är inte körd. Körd faller den på `compile.hopp` (0022:4).
5. Den som börjar på bana 24 och klarar den får veta att "alla 24 banor" är klarade (0022:5).

**Vad ändrades.** Exempelsidan Hopp blev ett helt spel: 24 banor (en för hand, 23 ur en
generator), tre fiender, liv, hjärtan, poäng över banorna och en topplista sparad med
`state_put`. Sidans egen räkning av vad en bild kostar passades om och taket sänktes till 6,55 M.

**Spec-id som berörs.** SPEC-5.3.3 (budgeten), SPEC-2.1.5 och SPEC-5.1.2 (samma tangenter, samma
spel), SPEC-5.2.9 och SPEC-9.3.1 (lagring, kvot), SPEC-6.2.2 (vila), SPEC-10.3.1 (fokus, se
0022:1), SPEC-12.2.4 och SPEC-12.2.3 (frame-budget och prestandagrind). `SPEC.md`,
`crates/vy-abi`, `docs/ABI-1.0.md`, SDK:t, runtimen och klienten är orörda (`git diff --stat`
över dem är tom); `tools/spec_trace.py`: 143 av 143.

**Risk.** Fel stannar i sandlådan. Det som står på spel är det sidan är till för: ägaren ska
presstesta klienten med den, så talen i raden och i texten måste gå att lita på, varje bana måste
gå att klara, och sidans gång får inte lura den som spelar.

**Bevis.** Eget: modulens 63 tester (63 av 63, 21 s), `cargo fmt --check` och wasm32-clippy utan
anmärkning, de sexton fallen (diff 0,000 %, dyraste bild 5 737 014), de två `vy-cli`-testerna
gröna; 9 480 egna konformansfall med riktigt bränsle, 1,73 miljoner bilder där sidans rad hållits
mot bränslet bild för bild, 1 200 fall med sänkt tak, 207 fall för kort, fokus och lagring, 52
inlagda fel, och egna spelare mot alla banor. Från författaren, inte omkört: GL-talen och
tabellen över vad klienten gör av bilderna.

**Nya beroenden.** Inga. `modules/hopp/Cargo.toml` får bara `[profile.test] opt-level = 2`.

**Hotbild.** Ingen ny import. Nytt: sidans manifest begär `storage` (1 KB) och sparar 30 byte
under nyckeln `hopp`: fem poäng med bana och en bit per klarad bana, inget annat. Sidan startar på
vilket sparat värde som helst (författarens test, 195 värden; mina fall med 31 byte och med
högsta möjliga poäng).

## Fynd

**0022:1 – Medel, krävs. Efter ett klick på en knapp startar varken mellanslag eller Enter
loppet.** `EXEMPEL.md` säger "Mellanslag, Enter eller ett klick startar". Värden flyttar fokus
till knappen man klickar på (SPEC-10.3.1), och SDK:ts knapp tar mellanslag och Enter när den har
fokus, före sidans egen regel sist i `event`. Den som väljer bana med musen och sedan trycker
mellanslag får alltså nästa bana i stället för start. Prövat i riktiga runtimen (`gen_ui2.py`,
`root-ui2`): `flow-next-click` ger "Bana 2 av 24", `flow-next-click-space` "Bana 3 av 24",
`flow-next-click-space-enter` "Bana 4 av 24", och knappen "Paus" finns inte i något av träden.
Efter ett klick på "Grafik" byter mellanslag nivå (`flow-level-click-space`: nivå 5, kortet kvar).
Samma sak nativt (`r22_flow`, `out/flow.txt`). Kvar att starta med är ett klick på "Börja" eller
på bilden, eller Tab till "Börja". I pausen säger kortet "Esc eller Enter fortsätter"; med fokus
kvar på "Grafik" byter Enter nivå. Under loppet hoppar mellanslag vad som än har fokus (testat av
författaren); det är bara korten som drabbas. Inget test klickar på en knapp och trycker sedan en
tangent. **Åtgärd:** låt mellanslag och Enter göra kortets sak när fokus kom till knappen med
pekaren (`Focus { keyboard }` säger vilket), eller bara när "Börja" har fokus eller ingen har det;
och ett test: klick på "Nästa", mellanslag, loppet går på bana 2.

**0022:2 – Medel, krävs. Boten träffas på bana 17 i de bildtider testerna själva spelar med.**
Påståendet "utan fall och utan träff" hålls av `every_course_can_be_finished_with_every_coin`,
som går i 4 ms-steg. `play_through` ger 16, 17, 17 ms ("as a screen at 60 Hz gives them") och är
vad `the_highest_level_fits_a_frame`, `the_lowest_level_is_the_plain_rest`,
`a_run_goes_on_from_course_to_course` och `the_last_course_ends_the_run` spelar med. Jag körde
den på varje bana och räknade (`r22_play_through_all`, `out/play_through.txt`): på bana 17
träffas boten en gång (bild 654, klockan 10 916 ms, landning på vilön 10 intill den som går i
den hitre filen, fötterna 0,29 över ön: 0,01 under gränsen för ett hopp på den) och går i mål
med två liv. Inget test kräver noll träffar där.

Orsaken: `Bot::play` tar bildens tid före `self.n += 1`, och `tried` kopierar boten efter. Kopian
spelar alltså med bildtiderna förskjutna en bild (17, 17, 16 där loppet får 16, 17, 17). Meningen
i `hopp-spel.md`, "Världen är densamma varje gång, så det som gick bra på kopian går bra på
riktigt", stämmer därför bara när alla bilder är lika långa. Med `b.n -= 1;` i `tried` träffas
boten inte på någon bana i 16/17/17, och modulens 63 tester är gröna (prövat, återställt).

Vad som håller, mätt: 4 ms-steg (testet); 16 ms-bilder på alla 24 banor genom sidan
(`r22_scripts`; författarens skript täcker fyra); jämna bilder om 8, 11, 20, 25 och 33 ms på alla
24 utan fall och träff (`r22_other_frames`). Vid 40 och 48 ms står boten kvar för alltid före
fjädern på bana 23 (plattform 8 till 9; inget rör sig där, så prövningen misslyckas likadant
varje gång). Det ser ut som botens styrning med tangenter lästa var 40:e ms, men jag har inte
visat att en människa klarar benet i 25 bilder per sekund.
**Åtgärd:** raden ovan; `assert_eq!((falls, hits), (0, 0))` i eller efter `play_through` för varje
bana; och skriv vilka bildtider beviset gäller.

**0022:3 – Medel. Fem inlagda fel fångas av ingenting, och sex bara av bilderna.** Jag lade in 52
fel, ett i taget (`mutate.py`): modulens tester efter vart och ett, och för dem som gick igenom
ett wasm-bygge mot de sexton fallen. 41 fångas av modulens tester, bland dem alla i reglerna för
liv, träff, skydd, fall och hjärtan, generatorns gap, filer, svävare och mynt, listans ordning,
dubbel bonus, banval som går runt, utseendet ett steg fel, gräset som inte tunnas ut, och botens
prövning som alltid säger ja. De som gick igenom:

| Fel | Modulens tester | Guldbilder och träd |
| --- | --- | --- |
| tidsbonusen utan golv vid noll (ett lopp över banans tid ger då miljarder poäng) | inte fångat | **inte fångat** |
| alla-mynt-bonus också när mynt saknas | inte fångat | **inte fångat** |
| ett hopp på en fiende räknas från fötterna, inte från övre halvan (`HEAD = 0`) | inte fångat | **inte fångat** |
| klarad bana sparas inte vid fyren (`keep()` i `cleared`) | inte fångat | **inte fångat** |
| gnistorna ritas också efter taket (`fx.draw`) | inte fångat | **inte fångat** |
| en fiende ger 100 poäng | inte fångat | fångat (bara `-course19-max`, botens enda hopp på en fiende) |
| två filer redan från bana 6 | inte fångat | fångat (bara `-course8`) |
| svävaren 0,05 över ön i stället för 0,35 | inte fångat | fångat (bara `-course14-foes`) |
| mynt långt bort ritas hela | inte fångat | fångat (8 fall) |
| `LOOK_WORK = 0`, `ORDER_WORK = 0` | inte fångat | fångat (14 och 10 fall), och av `vy-cli`-testet (4,47 och 4,35 under) |

De två första säger samma sak: boten tar alltid varje mynt och är alltid snabb, så inget test
klarar en bana med ett mynt kvar eller över banans tid. Poängens andra grenar är oprövade. Koden
är rätt i dag; det är testerna som inte skulle märka om den slutade vara det. Till det: att
native och wasm ger samma spel jämförs för hand. `the_conformance_cases_are_the_bots_games`
håller tangenterna lika, men inget test läser trädens rad, så `--update` skriver gärna "Liv 2".
Jag jämförde själv: se "Det som höll".
**Åtgärd:** ett test som klarar en bana efter banans tid (tid 0) och med ett mynt kvar (ingen
500); ett där figuren faller mot en fiendes nedre halva och träffas; ett som läser det sparade
värdet vid fyren, före loppets slut; en bild med levande gnistor och för lite rum; och låt
testet för botens fall läsa `conformance/semantic/<fall>.json` och kräva samma mynt, liv och tid.

**0022:4 – Medel, ägarens val. Prestandagrinden är inte körd, och körd faller den.**
`hopp-spel.md` säger att `vy-cli bench --compare` inte är kört på grenen. Jag körde det, före
(`d08608e`, 112 849 byte) och efter på samma maskin i samma session, 100 körningar, två omgångar
(`root-bench-before`, `root-bench-after`):

| Rad | Före, P50 | Efter, P50 | `--compare` |
| --- | --- | --- | --- |
| `compile.hopp` | 117–133 ms | 173–183 ms | regression, båda omgångarna |
| `compile-hit.hopp` | 0,54–0,56 ms | 0,74–0,76 ms (P95 0,81–0,90 av 1,00) | ingen |
| `raster.page.hopp` | 4,31–4,56 ms | 4,57–4,67 ms | ingen |

Kompileringen följer storleken (36 % fler byte, omkring 45 % mer tid), och klienten är densamma.
Skälet är detsamma som i 0021:7, där frågan om undantag fortfarande är obesvarad. Men grinden står
bland dem varje PR måste passera, och den här gången kördes den inte. **Åtgärd:** ägaren godtar
undantaget uttryckligen, eller grinden skrivs om så att den säger vad som gäller en sida som växer.

**0022:5 – Låg, krävs. "Alla 24 banor klarade" efter en bana.** Alla banor går att välja från
början. `cleared` sätter `through` när banans nummer är 24, varifrån loppet än började. Mitt fall
`det-c24` (`gen_det.py`: pil höger 23 gånger, botens spel) slutar med rubriken "Hela vägen!" och
raden "Poäng 3 880 · alla 24 banor klarade." efter en enda bana, och
`the_last_course_ends_the_run` kräver just den texten. **Åtgärd:** säg det bara när loppet
började på bana 1 (eller när alla 24 bitar i `cleared` är satta), annars "slutade på bana 24".

**0022:6 – Låg. Kortet ryms inte i små fönster, och raden överst går in under knappen.** Kortets
höjd är ett fast antal rader. Mätt ur träden (`gen_ui.py`, `ui_check.py`, `out/ui_check.txt`) och
sett i bilderna:
(a) I ett smalt fönster är kortet 384 pixlar högt före start och börjar vid 68. I 320 × 240, det
minsta fönster skalet tillåter, ligger knapparna vid y 396–432, utanför fönstret, och raden
nederst ritas över kortets text. Paus- och slutkortet likaså (knapparna vid 270–348).
Tangenterna fungerar; "Avsluta" nås bara med Tab.
(b) Raden överst: i 400 pixlars bredd, fönstret testet `narrow` använder, är "B24 · 3 liv ·
1 400" ritad från x 92 till 216 och knappen "Grafik" börjar vid 194; i 320 är överlappet 102
pixlar (`bar-c24-*` i `root-ui2`). Guldbilden har "B1 · 3 liv · 0", som precis ryms.
(c) Med fem lopp om 4 294 967 295 poäng i det sparade värdet (det `vy-cli`-testet startar sidan
på) går listans rader 12–15 pixlar in över knapparna i 1280 × 800, 800 × 600 och 640 × 360. En
lista sidan själv kan skriva (fem lopp med femsiffriga poäng) ryms, med 6 pixlar till godo i
ett brett fönster och även i 400 × 700 i skala 2. `decode` godtar också bana 0 och 255.
**Åtgärd:** räkna kortets höjd ur raderna (det ser de oincheckade ändringarna ut att göra) och
håll det inom fönstret; korta raden överst eller flytta knappen under 480 pixlars bredd; godta
bara bana 1–24 i `decode`.

**0022:7 – Låg. Ett fall strax efter ett fall är gratis, på vissa öar hur många gånger som
helst.** Kommentaren i `world.rs` och `hopp-spel.md` motiverar det fria fallet med att en träff
redan har kostat. Koden frågar bara om skyddstiden går, och skyddet ges på nytt efter varje fall.
Från en flagga hinner figuren av ön och ned på 1,26–1,39 s i 81 av 396 kombinationer av flagga
och håll, på 18 av 24 banor (`r22_free_falls`, `out/free_falls.txt`). Med tangenten mot ögat
hållen i en minut vid första banans andra flagga: 46 fall, ett liv (`r22_free_fall_chain`).
På startön kostar varje fall (3,3 enheter till kanten). Ingen vinst i poäng, men regeln beror på
öns mått. **Åtgärd:** gör fallet gratis bara när en träff gav skyddet, eller skriv vad som gäller.

**0022:8 – Låg. Ett lopp som inte avslutas finns inte.** Loppet tar plats på listan först när
sista livet är borta, sista banan är klarad eller spelaren väljer "Avsluta" i en paus. Kortet vid
fyren har bara "Nästa bana", och `vy_suspend` sparar ingenting om loppet. Fallet
`keep-cleared-reinit` (`gen_ui3.py`): boten klarar bana 2 med 2 060 poäng, fliken läggs undan och
öppnas igen, och kortet säger "Bana 2 av 24, Ängarna, klarad" och "Topplistan är tom."
`keep-over-reinit`, där loppet avslutas först, har "Topplista: 2 060 (bana 3)". Läst, inte
prövat: två flikar med sidan läser listan var för sig vid start och skriver hela, så den som
sparar sist skriver över den andras lopp. **Åtgärd:** för in loppet på listan vid `vy_suspend`
och vid varje fyr (och ersätt samma lopps tidigare plats), eller skriv i texten att ett lopp
måste avslutas.

**0022:9 – Låg. Sidans rad ligger över 4 hundradelar för högt på nivå 2 i låga breda fönster.**
Påståendet är 4 åt båda håll. Under håller det: som mest 2,94 i 1,73 miljoner bilder (bana 22,
7680 × 1200, ett fall mot ögat). Över håller det inte överallt: 4,24 på bana 24 i 2560 × 100
(raden säger 30 %, bilden kostade 2 060 970, alltså 25,8 %) och 4,06 på bana 22 i 5120 × 300, i
bilden efter start på nivå 2 (`gen_strip.py`; `r22_gap_strips`, `out/gap_strips.txt`). Tolv
lopp till i sådana fönster ligger på 3,7–4,0. Felet är åt det ofarliga hållet: sidan tror att
bilden kostar mer än den gör. Testet kör nivå 2 bara i 1280 × 800. **Åtgärd:** lägg nivå 2 i
2560 × 100 på bana 24 i testet och passa om det som väger tyngst där (molnen och rutnätets
rutor), eller skriv gränsen som den är mätt.

**0022:10 – Låg, krävs (text). Sex ställen säger annat än mätningen.**
(a) `gfx.rs`, kommentaren vid `ROOM`: "reckoned at 5.5 million in a window 1280 by 800" på vilken
bana som helst. Bana 16 räknas till 5,78 M där (`r22_paths_and_1280`), riktigt bränsle 5,81 M.
Samma kommentar har 6,3 M för fallet i 7680 × 1200; testet skriver 6,11 M, som `EXEMPEL.md`.
(b) `EXEMPEL.md`: "Den dyraste bild som mätts med riktigt bränsle är 6,05 M". Jag fick 6,32 M;
se nedan. I 1280 × 800 står 5,28 och 5,74 M för botens spel; ett hopp av startön på bana 19 ger
6,03 M där.
(c) `hopp-spel.md`: meningen om kopian (0022:2).
(d) `EXEMPEL.md`: "träden håller att mynt, liv och tid blir desamma i sviten som i testet".
Träden håller vad sviten gav; ingen jämför dem med testet (0022:3).
(e) "Spelet styrs bara med tangentbord": ett klick startar, och fem knappar tar klick.
(f) Smått: nativ clippy med `--all-targets` klagar på `self.n % 3 != 0` i `tests.rs` rad 764
(grinden kör bara wasm32, som är ren). Fallet `-course8` har `frames = 12` och kör 2.
**Åtgärd:** rätta (a)–(e) till det som är mätt; (f) när någon ändå är där.

## Det som höll

- **Varje bana går att klara.** Boten i 4 ms-steg och i 16 ms-bilder genom sidan: alla 24, varje
  mynt och hjärta, inga fall, inga träffar, 12–42 s mot banans 30–85. Den fuskar inte: det den gör
  är tangenter, och kopian ger den bara framsynthet. Hur mycket framsynthet som behövs mätte jag
  (`r22_bot_windows`): stående mitt på varje plattform i 12 s går 308 av 431 ben alltid att ta;
  13 har ett längsta fönster under en sekund, det snävaste 464 ms (bana 16, ben 11: en fil och en
  plattform som ska stämma samtidigt, 5 % av tiden), nästa 512 ms. Inget ben kräver en viss bild.
  En bot som dröjer 0,1 eller 0,2 s efter prövningen klarar alla 24 med 12 respektive 16 fall och
  träffar sammanlagt (`r22_sloppy_bots`); med 0,3 s fastnar min bot i fall på ett ben på bana 13,
  och jag har inte rett ut om det är boten eller benet.
- **Där figuren sätts tillbaka är det fritt.** På alla 99 flaggor, över varje fiendes hela varv:
  ingen fiendes låda når platsen, närmast 0,47 enheter (`r22_respawn_and_lanes`). Ingen fiende
  går genom platsen under ett mynt eller hjärta, och ingen är inom 2,3 enheter från fyren, så
  vunnet och förlorat kan inte hända i samma steg.
- **Samma tangenter, samma spel, native som wasm.** Botens skript för alla 24 banor i riktiga
  runtimen: slutkortets rader och raden nederst (ritsteg, kB, budget) är tecken för tecken det
  nativa testets, och likaså vid 117 stopp mitt i loppen (bild 150, 400, 700, 1 000 och 1 300).
  19 hela spel körda en gång till: diff 0,000 %. Grafiknivån ändrar inte spelet (fem nivåer, tre
  banor, samma bildantal och poäng).
- **Budgeten.** Ingen bild över 8 M i något av 9 480 fall: kortet före start på alla banor och
  nivåer i 13 fönster (64 × 64 till 16000 × 900, skala 0,5–2) 5,95 M som mest; botens hela spel
  på alla banor på nivå 5, 4 och 2 i 11 fönster 6,13 M; höga fönster (941 × 3000 till
  2000 × 8000) 6,11 M; fall från sex ställen längs varje bana åt fyra håll i fyra fönster
  6,13 M. Det dyra är banornas början, inte deras slut. **Dyraste bild jag fick
  fram: 6 317 345 bränsle (79 %)**, bana 19, nivå 5, 7680 × 1600, upp-vänster i 45 bilder och
  sedan vänster med ett hopp av startön (`search-c19-UL45-L-j`, `gen_budget.py search`); 1 800
  slumpade tangentföljder från starten på fyra banor gav som mest 6,28 M.
- **Taket.** Med taket sänkt till 2,0, 3,0, 4,0, 5,0 och 5,6 M i egna byggen (240 fall var:
  kort, botens spel, fall) kostar den dyraste bilden 0,93, 0,88, 0,67, 0,46 och 0,24 M över
  taket i riktigt bränsle. Rummet är 1,05 + 0,4 = 1,45 M. `PLAIN` mäts på nivå 1 och är inte
  exakt det som blir kvar (tinget som ritas när taket nås ritas färdigt på sin nivå), men
  marginalen räcker. Öar och träd efter taket fångas av ett test; gnistorna inte (0022:3).
- **Reglerna.** Ett fall från 1 till 20 enheter rakt ned på den som går eller svävar är alltid
  ett hopp på den (ingen tunnling: högst 0,12 enheter per steg mot minst 0,21), på den taggiga
  alltid en träff. Ett hopp rakt upp i en svävare är en träff. Hjärtan stannar vid fem. 32 mynt
  fyller bitarna utan spill, och generatorn ger högst 25 mynt, 9 fiender och ett hjärta.
- **Sidans gång.** Ingen tangent gör två saker: Enter på "Till start" med fokus går till kortet
  och inte vidare in i ett lopp; ett klick på bilden startar bara före start; pilen hållen
  stannar vid bana 24; `VISIBILITY` synlig kommer bara efter dold. Poängen räknas en gång.
- **Lagringen.** 30 byte är rätt (1 + 5 × 5 + 4). Sparas vid varje fyr och vid loppets slut. Ett
  nekat `state_put` försöks inte igen, och kortet säger "Listan sparas inte här". Utan storage
  spelar sidan likadant (`keep-over-nostore`).
- **Texten.** Stämmer med mina mätningar: nivåtabellen (114, 340, 655, 1 080, 1 615 ritsteg; 7,
  16, 31, 48, 64 kB; 0,72, 1,52, 2,77, 4,02, 5,10 M; 101, 222, 424, 636, 765 `PATH`), 12 och 28
  plattformar, 46 och 123 enheter, fiender från bana 2, 5 och 9, hjärta var tredje bana, 5,28 och
  5,74 M i `-max` och `-course19-max`, 0,94 M på nivå 1, 5,99 och 6,11 M räknat, 0,33 till godo,
  2,5 under och 2,5 över i `vy-cli`-testet.
- **Bilderna.** Öppnade: `-course14-foes`, `-course19-max`, `-course8`, `-over`, `-paused` och ett
  tiotal egna. Figuren är en kantig robot med ljust huvud, antenn och turkos kropp; de som går är
  röda kuber med ögon och tofs, den taggiga en mörkblå kub med vita taggar, den som svävar en
  lila kub med vingar. Inget liknar någon känd figur. Inget ritat i fel ordning som jag kunde
  se, och texten är läsbar på natten och i frosten.

## Inte prövat

- Ingen har sett bilden röra sig, och ingen människa har spelat. GL-vägen och fönstret är inte
  körda; tabellen över vad klienten gör av bilderna är författarens och inte ommätt.
- `cargo test --workspace`, arbetsytans clippy och fmt, `tools/test_modules.sh` för andra
  moduler, macOS och Windows.
- Bildtider som växlar på annat sätt än 16, 17, 17, och om en människa klarar bana 23 i 25
  bilder per sekund (0022:2).
- Vad `vy_event` kostar när pilen hålls före start (en bana byggs per tryck); runtimen mäter
  bara bilder.
- Två flikar mot samma lista (0022:8), och de oincheckade ändringarna i `/home/claude/vy`.

## Uppföljning

Av `b766047` (rättningarna) och `b251e76` (guldbilderna) ovanpå `d2f4beb`; `e35f062` är den här
sidan som den skrevs. Arbetskopian flyttad till `b251e76` och modulen byggd om: 157 899 byte, byte
för byte den i `target/wasm/`. Samma arbetssätt som ovan: egna konformansfall i riktiga runtimen,
egna tester i modulen, fel inlagda ett i taget; arbetskopian är återställd. Nytt i
`/tmp/review22-tools`: `gen_ui2u.py`, `ui_check_u.py`, `gen_strip2.py` till `gen_strip4.py`,
`mutate_u.py`, testerna `r22u_*` i `scratch.rs`, resultat i `out/u_*.txt` och
`out/mutants-u.txt`; `gen_ui.py` och `gen_ui3.py` skriver nu till `root-uiu` och `root-ui3u`.

Grindarna: modulens 70 tester (70 av 70, 17 s), `cargo fmt --check`, wasm32-clippy och nu också
nativ clippy rena; de sexton fallen diff 0,000 % mot de incheckade guldbilderna (dyraste bild
5 740 831); de två `vy-cli`-testerna gröna; `tools/spec_trace.py` 143 av 143. Utanför
`modules/hopp`, `conformance`, `docs` och `budget_tests.rs` är inget ändrat.

**0022:1 – rättat, med en lucka kvar (U1).** Mina fall om igen i riktiga runtimen
(`gen_ui2u.py`, `root-ui2u`): `flow-next-click-space` och `flow-next-click-enter` ger nu "Bana 2"
med knappen "Paus", alltså ett lopp på den valda banan; två klick på "Nästa" och mellanslag ger
bana 3 i lopp; ett klick på "Grafik" och mellanslag ger nivå 4 och ett lopp. I pausen fortsätter
Enter och mellanslag efter ett klick på "Grafik"; vid fyren går Enter vidare och på slutkortet
till start. Det som ska vara kvar är kvar: Tab till "Avsluta" och Enter avslutar loppet
(`pause-tab3-quit-enter`: "Slut"), Tab till "Nästa" och Enter byter bana, Tab till "Paus" under
loppet och Enter pausar, och nästa Enter fortsätter. Mellanslag hoppar under loppet vad som än
har fokus. Ingen tangent gör två saker i något av de 41 fallen.

**0022:2 – rättat.** `r22_play_through_all`: inga fall och inga träffar på någon av de 24 banorna
i 16, 17, 17 ms. `play_through` kräver det nu själv, och utan raden `b.n -= 1` faller två tester
(inlagt fel). Gränsen vid 40 ms står i `EXEMPEL.md` och i noteringarna som den är: inte prövad
med en människa.

**0022:3 – rättat.** De fem fel som ingenting fångade fångas nu av modulens tester: tidsbonusen
utan golv och alla-mynt-bonus trots mynt kvar (`a_course_earns_what_it_gave`), hopp räknat från
fötterna (`a_foe_is_jumped_on_from_its_upper_half`), inget skrivet vid fyren
(`a_run_is_on_the_list_before_it_is_over`), gnistor efter taket
(`specks_wait_when_there_is_no_room`). Testet för botens fall läser träden: jag ändrade liv, mynt,
poäng och tid i `hopp-course19-max.json`, en i taget, och testet föll varje gång. Därför fångas
också "en fiende ger 100" nu av modulens tester. De fem andra som bara bilderna såg ser
fortfarande bara bilderna (och `vy-cli`-testet för de två talen i räkningen); det räcker. 27 nya
fel riktade mot den nya koden: 22 fångas av modulens tester, resten står i U5.

**0022:4 – ägarens beslut, oförändrat.** Noteringarna återger min tabell. Med modulen som den är
nu (157 899 byte), två omgångar om 100: `compile.hopp` P50 176–199 ms mot 118–121 före grenen,
regression båda gångerna; `compile-hit.hopp` P50 0,80–0,81 ms och P95 0,95–0,97 av budgetens
1,00; `raster.page.hopp` 4,55–5,22 ms.

**0022:5 – rättat.** `det-c24` i riktiga runtimen: "Framme!" och "Poäng 3 880 · bana 24 klarad."
Nativt (`r22u_began`): från bana 23 "bana 23 till 24 klarade.", ett lopp som började på bana 1
"Hela vägen!" och "alla 24 banor klarade.", och den som avslutar på bana 24 får "Slut" och
"slutade på bana 24.".

**0022:6 – rättat i sak; resterna står i U2 och U3.** 475 egna bilder (`gen_ui.py`: 19 fönster,
från 320 × 196 och 2560 × 100 till 1280 × 800, fyra kort, sju sparade listor; `ui_check_u.py`):
ingen rad når knapparna i något fall, inte heller med fem lopp om 4 294 967 295 poäng; raden
nederst ritas aldrig över kortet; knapparna ligger inom fönstret från 240 pixlars höjd. Raden
överst (`bar-c24-*`, tolv bredder från 320 till 800): ställningen slutar minst 12 pixlar före
knappen i alla, och under 480 ritas inte sidans namn. En sparad lista med bana 255 läses som tom
(`ui-ready-1280x800@1-max255`).

**0022:7 – rättat.** `r22_free_fall_chain`: tangenten mot ögat hållen vid första banans andra
flagga ger tre fall och slut (förut 46 fall för ett liv). `r22u_struck`: av 395 andra fall från
en flagga är inget gratis utan en träff (tio var betalda av en träff på vägen). Vid kanten med en
taggig bakom sig: träff 3 → 2, fallet 0,96 s senare gratis, nästa fall 2 → 1, nästa slut. En
träff, 1,6 s stilla och sedan ett fall kostar. Inget nytt att utnyttja: efter fallet som en träff
betalade ger skyddet inte fler gratis fall.

**0022:8 – rättat.** `keep-cleared-reinit` säger nu "Topplista: 2 060 (bana 2)" efter att fliken
lagts undan vid fyren och öppnats igen. Försök att ha sönder det, nativt (`r22u_record`,
`out/u_record.txt`) och i runtimen (`gen_ui3.py`, `root-ui3u`): en full lista där loppet går in på
plats 4 vid första fyren och plats 3 vid nästa (en post, de andra orörda); tre `vy_suspend` i rad
i en paus, två på slutkortet och en på startkortet (ingen dubblett, inget skrivet för ett lopp
som inte finns); ett andra lopp i samma sida som går om det första (det första står kvar); lika
poäng som två äldre lopp (står sist av de tre); en full lista av bättre lopp (inget ändras);
inget tjänat (inte på listan, "Inte på topplistan den här gången."); nekad lagring (listan i
minnet, värden tillfrågas inte igen); platsen på slutkortet stämmer med listan. Två flikar skriver
fortfarande över varandra; det står nu i `EXEMPEL.md`.

**0022:9 – delvis; se U4.** Gränsen är flyttad till 4 under och 5 över och mitt värsta fönster
står i testet (4,2 över där, 2,8 över i medel).

**0022:10 – rättat.** Kommentaren vid `ROOM`, den dyraste bilden (6,32 M; med den nya modulen
6 321 094 i samma fall), meningen om kopian, vad träden håller och "bara tangentbord" i
`EXEMPEL.md` stämmer nu; `-course8` har `frames = 2`; nativ clippy är ren. Tre småsaker i U6.

### Nya fynd

**U1 – Låg. Tangentbordet först och sedan musen på samma knapp: tangenterna är fortfarande
knappens.** `by_keys` ändras bara av `FOCUS`, och värden skickar ingen när ett klick träffar den
nod som redan har fokus. `hole-tab4-next-click-space`: Tab fyra gånger (fokus på "Nästa"), ett
klick på "Nästa" (bana 2), mellanslag: "Bana 3 av 24" och kortet kvar. Likadant med "Grafik"
(`hole-tab1-level-click-level-space`: nivå 5, inget lopp) och vid fyren
(`cleared-tab-level-click-level-enter`: Enter går inte vidare). Nativt: `r22u_keys`. Ett klick på
en annan knapp eller på bilden ger tangenterna tillbaka till kortet (prövat). Smått i samma kod:
vid fyren och på slutkortet, där mellanslag inte är kortets tangent, trycker mellanslag den
knapp som klickades sist (`cleared-click-level-space`: nivå 4 blir 5).
**Åtgärd:** `self.by_keys = false` vid varje `PointerDown`, och ett test med Tab, klick, mellanslag.

**U2 – Låg. Kortet är högre än sin text: det täcker figuren i 800 × 600 och gömmer rader som
skulle rymmas.** `CARD_CHAR` 8,4 är mockens bredd per tecken. Klientens typsnitt ger 6,7 för
löpande text (51 tecken på 340 pixlar i raden överst) och omkring 7,9 för siffror, och en rad är
17,5 hög mot `CARD_ROW` 20. För listan med de längsta talen träffar uppskattningen (tre rader);
för allt annat är den för stor. Mellan sista raden och knapparna är det 55 pixlar på startkortet
i 1280 × 800 och 800 × 600, där 18 vore exakt, och 48–100 i smala fönster. Två följder: i
800 × 600 slutar startkortet vid y 392 (förut 338) och täcker figurens huvud, mot vad
kommentaren i `layout` säger (guldbilden `hopp-800x600@1-unsaved.png`); och i 320 × 480 visas 5
av startkortets 7 rader medan 100 pixlar står tomma över knapparna (`ui-ready-320x480@1-real`).
`the_card_holds_its_lines` kan inte se det: i mocken är uppskattningen exakt.
**Åtgärd:** mät raderna med `text_measure` i kortets bredd (sidan gör det redan för raden
överst), eller sätt `CARD_CHAR` efter klientens typsnitt (7,9 håller för siffror) och `CARD_ROW`
17,5.

**U3 – Låg. I låga fönster blir fel rad kvar, det överhoppade finns inte i trädet, och i skalets
minsta fönster sticker knapparna ut.** (a) Raderna hoppas över uppifrån. På startkortet blir
banans rad kvar, vilket är rätt. På slutkortet och vid fyren blir "Enter går till start." och
"Enter går vidare." kvar, och poängen, platsen och vad banan gav försvinner (104 av 475 fall har
en enda rad, till exempel `ui-over-1280x260@1-real`). (b) Det som inte ritas registreras inte
heller: de överhoppade raderna, raden nederst (borta i vila i 218 av 475 fall, bland dem hälften
av fallen i 640 × 360) och sidans namn under 480 pixlar saknas i det semantiska trädet, fast
raden överst lämnar hela ställningen i sin nod. SPEC-10.1.1 låter trädet vara helt också för det
som inte syns. (c) Kortet behöver 228 pixlar. Skalets minsta fönster är 320 × 240 och
adressfältet tar 44, så sidan får 196: knapparna ligger vid 172–208, 12 pixlar under kanten
(`ui-*-320x196@1-*`; de syns och går att klicka). I 320 × 240 med en lista går kortets nederkant
8 pixlar ut. Testet går ned till 320 × 240.
**Åtgärd:** låt poängraden stå sist på slutkortet och vid fyren; registrera noderna också för det
som inte ritas; lägg 320 × 196 i testet.

**U4 – Låg. 0022:9: den nya gränsen är satt där min mätning råkade sluta, och den håller inte
längre bort.** Jag mätte bilden efter start på nivå 2 och 3 i 3 661 remsor (`gen_strip2.py` till
`gen_strip4.py`). I samma höjd som testets fönster: 4,86 över i 5120 × 100 på bana 22 (raden säger
27 %, bilden kostade 22,1 %). I bredare och lägre remsor: 5,75 i 12000 × 120, 5,37 i 7000 × 30;
18 av 441 fall över 5. I fönster klienten kan visa (sidan minst 196 hög; 196 fall upp till 10240
brett) är det som mest 4,48, så där håller 5. Under är oförändrat: som mest 2,4 i 97 824 bilder
om igen (`r22_gap_bot` på bana 3, 16, 22 och 24), 2,94 förut. Är det ett ärligt sätt att avgöra
saken? Riktningen är ofarlig, sidan tror att bilden kostar mer än den gör, och texten säger rakt
ut att talen inte är ompassade. Det som inte stämmer är "som mest 4,2 över" och "fönster av alla
former" bredvid en gräns på 5. Och felet är inte brus: i testets egen remsa ligger räkningen 2,8
över i medel, vilket en ompassning av molnens del skulle ta bort.
**Åtgärd:** passa om det som molnen kostar; eller håll bara "under" som gräns, säg att "över"
gäller fönster som klienten kan visa (4,5 mätt), och skriv 4,9 och 5,8 för remsorna.

**U5 – Låg. Tre luckor i de nya testerna.** Av de 27 nya felen fångas fem av ingenting
(`mutate_u.py`, `out/mutants-u.txt`):

| Fel | Vad det säger |
| --- | --- |
| kortets tangenter gäller inte vid fyren och på slutkortet | 0022:1 är prövat på startkortet och i pausen, inte på de två andra korten |
| ett fall är gratis hur långt efter en träff som helst (`!self.struck`) | inget test faller efter att skyddet gått ut |
| "Framme!" också när loppet avslutas på bana 24 (`last` utan `won`) | inget test avslutar på sista banan |
| `decode` godtar en tom plats med bana | ofarligt: ett värde sidan aldrig skriver |
| `by_keys` står kvar när fokus lämnar knappen | likvärdigt: regeln sist i `event` gör då samma sak som den nya grenen |

**Åtgärd:** tre korta tester: klick på "Grafik" vid fyren och på slutkortet, sedan Enter; träff,
1,5 s, fall, ett liv till borta; "Avsluta" på bana 24 ger "Slut".

**U6 – Låg (text).** (a) Nivåtabellen i `EXEMPEL.md`: kortets bilder kostar nu 12 000 mer (raden
överst mäter sina former), så bränslet är 0,73, 1,53, 2,79, 4,03 och 5,11 M; tabellen har de
gamla talen, en enhet lägre i sista siffran. (b) "som mest 4,2 över" (U4). (c) `hopp-spel.md` har
kvar "Spelet styrs bara med tangentbord." under "Inte gjort".

### Det som höll, och det jag inte prövade

- Native och wasm räknar lika också med de nya reglerna: botens skript för alla 24 banor (samma
  tangenter som förut, bild för bild) ger samma slutrader, och de 117 stoppen mitt i loppen
  likaså.
- Budgeten: de 144 tyngsta fallen ur sökningen från starten om igen, dyraste bild 6 321 094
  (3 749 mer än förut, samma fall); botens spel på fyra banor bild för bild (48 spel) som mest
  6 134 000, raden som mest 2,4 under och 3,9 över där.
- Guldbilderna, öppnade: `hopp-1280x800@1`, `-course8`, `-paused` och `-unsaved`. Korten har sina
  rader i den nya ordningen, raden överst i det smala fönstret är "B1 · 3 liv · 0" utan sidans
  namn, inget är ritat över något annat. Det enda att anmärka är U2.
- Inte prövat: hela svepet om 9 480 fall är inte kört om (bara de tyngsta, remsorna och korten);
  `cargo test --workspace` och arbetsytans clippy; GL och fönstret; en lång lista utan lagring i
  klientens typsnitt (går inte att förinställa; bara i mocken); två flikar. Ingen har sett bilden
  röra sig, och ingen människa har spelat.
