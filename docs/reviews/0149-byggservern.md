# Granskning 0149 – byggservern (bygg steg 2)

Granskat: `d3698cf` på grenen `bygg-server`, sju commits ovanpå `4cde2e3`. Två av dem är planen och
fem är bygget. Jag skrev inte koden och har inte ändrat den.

**Dom.** Merge efter att fynd 1–3 är rättade. Fynd 4 ska rättas innan ägaren gör stegen hos Railway.
Sandlådan håller det den lovar. Jag har prövat den i produktionsläge, med uid 61000, seccomp och
landlock. Att merga slår inte på något: utan `VY_BYGG_URL` svarar `/_vy/bygg/` 404, och sajten bygger
samma `Dockerfile` med samma hälsokontroll som förut. Tre saker måste rättas: ett test faller ungefär
varannan gång (1), sajten signerar utan en egen ABI-kontroll (2), och `vy-dev --remote` skickar filer
utanför projektet när de nås genom symboliska länkar (3).

**Vad ändrades.**

- `crates/vy-bygg` och `Dockerfile.bygg`: en egen tjänst. Den tar emot en sidas filer och skriver
  `Cargo.toml` och `Cargo.lock` själv. Sedan bygger den offline med verktygskedjans `cargo`, i en
  sandlåda med egen uid, `no_new_privs`, seccomp, landlock där kärnan har det, och tak. Till sist
  prövar den ABI:t och utkastet och ritar en bild.
- `vy-serve`: `/_vy/bygg/` med kö, kvoter och jobb per konto. Sajten signerar det som publiceras med
  en förvaltad nyckel per konto (`accounts/<konto>/managed.key`, 0600). `VY_BYGG_URL` slår på bygget.
- `vy-dev build --remote` och `vy-dev publish --remote`. `railway.toml` har inte längre
  `dockerfilePath`. Planen, hotanalysen och handboken är uppdaterade.

**Spec-id som berörs.** Inga. `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*.md` och `vy-abi` är
orörda.

**Risk.** Det här är första gången en av tjänsterna kompilerar kod som någon annan har skrivit. Om
sandlådan brister kan en sida läsa eller skriva i byggtjänsten. Tjänsten har inga hemligheter, så det
värsta är att den lämnar en falsk modul till sajten. Sajten signerar den då åt kontot som bad om
bygget (hotanalysens punkt 8). För ett konto med förvaltad nyckel räcker en stulen
publiceringsnyckel för att publicera. Det är beslutat och står i dokumenten.

**Bevis.**

- `cargo fmt --all --check` och `cargo clippy --workspace --all-targets -- -D warnings`: rena.
  `spec_trace.py`: 308 av 308. Handboken genererad på nytt (`vy-dev handbook`): ingen diff.
- `cargo test --no-fail-fast -p vy-bygg -p vy-serve -p vy-dev`: allt grönt i andra körningen.
  `vy-bygg` klarade 23 tester, `vy-serve` 134 (och ett som var ignorerat redan förut) och `vy-dev` 51.
  Den första körningen föll i `http_is_plain_and_to_a_host` (fynd 1). Doc-testen föll en gång med
  "can't find crate" medan en annan arbetskopia byggde i samma målkatalog. De var gröna när jag körde
  om dem. `target/rooms/arena.wasm` är byggd ur grenen.
- För hand, som root, i produktionsläge: `vy-bygg selftest`, med verktygskedjan och SDK:t läsbara för
  uid 61000. Loggen sade `seccomp: on`, `landlock: on (ABI 7)` och `uid: on (61000:61000)`.
  Referenssida 0 byggdes, prövades och ritades på 1,7 s. Sedan skickade jag sex sidor till
  `vy-bygg serve`. De försökte läsa in `/etc/passwd`, `/proc/self/environ`, `/proc/net/tcp`,
  `/root/.bashrc`, `/dev/zero` och en fil i `/tmp`. Alla fick "Permission denied", ingen fick en
  modul, och arbetskatalogen var tom efteråt.
- `cargo tree`: `vy-serve` tar `vy-bygg` utan funktionen `service`. Sajtens bild får alltså varken
  wasmtime eller sandlådan.

**Nya beroenden.** Inga nya crates i `Cargo.lock`. `vy-bygg` använder `libc`, `tiny_http`,
`getrandom` och `serde_json`, som redan fanns, och skälen står i `Cargo.toml`.

