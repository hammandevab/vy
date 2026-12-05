# Multiplayer, första steget

Byggagentens noteringar för grenen `multiplayer`. Bakgrunden och vad som är ägarens beslut står i
`docs/multiplayer/README.md`, hotanalysen i `docs/reviews/hotanalys-rum.md`.

## Vad som kom till

| Del | Var | Vad |
| --- | --- | --- |
| Regler utan tick | `modules/arena/rules` | världen på ett rutnät av millisekunder, räknad bara där något ändras |
| Regelmodul | `modules/arena/room` | reglerna bakom sex exporter, utan importer; 32 KB |
| Rum | `crates/vy-room` | kör en regelmodul med bränsle och minnestak, bara när en spelare frågar |
| Vägar | `crates/vy-serve` (`rooms.rs`) | `POST /_vy/room/<namn>/join`, `sync`, `leave`; `GET /_vy/room/<namn>` |
| Sidan | `modules/arena` | ritar rummet genom 3D-lagret, frågar med `fetch_begin`; 64 KB |
| Publicering | `vy-publish build --origin`, `tools/publish_site.sh`, `Dockerfile` | sajtens origin i sidan, regelmodulen bredvid paketet |
| Mock | `vy_sdk::mock` | håller en sidas anrop öppna så att ett test kan svara |
| Konformans | `vy-cli conformance` | ett inspelat svar får vara byte (`hex`) |
| Provbygge | `tools/windows_prov`, `windows-prov.yml` | Arena med en egen liten server på datorn |
| CI | `ci.yml`, jobbet `server` | bygger serverns bild som Railway gör och låter ett rum ta en spelare |
| HTTP-biblioteket | `vendor/tiny_http` | en kopia av `tiny_http` 0.12.0 med en rättning (`VY.md` där), efter granskning 0047 |

Ingenting i klienten är ändrat, och ingen rad i `SPEC.md`.

## Det som inte gick som jag sa

Jag sa till ägaren att Arena skulle gå att spela med klienten han har. Det gör den, men inte från
den publika Railway-adressen: där körs varje sida i begränsat läge, eftersom nyckeln inte kan stå i
DNS under `railway.app` (`docs/notes/tassar-pa-servern.md`), och i begränsat läge beviljas ingen
capability (SPEC-7.4.3). Arena behöver `net`. Jag kände till det begränsade läget och såg inte vad
det betydde förrän sidan var byggd. Ägaren har fått veta, med de två vägarna för spel över nätet
(en egen adress med DNS-post, eller en ändrad regel) och provbygget som väg att spela nu. Han valde
regeln den 6 december (`docs/notes/obekraftad-nyckel.md`).

## Mått

Mätt i den här miljön, debugbyggen där inget annat sägs.

| Vad | Tal |
| --- | --- |
| En sekund av ett rum med tio figurer mitt i en runda | omkring 1,6 miljoner bränsle |
| Det dyraste anropet i fyra minuters spel, frågat var 3–43 ms | 0,57 miljoner bränsle |
| Tio sekunder ikapp på en gång, tio figurer, genom tio minuters matcher | som mest 24 miljoner bränsle (taket är 100); 16,1 i första rundan |
| Svarstid för `sync` mot `vy-serve` på samma maskin (debug), 1 400 frågor | median 0,8 ms, sämst 14 ms |
| Ett svar med världen, åtta figurer och tre skott | 655 byte |
| Ett svar när inget har ändrats | 13 byte |
| Motorns tick mot millisekunder, nio figurer i 500 sekunder | under en fjärdedel |

Motorn och definitionen jämförs i `the_engine_and_the_definition_agree_…`: 6 spel om en minut med
bara spelare, 4 om drygt åtta minuter med sju bottar, 3 där rummet frågas var 1–12 ms.

## Planterade fel

Jag planterade arton fel i motorn, ett i taget (ett tick för sent för var och en av händelserna,
en term bort ur var och en av sökningarna), och mina tester fångade sexton. Det är min egen
räkning och ingen annan har upprepat den. Granskaren planterade tjugofyra egna: mina tre
jämförande tester fångade nitton, och tre av de fem som gick igenom var verkliga fel (ett skott
som når en enhet för kort, ett skott som snuddar mellan första och andra steget, en figur som
snuddar ringens kant ett enda steg). Koden hade inte de felen, men mina tester hade inte sett
dem. Granskarens tester ligger nu i `modules/arena/rules/src/review.rs` och fångar alla tre.

De två av mina arton som inte fångades ändrade inget utfall, och båda ledde till något:

