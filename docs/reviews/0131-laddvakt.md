# Granskning 0131 – laddvakten: tidsgränsen och minnestaket (SPEC-9.3.10)

Granskat: fyra commits på grenen `klient-laddvakt`, ovanpå kompileringsvakten (`294c506`, granskning
0129): `d720fa5` (`spec:`), `34ebab1` (vy-shell), `5a6e758` (check-abi) och `59646ee` (noteringen).
Jag skrev inte koden och har inte ändrat i den.

**Dom.** Slå ihop, tillsammans med kompileringsvakten, efter fynd 1: ett bygge för macOS på grenen.
Tidsgränsen och taket i Linux sitter rätt och håller det de lovar. Jag hittade ingen väg förbi dem.
Koden för macOS har aldrig kompilerats, och inget bygge kompilerar den efter en merge heller, förrän
en release. Fynd 2 är två rader och bör följa med. Fynd 3–5 är små.

**Vad ändrades.**

- `SPEC.md`: en ny mening, SPEC-9.3.10, i §9.3.
- `vy-shell`: fönstret ger en laddning 10 s (120 s i ett felsökningsbygge, ingen gräns headless).
  Klockan går från att fönstret lämnar modulen till flikprocessen tills `vy_init` har svarat. Efter
  gränsen avslutas processen, och fliken säger varför och kan laddas om. Flikprocessen får använda
  `memory_max` och 1 GiB till: Windows-jobbet som förut, `RLIMIT_DATA` i Linux, och i macOS läser
  fönstret processens minne var 100:e ms medan sidan laddas.
- `vy-cli`: tre tester med riktiga flikprocesser. `check-abi` säger "OK, but this client refuses …"
  och "none in any function" (granskning 0129, fynd 3).
- `docs/notes/laddvakt.md`: mätningarna bakom talen.

**Spec-id som berörs.** Ny: SPEC-9.3.10. Med den blir SPEC-9.3.9:s sista led sant.

