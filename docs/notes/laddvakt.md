# Laddvakten: tidsgränsen och minnestaket (SPEC-9.3.10)

Gren `klient-laddvakt`, ovanpå `klient-kompileringsvakt` (`294c506`), efter granskning 0129:s
öppna punkt 1 och fynd 2. Skrivet av byggagenten. Grenarna slås ihop tillsammans, så att
SPEC-9.3.9:s sista led ("det hålls av flikprocessens tidsgräns och minnestak för laddningen")
är sant när det når `main`.

## Vad som är byggt

- **Tidsgränsen.** Fönstret noterar när det ger flikprocessen sidans modul (`ToTab::Load`) och
  slutar räkna när `vy_init` har svarat (`ToShell::Loaded`): kontrollen, kompileringen,
  instansieringen och `vy_init`. Hämtningen räknas inte. Tar det längre än gränsen avslutar
  fönstret processen (`Shell::watch_loads`, som `poll` anropar och `poll_in` väcker fönstret
  för). Fliken visar "Sidan stannade" med orsaken, `load stopped after 10s: …`, och en
  förklaring på svenska. Den kan laddas om. Ett svar som kommer efter gränsen räknas inte, och
  orsaken står kvar när processen är borta.
- **Minnestaket.** En flikprocess får använda sidans `memory_max` och 1 GiB till, samma tal som
  Windows-jobbet redan hade (`sandbox::memory_cap`, `MEMORY_HEADROOM`). Innan sidan är känd
  gäller det största `memory_max`, 4 096 sidor, och 1 GiB (`DEFAULT_MEMORY_LIMIT`).
  - **Windows:** jobbets gräns, som förut. En process över den slutar som Rusts `abort` slutar
    där, med `exit code: 0xc0000409`, och fliken säger samma sak som för `SIGABRT` (granskning
    0131, fynd 3). Jobbets eget besked om att gränsen nåddes läses inte: det är inte prövat i
    Windows här, och utgångskoden räcker för förklaringen.
  - **Linux:** `RLIMIT_DATA`, mjuk och hård, satt av fönstret med `prlimit` på barnet, först när
    processen startar och sedan sänkt till sidans tak innan laddningen skickas. Processen kan inte
    höja den. `RLIMIT_DATA` räknar privata skrivbara avbildningar: heapen, trådarnas stackar,
    wasmtimes åtkomliga linjära minne och minnesbilderna från en memfd. Den reserverade
    adressrymden utan åtkomst räknas inte, och därför går `RLIMIT_AS` inte att använda. En
    allokering över taket misslyckas, och processen slutar med "memory allocation of … bytes
    failed" och `SIGABRT`, utan kärndump: `RLIMIT_CORE` sätts till 0 i samma anrop. Fliken säger
    då att processen avbröts medan sidan laddades, oftast för att sidan behövde mer minne än
    klienten ger en flik. "Oftast": allt annat som avbryter processen, som en stack som tar slut,
    ser likadant ut, och vad processens data var när den slutade går inte att läsa efteråt.
  - **macOS:** `setrlimit(RLIMIT_DATA)` vägras under omkring 390 GiB på arm64 (EINVAL), och
    macOS tillämpar varken den eller `RLIMIT_AS` på avbildat minne. Fönstret läser i stället
    flikprocessens `ri_phys_footprint` (`proc_pid_rusage`) var 100:e ms och vid varje händelse i
    fönstret medan sidan laddas,
    och avslutar processen när den är över taket (`sandbox::footprint`, `watch_loads`). Det
    gäller bara medan sidan laddas: sedan håller wasmtime sidans minne till `memory_max`.
    `sandbox::footprint` är typkontrollerad och lintad för `x86_64-apple-darwin` här, i en egen
    låda med samma `libc`. Grenarna i `shell.rs` för macOS är granskade men inte kompilerade, och
    inget av det är kört på en Mac.
- **Headless.** `vy-cli render`, `conformance`, `bench` och skärmbilder har ingen tidsgräns
  (`load_deadline` är `None` i ett headless-skal). De är verktyg för utvecklare och CI, och ett
  felsökningsbygge kompilerar en stor sida på tiotals sekunder. Minnestaket gäller där också,
  eftersom det sätts på varje flikprocess.

## Hur gränsen valdes