- Ringens skarv ett tick för sent: ticket vid skarven körs ändå, och det ser själv efter. Lämnat.
- "Steget längs x blir fritt" medan figuren glider längs y: det kan aldrig inträffa före att hela
  steget blir fritt, för platsen steget leder till är den som hela steget ledde till ett steg
  tidigare, och den var inte fri. Termen togs bort, och testet med slumpade väggar håller att
  regeln aldrig går från att glida åt ena hållet till att glida åt det andra.

## Val jag gjorde

- **Regelmodul i wasm från början**, inte regler inbyggda i servern. Det kostade en värd
  (`vy-room`, drygt 800 rader) men servern förblev allmän, och samma kontrakt gäller nästa spel.
  Det betyder också att `vy-serve` nu länkar `wasmtime` med dess kompilator: en statisk
  filserver har fått en motor i sig. Motiveringen står i granskningssidan 0047. En sajt utan
  rum bygger ingen motor (`a_site_without_rooms_builds_none`).
- **Regelmodulen är en fil bredvid paketet**, inte en resurs i det. Ett manifestfält som pekar ut
  den avvisas av v0.4.0 (SPEC-4.3.3), och en resurs utan fält skulle bara vara en överenskommelse.
  Operatören lägger filen där; att binda den till signaturen är ägarens beslut.
- **Ingen tråd och ingen timer i servern.** Reglerna räknar ikapp när någon frågar. Det gör rummen
  lätta att prova (klockan är ett argument) och ett rum som ingen frågar om gratis.
- **Heltal.** 64 000 enheter på en meter och ett helt antal enheter per millisekund, så att var
  något är efter `k` steg är exakt och sökningarna har ett enda svar.
- **Figurer går igenom varandra.** Ingen krock mellan figurer i det här steget.
- **Skott hinner inte ändra sig.** Ett skott har sitt steg från början; väggarna står still, så
  var det tar slut är känt när det avfyras.
- **Bottarna är med flit inte bra.** De siktar inom 0,6 meter och en tiondel av avståndet och
  bestämmer sig ett par gånger i sekunden. En runda mellan åtta bottar tar ändå bara 15–30
  sekunder; hur fort spelet ska gå får ägaren säga när han har spelat.

## Inte gjort, inte prövat

- **Ingen människa har spelat.** Hur det känns över ett riktigt nät vet ingen. Sidans tester kör
  den mot reglerna genom ett låtsasnät med upp till 140 ms fram och åter och tappade frågor.
- **Den publika servern har inga spelare.** Jobbet `server` i CI bygger bilden och provar ett
  rum; på Railway får sidan inte nå servern (ovan), och säger det nu själv.
- **Tidsgränser i HTTP-lagret** finns inte (hotanalysen, punkt 3): en anslutning som tiger kostar
  en tråd. Ett eget HTTP-lager hör till arbetet med kanalen i ABI 1.2.
- **Exakt en gång.** Det som sägs en gång (ett klick, B, N) sägs igen när en fråga inte får svar.
  Gick svaret förlorat och inte frågan får rummet det två gånger. Att numrera sådant så att
  rummet känner igen en upprepning är inte gjort.
- **Rum med kod.** Servern tar en rumskod; sidan har inget fält att skriva den i och ber alltid om
  "vilket rum som helst".
- **Namn.** Sidan drar ett djur och ett tal åt spelaren.
- **Mac.** 3D-lagret visas inte på Mac än, så inte Arena heller.
- **En gräns per avsändare** för rummen finns inte (hotanalysen, punkt 3).
- **ABI 1.2** (kanal och muslåsning) och Arena i förstaperson är nästa steg.

## Efter pushen till main

Grenen lades på `main` den 5 december 2026 (`a0dcec4`), efter granskning 0047 och dess
uppföljning. Railway byggde och lade ut den. Det jag såg på den publika servern efteråt:

- `/arena` svarar med sidans reservtext i en webbläsare, och sidan står i sajtens lista.
- Arenas manifest har `https://vy-production-d83b.up.railway.app` som enda `net`-origin. Railway
  ger alltså bygget sitt värdnamn (`RAILWAY_PUBLIC_DOMAIN`), vilket ingen hade kunnat pröva förut.
- `/_vy/room/arena` svarar `404`, "the page has no rooms": bygget lämnade rummen utanför,
  eftersom adressen ligger under `up.railway.app` (`Dockerfile`).

Provbygget för Windows från `main` gick igenom hos GitHub: `Spela Arena.cmd` startade servern
första gången och inte den andra, och båda fönstren kom in i rum.

