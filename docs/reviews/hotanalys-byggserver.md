# Hotanalys: byggservern (bygg steg 2)

Skriven av byggagenten före koden, som en del av planen i `docs/bygg/README.md` ("Steg 2:
byggservern"). Steg 2 lägger ingen ABI-import till, men det är första gången en av projektets
tjänster kompilerar källkod som någon annan än ägaren har skrivit. Inget av det här är byggt än:
testerna under sista rubriken är de som ska bli gröna innan tjänsten sätts på, och ägaren har inte
beslutat om tjänsten (planen, "Vad ägaren beslutar och gör").

## Vad

**En egen tjänst hos Railway, `vy-bygg`**, utan publik domän, som bara `vy-serve` når över Railways
privata nät. Den tar emot en sidas filer (`src/**/*.rs`, `manifest.json` och resurserna, högst
1 MiB källkod och 8 MiB resurser), skriver själv `Cargo.toml` och `Cargo.lock` med `vy-sdk` ur
bilden, bygger med `cargo build --release --offline --frozen --target wasm32-unknown-unknown`,
kontrollerar modulen mot ABI:t (`check-abi`), ritar en förhandsbild (`vy-cli render`) och svarar
med kompilatorns utdata, kontrollen, modulen och bilden. Den har ingen nyckel, ingen volym och inga
variabler utom porten. Ett bygge åt gången.

**I `vy-serve`, på www.vyber.se**, under `/_vy/bygg/`: ett jobb per anrop med en
publiceringsnyckel (`Authorization: Bearer`), kön, kvoterna, resultaten i 30 minuter, och
publicering av ett byggt jobb (efter ägarens beslut om signering). Av utan `VY_BYGG_URL`.

**I `vy-dev`**: `build --remote` och `publish --remote`, där modulen byggs på sajten och signeras på
den egna datorn som i steg 1.

Det nya som kommer in: källkod från vem som helst med en publiceringsnyckel, som en kompilator läser.
Det nya som går ut: kompilatorns utdata och en modul byggd av den, och en bild som modulen ritat.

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
6. **Den som kommer över en publiceringsnyckel**: kan nu bygga i kontots namn, och (med förvaltad
   signering) publicera.
7. **Modulen själv**, när förhandsbilden ritas: en wasm-modul som försöker ta sig ur `vy-runtime`.
8. **Den som tar sig in i tjänsten** genom ett fel i verktygskedjan, wasmtime eller tjänstens egen
   kod.
9. **Den som vill använda sajten för att bygga något annat** än Vy-sidor, som gratis datorkraft.

## Hur begränsas det

1. **Ingen kod körs under bygget utom verktygskedjans.** Tjänsten tar inte emot `Cargo.toml`,
   `Cargo.lock`, `build.rs`, `.cargo/` eller `rust-toolchain`, och vägrar varje sökväg utanför `src/`,
   manifestet och resurserna det namnger. Den skriver `Cargo.toml` själv, med `vy-sdk` som sökväg
   och inga andra beroenden, så det finns inget byggskript och inget proc-makro att köra; `vy-sdk` och
   `vy-abi` har inga. `--offline --frozen` och ett eget, tomt `CARGO_HOME` per bygge: inget register,
   inget git, ingen konfiguration utifrån, och ingen `.cargo/` ovanför arbetskatalogen.
2. **Kompilatorn når inget värt att läsa.** Tjänsten har inga hemligheter: ingen nyckel, ingen volym,
   inget konto. Bygget körs dessutom som en egen uid utan rättigheter, som inte kan läsa tjänstens
   filer eller `/proc` för tjänstens process, med en tom miljö (`env!` når bara de få variabler
   bygget får, som inte är hemliga), och med landlock där kärnan har det: läsning bara av
   verktygskedjan, SDK:t och arbetskatalogen. Det som finns kvar att läsa är bilden, som är byggd ur
   det publika repot och en publik Rust-bild. `--remap-path-prefix` håller tjänstens sökvägar ute ur
   felen.
3. **Inget nät.** Tjänsten har ingen publik domän. Bygget och förhandsbilden körs med ett
   seccomp-filter som vägrar `socket` för `AF_INET`, `AF_INET6` och `AF_NETLINK`; nätet behövs
   inte, så filtret kostar ingenting. `vy-runtime` har inget nät för modulen i `render`.
4. **Tak överallt.** Per bygge 120 s processor, 180 s väggklocka för hela processgruppen, 3 GiB
   adressrymd per process, 256 MiB per fil, 64 processer, 1 GiB i arbetskatalogen och 64 KiB utdata
   tillbaka; ett bygge åt gången i tjänsten. I `vy-serve`: ett bygge åt gången per konto, 20 i
   timmen och 100 om dygnet, högst 16 i kön, och spärrade konton (`VY_SIDOR_BLOCKED`) bygger inte.
   Railways tak för tjänsten (förslag 2 vCPU och 3 GB) gör att ett fel aldrig kostar mer än det.
5. **Ett bygge ser bara sig självt.** Ett åt gången, i en ny arbetskatalog som tas bort efteråt; SDK:t
   förbyggt i en katalog som bygget får en kopia av och inte kan skriva i; ett jobb-id är 128
   slumpade bitar och gäller bara för kontot bakom nyckeln; resultaten finns i `vy-serve`, inte i
   tjänsten, och glöms efter 30 minuter.
6. **En stulen publiceringsnyckel**: ger byggen i kontots namn, inom kvoterna, och syns som "senast
   använd" på `publicera`, där den tas bort. Med `vy-dev publish --remote` signeras det byggda på den
   egna datorn, så nyckeln räcker fortfarande inte för att publicera (steg 1). Förvaltad signering,
   om ägaren väljer den, ska ha en egen sorts nyckel för det, så att det fortsätter att gälla.
7. **Modulen** körs bara i `vy-runtime`, med samma gränser som i klienten (budget, minnestak, inget
   nät, ingen lagring), i en egen process under lager 2–4. Den kan inte nå mer än klienten ger en
   sida, och tjänsten den körs i har inget att ge.
8. **Ett intrång i tjänsten** ger en tjänst utan hemligheter: den kan svara med fel moduler, som
   `vy-serve` publicerar bara efter beslutet om signering, och som klienten ändå kör i sin sandlåda.
   Den kan inte nå kontona, nycklarna eller volymen. Bilden byggs om från repot vid varje driftsättning.
9. **Gratis datorkraft**: bara kompilering av en crate utan beroenden, till wasm32, inom taken och
   kvoterna. Det som byggs körs aldrig utom i `vy-runtime` för en bild.

Det som inte begränsas: att en sida som byggs här gör något elakt i klienten. Det är samma sak som
för en sida byggd på den egna datorn och publicerad i steg 1, och begränsas av klienten
(sandlådan, capabilities och spärren på sajten).

## Test som bevisar begränsningen

Planerade, i `crates/vy-bygg` och `crates/vy-serve`; inget av dem finns än.

1. **Filerna:** `Cargo.toml`, `build.rs`, `.cargo/config.toml`, `rust-toolchain.toml`, `../x.rs`,
   `/abs.rs`, en länk, en sökväg med versaler eller över 128 tecken, och 65 filer vägras var för
   sig, innan något skrivs; mallens filer godtas.
2. **Läsa åt sidan:** en sida med `include_str!("/etc/hostname")`, en med
   `include_bytes!("/proc/1/environ")`, en med `#[path]` till en fil utanför arbetskatalogen och en
   med `env!("HOME_SECRET")` (satt i tjänstens miljö i testet) bygger inte, eller bygger utan
   innehållet; felen nämner ingen sökväg i tjänsten.
3. **Nätet:** en förhandsbild av en modul som inte kan be om nät är inget prov; i stället kör
   testet sandlådans eget självprov: en process under filtret får `EPERM` på
   `socket(AF_INET, …)` och `socket(AF_INET6, …)`.
4. **Taken:** en sida med en konstant som räknas utan slut stoppas efter processortaket; en med ett
   makro som växer stoppas av minnestaket eller klockan; ett jobb över filtaket vägras; utdata
   kortas till 64 KiB.
5. **En åt gången och ingen cache att förgifta:** två byggen samtidigt körs efter varandra;
   arbetskatalogen finns inte kvar efteråt; den förbyggda SDK-katalogen är oförändrad efter ett
   bygge som försökt skriva i den.
6. **Kontot:** ett jobb-id från ett annat konto ger 404; en borttagen publiceringsnyckel ger 403;
   det 21:a bygget på en timme ger 429; ett spärrat konto ger 403; utan `VY_BYGG_URL` svarar
   `/_vy/bygg/` 404; ingen nyckel och ingen kropp står i loggen.
7. **End to end:** `vy-serve` och `vy-bygg` på loopback: mallens sida byggs, kontrolleras och ritas,
   och `vy-dev publish --remote` publicerar den på en lokal zon som steg 1:s tester gör.