Mätt på byggagentens maskin med två kärnor, laddningen genom fönstrets flikprocess, från att
fliken öppnas tills sidan körs (testet `spec_9_3_10_the_largest_pages_load_under_a_quarter_of_the_cap`):

| Sida | Felsökningsbygge | Release (bara kompileringen, `Module::new`) |
| --- | --- | --- |
| Hopp 3D (282 KB) | 5,1 s | 0,45 s |
| Arena (7,35 MB, mest data) | 12,1 s | 0,98 s |

Releasetiderna är från mätningarna i `kompileringsvakt.md`. Instansieringen och `vy_init` är små
bredvid kompileringen: `vy_init` hålls av bränslet till klientens hårda gräns.

- **Release: 10 s**, omkring tio gånger Arenas laddning här. En dator som är dubbelt så långsam
  har fem gånger. Granskning 0129 föreslog samma tal.
- **Felsökningsbygge: 120 s**, omkring tio gånger Arenas 12 s. Ett felsökningsbygge kompilerar
  10–25 gånger långsammare.
- Det som gränsen stoppar: modulerna i `kompileringsvakt.md` som vakten släpper igenom och som
  tar sekunder, som 131 072 `call_indirect` i små funktioner (12 s), och 8 MiB kod av vanligt
  slag (räknat till omkring 24 s).

## Minnet

Flikprocessens data (`VmData`, det `RLIMIT_DATA` mäter), samplad medan sidan laddas, i ett
felsökningsbygge:

| Sida | Data som mest |
| --- | --- |
| Hopp 3D | 29 MiB |
| Arena | 67 MiB |

Med taket 1 GiB över `memory_max` har den största sidan femton gånger så mycket som den
behöver. Testet laddar båda med en fjärdedel av marginalen, 256 MiB.

Det som taket stoppar: granskning 0129:s 16 000 lokaler efter 4 096 `br_if`, vid SPEC-9.3.9:s
gräns, tog 1,8 GB. Testet här använder 8 000 lokaler efter 8 000 block, som tar 246 MiB att
kompilera, med marginalen sänkt till 64 MiB.

## Testerna

I `crates/vy-cli/src/shell_load_tests.rs`, med klientens egna flikprocesser (`vy-cli --tab`):

- `spec_9_3_10_a_load_past_the_deadline_is_stopped_and_the_next_page_loads`: 8 192 funktioner av
  16 `call_indirect`, 131 072 i allt, vid SPEC-9.3.9:s gräns för en modul. Ett releasebygge
  kompilerar den på 4–9 s och ett felsökningsbygge på minuter, så testet gäller i båda (granskning
  0131, fynd 4). Med gränsen 1 s stoppas fliken med orsaken och förklaringen. En annan flik med
  `hello` laddas och körs medan den långsamma laddar, och sedan laddar samma flik `hello`. Att
  processen är borta ses i `/proc`, alltså bara i Linux.
- `spec_9_3_10_a_new_address_takes_the_old_clock_with_it`: en fil som inte finns, öppnad medan
  den långsamma sidan laddar, misslyckas och står kvar som misslyckad förbi den gamla gränsen
  (granskning 0131, fynd 2).
- `spec_9_3_10_a_page_over_the_memory_cap_ends_only_its_tab` (Linux): fliken slutar med
  `SIGABRT` och säger att sidan behövde mer minne. Fliken med `hello` körs vidare, och samma
  flik laddar sedan `hello` under samma tak.
- `spec_9_3_10_the_largest_pages_load_under_a_quarter_of_the_cap` (Linux): Hopp 3D och Arena,
  med tider och minne som ovan.

Tidsgränsen är satt till 1 s i testet med `Shell::set_load_deadline`, och marginalen med
`Shell::set_memory_headroom`. I ett fönster är de `LOAD_DEADLINE` och `MEMORY_HEADROOM`.

## Det som är kvar

- **macOS** är inte prövat på en Mac, och `shell.rs` är inte kompilerad för macOS här: klientens
  beroenden kompilerar C och behöver macOS SDK. Nästa bygge på macOS (`macos-app.yml`) prövar
  det.
- **Medan sidan körs** har macOS inget tak; Linux och Windows har det hela processens liv.
- **`vy-room`** har varken vakt eller tak (granskning 0129, fynd 5).
- Granskning 0129 föreslog att samma läsning av processens minne kunde användas som en kontroll
  på Linux. Det är inte gjort: `RLIMIT_DATA` gäller där redan, hela tiden.
