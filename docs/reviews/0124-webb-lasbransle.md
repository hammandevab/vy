# Granskning 0124 – en läsning före en vägran betalas (SPEC-9.3.8)

Granskat: `93e6862` på grenen `webb-lasbransle`, två commits ovanpå `origin/main` (`b180f8a`). Jag
skrev inte koden och har inte ändrat i den. Mina egna prov körde jag i en kopia utanför
arbetskopian; de är inte incheckade.

**Dom.** Slå ihop efter fynd 1. Rättningen gör det granskning 0122 bad om: ett ljud eller ett värde
över kvoten läses inte längre, och det som läses före en vägran betalas. Varje import ger samma
felkod som förut för samma anrop. Det frysta är orört. Fynd 1 är en mening i specen som lovar mer
än klienten gör; den rättas med några ord, eller några rader kod.

**Vad ändrades.**

- `SPEC.md`: en ny mening, SPEC-9.3.8, i §9.3, i ett eget `spec:`-commit med ett ignorerat test.
- `vy-runtime`:
  - `slice` räknar varje byte den läser. Ett anrop betalar minst 1 bränsle (1 ns) per läst byte,
    nekat eller inte (`FUEL_PER_READ_BYTE`). Ett anrop som redan betalar mer betalar inget extra.
  - En ny `span` prövar tak och område utan att läsa. Med den prövas ljudets kvot, lagringens kvot
    för värdet, en modell som inte lever, ett urklipp som saknas och en modell kortare än sitt
    huvud innan byten läses.
  - 5 nya tester. 5 tester ändrade: de väntar sig nu att ett nekat anrop betalar det det läste.
- `docs/reviews/hotanalys-webbvisning.md`: fynd 1 och tabellen. Provet: konstanten och ett test i
  Node.

**Spec-id som berörs.** Ny: SPEC-9.3.8. Ingen mening ändras eller tas bort.

**Risk.** Liten. Vore rättningen fel kunde en sida få en annan felkod än förut, vilket vore ett brott
mot det frysta ABI:t, eller betala bränsle där den inte gjorde förut. Felkoderna har jag jämfört,
se fråga 3. Bränslet ändras för nekade anrop som läste, och för `state_get` och `state_delete`
(fynd 2).

**Bevis.**

- `cargo fmt --all --check`: rent.
- `cargo clippy -p vy-runtime --all-targets -- -D warnings`: rent.
- `cargo test -p vy-runtime`: 168 gröna, 1 ignorerat (`review_0116`, fynd 3, från förut). Testet för
  prislistan läser de byggda sidorna i `target/wasm`; dem tog jag från ett bygge av samma moduler
  som `origin/main`.
- `cargo test -p vy-cli` för det frysta och ABI-listningarna: 16 av 16 gröna, också
  `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`.
- `python3 tools/spec_trace.py`: 298 av 298.
- Konformansen, med grenen och med `main` på samma maskin och samma byggda sidor: Arena (108 fall)
  och sju av sidorna som får lagring (`settings`, `kanban`, `kalkyl`, `rita`, `skriv`, `block`,
  `studio`: 40 fall; Hopp-sidorna körde jag inte). Alla 148 är gröna, och utskriften med
  `--stats` är byte för byte lika för `main` och grenen: bränslet per frame, rasteriseringen och
  minnet. Dyraste framen är `arena-1280x800@1-stadentornettrangsel`, frame 132, 7 951 334 av
  8 000 000, på båda. Fyra Arena-fall skiljer 0,016–0,042 % mot guldbilden, lika mycket på båda,
  som i 0122. De övriga 140 fallen körde jag inte.
- Det körde jag inte: hela `cargo test --workspace`, modulgrinden, prestandagrinden och provets nya
  test i Node. Det sista kräver ett bygge av provet och går inte i CI; det prövar samma sak som
  `review_0122_finding_1_past_a_quota_nothing_is_read` i klienten, genom samma regler.

**Nya beroenden.** Inga.

