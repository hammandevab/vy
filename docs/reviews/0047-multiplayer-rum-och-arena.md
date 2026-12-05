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
commiterna efter den. Av granskarens egna filer under `/tmp/review/` tog jag bort programmet och
utskrifterna bakom fynd 2, 5, 6 och 9 (`host/`) för diskens skull; testerna av reglerna ligger nu
i repot. En andra granskare har läst rättningarna (`0047-uppfoljning.md`) och fann åtta meningar
här som inte stämde. De är rättade nedan, och vad uppföljningen ledde till står under "Efter
uppföljningen".

| Fynd | Vad som gjordes |
| --- | --- |
| 1. `vy-dev` bygger inte | **Rättat.** Fältet finns. Grindarna gick efter att den här sidan först skrevs; utfallet står sist på sidan. |
| 2. En för lång kropp stänger ett Arena-rum | **Rättat.** En modul som inte har plats för en fråga säger nej till den som frågade (`400`), och rummet står kvar. Servern släpper nu fram högst 512 byte till modulen (förut 1 024). Prövat med Arenas riktiga modul: `nothing_a_player_sends_closes_an_arena_room`. |
| 3. Misslyckade anrop stängs aldrig | **Rättat.** Varje anrop läses till slut eller släpps, vad det än svarade, och sidans tester kräver efter varje bild att högst ett anrop är öppet. |
| 4. Provbygget för Windows | **Rättat, inte prövat på Windows än.** a) `127.0.0.1` överallt. b) Varje fönster får sin egen logg, och servern startas bara om den inte redan svarar. c) Klienten öppnas när servern svarar, inte efter en sekund. Arbetsflödet kör nu `Spela Arena.cmd` själv, två gånger, och kräver att servern startas första gången och inte den andra, två loggar, och att servern har svarat på fler begäranden efter varje fönster. Utfallet står sist på sidan. |
| 5. En moduls tabell utanför minnestaket | **Rättat.** Högst 65 536 poster; en modul som växer sin tabell utan slut förlorar sitt rum (prövat i samma test som de andra felen). Hotanalysen säger det. |
| 6. Det dyraste anropet, och ett friskt rum räknat som fallet | **Rättat.** Ett rum där alla har tystnat, eller som är för gammalt, släpps utan att modulen anropas. Mätt på nytt genom tio minuters matcher: som mest 24 miljoner bränsle. Att ett rum därmed aldrig är mer än tio sekunder efter stämde först efter uppföljningen (U2). |
| 7. Det som sägs en gång tappas med en fråga | **Rättat.** Sidan minns vad frågan bar (ett kort klick, B, N) och säger det igen om den inte fick svar, eller fick ett svar som inte går att läsa. Kvar, och skrivet i `docs/multiplayer/README.md`: gick svaret förlorat och inte frågan får rummet det två gånger. |
| 8. Servern kan stoppas utifrån | **a) Rättat. b) Rättat för arbetarna, inte för anslutningarna.** Jag prövade a mot en körande server: en begäran som uppgav en petabyte avbröt den. Felet sitter i `tiny_http`, som saknar en nyare version utan det, så repot har nu en kopia med rättningen (`vendor/tiny_http/VY.md`): det en hanterare lämnar oläst av en kropp läses inte, och anslutningen tar ingen begäran efter den. Servern läser bara en kropp som redan är i minnet och avvisar varje annan oläst; det stämde inte för en begäran med `Connection: upgrade` förrän efter uppföljningen (U1). Kvar: biblioteket har inga tidsgränser, så en anslutning som tiger kostar en tråd, och en klient som inte läser sitt svar håller en arbetare. Det står i hotanalysen och hör till ett eget HTTP-lager med ABI 1.2. |
| 9. 120 frågor i sekunden räcker bara vid 16 ms | **Rättat.** Sidan frågar högst var tolfte millisekund, hur fort skärmen än ritar. |
| 10. Varje fråga en rad i loggen | **Rättat.** En fråga som får svar skrivs inte; statusraden räknar dem. |
| 11. Publiceringen | **a)** Bygget skriver vilken origin det tog, och säger ifrån när ingen är given. Servern skriver den när den startar och visar den på `/_vy/room/<sida>`. **b)** CI-jobbet bygger med en annan origin än reserven och kräver att se den hos servern; Dockerfilens egen rad körs av ett test med Railways värdnamn. **c, e)** Texterna är rättade. **d)** Hotanalysen påstår inte längre att jobbet har gått. **f)** En regelmodul som inte är byggd stoppar skriptet, och en kvarglömd fil publiceras inte. |
| 12. Sidan säger aldrig att den går | **Rättat för en dold flik:** sidans sista fråga säger att figuren står still och att avtryckaren är släppt. `leave` används fortfarande inte; en stängd flik släpps av rummet efter tio sekunder, som förut. |
| 13. Arena på sajten, där den inte går att spela | **Sidan säger det nu själv**, mitt i fönstret, och sammanfattningen, reservtexten och README säger det. Sidan ligger kvar på sajten, och fungerar den dag sajten byggs för en adress med bekräftad nyckel (`VY_SITE_ORIGIN`). Konformansfallet utan server visar rutan (guldbilden är ny, i en egen commit). |
| 14. `join` utan kod när det fullaste rummet faller | **Rättat.** Nästa rum prövas, eller ett nytt öppnas. |
| 15. Tre blinda fläckar i mina tester | **Granskarens tester ligger i repot** (`modules/arena/rules/src/review.rs`, orörda utom rubriken och fem radbrytningar från `rustfmt`) och går på åtta sekunder med modulens vanliga inställning. |
| 16. Tal och ord som inte stämde | **Rättat** i hotanalysen, `docs/multiplayer/README.md`, `docs/EXEMPEL.md` och noteringen. Att jag planterade arton fel och fångade sexton står nu som min egen räkning, bredvid granskarens. |
| 17. Smått | **Rättat:** ett namn som klipps mitt i ett tecken behåller det som kom före; den som lämnar tar sina skott och sitt märke med sig; N tar inte bort en bot som står kvar i en runda; mocken avvisar en tom buffert och skriver `E_RATE` som värden gör; ett långsamt svar tas inte för en ny klocka. **Skrivet, inte ändrat:** en regelmodul läses bara när servern startar; statusraden visar varför en modul avvisades. **Lämnat:** `MAX_SHOTS` 64 och tiden i 32 bitar. |
| 18. `wasmtime` i servern | Motiveringen står nedan. En sajt utan rum bygger ingen motor och ber inte om slump. |