**Hotbild.** Ny: `docs/reviews/hotanalys-byggserver.md`. Den stämmer med koden, med två undantag. Den
säger att bara projektets egna filer skickas (fynd 3) och att sajten bara publicerar det som höll
(fynd 2).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Sandlådan | **Håller.** *Kod under bygget:* ingen kod från sidan körs. Filerna prövas innan något skrivs. I `Cargo.toml` är namnet fast och SDK:ts sökväg kommer från tjänstens egen konfiguration, så en sida kan inte föra in något där. Målkatalogen ligger utanför sidans katalog. Därför kan en sida inte lägga en `.rlib` eller ett proc-makro (`.so`) där rustc letar efter `extern crate`. Det var det enda sätt jag hittade att få kompilatorn att ladda sidans kod, och det är stängt. Miljön töms, bygget körs `--offline --frozen` med tomt `CARGO_HOME`, och det finns ingen `.cargo/` ovanför arbetskatalogen. *Lagren:* uid och gid 61000 utan grupper, `setsid`, `PDEATHSIG`, rlimits, `no_new_privs`, landlock och sist seccomp. seccomp släpper bara igenom `socket` för `AF_UNIX`. Följande ger `EPERM`: `ptrace`, `process_vm_*`, `io_uring_*`, `bpf`, `perf_event_open`, `userfaultfd`, `keyctl`, `add_key`, `request_key`, `unshare`, `setns`, alla anrop för montering, kärnmoduler, `kexec`, `reboot` och swap. Ett anrop för en annan arkitektur dödar processen. Ett x32-anrop får `EPERM`, inte döden som README säger, men det räcker. `clone` och `clone3` med flaggor för namnrymder släpps igenom (fynd 7). *Taken:* processortid 120 s per process. Väggklockan är 180 s; sedan dödas hela gruppen och varje process med uid:en (`kill(-1)` som uid:en). Adressrymden är 3 GiB, en fil högst 256 MiB, och högst 64 processer. Katalogen får ha 1 GiB och 50 000 filer, vilket kontrolleras var 200:e ms, och utdata är högst 64 KiB. Katalogen tas bort efter bygget. Tjänsten läser modulen utan att följa länkar och bara inifrån katalogen. *Cache att förgifta:* ingen. Ingen målkatalog delas mellan byggen. SDK:t och verktygskedjan ägs av root och uid:en kan inte skriva i dem, och `/work` är 0755 och ägs av root. *Lager som beror på kärnan:* **seccomp krävs**. Utan det startar tjänsten och svarar på `/hello`, men `/build` ger 503 och `/_vy/bygg/` säger `"ready": false`. Det gäller också på andra arkitekturer än x86_64 och aarch64. **En egen uid krävs**: utan root bygger tjänsten inte, om inte `VY_BYGG_DEV=1` är satt. **landlock är valfritt.** Utan det bygger tjänsten ändå och skriver `landlock: OFF` i loggen. Då kan kompilatorn läsa allt i bilden som alla användare får läsa, som `/etc`, `/proc/net` och `/sys`, men där finns inga hemligheter, och seccomp stänger fortfarande nätet. Att TCP är stängt kräver landlock ABI 4, och att signaler och abstrakta socketar inte når ut kräver ABI 6 (fynd 8). |
| 2. `/_vy/bygg/` | **Håller, med fynd 2, 5 och 6.** Längden prövas först, sedan nyckeln och kontots tur, och sist läses kroppen: högst fyra åt gången och högst 120 s. Kvoterna håller: ett bygge åt gången, 20 i timmen och 100 om dygnet per konto, och högst 16 i kön. Ett annat kontos jobb ger 404 för status, filer och publicering. Den förvaltade nyckeln skapas med `create_new` och 0600, skrivs aldrig i loggen och serveras aldrig (värden serverar bara den publika nyckeln). Den glöms vid "Börja om" och när kontot tas bort. Ett konto med egen nyckel får 409 med en text som `vy-dev` känner igen. Gör kontot "Börja om" medan en publicering pågår blir svaret 409, och ingen sida publiceras med den glömda nyckeln. Utan `VY_BYGG_URL` eller utan zon svarar `/_vy/bygg/` 404. Svaren från `vy-bygg` får vara högst 24 MiB och ta högst 300 s, och svar i delar vägras. Base64 prövas, och paketet prövas med `validate` innan det sparas. Ingen ABI-kontroll görs (fynd 2). |
| 3. `railway.toml` | **Sajten går inte sönder.** Utan sökväg bygger Railway `Dockerfile` i roten ("Railway will always build with a Dockerfile if it finds one"), och hälsokontrollen och omstartsregeln står kvar i filen. Men skälet i kommentaren stämmer inte för den nya tjänsten, och filen slutar gälla den 1 januari (fynd 4). |
| 4. `vy-dev --remote` | **Nycklarna: håller. Filerna: nej.** Publiceringsnyckeln skickas bara till den sajt den sparades för, över https (utom localhost). Den följer inte med vid en omdirigering, eftersom `max_redirects` är 0. `publish.key` lämnar aldrig datorn: modulen signeras lokalt. Men länkar följs (fynd 3). |
| 5. Dokumenten | **Delvis.** Handboken är genererad på nytt. Ägarens steg saknar hälsokontrollen för `vy-bygg`, och steg 9 säger fel om omstarten (fynd 4). |
| 6. Fryst, spårning och beroenden | **Håller.** |