**Hotbild.** Bättre. Webbvisningen kopierar inte längre 4 MiB för ett ljud som nekas, och en frame
full av nekade `state_put` når den hårda gränsen efter sekunder i stället för minuter (fynd 3).
Hotanalysen beskriver rättningen och säger att den ska vara inne före W2.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Det frysta | **Orört.** Diffen mot `origin/main` är tom för `docs/SPEC-fryst.txt` och `docs/ABI-*.md`. I `SPEC.md` är den en enda ny rad, mellan SPEC-9.3.7 och SPEC-9.4.1. §9 är inte fryst. Meningen strider inte mot något fryst: SPEC-5.3.3 säger redan att värdens kopiering debiteras budgeten, och nu gäller det också före en vägran. SPEC-F.2.2 håller: byten prövas mot minnet före kvoten, och ett ljud över kvoten kopieras inte. SPEC-9.3.5 håller: ett nekat ljud läses inte och kostar 0 i värdens bränsle. |
| 2. `spec:`-commit och test | **Ja.** `1e4dc84` har bara meningen och testet `spec_9_3_8_every_byte_read_is_paid_refused_or_not`, ignorerat. Nästa commit tar bort `#[ignore]`. |
| 3. Samma felkoder | **Ja.** Sex importer har ny ordning inuti: `m3_model`, `dl_mesh`, `dl_glass`, `snd_sample`, `state_put` och `clipboard_write`. I alla sex prövas samma saker i samma ordning som förut; bara läsningen har flyttat efter prövningarna. `span` ger samma fel som `slice` för samma pekare och längd. Jag körde reglerna från `origin/main` och från grenen på 854 anrop till de sex, med ett minne som kopierar som webbvisningens. Felkoden skilde sig i inget av dem. Bara hur mycket som lästes och bränslet skilde. Övriga importer har bara fått ett argument till `slice`. |
| 4. Rättningen hel | **Ja, med fynd 1.** 29 importer läser sidans minne, alla genom `slice`. Varje sådan import går genom `with_memory`, som drar bränslet efter anropet, i klienten och i provet. Försöket från 0122, i kopian: 1 000 `state_put` som nekas med `E_QUOTA` i en frame (1 byte nyckel, 1 MiB värde, genom wasmtime, felsökningsbygge) tog 0 bränsle för värdens arbete och 47–53 ms på `main`, och 1 000 bränsle och 1 ms på grenen. Ett ljud på 4 MiB över kvoten kopierade 4 194 304 byte på `main` och 0 på grenen. Ett värde på 1 MiB över kvoten med 256 byte nyckel: 1 048 832 byte mot 256, som betalas. Tre importer läser fortfarande före en vägran som inte behöver byten: `id_sign`, `msg_open` och `msg_hold` före takten (`E_RATE`), `id_sign` också före trycket (`E_GESTURE`). De betalar nu per byte, och det stämmer med meningen, för en takt och ett tryck är varken en längd eller ett id. |
| 5. Bränslet för sidor som inte nekas | **Oförändrat, utom fynd 2.** Prislistans test är grönt, också det nya med en betald vägran. I de 148 konformansfall jag körde gav `main` och grenen exakt samma bränsle i varje frame. Mitt försök gav samma bränsle för varje anrop som lyckades bland de 854. |
| 6. Grindar | Se **Bevis**. |

## Fynd

**1 (måste före merge, liten). SPEC-9.3.8 lovar mer än klienten gör.**

- Meningens andra halva säger: "Det ett anrop kan nekas för av längderna och id:n ensamma – ett tak
  (SPEC-9.3.2), en kvot, en modell som inte lever, ett urklipp värden inte har – prövas innan något
  läses."
- I två importer läser klienten först, och grenens egna tester väntar sig det:
  - `state_put` läser nyckeln, upp till 256 byte, och nekar sedan för värdets tak eller område.
    `spec_9_3_1_byte_caps_per_call`, fall 12, väntar sig 1 läst och betald byte.
  - `fetch_begin` läser URL:en, upp till 2 KB, och nekar sedan för kroppens tak. Samma test, fall
    10, väntar sig 10 byte.
  - Felkoden är `E_ARG` vilken av delarna som än är fel. Utfallet avgörs alltså av längderna
    ensamma.
- Hotanalysen säger att "lagringens kvot" prövas innan något läses. Där läses nyckeln först, och det
  måste den: kvoten beror på värdet som nyckeln redan har.
  `review_0122_finding_1_past_a_quota_nothing_is_read` väntar sig just det ("the key alone").
- Ingen fara: byten betalas, och det är högst 2 KB. Men specen är källkoden, och meningen stämmer
  inte från första dagen. Inget test prövar att ett anrop som nekas för ett tak inte läser något
  alls.
- Rättning, ett av två. (a) Skriv om meningen i ett `spec:`-commit, till exempel "… prövas innan de
  byte det gäller läses", och samma i hotanalysen. (b) Pröva båda områdena med `span` innan något
  läses i `state_put` och `fetch_begin`. Felkoderna blir desamma med båda. Jag föreslår (a): den
  säger det klienten gör och det testerna redan prövar.