**Risk.** Utan det här kan en modul som vakten släpper igenom hålla en flik i minuter, och i Linux och
macOS ta allt minne. Åt andra hållet kan en riktig sida stoppas, på en långsam dator med många stora
sidor som laddas på en gång. Arena tar 1 s här av de 10.

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-shell -p vy-cli --all-targets -- -D warnings`: rent.
- `cargo test -p vy-cli --lib shell_load`: 3 gröna på 19 s. I felsökningsbygge, med 256 MiB marginal,
  laddades Hopp 3D på 5,3 s med som mest 29 MiB data, och Arena på 12,9 s med 67 MiB. Sidan över
  taket slutade med "memory allocation of 32016 bytes failed" och SIGABRT.
- `cargo test -p vy-cli --lib spec_12_3_1`: grönt. vy-shell har 395 851 av 400 000.
- De 15 testerna för det frysta och ABI-listningarna: gröna. `docs/SPEC-fryst.txt` och
  `docs/ABI-*.md` är orörda.
- `python3 tools/spec_trace.py`: 300 av 300.
- `cargo test -p vy-shell --lib`: 130 gröna och 2 ignorerade, på 7,7 minuter, bland dem de tre
  `spec_9_1_3_*` för sandlådan.
- Inte kört: hela arbetsytan, modulgrinden, konformansen, och inget i Windows eller macOS.

**Nya beroenden.** Inga.

**Hotbild.** Bättre. `RLIMIT_DATA` räknar privat skrivbart minne. Delat minne räknas inte, men det
når bara den som redan tagit över flikprocessens egen kod, och mot det står sandlådan.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Tidsgränsen | **Rätt, utom fynd 2.** `Loaded` skickas på ett ställe, efter `vy_init`, och sidans kod kan inte skicka något själv. Mellan `Loaded` och första framen finns ingen lucka: wasmtime kompilerar allt vid laddningen, och varje anrop in i sidan har sedan den hårda gränsen. Klockan startar när fönstret köar `Load`, direkt efter att processen startats. En flikprocess som hänger innan den läst modulen stoppas alltså också, och ABI-kontrollen och vakten körs i flikprocessen, inom klockan. En sida som väntar på förra processens lagring har ingen klocka, men den väntan är högst 500 ms. Klockan är per flik, och testet visar en annan flik som körs under tiden. En omladdning får en ny process och en ny klocka. Gränsen gäller i alla tre systemen: fönstret anropar `poll` efter `drain`, så ett `Loaded` som redan kommit räknas först. |
| Det som blir kvar | **Inget.** Processen får SIGKILL. Statusen hämtas och processen väntas in, så ingen zombie blir kvar (testet ser efter i Linux). Skrivartråden slutar på EPIPE. Cachen skrivs bara av huvudprocessen, genom en temporär fil och `rename`, och en sparad kod vars laddning stoppas glöms. |
| 10 s | **Räcker.** Arena kompileras på 1 s här, i release på en kärna av två. Ägarens dator har snabbare kärnor, och varje flik kompilerar på en egen kärna. Risken är många stora sidor på en gång på en långsam eller swappande dator. Då säger fliken varför och kan laddas om. |
| 2. Taket i Linux | **Rätt.** Ingen kapplöpning: standardtaket sätts direkt efter starten, innan barnet läst något, och sidans tak sätts innan `Load` köas. Processen kan inte höja det. Den mjuka och den hårda gränsen är lika, en hård gräns höjs bara med `CAP_SYS_RESOURCE`, och seccomp nekar `setrlimit` och `prlimit64`. Reserverat minne utan åtkomst räknas inte, bara det som görs skrivbart. Efter laddningen ryms det linjära minnet, högst `memory_max`, i taket, och marginalen är femton gånger Arenas topp. En testprocess med pid 0 hoppas över (`prlimit(0)` hade träffat fönstret självt). Misslyckas `prlimit` blir det en varning i sandlådans rapport. |
| 3. macOS | Fynd 1. |
| 4. SPEC-9.3.10 | **Utanför det frysta.** §9 är inte fryst, och tre tester refererar meningen. Den stämmer per system, utom att fliken i Windows inte säger att det var minnet (fynd 3). "Från att flikprocessen får modulen" är i koden "från att fönstret lämnar den", vilket är strängare. |
| 5. Tokens | **En risk framåt.** 4 149 kvar i vy-shell. Fynd 2 och 3 ryms. Nästa funktion i vy-shell måste först flytta ut något till en egen låda, till exempel sandlådan. |

## Fynd

**1 (före merge). Koden för macOS är aldrig kompilerad, och inget bygge gör det före en release.**

- `ci.yml` kör Linux och Windows (matrisen `platform` har bara `windows-latest` sedan ägarens ord
  14 december). `macos-app.yml` körs för hand, eller vid push till `main` när Mac-paketeringen ändras.
  En ändring i `shell.rs` startar den inte. Ett fel skulle ligga på `main` tills `release.yml` bygger
  för Mac.
- Jag har läst grenarna för macOS rad för rad. `libc` 0.2.191 har `proc_pid_rusage`, `RUSAGE_INFO_V2`
  och `ri_phys_footprint` som koden använder dem. `over_memory` och `loads_in` har jag kompilerat som
  en kopia med `cfg` utbytt, med `-D warnings`: rent. Jag hittar inget fel, men det är läst, inte byggt.
- Gör så här: pusha grenen och kör `macos-app` på den, med `gh workflow run macos-app.yml --ref
  klient-laddvakt` eller "Run workflow" under Actions med grenen vald. Det bygger `vy-shell` för båda
  arkitekturerna och startar appen med sidor, så minnesvakten körs medan de laddas. Clippy och
  testerna körs inte på Mac av det.
- Det finns inget test för minnesvakten i macOS. Ett sådant, med 64 MiB marginal, är billigt när Mac
  kommer tillbaka i CI.

**2 (liten, bör följa med). En ny adress nollställer inte den gamla klockan.** `navigate_tab`
nollställer ett fyrtiotal fält i fliken, men inte `load_sent` och `load_stop`. Om användaren går till
en annan adress medan en långsam sida laddas, går den gamla klockan vidare tills den nya sidan lämnas
till en process. Misslyckas den nya hämtningen, eller tar den länge, skriver fönstret vid den gamla
gränsen "Sidan tog för lång tid att ladda" över felet, om en sida som inte ens hämtats. Ingen fel
process avslutas: den gamla är redan släppt, och den nya får en egen klocka. Rättning: två rader i
`navigate_tab`, och ett test där en fil som inte finns följer på en långsam sida.

**3 (liten). I Windows säger fliken inte att det var minnet.** Förklaringen om minne väljs när
processen slutat med SIGABRT medan sidan laddades. I Windows slutar en process över jobbets gräns,
såvitt jag läser Rusts std, med `exit code: 0xc0000409`. Fliken säger då bara att processen avslutades
medan sidan laddades. SPEC-9.3.10 säger "fliken säger varför", och Windows är ägarens system. Jag har
inte kunnat pröva det. Billigast är att läsa jobbets största minne när processen är borta och jämföra
med gränsen. I Linux kallas å andra sidan varje SIGABRT under laddningen minne, också en stack som tar
slut. En SIGABRT kan också lämna en kärndump på upp till taket där systemet sparar sådana.
`RLIMIT_CORE` 0 i samma anrop vore billigt.

**4 (liten). Testet för tidsgränsen kräver ett felsökningsbygge.** Sidan med 8 000 tomma `loop` tar
20 s att kompilera i ett felsökningsbygge men under en sekund i release (0129: 4 096 på 384 ms). Med
`cargo test --release` laddas den troligen före gränsen, och testet fäller. CI kör testet bara i
felsökningsbygge. Testet ser också i `/proc` om processen är borta, så i Windows och macOS är den
kontrollen alltid sann.

**5 (liten). Några tal och ord stämmer inte.**

- `LOAD_DEADLINE` säger att ett felsökningsbygge laddar Arena på 24 s och Hopp 3D på 12 s. Noteringen
  säger 12,1 och 5,1 s, och jag fick 12,9 och 5,3.
- `MEMORY_HEADROOM` säger 60 MiB för Arena, men testet ger 67.
- Minnesvakten tittar var 100:e ms och vid varje händelse i fönstret, inte "tio gånger i sekunden".
- När ABI:t inte håller skriver `check-abi` ", but this client refuses …" efter ett problem, inte
  efter "OK".

Inget av det ändrar vad klienten gör.

**Rekommendation.** Slå ihop tillsammans med `klient-kompileringsvakt` när `macos-app` har byggt
grenen (fynd 1). Ta med fynd 2. Fynd 3–5 kan vänta, men fynd 3 gäller ägarens Windows.

## Efter rättningen

Granskat igen: `aceeb13`. Hela kedjan, vakten och laddvakten, är ombaserad på `origin/main`
(`aed8fff`, med W1 steg 3). Efter min sida kom `821c994` (fynd 2–5), `0a12865` (noteringen) och
`aceeb13` (webbkärnan vägrar en sida över vakten).

**Dom.** Slå ihop när två saker är gjorda. macOS-bygget ska vara grönt: det har inte körts, eftersom
GitHub aldrig gav jobbet en Mac (fynd 1). Testfilen ska få ett eget namn per test, ett ord (fynd 6).
Fynd 2–5 är rättade som jag föreslog, och vakten står kvar före motorn efter ombaseringen.

| Fynd | Nu |
| --- | --- |
| 1. macOS | **Inte byggt.** Körningen [50299085297](https://github.com/hammandevab/vy/actions/runs/50299085297) gällde rätt commit (`aceeb13` på `klient-vakter-2`). Jobbet stod i kö i 15 minuter och avbröts sedan: "The job was not acquired by Runner of type hosted even after multiple attempts". GitHub skriver att det just nu är ont om Mac-maskiner med arm64. Inget kompilerades. Kör om den med `gh run rerun 50299085297 --repo hammandevab/vy`, eller med "Re-run jobs" i Actions. |
| 2. Klockan | **Rättat.** `navigate_tab` nollställer `load_sent` och `load_stop`. Det nya testet `spec_9_3_10_a_new_address_takes_the_old_clock_with_it` är grönt. |
| 3. Windows | **Rättat.** `exit code: 0xc0000409` ger samma förklaring som SIGABRT, och texten säger "oftast" mer minne, vilket stämmer. `RLIMIT_CORE` sätts till 0 i samma anrop. En rest finns. I Windows strikta läge (`VY_SANDBOX=strict`) skriver fönstret flikprocessens utgångskod decimalt (`exit code: 3221226505`, i `StrictChild::try_wait`). Där får fliken bara den allmänna förklaringen. Det är litet, och läget är frivilligt. |
| 4. Testet | **Rättat.** 131 072 `call_indirect`, vid gränsen för en modul, tar 4–9 s i release. Kontrollen i `/proc` görs bara i Linux. Men se fynd 6. |
| 5. Talen | **Rättat.** Talen i kommentarerna och noteringen stämmer nu. När ABI:t inte håller skriver `check-abi` först problemen och sedan "This client also refuses …", och ett test visar det. |

**Vakten efter ombaseringen.** `Runtime::load_with` är nu generisk över motorn. Hashen, ABI:t,
versionen och `memory_max` prövas först, sedan `compile_limit::check`, och först efter det kallas
`start`. Vakten gäller därför båda motorerna: wasmtime, genom `Runtime::load`, och webbkärnan, som
laddar genom samma `load_with`. `compile_limit` ligger inte bakom flaggan `wasmtime`, bara dess tester
gör det. `Wasmtime::start` nås bara genom `load_with`. Den enda andra `Module::new` är fortfarande
`vy-room` (0129, fynd 5). `granskning.mjs` är grönt, 13 av 13. Det nya testet där webbkärnan vägrar
4 097 `loop` och tar 4 096 är med.

**6 (före merge, ett ord). Två tester skriver samma fil samtidigt.**

- `slow_page()` skriver modulen till `vy-load-slow-<pid>.wasm`. Både tidsgränstestet och testet för
  fynd 2 anropar den, och testerna körs parallellt i samma process. Det ena kan alltså läsa filen
  medan det andra skriver om den.
- Min första körning av de fyra testerna fällde testet för fynd 2 efter 120 s. Den långsamma sidan
  blev aldrig en process, och fliken sa "Filen kunde inte öppnas": filen var tom eller halv.
- Ensamt var testet grönt, och de två testerna ihop var gröna två gånger. Alla fyra var gröna två
  gånger till.
- Rättning: ett eget namn per test, till exempel `slow_page(tag)`.
- Ett test som fäller då och då i `cargo test --workspace` fäller CI då och då. Därför före merge.

**Bevis på `aceeb13`.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-shell -p vy-cli -p vy-runtime --all-targets -- -D warnings`: rent. Även
  `vy-runtime` utan `wasmtime` är rent.