## Fynd

**1 (måste rättas före merge). Ett test faller ungefär varannan gång.** Testet
`wire::tests::http_is_plain_and_to_a_host` i `crates/vy-bygg/src/wire.rs` har en låtsasserver som läser
en enda gång och sedan svarar. Klienten skriver huvudet och kroppen med två anrop till `write_all`. Om
kroppen inte hunnit fram vid läsningen faller `asked.ends_with("{}")`. Om den kommer efter att servern
stängt får klienten "Connection reset by peer". Här föll 24 av 40 körningar, så grinden
`cargo test --workspace` blir slumpmässig i CI. Rättning: låt testservern läsa tills den har fått så
många byte av kroppen som `Content-Length` säger. Klienten är rätt.

**2 (måste rättas före merge). Sajten signerar på byggtjänstens ord.** `Built::from_json` gör
`"state": "built"` till `ok`. `Sidor::publish_built` kör sedan bara `Package::validate`, som prövar
att modulen är wasm med minne och prövar storlekar, hashar, resurser och capabilities. ABI:t prövas
inte. En `vy-bygg` som ljuger kan alltså få sajten att signera en modul som bryter mot ABI:t, med
kontots förvaltade nyckel. Dessutom tar `vy-bygg` sin dom från den sista raden som är JSON i utdata
från `vy-bygg check` (`builder.rs`), och där är stdout och stderr blandade. Jag hittade inget sätt för
en sida att skriva där, men upplägget är skört. Rättning: kör `check_abi_bytes` i `vy-serve` innan
`manifest.sign`. Den använder bara `wasmparser`, som `vy-manifest` redan har. Låt också `vy-bygg check`
skriva domen till en fil i `out/`. Det skyddar inte mot en tjänst som tagits över och lämnar en elak
men giltig modul. Den risken är hotanalysens punkt 8 och står kvar.

**3 (måste rättas före merge). `vy-dev --remote` följer symboliska länkar ut ur projektet.** Funktionen
`walk` i `crates/vy-dev/src/remote.rs` använder `path.is_dir()` och `fs::read` för `src/` och `res/`,
och båda följer länkar. Resurserna som utkastet namnger läses på samma sätt. Jag prövade med
`res/data.txt -> ../../outside/hemlig.txt` och `res/hem -> <en katalog utanför>`, mot en server som
sparade kroppen. Kroppen innehöll båda filerna, som `res/data.txt` och `res/hem/id_ed25519`. Ett klonat
repo med en länk till `~/.ssh` räcker alltså. Filerna når sajten och byggtjänsten och ligger i minnet
i 30 minuter. Rättning: läs med `symlink_metadata` och vägra länkar, eller kanonisera sökvägen och kräv
att den ligger i projektet. Det ska gälla resurserna också.

**4 (rättas innan ägaren gör stegen). Railway läser inte `railway.toml` för en ny tjänst, och snart
inte alls.** Enligt Railways dokumentation i december 2026 (docs.railway.com/config-as-code) är Config
as Code föråldrat. Där står "New services cannot opt into Config as Code", och befintliga filer
fungerar bara fram till 2027-01-01 ("hard cutoff"). Det får fem följder:

- a. `vy-bygg` får varken hälsokontrollen `/hello` eller omstartsregeln från filen. Lägg till ett
  steg: i `vy-bygg`, **Settings**, **Deploy**: Healthcheck Path `/hello` och Restart Policy *On
  Failure* med 3 försök.
