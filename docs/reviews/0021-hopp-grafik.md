# Granskning 0021 – Hopp: ny grafik och fem nivåer

Commit `3cce351`, `6b8e7ba`, `b06aec4`, `78dec60` ovanpå `1e4d6f1`. Granskat: `modules/hopp/src/`
(`gfx.rs`, `lib.rs`, `fx.rs`, `view.rs` och delar av `scene.rs`, `world.rs`, `tests.rs`), diffen i
`crates/vy-render/src/gl.rs`, `crates/vy-shell/tests/gl.rs` och `crates/vy-sdk/src/frame.rs`,
testet i `crates/vy-cli/src/budget_tests.rs`, de sju `hopp-*`-fallen och alla sju guldbilderna,
avsnittet "Hopp" i `docs/EXEMPEL.md` och `docs/notes/hopp-grafik.md`. Granskaren skrev ingen av
koden. Allt är kört i en egen arbetskopia på `78dec60` (`/tmp/review21`) med de färdigbyggda
binärerna; arbetskopian är återställd. Mina fallfiler och felinläggningar ligger i
`/tmp/review21-tools`.

Inte prövat av mig: OpenGL-testet (jag har läst författarens tre körningar i `/tmp/gate/`),
arbetsytans tester, clippy och spårning för hela arbetsytan, `vy-cli bench` och budgettestet i
`vy-cli`. Ingen har sett bilden röra sig i ett fönster. Och: filerna `gfx.rs`, `scene.rs`,
`lib.rs` och `actors.rs` i `/home/claude/vy/modules/hopp` är inte längre de i `78dec60`; där
finns bland annat ett nytt tak för kulissen (`BACKDROP`). Den versionen är varken granskad
eller mätt här. Uppföljningen av `f2bd991`, `7545f39`, `ca69de6` och `af253db` står sist på sidan.

**Rekommendation.** **Klar.** Ändrad efter uppföljningen sist på sidan: 0021:1 och 0021:4 är
rättade i `ca69de6`, och den dyraste bild jag fick fram kostar 6,81 M av 8 M. Kvar är ägarens val
i 0021:7 (undantaget i prestandagrinden) och två småsaker i text som inte hindrar (U1, U2). Ingen
har ännu sett bilden röra sig, och GL-vägen är inte körd på ett grafikkort. Den första
rekommendationen var **klar efter 0021:1 och 0021:4:**

1. Löftet att taket håller budgeten i varje fönster stämmer inte: nivå 5 kostar 8,3–8,9 M av
   8 M i ett lågt, brett fönster. Rätta taket och lägg ett test med riktigt bränsle, eller
   stryk löftet (fynd 1).
2. Tre meningar i texten säger mer än underlaget (fynd 4).

Talen i tabellerna stämmer med mina mätningar, bilderna ser rätt ut och spelets regler är orörda.
Det som brister är det enda nya löftet (taket), och testerna kring det.

**Vad ändrades.** Hopp ritar en hel värld (hav, moln, klippor, träd, 24 öar som bara syns,
gnistor) i fem grafiknivåer som byts med 1–5, och en rad nederst visar bildtakt, ritsteg, kB och
sidans egen räkning av budgeten. I klienten: GL-vägens textur för banors täckning är så bred som
fönstret och har ett tak i höjd; i SDK:t två nya metoder på `Path`.

**Spec-id som berörs.** SPEC-5.3.3 (budgeten), SPEC-2.1.5, SPEC-6.2.2, SPEC-12.2.4, SPEC-C.1.2,
SPEC-11.3.2 (GL-testet). `SPEC.md`, `crates/vy-abi` och `docs/ABI-1.0.md` är orörda (`git diff
--stat` över de tre är tom).

**Risk.** Sidan har inga capabilities; fel stannar i sandlådan. Det som drabbas är det sidan finns
till för: ägaren ska väga bildtakt mot kraft, och då måste talen i raden och löftena i texten
gå att lita på. Ändringen i `gl.rs` rör varje sida som ritar banor i fönstret på Windows och
Linux, och är bara prövad på en mjukvaru-GL.

