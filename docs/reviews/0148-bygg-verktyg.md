# Granskning 0148 – verktygen för utomstående byggare

Granskat: `7376157` på grenen `bygg-verktyg`, tre commits ovanpå `f7601c5` (origin/main). Jag skrev
inte koden och har inte ändrat den.

**Dom.** Merge. Inget fynd blockerar. Pinnen på commit fungerar. Releasen och provbygget bäddar in
samma id som de sedan prövar, och ingen hemlighet kan hamna i zip-filen. Två meningar i texten leder
fel och bör rättas snart: den om ett nytt provbygge (fynd 1) och den om macOS och Linux (fynd 2).

**Vad ändrades.**

- `vy-dev new` utan `--sdk` pinnar `vy-sdk` på `rev = "<hela id:t>"`, den commit som verktyget
  byggdes av (`VY_BUILD_COMMIT`). Vet verktyget inte sin commit pinnar det taggen som förut och
  varnar. `tools/repro_env.sh` ger nu hela id:t, och klienten visar som förut de tolv första
  tecknen. Jobbet `smoke` i `release.yml` prövar pinnen utan `--sdk`, också i en repetition.
- Provbygget för Windows får `vy-dev.exe`, `vy-cli.exe`, `vy-publish.exe` och `studio.vyp`. Ett nytt
  steg gör en sida med dem, bygger den mot GitHub, kontrollerar den och ritar den. `Instruktioner.txt`
  har fått "Bygg en egen sida" och "Publicera på vyber.se".
- Handbokens del 1 har fått "Kom igång på Windows", "Publicera på vyber.se" med en tabell över
  gränserna, "Publicera på en egen värd" och felsökning.

**Spec-id som berörs.** SPEC-9.7.1. `SPEC.md`, `docs/SPEC-fryst.txt`, `docs/ABI-*.md` och `vy-abi`
är orörda (diffen mot origin/main är tom för dem).

**Risk.**

- Varje provbygge och varje release hämtar nu Vy:s repo från GitHub, omkring 800 MB, i ett av sina
  sista steg. Om GitHub krånglar faller provbygget och läggs inte ut. Det är rätt håll att falla åt,
  men det är ett nytt beroende av nätet.
- En byggare laddar ner omkring 800 MB första gången. Varje ny commit som pinnas ger dessutom en ny
  utcheckning på ungefär 170 MB. Handboken nämner 800 MB.
- Pinnen kräver att commiten finns kvar på GitHub. Det gör den för main och för taggar. Ett
  provbygge som körs för hand från en gren som sedan skrivs om kan förlora sitt SDK, men den
  artefakten finns bara i 14 dagar, och bara main läggs ut publikt.

**Bevis.**

- `cargo fmt --all --check`: rent. `cargo clippy -p vy-dev -p vy-cli --all-targets -D warnings`:
  rent.
- `cargo test -p vy-dev`: 50 av 50, bland dem `sdk_is_pinned_to_the_commit_vy_dev_was_built_from`,
  `part_one_starts_on_windows_and_publishes_with_the_sites_limits` och
  `the_handbook_in_docs_is_made_from_its_parts`. Två tidiga körningar föll i doc-testet med "can't
  find crate". En annan agent byggde då i samma målkatalog. När ingen annan byggde var allt grönt,
  och origin/main gav samma resultat.
- `cargo test -p vy-cli --test release`: 10 av 10, med det nya testet för Windows.
  `vy-shell`-testet för "Bildtid" är grönt med ett helt id. `spec_trace.py`: 308 av 308.
- Jag byggde `vy-dev` tre gånger och körde `vy-dev new` i en tom katalog. Med hela id:t för
  origin/main blev raden `rev = "f7601c5664658be12d9646f05b751dc9763fd605"`, och verktyget skrev ut
  `f7601c566465`. Utan variabeln och med ett id på bara tolv tecken blev det `tag = "v0.8.0"`, med en
  varning på stderr som säger `--sdk`.

**Nya beroenden.** Inga, och `Cargo.lock` är orörd.

**Hotbild.** Oförändrad. Ingen ABI-import.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Reproducerbart | **Håller.** Bara `vy-dev` och `vy-shell` läser `VY_BUILD_COMMIT`, och ingen modul gör det. `spec_9_7_1_reproducible_build`, som bygger moduler, påverkas därför inte. Två byggen av samma commit får samma id ur `git rev-parse HEAD`, och CI:s jobb `repro` bygger två arbetskopior av samma HEAD. I releasen kommer id:t ur `build_release.sh` och är lika med `GITHUB_SHA`. `BUILD.md` skriver `commit=$GITHUB_SHA`, och `smoke` prövar `rev = "$GITHUB_SHA"`: alla tre är samma värde. En sak blev rättad på köpet. Förut sade `RELEASING.md` att den som bygger ur ett källarkiv ska sätta variabeln ur `BUILD.md`. Det gav hela id:t medan releasen hade tolv tecken, alltså andra byte. Nu stämmer de. Utanför git blir variabeln tom, och då pinnas taggen med en varning (prövat). Ett smutsigt träd märks inte (fynd 3). |
| 2. Windows-flödet | **Håller.** Jobbet läser bara `contents: read`, och det nya steget använder ingen hemlighet. Utvecklarnyckeln som `vy-dev build` gör hamnar i `%APPDATA%\vy` på maskinen och inte i `stage/`. Sökningen efter `*.key` körs efter steget, och testet kräver den ordningen. Studios engångsnyckel ligger i en `mktemp`-katalog som skriptet tar bort. Projektet och `handbook.md` ligger utanför `stage/`. Loggarna visar bara commit-id och sökvägar. Verktygen byggs med samma paket och i samma uppdelning som i `build_release.sh`: verktygen i ett anrop och klienten i ett annat. De får därför samma features. Byten är inte desamma (`crt-static`, ingen sökvägsommappning), men det påstår ingen. |
| 3. Handboken och `Instruktioner.txt` | **Delvis.** Kommandon, flaggor, filnamn, katalogerna för nycklarna, knapparna på `publicera` och felmeddelandena stämmer med koden. Testet binder tabellens gränser till konstanterna i `vy_serve`: 8 MiB, 20 sidor, 32 MiB, 30 uppladdningar i timmen, fem nycklar, de reserverade namnen och sidnamnet. Se fynd 1, 2, 4 och 5. |
| 4. Fryst, spårning, handbokstestet | **Håller.** Inget fryst är ändrat, `spec_trace` är grönt och handbokstestet är grönt. |