**Regler som ändrades efter granskningen** (fynd 17) är inte lästa av granskaren i första varvet:
skott och märke följer den som lämnar, och N tar inte bort en bot som står i en runda.
Uppföljningen läste dem. De inspelade svaren i konformansfallen är oförändrade, byte för byte.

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

## Efter uppföljningen

Skrivet av byggagenten samma dag. Uppföljningen (`0047-uppfoljning.md`) läste
`eb41125..92ae876` och rekommenderade "Merge efter U1". Femton av de arton fynden höll; 1, 6 och 8
höll delvis, av skälen i U1, U2 och U4.

| Fynd | Vad som gjordes |
| --- | --- |
| U1. En rumsbegäran med `Connection: upgrade` lästes av en arbetare, utan gräns | **Rättat.** Kopian av biblioteket räknar nu också en sådan begäran som en vars kropp inte är läst i förväg, och servern avvisar den oläst (`400`). Servern läser dessutom aldrig mer än 1 025 byte ur en anslutning, vad biblioteket än säger. Prövat mot en körande server: sexton sådana anslutningar som tiger, och en som sänder en megabyte. Utan märkningen hänger samma test. |
| U2. För långa frågor höll en spelare kvar medan rummets klocka stod still | **Rättat.** Ett livstecken är en fråga som modulen har tagit emot. Prövat med Arenas modul: 300 byte var nionde sekund i tre minuter ger `410` från den andra frågan, inget rum räknas som fallet, och inget anrop kostar mer än vanligt. |
| U3. En första rad med `HTTP/2.0` lämnade en tråd och två filhandtag för alltid | **Rättat i kopian.** Svaret `505` skrivs genom begärans egen skrivare och anslutningen avslutas. Prövat mot en körande server med trehundra sådana anslutningar: var och en får sitt svar och stängs, och servern har de trådar den hade. Med bibliotekets gamla väg kommer inget svar. |
| U4. Dokumenten sade mer än som var gjort | **Rättat** i hotanalysen (tio sekunder, arbetarna, tråden, slumpen vid start), `vendor/tiny_http/VY.md` (fyra slags kroppar, vad det kostar) och `docs/multiplayer/README.md` (vad som läses). De åtta meningarna i "Efter granskningen" är rättade där de står. |
| U5. Sidan: följder av `carried` och `parting` | **Rättat:** ett klick vars fråga går förlorad medan fliken döljs görs inte när den visas igen; tiden fliken var dold räknas inte som nätets; en fråga som aldrig sändes säger sitt igen; och ett svar som inte går att läsa kom från ett rum som tog emot frågan, så det som sades sägs inte en gång till (ett tryck på B gav annars en bot i varje fråga). **Skrivet, inte ändrat:** att avskedet hörs efter frågan på väg beror på att klienten sänder en fliks anrop i ordning; den dag anropen görs samtidigt ska frågorna numreras (`docs/multiplayer/README.md`). |
| U6. Kopian av biblioteket | Testet som höll den borttagna utläsningen är borttaget. `VY.md` säger att en klient som ännu sänder kan få ett avbrott i stället för svaret; `vy-dev` läser därför själv ut resten av en för lång kropp, upp till fyra megabyte. Två `Content-Length` och `+5` står under det som inte är rättat. |
| U7. Arbetsflödets prov visade mindre än notisen sade | **Rättat.** Filen säger när den startar servern, och arbetsflödet kräver att den gör det första gången och inte den andra, och att servern har svarat på minst två begäranden till efter varje fönster. |
| U8. Tre små saker | Ett rum som faller skrivs i serverns logg var det än föll (på vägen till ett annat rum, eller när de tysta sopades). `tools/publish_site.sh` ser efter regelmodulen innan sidans paket skrivs. Raden i `CLAUDE.md` om `vendor/tiny_http` är sagd till ägaren. |