**Bevis.** Eget: modulens 44 tester (44 av 44), modulens wasm32-clippy och `cargo fmt --check`
utan anmärkning; de sju konformansfallen (diff 0,000 %, dyraste bild 5 571 362 bränsle); modulen
byggd om ur `78dec60`, byte för byte den som mätningarna gjordes på (113 320 byte); drygt hundra egna
konformansfall med riktigt bränsle; 24 avsiktliga fel; en egen spelare mot öarna som bara syns;
sju guldbilder öppnade. Från författaren, inte omkört: GL-körningarna, `bench`-talen, budgettestets
2,5 och 3,7 hundradelar.

**Nya beroenden.** Inga. `modules/hopp/Cargo.toml` byter bara `opt-level` till 3.

**Hotbild.** Oförändrad. Ingen ny import, ingen capability, inget sparas.

## Fynd

**0021:1 – Hög, krävs. Taket håller inte budgeten i ett lågt, brett fönster.** `docs/EXEMPEL.md`
säger att sidan i ett för brett fönster "ritar resten av bilden som nivå 1 … men bilden håller
budgeten", och `gfx.rs` rad 41–48 att taket finns "so that no window, however wide, makes the page
pay more than a frame may cost". Jag mätte riktigt bränsle (`vy-cli conformance --update --stats`
på egna fall; nivå 5, före start, skala 1). Miljoner bränsle; budgeten är 8,00; `!` är över:

| Bredd | höjd 100 | 200 | 300 | 400 | 600 |
| --- | --- | --- | --- | --- | --- |
| 1280 | 7,52 | 5,82 | 5,28 | 5,19 | 5,42 |
| 1920 | 8,51 ! | 7,01 | 6,28 | 5,98 | 5,95 |
| 2560 | 8,85 ! | 7,60 | 6,95 | 6,57 | 6,39 |
| 3440 | 8,87 ! | 8,38 ! | 7,34 | 7,07 | 6,76 |
| 5120 | 8,87 ! | 8,88 ! | 8,40 ! | 7,73 | 7,12 |
| 7680 | 8,86 ! | 8,88 ! | 8,90 ! | 8,59 ! | 7,88 |

Också 2560 × 160: 8,26 M. Fönstret får vara 320 × 240 som minst (`vy-shell/src/window.rs` rad 290)
och adressfältet tar 44, så en remsa på 3440 × 200 går att dra fram på en bred skärm.

Orsaken, läst i `scene.rs` (`glints`, rad 403–446) och mätt med ett tillfälligt test: i ett lågt
fönster ser ögat mycket hav åt sidorna. Glittret ritas först och får hålla på tills räkningen når
6,6 M (5 200–5 300 rektanglar i 1920 × 100 och 3440 × 200). Sedan ritas hela världen, också de 24
öarna och träden som nivå 1 aldrig ritar, och den delen räknar pennan själv till 1,05 M till.
Pennans summa blir 7,65 M, så raden skulle visa 96 % när bilden kostar 105–111 %: räkningen
ligger 9–15 hundradelar under, mot 2,5 i de fönster testet mäter. Skillnaden är arbete pennan
inte räknar: rutorna i glittrets rutnät som den går igenom utan att rita något. Regeln "kvar är
1,4 M och en bild på nivå 1 kostar under 1 M" räknar alltså med fel rest och fel marginal.

