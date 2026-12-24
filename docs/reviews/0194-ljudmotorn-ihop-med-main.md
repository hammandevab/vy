# Granskning 0194 – ljudmotorn (ABI 1.10) ihop med main

Granskat: den stagade sammanslagningen på `ljud-motor` mot `github/main`, 24 december 2026. Jag skrev inte koden. Det som
står i 0191–0193 upprepas inte.

**Vad ändrades.** Ägarens ljudmotor (`snd_open`, `snd_scene`, ny blandare, WASAPI, AudioToolbox) möter det main har fått
sedan dess: krav på sidor utan loggade fel i konformansen och lagring i webbvisningen.

**Spec-id som berörs.** Bilaga M, SPEC-11.3.6 och SPEC-11.3.15. Det frysta är orört: `docs/SPEC-fryst.txt` och
`docs/ABI-1.0.md` till `docs/ABI-1.9.md` har ingen skillnad mot main.

**Risk.** Två grindar är röda efter sammanslagningen. I själva ljudet hittade jag ingen väg till panik, överspill, läsning
utanför gränser eller ljud över taket.

**Fynd.**

1. **Stoppar: `vy-cli` är större än specen tillåter.** Med `SPEC.md` och `CLAUDE.md` är den 400 531 tokens, taket i
   SPEC-12.3.1 är 400 000. På main är den 388 626. Räknat med testets egen regel över git-spårade filer, testet är inte kört.
   *Bevis:* `cargo test -p vy-cli --lib spec_12_3_1_codebase_tokens`. *Rättning:* flytta mätningen och WAV-skrivningen
   (`crates/vy-cli/src/sound.rs:229` och framåt) till en annan låda. Marginalen är liten också i `vy-shell` (1 454) och
   `vy-render` (1 949), så varje ny rad i specen märks.
2. **Stoppar: formatgrinden.** `crates/vy-cli/src/conformance.rs:1423`, raden som slog ihop mains felkrav med ljudets facit,
   är inte formaterad. *Bevis:* `cargo fmt --all --check`. Logiken på raden är rätt: loggade fel, bild och ljud
   prövas alla, och `--update` skriver inget facit för en sida som loggar fel. `tools/webb-prov/src/lib.rs` har två
   likadana ställen, men den ligger utanför grinden.
3. **Bör rättas: licensen följer inte med överallt.** `LICENSE-SADIE-II` ligger i releasens zip per system, men inte i
   `Vy.app` (`tools/macos_app.sh:59`) och inte bland webbvisningens filer (`tools/webb_site.sh:23`). Båda innehåller
   filtren, och Apache 2.0 §4 kräver att den som får verket får licensen. *Bevis:* `grep -n LICENSE` i de två skripten ger
   inget. *Rättning:* lägg den i `Contents/Resources` och som en fil under `/webb/`.
4. **Bör rättas: en sida kan tränga ut sin egen adress.** Märket "ljud för högtalare · Ctrl+Skift+M" visas av sig självt i
   2,5 s, en gång per start, när en sida lämnar en lista med platser (`chrome.rs:1396` och `1525`). Det har ingen kort form,
   som märkena för förseglad ruta och kopierat brev har. I ett fönster på 480 pixlar tar det och ljudmärket 343 av fältets
   358, och för adressen blir inget kvar; med låst mus gäller det också vid 640. Räknat med typsnittets mått, inte kört.
   *Bevis:* rita `View` med `width: 480`, `sound: Some(false)` och `listening: Some(Speakers)`, och leta efter värdens namn.
   *Rättning:* låt det ersätta ljudmärket medan det visas.
5. **Bör avgöras före frysningen: bilaga M säger inte det koden gör.** SPEC-M.3.7 säger att de starkaste hörs bland röster med
   lika `priority`. Koden låter en röst som redan hörs vinna över en som är upp till 1,25 gånger starkare (`stage.rs:955`),
   och räknar en röst utan plats utan sin vägg (`stage.rs:407`). Inledningen säger också att ljuden i bilaga F "låter som
   förut", vilket SPEC-11.3.6 ändrar. *Bevis:* 65 röster där den sista är 10 % starkare än den svagaste som hörs.