- b. Sajtens hälsokontroll och omstartsregel försvinner om tolv dagar. README säger att de "bör då"
  flyttas. Gör det till ett steg som görs nu: `/hello`, timeout 60, *On Failure*, 3 försök.
- c. Steg 9 säger att sajten startar om av sig själv. Men Railway lägger ändringar i projektet som
  väntande ändringar ("staged changes") tills någon trycker **Deploy**. Skriv det i steg 7 och 9.
- d. Steg 8 säger att `Dockerfile` byggdes för att variabeln var felstavad. Det kan också betyda att
  den första driftsättningen startade innan variabeln fanns. Då räcker **Redeploy**.
- e. Kommentaren i `railway.toml` och README säger att sökvägen i filen gällde båda tjänsterna. Det
  stämmer troligen inte längre. Att ta bort `dockerfilePath` skadar ändå inte och fungerar i båda
  fallen. Låt ändringen stå och rätta texten.

**5 (låg). Ett konto kan hålla alla fyra platser för uppladdning.** `Bygg::admit` reserverar ingen
plats, och kvoten räknas först vid `submit`. Med en enda nyckel kan ett konto därför hålla fyra
långsamma uppladdningar öppna samtidigt, 120 s var, gång på gång, utan att nå gränsen på 20 i timmen.
Under tiden får alla andra 503. Rättning: högst en kropp åt gången per konto, och räkna försöken.

**6 (låg). Varje fråga om ett jobb skriver till volymen.** `who_by_bearer` anropar `mark_used`, som
skriver kontots två filer. `vy-dev` frågar varje halv sekund, med en ny TLS-anslutning varje gång. Det
blir upp till 1 200 skrivningar för ett enda bygge. Rättning: skriv bara när minuten har ändrats, och
fråga mer sällan.

**7 (låg). seccomp stoppar inte `clone` och `clone3` med flaggor för namnrymder.** Hotanalysen säger
det själv. Montering, `unshare` och netlink är ändå stängda, så en ny namnrymd ger inte mycket. Men en
ny användarnamnrymd öppnar en stor del av kärnan. Det vanliga är att `clone3` får `ENOSYS`, så att
libc faller tillbaka på `clone`, och att `clone` med `CLONE_NEW*` får `EPERM`. Abstrakta unix-socketar
är bara stängda med landlock ABI 6.

**8 (låg). landlock är valfritt, och i testerna prövar bara sonden uid:en.** `main.rs` sätter
`require_landlock: false`, så det är Railways kärna som avgör. Ägaren ska läsa raden `landlock:` i
loggen. Utan landlock är det uid:en och en bild utan hemligheter som skyddar mot läsning. Enligt
hotanalysen räcker det. `VY_BYGG_DEV=1` hos Railway skulle låta byggen köra som root, så skriv i
stegen att den variabeln aldrig sätts där. Testerna bygger som testets egen användare. Ett riktigt
bygge som uid 61000 sker därför första gången hos Railway; jag körde ett för hand (ovan). Förslag: kör
`vy-bygg selftest` i `Dockerfile.bygg` eller när tjänsten startar.

**9 (låg). `publish --remote` skapar en ny `publish.key` om den saknas.** Gäller ett konto med egen
nyckel som publicerar från en annan dator. `load_or_create_key` skapar en ny nyckel och signerar med
den, och sajten svarar 403. Kvar på datorn ligger en nyckel som inte hör till kontot. Rättning: läs
nyckeln utan att skapa en, och säg vad som saknas.

## Det jag inte kunde pröva

- Det som beror på Railway: vilka lager kärnan där ger, att `RAILWAY_DOCKERFILE_PATH` väljer
  `Dockerfile.bygg`, och att det privata nätet fungerar. Det gäller `vy-bygg.railway.internal`, IPv6
  och namnuppslagningen i sajtens statiska musl-binär. Inte heller att `Dockerfile.bygg` bygger; ett
  test läser den bara.
- En sandlåda utan landlock, eftersom kärnan här har ABI 7. Inte heller `clone` med namnrymder, som
  kräver kod som körs under bygget.
- Hela kedjan över https. `tests/chain.rs` kör den över loopback.

## Efter rättningarna