## Fynd

**1 (bör rättas). Ett nytt provbygge på ett nytt ställe ger de gamla verktygen.** Två texter säger
"packar du upp den någon annanstans, gör steg 3 där": `Instruktioner.txt` steg 3 och
`DEVELOPING.md`. Raden i PowerShell lägger mappen *sist* i `PATH`. Finns den gamla mappen kvar är
`vy-dev` därför fortfarande det gamla. Det händer lätt: en ny nedladdning heter som standard
`…(1).zip` och packas upp i en ny mapp. Då pinnar `vy-dev new` den gamla commiten, och Studio
kommer ur den gamla mappen. Samtidigt dubbelklickar användaren på den nya `VyberWeb.exe`. Rättning:
"packa upp den nya över den gamla mappen och svara Ersätt", eller "ta bort den gamla mappen först".

**2 (bör rättas). På macOS och Linux stämmer stegen inte än.** Texten säger att stegen är desamma
"med verktygen ur releasezippen", och förordet säger att källkoden inte behövs. Den senaste releasen,
v0.7.0, har bara `new`, `build` och `serve`, alltså varken `vy-dev handbook` eller `vy-dev publish`.
Dess SDK är 0.7.0, medan `docs/BYGGHANDBOK.md` på main beskriver main, till exempel ABI 1.5. Och
v0.8.0 kan inte släppas så länge 1.6–1.8 är under arbete. Skriv att man på macOS och Linux tills
vidare bygger verktygen ur en checkout med `tools/build_release.sh`, som "Förutsättningar" redan
beskriver.

**3 (liten). Ett smutsigt träd och en commit som inte är pushad märks inte.** `git rev-parse HEAD`
ser inte ändringar som inte är incheckade, och vet inte om commiten finns på GitHub. Ett `vy-dev`
som byggs med `build_release.sh` ur ett sådant träd pinnar utan varning en commit vars SDK är ett
annat eller inte går att hämta. CI bygger alltid rent och pushat, så releasen och provbygget berörs
inte, och felsökningen tar upp symtomet. Antingen en rad om det i `RELEASING.md`, eller en tom
variabel när `git status --porcelain` inte är tom.

**4 (liten). Förordet hänvisar till "taggen för deras version".** Det gäller filer ur repot och
exemplen i `modules/`. För den som har provbygget finns ingen tagg för 0.8.0. Rätt ställe är
commiten i projektets `Cargo.toml`, som `vy-dev new` skriver ut.

**5 (liten). Tre småsaker i texten.**

- Länka direkt till `https://github.com/hammandevab/vy/releases/tag/provbygge`.
- "sidan öppnas i `VyberWeb.exe` på …" låter som om den öppnas av sig själv, men `vy-dev serve`
  öppnar ingenting. Skriv "starta `VyberWeb.exe` och skriv adressen i adressfältet".
- Felsökningen upprepar "20 pages" och "32 MiB", som testet inte binder till konstanterna. Hänvisa
  till tabellen i stället.

## Inte testat

- Ett helt bygge mot GitHub, där cargo hämtar omkring 800 MB. Jag gjorde det inte och litar på
  författarens prov på `b1c17b6` och på de två CI-steg som gör det. Om de har körts för den här
  grenen kan jag inte se.
- Själva arbetsflödena `windows-prov.yml` och `release.yml`. Jag har varken Windows eller Actions.
  Jag läste filerna, och testerna läser dem också.
- Raderna i PowerShell och hur Utforskaren packar upp. Det jag skriver bygger på hur Windows fungerar,
  inte på en körning.
- Cargos feltexter för en commit som saknas, som felsökningen citerar.
- `spec_9_7_1_reproducible_build` och CI:s jobb `repro`, eftersom de är för tunga här. En sökning
  visar att ingen modul läser variabeln.
- Att publicera på vyber.se. Det är avstängt. Texten är jämförd med koden och med sidans knappar.

## Rekommendation

Merge. Rätta fynd 1 och 2 i den här grenen eller i nästa, innan någon ber utomstående byggare
uppdatera provbygget eller pekar dem som har macOS eller Linux hit. Fynd 3–5 kan vänta tills det
passar.