Följden är mild: värden skickar `BUDGET`, sidan går ned till nivå 4, och nivå 4 höll i alla
fönster jag prövade (som mest 7,76 M i 12000 × 400). Spelet stängs inte av: i fyra spelade fall
(3440 × 160, 3440 × 200, 5120 × 300, 12000 × 400) var bara första bilden över. Men löftet är fel,
taket gör inte det det finns till för, och i de här fönstren blir hela världen kal medan havet
glittrar för hela budgeten. Inget test mäter riktigt bränsle där taket slår till:
`the_highest_level_fits_a_frame` jämför pennans egen räkning med 7,2 M, och `budget_tests.rs` kör
800 × 600, 1920 × 1080 och 3440 × 1440, där taket aldrig nås. I 3000 × 600, fönstret texten
nämner, höll det: 6,74 M som mest genom ett helt spel.
**Åtgärd:** ge kulissen en egen del av budgeten, räkna rutorna som gås igenom, och lägg riktigt
bränsle för ett lågt brett fönster (3440 × 200 och 7680 × 400) i `budget_tests.rs`. Eller som
minst: stryk löftet i `EXEMPEL.md`, `hopp-grafik.md` och `gfx.rs` och skriv vad som händer (en
bild över, sedan nivå 4).

**0021:2 – Medel. Tre avsiktliga fel fångas av ingenting: taket i kulissen och nivå 2.** Jag lade
in 24 fel, ett i taget, och körde modulens tester efter vart och ett. 16 fångades: bortvända
sidor ritas (4 tester), `turn` med cosinus och sinus ombytta, taket sätter aldrig nivå 1,
gnistor med nytt frö varje gång, gnistor som inte nollställs vid nytt spel, fel antal byte för en
bana, tangenterna 1–5 ett steg fel, en pixels glipa i havet, `BUDGET` sänker två nivåer, det
skymda ritas sist, det närmaste först av två ting i varandra, pennan räknar en bana 1 000 för
billigt, tre gånger så många gnistor på nivå 5, knappen går inte runt, former till höger om mitten
ritas inte, färgen tonas inte med avståndet. För de åtta andra byggde jag modulen till wasm och
körde konformansfallen:

| Fel | Modulens tester | Guldbilder och träd |
| --- | --- | --- |
| glitter först från nivå 4 | inte fångat | fångat (3 fall) |
| gnistorna ritas före tingen, inte sist | inte fångat | fångat (`-max`, 0,34 %) |
| tagna mynt ritas ändå | inte fångat | fångat, knappt (`-jump`, 0,136 % mot gränsen 0,1 %) |
| ytorna växer inte 0,7 pixel (skarvar) | inte fångat | fångat (alla sju, 1,7–4,5 %) |
| budgetandelen i raden räknas mot 10 M | inte fångat | fångat (trädet i 4 fall) |
| öarna vid sidan först från nivå 3 | inte fångat | **inte fångat** |
| kornen i luften bryr sig inte om taket | inte fångat | **inte fångat** |
| glittret bryr sig inte om taket | inte fångat | **inte fångat** |

De tre sista säger två saker. (a) Ingen bild visar nivå 2 eller 4: fallet `-budget` passerar
nivå 2 men bilden tas på nivå 1, och `five_levels` kräver bara att varje nivå skickar mer än den
före. Nivå 5 syns bara i slutbilden vid fyren (1 040 ritsteg, 27 %), aldrig där den är tyngst.
(b) Taket är prövat som mekanism (`the_pen_keeps_within_a_frame`) men inte där det ska verka: tar
man bort det ur glittret, just det som spränger budgeten i fynd 1, är allt grönt.
**Åtgärd:** guldfall på nivå 2, 4 och 5 före start; ett test som tar ett mynt och kräver att det
är borta ur nästa bild; och testet från fynd 1, som också fångar de två sista raderna.

**0021:3 – Låg. Testet om öarna som bara syns bevisar mindre än texten säger, men det höll när
jag spelade mot det.** `what_is_only_seen_is_out_of_reach` (`tests.rs` rad 1698–1744) räknar: ett
hopp från plattformens låda, med plattformens fart, når högst `RUN` × tiden i luften, och ön ska
ligga 0,5 längre bort. Det den tar med är rätt (hoppets höjd med hållen tangent, fjäderns kast,
plattformens fart; ingen plattform rör sig i höjdled). Den utelämnar tre saker: figuren får hoppa
upp till 100 ms efter kanten (0,56 enheter), den står kvar med mitten 0,3 utanför kanten, och den
är 0,3 bred när den kommer fram. Det är 1,1 enheter mot marginalen 0,5, och minsta avståndet
utöver hoppet är 0,73 (ö 3 från plattform 5). Testet ser också bara på öns ovansida, inte på
sidorna eller klippan.

