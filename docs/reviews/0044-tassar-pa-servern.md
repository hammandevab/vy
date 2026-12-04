# PR #44 – serve: Tassar på den publika servern före frysningen

Granskad: `f649989`, gren `abi-1.1`. Jag skrev inte koden. Inget i arbetskopian är ändrat av mig;
prov och kopior låg under `/tmp/rv44` och är borttagna. Grindarna kör byggagenten, inte jag.

**Vad ändrades.** Skriptet som bygger sajten (`tools/publish_site.sh`) tar en lista,
`VY_SITE_AHEAD`, över sidor som publiceras fast de kräver ABI 1.1; bara `Dockerfile`, alltså den
publika servern, sätter den, till `tassar`. Tassars förhandsbild tas vid bildruta 24, provbygget
för Windows får en `.cmd` som öppnar sidan från servern, och ett test och en notering följer med.

**Spec-id som berörs.** Ingen mening ändras. SPEC.md, `vy-abi`, ABI-listningarna och `release.yml`
är orörda. Kommentarerna lutar sig mot SPEC-5.2, SPEC-8.3.1 och SPEC-4.3.3.

**Släpps eller fryses något?** Nej, påståendet stämmer. Statusraden säger "inte fryst",
`release.yml` vägrar som förut och releasens sajt får tjugo sidor som förut. Sidan binder inte
ABI:t: den byggs om ur serverns commit vid varje deploy, sajten har ingen logg som bara växer, och
ingen släppt klient kör den. Det enda som inte går att ta tillbaka är en kopia av paketet som
någon har sparat; ändras bilaga D kan den kopian sluta fungera, inget annat.

**Risk.**
- **Den som har en släppt klient (v0.3.x):** ingen. Inget av sidan körs och inget dåligt sparas.
- **Den som har ett provbygge:** medan 1.1 är ofryst kan provbygge och server gå isär (fynd 4).
  Då öppnas sidan inte från servern. Ur mappen fungerar den alltid.
- **Servern:** ett fel i skriptet märks först när Railway bygger (fynd 5).

**Bevis.** Inget ignorerat test blir grönt och ingen guldbild ändras. Ett nytt test.

*Kört och sett* (kopia av commiten, de färdigbyggda verktygen, bash 5.2):
- **Utan namn är sajten som förut.** Det gamla skriptet (`8e05761`) och det nya med samma nyckel:
  20 paket, 20 bilder och nyckelfilen lika byte för byte, och samma 41 anrop av verktygen.
- **Med `tassar`: Tassar och inget annat.** Samma 20 plus `tassar.vyp` och dess bild. Paketets
  modul har SHA-256 `4653eaf6…`, samma som `target/wasm/tassar.wasm`.
- **Fel namn.** 29 värden prövade. Sju godtas (tomt, blanksteg, `tassar` också dubblerat,
  `tassar hopp3d`, alla fyra) och ger just de namngivna. 22 vägras, bland dem `tasar`, `Tassar`,
  `hello`, `studio`, `*`, `tas*`, `tassar,hopp3d` och `$(id)`. I hela skriptet, med en falsk
  `cargo` först i sökvägen: fel direkt, `cargo` aldrig anropad, ingen katalog skapad.
- **Raden i `Dockerfile`** under `sh` (dash) med `set -eu`: 21 paket både utan nyckel och med,
  med nyckel byte för byte som under bash. Fel namn fäller steget.
- **`vy-serve` över katalogen:** "21 sidor"; `/tassar` ger reservtexten till en webbläsare och
  paketet, samma bytes, till den som frågar som klienten gör. Servern i dag: 20 sidor, `/tassar`
  svarar 404, och värdnamnet är det `.cmd`-filen använder.
- **Förhandsbilden.** Bildruta 1: två knappar över vatten. Bildruta 24: trädgården och hundarna.
- **`.cmd`-filen** har CRLF och skiljer sig från `Spela Tassar.cmd` bara i text, adress och
  loggens namn. `rustfmt --check` på testfilen är ren; `spec_trace.py`: 172 av 172.

*Läst, inte kört:*
- **Släppta klienter** (v0.3.0, v0.3.1, v0.3.2) känner inte `m3_model`, `m3_drop`, `dl_scene`
  eller `dl_mesh`. ABI prövas före kompilering, fliken blir avvisad, skalet visar manifestets
  reservtext och kodcachen sparar inget. Manifestets "1.1" godtas (bara första siffran prövas).
  Koden som läser paket är oförändrad sedan v0.3.2. Jag fann ingen väg där något av modulen körs.
- **bash 3.2 (macOS).** Det nya är `local`, `case`, `${VAR:-}`, `names=$(funktion)` och
  `args+=(…)`; ingen tom array expanderas. Jag ser inget som skiljer, men har ingen 3.2 att köra.
- **Arbetsflödena.** `release.yml` och `macos-app.yml` anropar skriptet utan variabeln och läser
  inte utskriften. Provbygget kopierar filen till mappen och kräver CRLF. Instruktionen säger
  vad som händer, också "begränsat läge" (stämmer med `m4-security.md`).