**2 (liten). `state_get` och `state_delete` kostar lite mer, också när de inte nekas.**

- De läste nyckeln utan att betala för den. Nu betalar de minst 1 bränsle per nyckelbyte, högst 256
  per anrop (0,26 µs). Jag mätte det: `state_delete` alltid, och `state_get` när den skriver få
  byte, till exempel när det inte finns något värde än (`E_RESOURCE`, som specen kallar ett vanligt
  utfall) eller när `max` är 0.
- Det är rätt enligt SPEC-9.3.8, och commit-meddelandet säger det. Men "bara nekade anrop kostar
  mer" är inte hela sanningen. I de 40 konformansfall med lagring som jag körde syns det inte:
  varje frame kostar exakt lika mycket på `main` och grenen. Inget att göra.

**3 (liten, före W2). Det som är kvar av försöket är vad ett nekat anrop kostar i sig.** På grenen
kostar ett nekat `state_put` 15 bränsle och tar omkring 1 µs i felsökningsbygget. Den hårda
gränsen på 64 miljoner nås då efter omkring 4 sekunder, inte efter minuter som förut. Det gäller
varje nekat anrop, inte läsningen, och ligger utanför den här grenen. Det är värt att mäta i ett
release-bygge och i webbvisningen innan W2.

**Rekommendation.** Slå ihop efter fynd 1, som är några ord i specen och hotanalysen (eller några
rader kod). Fynd 2 och 3 kräver inget före merge.

## Efter rättningen

Granskat: `e721f80`, två commits till ovanpå sidan: `cf640c3` (`spec:`, meningen och ett test) och
`e721f80` (hotanalysen). `host.rs` är orörd sedan granskningen.

- **Fynd 1 är rättat.** SPEC-9.3.8 säger nu att det som kan nekas för längderna och id:n ensamma
  prövas "innan de byte det gäller läses", och att det ett anrop måste läsa för att kunna pröva får
  läsas först och betalas. Det nya testet `spec_9_3_8_a_cap_is_tried_before_the_bytes_it_concerns`
  prövar ett tak: ett värde en byte över sitt tak läses inte, bara nyckeln, som betalas.
- **Meningen stämmer med klienten.** Jag gick igenom de 29 importer som läser sidans minne. I alla
  prövas tak, kvot, en modell som inte lever och ett urklipp som saknas innan de byte de gäller
  läses. Läser en import före en annan prövning är det byte som prövningen inte gäller, eller byte
  som en prövning tidigare i ordningen behöver: texten i `dl_text`, `sem_node` och `link_register`
  för UTF-8, och en modells innehåll före kvoten, som den frysta SPEC-D.5.1 bestämmer. Allt det
  betalas.
- **Inget fryst berörs.** Diffen mot `origin/main` är fortfarande en enda ny rad i §9.3 och tom för
  `docs/SPEC-fryst.txt` och `docs/ABI-*.md`. Meningen strider inte mot SPEC-5.3.3, SPEC-F.2.2 eller
  SPEC-D.5.1, vars "utan kopia" för en för kort modell grenen nu håller också i webbvisningen.
- **Små saker, inget före merge:**
  - Hotanalysen säger att adressen i `fetch_begin` är något anropet "måste läsa för att pröva"
    kroppens tak. Det måste den inte. Adressen läses först för att dess egna prövningar kommer först,
    och det tillåter meningen.
  - `text_caret` och `fetch_begin` läser också före en prövning som inte behöver byten.
    `text_caret` läser texten före ett negativt `byte_offset`, som varken är en längd eller ett id.
    `fetch_begin` läser kroppen, upp till 1 MB, före sina två gränser för nätet (`E_RATE`). De
    kommer efter prövningarna av adressen och avgörs alltså inte av längderna ensamma, men de
    behöver inte kroppen. Båda betalas, kroppen med 32 bränsle per byte sedan förut. När
    webbvisningen får `net` kan det vara värt att läsa kroppen efter gränserna.
- **Grindar:** `cargo fmt --all --check` rent. `cargo clippy -p vy-runtime --all-targets --
  -D warnings` rent. `cargo test -p vy-runtime`: 169 gröna, med det nya testet, och 1 ignorerat som
  förut. `spec_trace.py`: 298 av 298. Testerna för det frysta och ABI-listningarna i `vy-cli`: 16 av 16. Konformansen körde jag
  inte igen; koden är densamma som i de 148 fallen ovan.

**Dom efter rättningen.** Slå ihop. Fynd 2 och 3 och de små sakerna ovan kräver inget före merge.