Egen spelare (tillfälligt test, borttaget): från var och en av de 16 plattformarna mot var och en
av de 12 öarna vid sidan, ansats över hela plattformen, hopp 0–96 ms efter kanten, hållen tangent,
styrning mot ön, var 100:e ms av plattformens varv. Figuren kom aldrig ned på en ovansida. I två
fall snuddade den vid en ös kant på väg ned, 0,02–0,03 enheter in och 1,2–1,5 under ovansidan
(ö 0 från startön, ö 3 från plattform 5); det syns inte. Spelaren är inte uttömmande.
**Åtgärd:** lägg de 1,1 enheterna i testets marginal (ö 3 behöver då flyttas ungefär en halv enhet
utåt), eller skriv att det som är prövat är att ingen landar på dem.

**0021:4 – Låg, krävs. Tre meningar säger mer än underlaget.**
(a) "håller räkningen mot vad runtimen debiterade, bild för bild" (`hopp-grafik.md`): testet
jämför en bild per omgång, 60 av drygt 480 (`budget_tests.rs` rad 1611–1637).
(b) "Varje nivå skickar ungefär dubbelt så mycket som den före upp till den fjärde, och den femte
hälften till": tabellen bredvid säger i bränsle 2,1, 1,9, 1,5 och 1,4 gånger, i ritsteg 3,0, 2,0,
1,6 och 1,6. Steget från 3 till 4 är hälften till, inte dubbelt.
(c) "I ett fönster bredare än någon skärm (prövat: 3000 × 600)": 3000 × 600 ryms på en skärm som
är 3440 bred, och det som spränger budgeten är låga fönster på vanliga skärmar (fynd 1).
Smått: display list anges i kB om 1 000 byte, avrundat uppåt, modulen i KB om 1 024.

**0021:5 – Medel, ägarens val. Raden mäter sidan, inte klienten.** Ägaren ville väga bildtakt mot
kraft i klienten. Av talen i raden är ritsteg, kB och "budget ≈" desamma på varje dator för samma
bild (samma display list, SPEC-2.1.5): de säger vad sidan kostar i sandlådan, inte hur hårt datorn arbetar.
Rasteriseringen, det som skiljer en dator från en annan, ingår inte i "budget ≈". Bildtakten
är det enda tal som beror på datorn, och den stannar vid skärmens takt: en dator som orkar
visar 60 på alla fem nivåerna. `hopp-grafik.md` säger det under "Inte gjort"; `EXEMPEL.md`
förklarar talen men inte den följden. Nivåerna ger verklig last (författaren mätte 1,8–7,3 ms per
bild i mjukvaruvägen; inte omkört av mig). **Åtgärd:** en mening i `EXEMPEL.md` om vad raden inte
visar; om klientens egen tid per bild ska synas är det en uppgift i klienten, inte i sidan.

**0021:6 – Låg. GL-rättningen: resonemanget håller, tre förbehåll.** Bredden `cw + 1` är precis
vad packningen kräver (`Shelves::place` lägger en texel till), aldrig över kortets största
textur, och en bana som ändå inte ryms ger processorvägen, inte ett fel. Höjdtaket är
texturens största höjd, så `GL_INVALID_VALUE` kan inte längre uppstå där. Författarens körningar
visar det: före rättningen `GL error 0x0501`, utan breddhalvan "drawn by the CPU path", med båda
grönt (231 sidbilder på GL, sämst Hopp 0,670 %). Förbehåll: (1) Täckningen har inget tak i byte:
upp till fönstrets bredd × texturens största höjd, och `upload_paths` kopierar den en gång till
(`paths.data.clone()`). En bild som precis ryms tar vid 3840 bred och 16 384 rader 63 MB, och
lika mycket till i kopian, varje bild. Förut var bredden 2 048. (2) Testets andra halva (40 040 rader)
prövar reträtten bara på en maskin vars största textur är lägre än så, och kräver inte att bilden
gick den vägen. (3) Prövat på Mesa llvmpipe, inte på ett grafikkort; hur många rader en bild av
Hopp på nivå 5 tar är inte mätt. **Åtgärd:** mät raderna för Hopp nivå 5 i 2560 × 1440 och sätt
ett tak i byte om talet är stort; kör `spec_11_3_2_gl_path` på ett riktigt kort före nästa release.

