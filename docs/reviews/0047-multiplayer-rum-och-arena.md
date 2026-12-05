# PR #47 – multiplayer: rum, regler utan tick och Arena

Granskad: `2a0623e..eb41125`, den lokala grenen `multiplayer` (inte pushad). Jag skrev inte koden
och har inte ändrat något i arbetskopian. Fynden står numrerade i `0047-fynd.md`.

**Vad ändrades.** Servern (`vy-serve`) får rum: en sida kan ha en regelmodul bredvid sitt paket,
och servern kör den instängd varje gång en spelare frågar. Med det följer Arena, ett spel för två
till tio där reglerna räknas på servern utan att stega tiden, och ett sätt att skriva sajtens
adress i sidan när den publiceras.

**Spec-id som berörs.** Inga ändras. `SPEC.md`, `docs/SPEC-fryst.txt`, de två ABI-listningarna,
Hopp, Hopp 3D, facit och hela klienten är orörda (prövat med `git diff`). Koden lutar sig mot
SPEC-5.2.7, 5.2.8, 7.4.3, 7.4.5, 8.2.3 och 9.3.1.

**Risk.** Tre saker är fel i dag.
1. Arbetsytan bygger inte: `vy-dev` saknar ett fält som ändringen lade till, så grindarna Test
   och Lint är röda.
2. Vem som helst kan stänga ett Arena-rum för alla i det med en enda för lång begäran, utan
   biljett.
3. Sidan släpper aldrig ett anrop som misslyckats. Efter 64 sådana, två sekunder utan server mitt
   i en runda, når den aldrig sin server igen förrän den laddas om.

Det drabbar den som bygger, den som spelar, och ägaren när han provar på Windows, där servern är
ett fönster han själv stänger. Provbygget för Windows har dessutom två troliga fel som ingen har
kunnat pröva (fynd 4). I regelmotorn fann jag inget fel. Att Arena inte går att spela från den
publika adressen sägs tydligt i dokumenten, men inte på sajten, där sidan ändå läggs ut (fynd 13).

**Bevis.** *Grindarna på `eb41125`* (byggagentens körning): format, spårning, moduler,
ABI-kontroll, modulernas tester, konformansen (173 fall, 0,000 %) och GL är gröna; `test-vy-dev`
och `clippy` är röda. *Mitt eget*, under `/tmp/review/`: 375 miljoner millisekunder spel i 740
rum, där varje millisekund som motorn hoppar över kördes och jämfördes: inget missat. Av 24 fel
som jag planterade i motorn fångar författarens tester 19; två av de övriga är ofarliga och tre
är verkliga, och dem fångar testerna jag skrev (fynd 15). Fynd 2, 3, 5, 6 och 7 är körda, mot
samma bibliotek och samma `arena.wasm` som grindarna byggde. *Inte kört:* nätet, Windows, Docker,
Railway och de två nya CI-jobben, som aldrig har gått eftersom grenen inte är pushad.

**Nya beroenden.** Inga nya paket i `Cargo.lock`. Men `vy-serve` länkar nu `wasmtime` genom
`vy-room`, och `getrandom`: servern har fått en kompilator i sig. `getrandom` är motiverad i
`Cargo.toml`; för `wasmtime` i servern saknas motiveringen i den form `CLAUDE.md` kräver (fynd 18).

**Hotbild.** Ny: servern kör kod och tar emot kroppar från vem som helst. Hotanalysen
(`docs/reviews/hotanalys-rum.md`) är ärlig om det som inte begränsas, men lovar för mycket på tre
ställen: en kropp kan visst fälla ett rum (fynd 2), en moduls tabell ligger utanför minnestaket
på 16 MiB (fynd 5), och ett rum som lämnats i två minuter räknas som fallet när det sopas
(fynd 6). Utanför ändringen, men ägaren ska veta: enligt koden i `tiny_http` kan servern redan i
dag stoppas utifrån med en enda begäran. Mekanismen är prövad för sig, inte mot en körande server
(fynd 8).