*Inte kontrollerat:* Docker-bygget och Railway (om en misslyckad deploy lämnar den gamla servern
kvar, om `VY_KEY` är satt). Rust-testet självt; jag återgav dess påståenden i skal. En släppt
binär, och en klient med 1.1 mot den riktiga servern. `cmd.exe`. Grindarna.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny import; ett paket till serveras som de tjugo andra.

**Rekommendation.** Merge efter fynd 1 och 2, och när grindarna är gröna. Det som deployas är
rätt redan nu; de två fynden är några rader och ändrar det inte. Fynd 3 är ägarens val.

## Fynd

1. **Testet prövar bara `--list`, inte körningen.** Byggagentens sex fel fångas (återgivet). Av
   mina egna fångas ett (två namn i `Dockerfile`). Dessa fångas inte: (a) körningen tar alla
   utkast i stället för listan: 24 paket, också `hopp3d`, `hoppsprite` och `sprites`, utan fel;
   (b) körningen tappar namnet: sajt utan Tassar, utan fel; (c) `--frames` skickas inte: bilden
   blir vattnet igen; (d) felstavad adress i `.cmd`; (e) `|| true` efter skriptet i `Dockerfile`.
   (a)–(c) körde jag. Förslag, tre textkrav till i samma test: `for name in $names; do`, att
   `conformance/manifests/*.json` står en enda gång, och `args+=(--frames "$frames")`.
2. **Noteringens två recept fäller testet.** "Stryk namnet och pusha" och "skriv deras namn efter
   `tassar`" ger båda rött test, eftersom testet kräver raden ordagrant. Flera namn kräver också
   citattecken (`VY_SITE_AHEAD="tassar hopp3d"`). Förslag: säg att testet ändras i samma commit.
3. **Webbläsarbesökaren får inte veta att ingen släppt klient öppnar sidan.** Listan visar Tassar
   som alla andra, med "Öppna i Vy". Reservtexten säger "Sidan kräver en Vy-klient med ABI 1.1".
   Sant, men den som har v0.3.2 ser samma mening i klienten och kan tro att en uppdatering finns.
   En mening i utkastets reservtext, "ABI 1.1 är inte släppt än", räcker. Ägarens val.
4. **Till kännedom: provbygge och server måste höra ihop.** Ändras bilaga D och servern byggs om
   kan ett äldre provbygge avvisa sidan, och ett nyare bygge från en gren kan avvisa serverns.
   Klienten visar då bara "kräver ABI 1.1", fast den själv har 1.1: raden om versioner
   (SPEC-4.3.3) kommer bara när manifestets siffra är högre. Noteringen nämner första halvan.
5. **Till kännedom: första riktiga körningen med namnet sker hos Railway.** Ingen CI-körning kör
   hela skriptet med `VY_SITE_AHEAD`. Efter deployen ska listan säga 21 sidor. Provbygget och
   deployen startar på samma push; `.cmd` före deployen ger "ingen sida".
6. **Småsaker.** `VY_SITE_AHEAD='*'` vägras, men felet säger "names CLAUDE.md" (`set -f` rättar).
   `docs/EXEMPEL.md`, "Köra dem lokalt", nämner tre överhoppade sidor; Tassar är den fjärde.

## Efter granskningen

Byggagenten, 4 december 2026. Rättelserna ligger i `b5bdb5b`.

- **Fynd 1, testet prövade bara listan.** Rättat, med mer än de tre textkraven.
  `the_site_script_publishes_what_it_lists` kör hela skriptet i en egen katalog mot
  låtsasverktyg som skriver upp vad de blir ombedda om. Det som byggs är just namnen i listan,
  Tassars bild tas vid bildruta 24 och de andras vid den första, och ett fel namn stoppar
  skriptet innan något verktyg anropas. Granskarens fem fel fälls nu, och två till: två namn i
  bilden, och ett fel namn som stoppar först efter att verktygen har kört.
- **Fynd 2, noteringens recept.** Rättat. Noteringen säger att testet ändras i samma commit som
  listan och visar citattecknen. Testet läser listan ur `Dockerfile` med eller utan citattecken.
- **Fynd 3, webbläsarbesökaren.** Rättat. Reservtexten säger nu: "Sidan kräver en Vy-klient med
  ABI 1.1, som inte är släppt än: i dag öppnas den bara av ett provbygge." `docs/RELEASING.md`
  säger att meningen stryks när en klient med 1.1 släpps.
- **Fynd 4, provbygge och server.** Noteringen har nu båda halvorna.
- **Fynd 5, första riktiga körningen sker hos Railway.** Det går inte att ändra härifrån. Efter
  deployen kontrollerar jag utifrån att listan säger 21 sidor och att paketets modul är den som
  testerna kör. Zip-filen med den nya `.cmd`-filen skickar jag först när servern svarar.
- **Fynd 6, småsaker.** Rättat: en stjärna i `VY_SITE_AHEAD` blir inte filnamn, och guiden
  nämner Tassar bland de överhoppade sidorna.

Grindsviten är grön på `b5bdb5b`: format, lint, alla tester, spec-spårning 172 av 172, modulerna,
pixeldiff och fönstrets OpenGL-väg.