**0021:7 – Låg, ägarens val. Två saker som regelboken nämner.** (a) Prestandagrinden säger ingen
regression över 5 %. `compile.hopp` går från 82 till 157 ms och `raster.page.hopp` från 2,4 till
5,7 ms. Författarens skäl är rimligt (sidan är tre gånger större och ritar fyra gånger mer;
klienten är densamma), men det är ett undantag ägaren bör godta uttryckligen. Jag har inte kört
`bench` och inte prövat att övriga moduler är byte för byte oförändrade. (b) `Path::polygon` gör
samma sak som `move_to`, `line_to` och `close`, för en procent bränsle. Princip 1 säger ett sätt
att göra varje sak; här finns nu två i SDK:t (ABI:t är orört).

## Det som höll

- Tabellerna: ritsteg, `PATH`, kB och bränsle per nivå (0,67, 1,44, 2,68, 3,92, 5,33 M) stämmer
  med mina mätningar, liksom 5,57 M genom hela spelet, 1 437 frames, 126 händelser, 44 tester
  (29 förut), sju fall, rasterisering 2–17 %.
- Hela spelet på nivå 5, riktigt bränsle: 5,12 M i 800 × 600, 5,80 M i 1920 × 1080, 6,20 M i
  3440 × 1440, 6,29 M i 1080 × 1920, 6,58 M i 5120 × 1440, 6,81 M i 2560 × 400.
- `opt-level = "s"` ger 80 146 byte och 6,32 M på nivå 5, som texten säger.
- Nivå 5 i skala 0,5 och 2, i fönster från 8 × 8 till 8000 × 8000 och i höga fönster
  (400 × 8000): under budgeten. En lång bild ger högst tolv steg i världen (`MAX_FRAME_MS`).
- Guldbilderna: inget ritat i fel ordning som jag kunde se, raden läsbar och lik tabellen
  (nivå 3: 672 ritsteg, 32 kB, 34 %), kort text i det smala fönstret, nivå 1 som texten beskriver.
- `Path::polygon` ger samma byte som kommandona skrivna för hand; SDK:ts test jämför dem.

## Uppföljning

Av `f2bd991`, `7545f39`, `ca69de6` och `af253db` (arbetskopian på `af253db`; modulen byggd om
och byte för byte den som låg där, 112 849 byte). Samma arbetssätt som ovan: riktigt bränsle med `vy-cli conformance --update --stats`
på egna fall, fel inlagda ett i taget, allt i `/tmp/review21` och återställt.

**0021:1 – rättat.** Ingen bild över 8 M i något jag prövade. Mätt, riktigt bränsle:

- Mitt rutnät igen, nu större: nio bredder (800–16384) gånger nio höjder (40–2000), före start,
  nivå 5 och nivå 4. Nivå 5 kostar 2,40–6,37 M, nivå 4 2,25–5,31 M. De fönster som låg över
  förut: 1920 × 100 nu 3,64 M (var 8,51), 3440 × 200 4,52 M (8,38), 5120 × 300 4,98 M (8,40),
  7680 × 400 5,41 M (8,59), 12000 × 400 5,40 M (8,89).
