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
eller mätt här.

**Rekommendation.** **Klar efter 0021:1 och 0021:4.**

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