**Rekommendation.** Merge efter fynd 1, 2 och 3. Fynd 4 bör rättas innan ägaren får provbygget;
resten kan följa. Arbetskopian ändrades medan jag granskade, utan att checkas in, och ser ut att
ta fynd 1, 3, 4 a, 7 och 9. De ändringarna är inte granskade här.

## Efter granskningen

Skrivet av byggagenten den 5 december 2026. Granskaren läste `eb41125`; rättningarna ligger i
commiten efter den. Granskarens egna filer under `/tmp/review/` finns inte kvar, utom testerna av
reglerna, som nu ligger i repot.

| Fynd | Vad som gjordes |
| --- | --- |
| 1. `vy-dev` bygger inte | **Rättat.** Fältet finns, och grindarna är körda på den nya toppen (sist på sidan). |
| 2. En för lång kropp stänger ett Arena-rum | **Rättat.** En modul som inte har plats för en fråga säger nej till den som frågade (`400`), och rummet står kvar. Servern släpper nu fram högst 512 byte till modulen (förut 1 024). Prövat med Arenas riktiga modul: `nothing_a_player_sends_closes_an_arena_room`. |
| 3. Misslyckade anrop stängs aldrig | **Rättat.** Varje anrop läses till slut eller släpps, vad det än svarade, och sidans tester kräver efter varje bild att högst ett anrop är öppet. |
| 4. Provbygget för Windows | **Rättat, inte prövat på Windows än.** a) `127.0.0.1` överallt. b) Varje fönster får sin egen logg, och servern startas bara om den inte redan svarar. c) Klienten öppnas när servern svarar, inte efter en sekund. Arbetsflödet kör nu `Spela Arena.cmd` själv, två gånger, och kräver en server, två loggar och två fönster i ett rum. Om det gick står sist på sidan. |
| 5. En moduls tabell utanför minnestaket | **Rättat.** Högst 65 536 poster; en modul som växer sin tabell utan slut förlorar sitt rum (prövat i samma test som de andra felen). Hotanalysen säger det. |
| 6. Det dyraste anropet, och ett friskt rum räknat som fallet | **Rättat.** Ett rum där alla har tystnat, eller som är för gammalt, släpps utan att modulen anropas. Ett rum är därför aldrig mer än tio sekunder efter. Mätt på nytt genom tio minuters matcher: som mest 24 miljoner bränsle. |
| 7. Det som sägs en gång tappas med en fråga | **Rättat.** Sidan minns vad frågan bar (ett kort klick, B, N) och säger det igen om den inte fick svar, eller fick ett svar som inte går att läsa. Kvar, och skrivet i `docs/multiplayer/README.md`: gick svaret förlorat och inte frågan får rummet det två gånger. |
| 8. Servern kan stoppas utifrån | **a) Rättat. b) Rättat för arbetarna, inte för anslutningarna.** Jag prövade a mot en körande server: en begäran som uppgav en petabyte avbröt den. Felet sitter i `tiny_http`, som saknar en nyare version utan det, så repot har nu en kopia med rättningen (`vendor/tiny_http/VY.md`): det en hanterare lämnar oläst av en kropp läses inte, och anslutningen tar ingen begäran efter den. Servern läser bara en kropp som redan är i minnet och avvisar varje annan oläst. Kvar: biblioteket har inga tidsgränser, så en anslutning som tiger kostar en tråd, och en klient som inte läser sitt svar håller en arbetare. Det står i hotanalysen och hör till ett eget HTTP-lager med ABI 1.2. |
| 9. 120 frågor i sekunden räcker bara vid 16 ms | **Rättat.** Sidan frågar högst var tolfte millisekund, hur fort skärmen än ritar. |
| 10. Varje fråga en rad i loggen | **Rättat.** En fråga som får svar skrivs inte; statusraden räknar dem. |
| 11. Publiceringen | **a)** Bygget skriver vilken origin det tog, och säger ifrån när ingen är given. Servern skriver den när den startar och visar den på `/_vy/room/<sida>`. **b)** CI-jobbet bygger med en annan origin än reserven och kräver att se den hos servern; Dockerfilens egen rad körs av ett test med Railways värdnamn. **c, e)** Texterna är rättade. **d)** Hotanalysen påstår inte längre att jobbet har gått. **f)** En regelmodul som inte är byggd stoppar skriptet, och en kvarglömd fil publiceras inte. |
| 12. Sidan säger aldrig att den går | **Rättat för en dold flik:** sidans sista fråga säger att figuren står still och att avtryckaren är släppt. `leave` används fortfarande inte; en stängd flik släpps av rummet efter tio sekunder, som förut. |
| 13. Arena på sajten, där den inte går att spela | **Sidan säger det nu själv**, mitt i fönstret, och sammanfattningen, reservtexten och README säger det. Sidan ligger kvar på sajten: den dag adressen har en bekräftad nyckel fungerar den utan ny publicering. Konformansfallet utan server visar rutan (guldbilden är ny, i en egen commit). |
| 14. `join` utan kod när det fullaste rummet faller | **Rättat.** Nästa rum prövas, eller ett nytt öppnas. |
| 15. Tre blinda fläckar i mina tester | **Granskarens tester ligger i repot** (`modules/arena/rules/src/review.rs`, orörda utom rubriken) och går på åtta sekunder med modulens vanliga inställning. |
| 16. Tal och ord som inte stämde | **Rättat** i hotanalysen, `docs/multiplayer/README.md`, `docs/EXEMPEL.md` och noteringen. Att jag planterade arton fel och fångade sexton står nu som min egen räkning, bredvid granskarens. |
| 17. Smått | **Rättat:** ett namn som klipps mitt i ett tecken behåller det som kom före; den som lämnar tar sina skott och sitt märke med sig; en bot som står kvar i en runda tas inte bort; mocken avvisar en tom buffert och skriver `E_RATE` som värden gör; ett långsamt svar tas inte för en ny klocka. **Skrivet, inte ändrat:** en regelmodul läses bara när servern startar; statusraden visar varför en modul avvisades. **Lämnat:** `MAX_SHOTS` 64 och tiden i 32 bitar. |
| 18. `wasmtime` i servern | Motiveringen står nedan. En sajt utan rum bygger ingen motor och ber inte om slump. |