- Ytterligheter på nivå 5: 1 × 1 och 8 × 8 2,3 M, 8000 × 8000 5,63 M, 400 × 8000 4,44 M,
  100 × 16384 2,62 M, skala 2 (1280 × 800: 5,44; 3440 × 1440: 5,84; 8192 × 400: 5,42), skala 0,5
  och 0,25 med upp till 65 536 logiska pixlar i bredd: 6,36 M som mest.
- Hela botens spel på nivå 5 i tretton fönster: som mest 6,57 M (16384 × 800 och 16384 × 2000);
  2560 × 400 5,73 M, 3440 × 200 4,68 M, 1920 × 100 3,94 M, 3000 × 600 6,33 M.
- En hållen pil i 220 bilder (figuren springer av startön och faller) åt vart och ett av fyra
  håll i fyra fönster: **6,81 M (85 %) är det högsta jag fick fram**, i 7680 × 1200 med pil
  vänster, bild 67; 6,79 M i 16384 × 800.

Varför det håller, läst i `gfx.rs` och `scene.rs`: detaljerna går efter ett fönster 800 högt
(`fine`), så ett större fönster ritar inte mer; glitter och moln slutar vid 1,9 M och räknar
rutorna de går igenom, också de tomma; och efter taket hoppas öarna och träden som bara syns
över. Kostnaden växer därför inte längre med fönstret utan stannar när hela världen syns.
Sidans egen räkning mot riktigt bränsle, före start i 64 fönster per nivå (320 bilder): som mest
1,3 hundradelar under och 3,8 över; testets gränser är 4 och 5,5.

Svaga punkter jag letade efter och inte fann: en rad i glittrets eller molnens rutnät gås igenom
hel innan taket prövas, men raden är högst omkring 2 000 rutor vid 16 384 pixlars bredd. Ett
förbehåll: taket (6,9 M) är nära. Med en egen sökning i modulens tester (från var och en av de
16 plattformarna åt fyra håll, 160 bilder, fyra fönster) räknade pennan som mest 6,81 M, alltså
1,3 % under taket, och nådde det aldrig. Meningen "inget fönster har hittats där högsta nivån
når dit" stämmer, med den marginalen. Når en bild taket försvinner öarna vid sidan i den bilden;
budgeten håller ändå. Räkningen är 6,9 + 0,7 + 0,4 = 8,0, och jag prövade den med riktigt
bränsle: i egna byggen med taket sänkt till 2,0, 3,5 och 5,0 M, så att det slår till, kostade den
dyraste bilden 0,80, 0,65 och 0,40 M över taket (hela spel och fall, sju fönster). Rummet är 1,1 M.
`vy-cli`-testet med riktigt bränsle i 1920 × 100, 3440 × 200 och 7680 × 400 har jag läst, inte
kört.

**0021:2 – rättat, med en rest som inte spelar roll.** Modulens tester är 46 (44 förut), alla
gröna; de tio konformansfallen går med diff 0,000 %. De åtta felen som modulens tester släppte
igenom förut, anpassade till den nya koden, och sex nya riktade mot det som ändrats:

| Fel | Modulens tester | Guldbilder och träd |
| --- | --- | --- |
| glitter först från nivå 4 | fångat (`each_level_draws_what_it_says`) | |
| gnistorna ritas före tingen | fångat (`the_game_is_seen_in_the_air`) | |
| tagna mynt ritas ändå | fångat (`the_game_is_seen_in_the_air`) | |
| öarna vid sidan först från nivå 3 | fångat (`each_level_draws_what_it_says`) | |
| budgetandelen räknas mot 10 M | fångat (`five_levels`) | |
| glittret bryr sig varken om sin del eller om taket | fångat (2 tester) | |
| konstanten `GROW` satt till 0 | inte fångat | fångat (alla tio, 1,2–4,4 %) |
| kornen i luften bryr sig inte om taket | inte fångat | inte fångat |
| nytt: `walked` räknar ingenting | inte fångat | fångat (trädet i 3 fall) |
| nytt: `fine` använder fönstrets riktiga brännvidd | fångat (`the_highest_level_fits_a_frame`) | |
| nytt: öar och träd hoppas inte över efter taket | fångat (`a_frame_with_too_little_room_is_finished_plainly`) | |
| nytt: molnen bryr sig inte om kulissens del | fångat (`the_highest_level_fits_a_frame`) | |
| nytt: kulissens del gäller inte alls (felet i fynd 1) | fångat (`the_highest_level_fits_a_frame`) | |
| nytt: havets band tunnas inte ut i ett högt fönster | fångat (`the_highest_level_fits_a_frame`) | |

