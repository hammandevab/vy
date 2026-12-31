# Hotanalys: byggservern (bygg steg 2)

Skriven av byggagenten före koden, som en del av planen i `docs/bygg/README.md` ("Steg 2:
byggservern"), skriven om när koden var byggd (grenen `bygg-server`), och rättad efter granskning
0149 (fynd 2, 3, 5, 6, 8 och 9), efter ägarens beslut den 20 december 2026: en egen tjänst, och det som byggs på sajten signeras av sajten med en nyckel per
konto. Steg 2 lägger ingen ABI-import till, men det är första gången en av projektets tjänster
kompilerar källkod som någon annan än ägaren har skrivit, och första gången sajten signerar något åt
en användare.

## Vad

**En egen tjänst hos Railway, `vy-bygg`** (`crates/vy-bygg`, `Dockerfile.bygg`), utan publik domän,
som bara `vy-serve` når över Railways privata nät. Den tar emot en sidas filer (`src/**/*.rs`,
`manifest.json`, resurserna det namnger och data under `res/`; högst 1 MiB källkod och 8 MiB
resurser och data), skriver själv `Cargo.toml` och `Cargo.lock` med `vy-sdk` ur bilden, bygger med
verktygskedjans egen `cargo build --release --offline --frozen --target wasm32-unknown-unknown`,
och kör sedan `vy-bygg check` i en egen process: ABI-kontrollen, utkastet mot modulen och bildrutorna
mot 8 ms, och en förhandsbild. Den svarar med kompilatorns utdata, kontrollerna, modulen och bilden.
Den har ingen nyckel, ingen volym och inga variabler utom porten. Ett bygge åt gången.

**I `vy-serve`, på www.vyber.se**, under `/_vy/bygg/`: ett jobb per anrop med en
publiceringsnyckel (`Authorization: Bearer`), kön, kvoterna, resultaten i 30 minuter, och
publicering av ett byggt jobb. Det publicerade signeras med en **förvaltad nyckel** som sajten gör
för kontot vid dess första sida, om kontot inte redan har en egen, och håller i
`/data/sidor/accounts/<konto>/managed.key`.

**I `vy-dev`**: `build --remote` och `publish --remote`, som skickar projektets egna filer och
aldrig följer en symbolisk länk. För ett konto med egen nyckel signeras bygget på den egna datorn som
i steg 1, med den nyckel som finns där; en ny görs inte.

Det nya som kommer in: källkod från vem som helst med en publiceringsnyckel, som en kompilator läser.
Det nya som går ut: kompilatorns utdata, en modul byggd av den, en bild som modulen ritat, och sidor
signerade av sajten åt ett konto.

## Vem kan missbruka

1. **Den som vill köra egen kod under bygget**: ett `build.rs`, ett proc-makro, en `.cargo/config.toml`
   som byter länkare eller `rustc`, en `rust-toolchain`, ett beroende ur ett register eller git.
2. **Den som vill att kompilatorn läser något åt den**: `include_bytes!("/data/id/issuer.key")`,
   `include_str!("/proc/1/environ")`, `#[path = "/etc/…"] mod x;`, `env!("VY_…")`, och läser ut det
   ur modulen, förhandsbilden eller ett felmeddelande.
3. **Den som vill nå nätet ifrån tjänsten**: Railways privata nät (sajten, andra tjänster) eller
   internet.
4. **Den som vill hålla eller fylla tjänsten**: makron som växer utan slut, konstanter som räknas
   utan slut, en jättelik modul, många byggen, många konton.
5. **Den som vill se eller ändra en annans bygge**: läsa en annans källkod eller resultat, lägga
   något i en cache som nästa bygge använder, gissa ett jobb-id.
6. **Den som kommer över en publiceringsnyckel**: kan nu bygga i kontots namn, och för ett konto med
   förvaltad nyckel publicera.
7. **Modulen själv**, när förhandsbilden ritas: en wasm-modul som försöker ta sig ur `vy-runtime`.
8. **Den som tar sig in i tjänsten** genom ett fel i verktygskedjan, wasmtime eller tjänstens egen
   kod.
9. **Den som vill använda sajten för att bygga något annat** än Vy-sidor, som gratis datorkraft.
10. **Den som tar sig in i `vy-serve`**: kommer nu också åt de förvaltade nycklarna.
11. **En byggtjänst som ljuger** (tagits över, eller fel): säger "built" om en modul som inte håller
    ABI:t, för att få sajten att signera den.
12. **Den som får `vy-dev` att skicka annat än projektet**: en symbolisk länk i ett klonat projekt
    till `~/.ssh` eller en annan fil hos användaren.

## Hur begränsas det

1. **Ingen kod körs under bygget utom verktygskedjans.** Tjänsten tar inte emot `Cargo.toml`,
   `Cargo.lock`, `build.rs`, `.cargo/` eller `rust-toolchain`, och vägrar varje sökväg utanför
   `src/`, manifestet, resurserna det namnger och `res/`, och varje led som är tomt eller börjar med
   en punkt. Den skriver `Cargo.toml` själv, med `vy-sdk` som sökväg och inga andra beroenden,
   `build = false` och inga mål utom biblioteket, så det finns inget byggskript och inget proc-makro
   att köra; `vy-sdk`, `vy-abi` och `vy-rules` har inga (ett test håller det). Verktygskedjans egen `cargo` och
   `rustc` anropas med sina sökvägar (ingen `rustup`), `--offline --frozen`, med ett eget, tomt
   `CARGO_HOME` per bygge: inget register, inget git, ingen konfiguration utifrån, och ingen
   `.cargo/` ovanför arbetskatalogen (prövas när tjänsten startar).
2. **Kompilatorn når inget värt att läsa.** Tjänsten har inga hemligheter. Bygget körs dessutom som
   en egen uid (61000) utan extra grupper, som inte kan läsa tjänstens filer eller `/proc` för
   tjänstens process, med en tom miljö, och med landlock där kärnan har det: läsning bara av
   verktygskedjan, SDK:t, systemets bibliotek och `/etc/ld.so.cache`, inte `/proc`, `/sys` eller
   resten av `/etc`. Verktygskedjans kataloger är inte skrivbara för uid:en i bilden.
   `--remap-path-prefix`, och tjänstens sökvägar bortskrivna ur det som går tillbaka, håller dem ute
   ur felen.
3. **Inget nät.** Tjänsten har ingen publik domän. Bygget och kontrollen körs under ett
   seccomp-filter som vägrar `socket` för allt utom `AF_UNIX`, och `io_uring` som kan göra egna
   socketar; under landlock (ABI 4) dessutom varje TCP-anslutning. `vy-runtime` har inget nät för
   modulen.
4. **Tak överallt.** Per bygge 120 s processor per process, 180 s väggklocka för hela processgruppen,
   3 GiB adressrymd per process för kompilatorn och 1 GiB data för kontrollen, 256 MiB per fil, 64
   processer, 1 GiB och 50 000 filer i arbetskatalogen och 64 KiB utdata tillbaka; ett bygge åt
   gången i tjänsten. I `vy-serve`: kroppen prövas på nyckel, kontots tur och längd innan den läses,
   högst fyra åt gången; ett bygge åt gången per konto, 20 i timmen och 100 om dygnet, högst 16 i
   kön, 64 jobb och 192 MiB i minnet, och spärrade konton (`VY_SIDOR_BLOCKED`) bygger inte. Ett konto
   har en tur åt gången från att nyckeln prövats tills bygget köas, så att det håller högst en av de
   fyra platserna för kroppar, och varje tur räknas mot timmen. En nyckels senaste användning skrivs
   högst en gång i minuten, så att frågor om ett jobb inte skriver till volymen. Railways
   tak för tjänsten (förslag 2 vCPU och 3 GB) gör att ett fel aldrig kostar mer än det.
5. **Ett bygge ser bara sig självt.** Ett åt gången, i en ny katalog med ett slumpat namn som tas bort
   efteråt; varje process med byggets uid dödas efter varje körning; ingenting delas mellan byggen
   utom verktygskedjan och SDK:t, som bygget bara kan läsa (SDK:t är inte förbyggt, så det finns
   ingen cache att förgifta). Tjänsten läser det bygget skrev först när byggets processer är borta,
   utan att följa en länk och bara inom byggets katalog. Ett jobb-id är 128 slumpade bitar och gäller
   bara för kontot bakom nyckeln; resultaten finns i `vy-serve`, inte i tjänsten, och glöms efter 30
   minuter.
6. **En stulen publiceringsnyckel** ger byggen i kontots namn, inom kvoterna, och syns som "senast
   använd" på `publicera`, där den tas bort. För ett konto med egen nyckel räcker den fortfarande inte
   för att publicera (steg 1). **För ett konto med förvaltad nyckel räcker den**: det är priset för
   att sajten signerar, och det gäller bara konton vars första sida byggdes på sajten. Steg 3 ska ha
   en egen sorts token för assistenter, så att ingen publiceringsnyckel behöver lämnas till en.
7. **Modulen** körs bara i `vy-runtime`, med samma gränser som i klienten (budget, minnestak, inget
   nät, ingen lagring), i en egen process under samma lager. Den kan inte nå mer än klienten ger en
   sida, och tjänsten den körs i har inget att ge.
8. **Ett intrång i tjänsten** ger en tjänst utan hemligheter: den kan svara med fel moduler, som
   `vy-serve` publicerar bara åt kontot som bad om bygget, och som klienten ändå kör i sin sandlåda.
   Den kan inte nå kontona, nycklarna eller volymen. Bilden byggs om från repot vid varje
   driftsättning. Tjänsten kör som root för att kunna ge byggen en egen uid; den nås bara från det
   privata nätet, och bara `vy-serve` finns där. `VY_BYGG_DEV=1`, som bygger som tjänstens egen
   användare, vägras när Railways variabler är satta, och tjänsten bygger referenssida 0 som byggets
   uid innan den tar emot något.
9. **Gratis datorkraft**: bara kompilering av en crate utan beroenden, till wasm32, inom taken och
   kvoterna. Det som byggs körs aldrig utom i `vy-runtime` för en bild.
10. **De förvaltade nycklarna** ligger bredvid kontona på volymen, 32 byte, läsbara bara för servern,
    och skrivs aldrig i loggen eller någon annanstans. Den som tar sig in i `vy-serve` kan signera
    nya versioner av de kontonas sidor, också för dem som har pinnat nyckeln; för ett konto med egen
    nyckel kan den inte. Det är samma volym som redan har ID-tjänstens och zonens nycklar. "Börja om"
    på `publicera` glömmer nyckeln, och ett borttaget konto tar den med sig.

11. **En byggtjänst som ljuger** får ingenting signerat som inte håller: `vy-serve` prövar själv
    modulen innan den gör eller använder en förvaltad nyckel, med ABI-kontrollen
    (`check_abi_bytes`, samma kod som `vy-cli check-abi`, wasmparser; ingenting körs) och versionen
    i utkastet (SPEC-4.3.4). Kvar står punkt 8: en elak men giltig modul. Inne i `vy-bygg` skrivs
    kontrollens dom till en fil, som läses som allt bygget lämnar, inte ur blandad utdata.
12. **`vy-dev` följer ingen symbolisk länk**: varje led på vägen till en fil prövas med
    `symlink_metadata`, en länk vägras med sitt namn, och en resurs vars sökväg leder ut ur
    projektet läses aldrig.

Det som inte begränsas: att en sida som byggs här gör något elakt i klienten. Det är samma sak som
för en sida byggd på den egna datorn och publicerad i steg 1, och begränsas av klienten
(sandlådan, capabilities och spärren på sajten). Inte heller används namnrymder eller cgroups
(Railways behållare), och `clone` med flaggor för nya namnrymder filtreras inte (`unshare` och
`setns` gör det).

## Test som bevisar begränsningen

Alla gröna i `cargo test`; inget är markerat `#[ignore]`. Taken prövas med mindre värden än
tjänstens, så att ett test inte väntar i minuter.

1. **Filerna** (`vy-bygg`, `files::tests`): `Cargo.toml`, `Cargo.lock`, `build.rs`,
   `.cargo/config.toml`, `rust-toolchain`, `rust-toolchain.toml`, `../x.rs`, `/abs.rs`, ett tomt led,
   en dold fil, versaler, mellanslag, `\`, en sökväg över 128 tecken, 65 källfiler, 1 MiB källkod och
   8 MiB resurser för mycket, och en resurs som utkastet pekar ut ovanför projektet vägras var för
   sig, innan något skrivs; mallens filer godtas. Och `tests::the_image_has_the_sdk_alone_and_no_secret`:
   SDK:t i bilden har inga byggskript, proc-makron eller andra beroenden, och bilden ingen hemlighet.
2. **Läsa åt sidan** (`tests/sandbox.rs`): en sida med `include_str!("/etc/hostname")`, en med
   `include_bytes!("/proc/1/environ")`, en med `../` ovanför arbetskatalogen och en med
   `#[path = "/etc/passwd"]` bygger inte där landlock finns
   (`the_compiler_reads_nothing_for_a_page_but_its_own`); `vy-bygg serve` startad med en variabel i
   sin miljö bygger en sida med `env!` av den inte, och en med `option_env!` utan värdet
   (`the_services_environment_is_not_the_builds`); inget svar nämner en sökväg i tjänsten.
3. **Nätet** (`no_network_from_the_sandbox`): en process under filtret får `EPERM` på
   `socket(AF_INET)`, `socket(AF_INET6)`, `socket(AF_NETLINK)` och `ptrace`; under landlock ensamt
   vägras en TCP-anslutning (`EACCES`); utan lagren når samma process nätet. Och
   `each_layer_is_proven_before_anything_is_built`: lagren bevisas så när tjänsten startar, uid:en
   med ett barn som har den och inte kan läsa en fil bara tjänsten får läsa.
4. **Taken**: en konstant som räknas utan slut stoppas av processortaket och av väggklockan; en stor
   `static` av filtaket och av katalogens tak; en konstant större än minnestaket vägras; utdata kortas
   till sitt huvud och sin svans, högst 64 KiB.
5. **En åt gången och ingen cache att förgifta** (`one_build_at_a_time`,
   `a_page_is_built_checked_and_drawn`): ett andra bygge samtidigt vägras; arbetskatalogen finns inte
   kvar efteråt; SDK:ts filer är oförändrade efter ett bygge.
6. **Kontot** (`vy-serve`, `bygg::tests` och `tests/bygg.rs`): ett jobb-id från ett annat konto ger
   404; utan nyckel 401, en okänd eller tillbakatagen nyckel 403; det 21:a bygget på en timme och det
   101:a på ett dygn ger 429; den 17:e i kön 503; ett spärrat konto ger 403; utan `VY_BYGG_URL` eller
   utan zon svarar `/_vy/bygg/` 404; ett bygge som inte höll publiceras inte; den förvaltade nyckeln
   är 0600 och är den användarens värd serverar; ett konto med egen nyckel behåller den; "Börja om"
   glömmer den förvaltade; längden prövas innan kroppen läses; och i `vy-serve`-binärens logg står
   ingen nyckel, ingen förvaltad nyckel, ingen kropp och ingen fråga ur adressen. Och
   (`one_turn_at_a_time_and_every_turn_counts`) en andra tur för samma konto ger 429 medan ett
   annat konto inte hålls upp, och en tur vars filer aldrig kom räknas;
   (`a_keys_last_use_is_written_to_the_minute`) en nyckels användning skrivs en gång i minuten.
7. **End to end** (`vy-bygg`, `tests/chain.rs`): `vy-serve` och `vy-bygg` på loopback; mallen från
   `vy-dev new` byggs, kontrolleras och ritas, och `vy-dev publish --remote` publicerar den på en lokal
   zon, signerad med sajtens nyckel för kontot; för ett konto med egen nyckel signeras samma bygge
   på den egna datorn och laddas upp.

8. **En byggtjänst som ljuger** (`vy-serve`, `tests/bygg.rs`,
   `the_site_signs_nothing_on_the_build_services_word`): en tjänst som säger "built" om en modul med
   en okänd import, och om en utan `vy_frame`, får 422; ingen nyckel görs, ingen sida och ingen
   nyckelfil serveras; en modul som håller signeras som förut.
9. **Länkar i projektet** (`vy-dev`, `remote::tests::a_symbolic_link_is_refused_not_followed`): en
   länk till en fil och till en katalog under `res/`, en under `src/`, en länkad katalog på vägen
   till en resurs och ett länkat manifest vägras var för sig, utan att innehållet nämns.
10. **Utvecklarens inställning hos Railway** (`the_developers_setting_is_refused_on_railway`):
    `VY_BYGG_DEV=1` med `RAILWAY_ENVIRONMENT` satt vägras; och `vy-bygg serve` har byggt
    referenssida 0 innan den lyssnar (`the_services_environment_is_not_the_builds`).

Inte prövat här, och synligt först hos Railway: vilka av lagren kärnan där ger. Tjänsten bevisar dem
när den startar och skriver dem i loggen (`docs/bygg/README.md`, sist).

## Tillägg: ett bygge som börjar från ett annat (31 december 2026, PR #180)

**Vad.** `vy_build` med `from` tar de filer som inte skickas ur ett av kontots egna jobb eller ur spelmallen. Ett anrop på hundra
byte kan alltså ge ett bygge på tre megabyte. **Vem kan missbruka.** Ett konto som får bygga. **Hur begränsas det.** Kontots tur
tas först, med hela storleken: ett bygge åt gången, 20 i timmen, och platsen räknas mot `MAX_BYTES`. Filerna kopieras först efter
det, en gång, och `Files::new` prövar dem som om de hade skickats. Ett annat kontos jobb är inget jobb. **Test som bevisar
begränsningen.** `a_game_is_begun_and_changed_with_only_what_is_changed` i `crates/vy-serve/tests/mcp.rs`.