- `cargo test -p vy-cli --lib shell_load`: 4 av 4 i två körningar av tre (fynd 6). Hopp 3D laddades
  på 5,0 s med 29 MiB och Arena på 12,2 s med 67 MiB.
- `cargo test -p vy-cli --test bin`: 6 av 6.
- Det frysta, ABI-listningarna och `spec_12_3_1`: 17 av 17. vy-shell har nu 396 271 tokens, 3 729
  kvar.
- `cargo test -p vy-shell --lib`: 130 gröna och 2 ignorerade.
- `cargo test -p vy-runtime --lib spec_9_3_9`: 9 gröna. Utan `wasmtime` är 14 tester gröna, men
  inget av dem prövar vakten; det gör webbtestet.
- `node --test tools/webb-prov/test/granskning.mjs`: 13 av 13, med kärnan byggd från `aceeb13`.
- `python3 tools/spec_trace.py`: 300 av 300.
- Inte kört: hela arbetsytan, modulgrinden, konformansen, och inget i Windows eller macOS.

**Rekommendation.** Slå ihop tillsammans med kompileringsvakten när två saker är gjorda: testfilen har
fått ett eget namn per test (fynd 6), och en omkörning av `macos-app` på `aceeb13` eller senare är grön
(fynd 1). Det återstående i fynd 3 kan vänta.