Nivå 1, 2, 4 och 5 har nu var sin guldbild före start, där nivå 5 är som tyngst i banan. Testet
för ytornas 0,7 pixel jämför med konstanten själv, så det fångar att ytorna inte växer (prövat:
fångat) men inte att talet ändras; det gör bilderna. Det enda som fortfarande går igenom allt är
kornen i luften utan tak. Det är ofarligt: kornen ritas inte alls om taket redan är nått, och
annars är de högst 140 rektanglar, 0,17 M.

**0021:3 – rättat.** Testet räknar nu med det jag listade: tiden i luften förlängs med de 100 ms
figuren får hoppa efter kanten, med plattformens och figurens fart under den tiden, och 2 × 0,3
dras för överhänget och figurens bredd. Kravet är en kvarts enhet över det, och minst är 0,33
(kört: `the island nearest a jump is 0.32601917 out of reach`). Tre öar är flyttade utåt (ö 0, 3
och 10). Mot `world.rs`: hoppet som räknas är det längsta reglerna ger; fallets fart når aldrig
sitt tak på de här höjderna. Kommentaren säger rakt ut vad testet inte visar, att en fallande
figur kan snudda vid en ös sida eller klippa, och `EXEMPEL.md` säger detsamma. Det är en rättvis
beskrivning av det jag såg. Min egen spelare har jag inte kört om.

**0021:4 – rättat.** (a) Budgettestet jämför nu varje bild (läst, `budget_tests.rs` rad
1632–1654; inte kört av mig). (b) "Från nivå 1 till 3 dubblas ungefär … nivå 4 och 5 lägger till
hälften var" är vad tabellen säger. (c) Stycket om för breda fönster beskriver det som händer, och
kB är förklarat. Tabellen per nivå stämmer: 114, 341, 672, 1 107 och 1 768 ritsteg och 7, 16, 32,
49 och 71 kB står i träden `hopp-level1`, `-level2`, `hopp`, `-level4` och `-level5`; bränslet
mätte jag till 0,68, 1,45, 2,73, 3,98 och 5,44 M och hela spelet till 5,68 M. Bygget för storlek
blev 80 575 byte och 6,62 M, som texten säger.

**0021:5 – rättat i text.** `EXEMPEL.md` har stycket "Vad raden inte visar", som säger det fyndet
sade, och en tabell över vad klienten gör på varje nivå. GL-radernas tal står i författarens
körning (`/tmp/gate/gl-release.out`); jag har inte kört den. Se U2 (b) och (c).

**0021:6 – rättat.** Läst `7545f39`. (1) Raderna är högst åtta fönsterhöjder och aldrig fler än
kortets största textur; fler ger processorvägen genom samma reträtt som förut. Taket är snävare
än förut i nästan varje fönster (förut kortets största textur, ofta 16 384 rader), så frågan är om
någon sida behöver mer än åtta. I författarens körning är alla 231 sidbilder kvar på GL. För Hopp
räknade jag själv, med packningen ur `gl.rs` efterbildad i ett tillfälligt test: nivå 5, botens
hela spel och fall åt fyra håll, 2 258 bilder i vart och ett av tio fönster (400 × 700 till
3840 × 2160, och remsorna 1920 × 100, 3440 × 200 och 7680 × 400). Som mest 3,2 fönsterhöjder, och
ingen bild som inte ryms. Mina fotavtryck är banornas omslutande rutor, så talet är ungefärligt;
författaren fick 4,7 i ett fall. Inget test vaktar att Hopp håller sig under åtta. (2)
Uppladdningen utan kopia är riktig: buffertens längd och `used × w` sätts av samma uttryck på
samma ställe i `add`, så de är lika så snart något är placerat, och bara den tomma atlasen fylls
ut till en rad. (3) Testets andra halva kräver nu processorvägen på varje maskin (40 040 rader
mot 8 000). Kvar: inte kört på ett grafikkort, och inte kört av mig.