Granskat: `4c1fb5d`, sju commits ovanpå `69c43e1` (`b4d5aa8`..`4c1fb5d`). Jag har läst diffen och kört
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `spec_trace.py`
(308 av 308) och `cargo test --no-fail-fast -p vy-bygg -p vy-serve -p vy-dev`, och genererat handboken
på nytt. Allt är grönt, och handboken ger ingen diff. Två körningar föll i början, på `vy-dev`s
ABI-test och på doc-testen, därför att andra arbetskopior hade lagt sina byggen i samma målkatalog.
De var gröna när jag körde om dem. Inget fryst är ändrat och `Cargo.lock` är orörd.

**Dom.** Merge. Varje fynd som skulle rättas är rättat. Två nya iakttagelser är små och blockerar
inte (10 och 11).

| Fynd | Efter rättningen |
| --- | --- |
| 1 | **Rättat.** Testservern läser hela begäran. Jag körde testet 40 gånger från en kopierad binär och det var grönt alla 40. |
| 2 | **Rättat.** `publish_built` kör `check_abi_bytes` och prövar utkastets minor-version innan en nyckel görs eller används, och svarar annars 422. Domen kommer från `out/verdict.json`, läst utan att följa länkar. Det nya testet `the_site_signs_nothing_on_the_build_services_word` är grönt. Jag prövade också för hand som uid 61000 att domfilen fungerar. Punkt 8 i hotanalysen står kvar. |
| 3 | **Rättat.** Varje led prövas med `symlink_metadata`. Med den nya binären vägrades en länkad fil och en länkad katalog under `res/` med sina namn, och sajten fick ingen anslutning alls. |
| 4 | **Rättat.** Stegen sätter hälsokontrollen och omstartsregeln i båda tjänsternas inställningar och förklarar **Details** och **Deploy**. Railways dokumentation säger samma sak: ändringar väntar, utom de under Networking. Stegen tar också upp **Redeploy**, och att `VY_BYGG_DEV` aldrig sätts. Den förväntade loggen stämmer med koden. Stegen är kompletta för en ägare som inte är tekniker. |
| 5 | **Rättat.** Ett konto har bara en tur åt gången (`take_turn`), också medan filerna skickas, och varje tur räknas. Se 11. |
| 6 | **Rättat.** Nyckelns senaste användning skrivs högst en gång i minuten, och `vy-dev` frågar en gång i sekunden, efter 30 s var tredje sekund. |
| 7 | **Kvar, dokumenterat.** Godtagbart, eftersom montering, `unshare`, `setns` och nätet är stängda. |
| 8 | **Rättat.** `VY_BYGG_DEV=1` vägras när Railways variabler finns. Tjänsten bygger referenssida 0 innan den lyssnar. Som root här blev loggen `selftest: … built, checked and drawn in 2.4 s`, före `listening`. landlock är fortfarande valfritt, och loggen visar om det finns. |
| 9 | **Rättat.** `own_key` läser nyckeln och gör aldrig en ny. Testet är grönt. |

**10 (låg, ny). `vy-runtime` utan wasmtime drar in renderaren i sajten.** `cargo tree -p vy-serve -e
normal` visar 43 nya crates efter rättningen: `vy-render`, `vy-dl`, `cosmic-text`, `fontdb`,
`tiny-skia`, `png`, `swash`, `memmap2` och `sys-locale`; `vy-render` har dessutom inbäddade typsnitt. wasmtime och
cranelift finns i trädet, men de fanns redan före rättningen genom `vy-room`, för Arenas rum. Ingen ny
crate når nätet och ingen är en `-sys`-crate. Den nya koden körs bara om den anropas, och
`check_abi_bytes` anropar ingen av den. Men den gör sajtens binär större bara för att läsa en moduls
importer. Förslag, senare: flytta `check_abi_bytes` till en crate som bara har `wasmparser`, till
exempel `vy-manifest`, som redan har den.

**11 (låg, ny). En 503 kostar ett bygge.** Turen räknas mot timmen innan sajten vet om det finns en
ledig plats för kroppen. Ett konto som får "too many builds are being sent at once" har därför förlorat
ett av sina 20 byggen den timmen. Förslag: ta platsen före turen, eller ge tillbaka turen vid 503.

**Inte prövat, utöver det som står ovan.** Sajtens musl-bygge med `vy-runtime`. Målet finns inte
här, men de nya cratesen har inga byggskript och inga `-sys`-beroenden.