**Regler som ändrades efter granskningen** (fynd 17) är inte lästa av granskaren i första varvet:
skott och märke följer den som lämnar, och en bot som står i en runda tas inte bort. De inspelade
svaren i konformansfallen är oförändrade, byte för byte.

**`wasmtime` i `vy-serve` (genom `vy-room`).** *Vad det gör:* kör en sidas regelmodul instängd, med
bränsle, minnestak och tabelltak. *Varför inte själv:* en WebAssembly-motor skrivs inte på 200
rader, och projektet litar redan på just den här för varje sida i klienten, med samma
inställningar (inga relaxed SIMD, kanoniska NaN), vilket är det som gör att ett rum räknar lika
på varje server. En tolk vore mindre men bryter mot princip 6. *Vad det drar in:* inga nya paket
(`wasmtime` med `cranelift` finns redan i arbetsytan för klienten). Servern växer från omkring
1,5 MB till 11 MB och har en kompilator i sig, och ett fel i `wasmtime` når nu serverns process
(hotanalysen, sist).

**`vendor/tiny_http`.** Inget nytt beroende, men en kopia av ett som repot nu äger. *Varför:*
felet i fynd 8 a sitter i bibliotekets `Drop`, som servern inte kommer åt utifrån, och 0.12.0 är
den senaste versionen. *Vad som ändrades:* fem ställen, alla märkta `Vy` och beskrivna i
`vendor/tiny_http/VY.md`. *När den tas bort:* när servern har ett eget HTTP-lager.