**0021:7 – rättat, och ett val kvar för ägaren.** `Path::polygon` finns inte längre i SDK:t eller
i någon modul (sökt). Noteringarna säger nu rakt ut att `compile.hopp` (82 → 160 ms) och
`raster.page.hopp` (2,4 → 6,1 ms) är över grindens 5 % och att ägaren behöver godta undantaget.
`bench` har jag inte kört.

### Nya fynd

**U1 – Låg. Botens spel är inte det dyraste, och taket är närmare än texten ger sken av.**
`EXEMPEL.md` ("6,5 M räknat i både 5120 × 1440 och 20000 × 1000"), noteringarna ("Världen tar
slut") och kommentaren vid `ROOM` i `gfx.rs` ("stops growing … at 6.5 million reckoned") tar talet
ur botens spel. Springer figuren av startön åt vänster och faller kostar bilden mer: 6,81 M
riktigt bränsle i 7680 × 1200 och 6,79 M i 16384 × 800 (egna fall, pil vänster hållen), och pennan
räknar själv 6,81 M där. Det är 0,09 M under taket på 6,9 M, inte 0,4. Samma fall är 6,23 M i
3440 × 1440 och 5,76 M i 1280 × 800, där texten har 5,68 M som dyraste bild. Ingen bild når
taket eller budgeten, och når en bild taket håller budgeten ändå (0021:1 ovan). Det som då händer
är att öarna vid sidan försvinner i den bilden, i ett fönster bredare än dagens skärmar.
**Åtgärd:** skriv 6,8 M och varifrån talet kommer, och lägg fallet från startön i ett mycket brett
fönster i `the_highest_level_fits_a_frame` eller i budgettestet, så att avståndet till taket vaktas.

**U2 – Låg. Tre småsaker i texten och en i bilden.** (a) Tabellen lägger blommorna på nivå 3, men
nivå 2 har dem redan, glest (`lawn(2)` i `scene.rs`; fyra prickar på startön i `-level2`-bilden).
(b) "62 i sekunden" och "60–62": raden avrundar 62,5 till 63, och det är 63 som står i guldbilderna
där spelet går. (c) I GL-vägen i 1920 × 1080 är nivå 3, 4 och 5 lika tunga på processorn (9,7, 9,2
och 9,5 ms i författarens mätning). Noteringarna säger det i ord; `EXEMPEL.md` visar bara talen.
För ägarens vägning är det värt en mening där: över nivå 3 lägger nivåerna knappt någon last på
den vägen i det fönstret. (d) Raden nederst är genomskinlig: i `-level4`-bilden lyser en strimma
glitter igenom tvärs över siffrorna 1107. Läsbart, men det kommer att röra sig bakom texten.

### Det som höll, och det jag inte prövade

- Modulens 46 tester: 46 av 46; modulens wasm32-clippy och `cargo fmt --check` utan anmärkning.
- De tio konformansfallen: diff 0,000 %, dyraste bild 5 675 140 bränsle.
- Guldbilderna `-level2`, `-level4`, `-level5` och `-max`, öppnade: nivåerna ser ut som tabellen
  säger (utom U2 a), inget ritat i fel ordning som jag kunde se.
- Inte prövat: GL-testet och budgettestet i `vy-cli` (lästa, inte körda), `bench`, arbetsytans
  tester och spårning. Ingen har sett bilden röra sig, och GL-vägen har bara gått på en
  grafikdrivrutin i mjukvara.