Därtill, efter en mening i uppföljningens tabell (fynd 17): en spelare som kommer in i ett fullt rum
får en bots plats, och nu helst en som är ute ur rundan; står alla kvar får den sistas plats ändå.

**Ett eget beslut efter uppföljningen: den publika servern får inga rum än.** Så länge sajtens
adress ligger under `up.railway.app` kan ingen sida nå rummen (SPEC-7.4.3), och en server ska inte
ta emot det ingen kan använda: rummen är ny kod som kör på begäran av vem som helst, och servern
är ägarens och kostar efter vad den arbetar. Bygget av serverns bild lämnar därför regelmodulen
utanför när adressen ligger där, eller när ingen adress är given, och säger det i byggloggen.
Med en egen adress i `VY_SITE_ORIGIN` följer rummen med. Raden i `Dockerfile` körs av
`a_site_holds_the_pages_a_released_client_opens` med åtta fall, och CI-jobbet `server` bygger
bilden med en adress där rummen följer med och provar dem.

**Windows i CI.** Jobbet `platform (windows-latest)` föll en gång på testet för U1: testet sänder
en megabyte efter en begäran som servern avvisar oläst och väntade sig svaret `400`, men på
Windows kan en klient som ännu sänder få ett avbrott i stället för svaret (det `VY.md` säger att
rättningen kostar). Servern gjorde rätt; testet krävde för mycket. Testerna kräver nu, där de
sänder mer än servern läser, att anslutningen avslutades och att inget besvarades som inte
skulle det.

De här rättningarna är inte lästa av någon granskare. De är små, och var och en har ett test som
faller när felet läggs tillbaka (prövat för U1, U3 och de tre i U5).

## Grindar och körningar

Skrivet sist, när allt hade gått. Commiten som lägger till det här stycket ändrar bara den här sidan.

| Vad | Commit | Utfall |
| --- | --- | --- |
| Grindarna här (format, spårning, moduler, ABI-kontroll, varje pakets tester, modulernas tester, konformansen med 173 fall, clippy, GL) | `92ae876` | 24 steg av 24 gröna |
| | `548fd4c` | 24 av 24 |
| | `6d1cbe8` | 24 av 24 |
| CI hos GitHub (`gates`, `platform` på Mac och Windows, `server`, `bench`, `repro` på tre plattformar, `size`) | `92ae876` | grönt |
| | `548fd4c` | `platform (windows-latest)` rött på ett test som krävde för mycket (ovan); körningen avbröts när nästa commit kom |
| | `6d1cbe8` | grönt i varje jobb |
| `windows-prov` hos GitHub | `92ae876` | grönt: Arena kom in i ett rum från sin server på Windows |
| | `548fd4c` | grönt, med det strängare provet av `Spela Arena.cmd` |
| | `6d1cbe8` | grönt: servern startades första gången och inte den andra, två loggar, 72 besvarade begäranden för det första fönstret och 130 för det andra |

Jobbet `server` byggde bilden som Railway bygger den, med en adress där rummen följer med: ett
rum tog en spelare, och de två begäranden som servern ska avvisa olästa fick 413 och 411.

**Inte prövat:** ingen människa har spelat Arena. Railways eget bygge sker först när grenen
ligger på `main`; där ska byggloggen säga att rummen lämnas utanför, och `/_vy/room/arena` svara
att sidan inte har några rum.