6. **Kan vänta: paketets ljudfiler kopieras medan blandaren är låst** (`shell.rs:2247`, `vy-audio/src/lib.rs:489`). Mätt i en
   kopia: 20–45 ms för fyra filer om 30 MB. Windows har 20 ms i förråd, så en flik som laddas i bakgrunden kan ge ett hack i den
   som hörs. Kopian, upp till 128 MB per flik, görs också för sidor under ABI 1.10, som inte kan öppna den.
   *Rättning:* gör kopian före låset, och bara när `abi_minor` är minst 10.
7. **Kan vänta: Ctrl+M med Skift nere tystar inte längre** (`shell.rs:5791`), utan byter lyssningssätt och sparar det. Under
   muslåset är Ctrl+M enda vägen till tystnad, och där håller en spelare ofta Skift för att springa.

**Gamla sidor (ABI 1.3–1.9).** `snd_sample`, `snd_play` och `snd_drop` svarar som förut, i samma ordning. Läst. Det som
skiljer är det SPEC-11.3.6 säger, fynd 7, och att Ctrl+Skift med komma eller punkt är klientens medan ljudmärket syns.

**Webbvisningen.** Ljudet krockar inte med lagringen, läst: `keeps` går i ett eget meddelande, `HOST_GOING` är en ledig bit,
och `pagehide` stoppar både Worker och ljud innan `pageshow` laddar om. Webbtesterna är inte körda.

**Bevis.**

- Hörlursfiltren är härledda som `tools/ljud/ora.py` säger: jag hämtade SADIE II:s mätning av D1 och körde skriptet, och
  tabellen blev densamma byte för byte. Yorks sida anger Apache 2.0.
- 3 000 slumpade rundor med överspillskontroll, i en kopia utanför arbetsträdet: kedjor och ringar av `after`, skräpfiler i
  QOA, ytterlighetsvärden, två flikar och hopp på ett år. Högsta prov 16 384, ingen panik.
- 256 röster som väntar på varandra kostar 0,05–0,13 ms per lista. Den största filen prövas på under 0,4 ms och betalas med
  1,6 ms bränsle.
- `spec_trace.py`: 455 av 455. COM-tabellernas index i `wasapi.rs`, också det nya för hörlurar, stämmer med det jag vet om
  gränssnitten. Livslängderna i `wasapi.rs` och `mac.rs` är lästa utan fynd; `kernel.rs` har ingen `unsafe`.
- **Inte kört:** hela sviten, konformansen, webbläsartesterna, Windows, macOS och en riktig ljudenhet.

**Nya beroenden.** Inga paket. `vy-pad` är kod som flyttats ut ur `vy-shell`.

**Hotbild.** Som i `hotanalys-ljud-i-rymden.md`. Fynd 4 är det enda som rör vad en sida kan göra mot användaren.

**Rekommendation.** Merge efter 1 och 2. Ta 3 och 4 före nästa release eller publicering av webbvisningen, och 5 före frysningen.

**Efter granskningen** (skrivet av den som rättade).

- 1: mätningen och WAV-skrivningen ligger i `crates/vy-audio/src/measure.rs`. `spec_12_3_1_codebase_tokens` är grön.
- 2: formaterad.
- 3: licensen ligger i `Vy.app/Contents/Resources` och serveras som `LICENSE-SADIE-II.txt` bredvid webbvisningens kärna.
- 4: ordet om lyssningssätt har en kort form, och står i stället för ljudmärket där båda inte får plats med adressen
  (`review_0194_the_word_on_listening_leaves_room_for_the_address`, vid 480 och 640 pixlar).
- 6: kopian görs före låset, och bara för sidor med ABI 1.10.
- 7: under muslåset tystar Ctrl+M också med Skift nere (`shell_lock_tests.rs`).
- 5 är kvar till frysningen: antingen ändras SPEC-M.3.7 eller koden.
