# Granskning 0151 – ny ljudblandare, WASAPI och AudioToolbox

Granskat i två omgångar: det ocommittade arbetsträdet på `storre-paket` mot HEAD, och sedan rättningarna.
Jag skrev inte koden.

**Vad ändrades.** Blandaren läser ljud genom ett filter, vrider ned i stället för att klippa och tonar ut
det som bryts. Windows går till WASAPI, macOS får ljud, spelningar som hör ihop skickas i ett meddelande
(`ToShell::Plays`), och `vy-cli sound` skriver och mäter hur ett konformansfall låter.

**Spec-id som berörs.** SPEC-11.3.6 (klientens eget mått). Bilaga F är orörd, och svaren till sidan är desamma.

**Risk.** Ett fel i utgången gör klienten tyst eller låter märket stå kvar. Ingen väg till panik, överspill,
läsning utanför gränser eller högre ljud än taket hittades.

**Återstår.**

1. **Tre röda tester i `vy-dev`, av ändringen i `docs/SPEL.md:109`.** Handboken får inte nämna en ABI som är under
   arbete, och där står "ABI 1.9"; `application/octet-stream` läses som en fil som inte finns. Jag missade det i
   första omgången. Ta bort meningen tills 1.9 är fryst och gör om `docs/BYGGHANDBOK.md`.
2. **Litet, bara läst: `wasapi.rs:319` kan öppna om utan väntan.** Väntetid räknas nu in i `since_look`. En enhet
   som startar, står still i 0,2 s och sedan ger ett fel räknas därför som utbytt och öppnas om genast, utan de
   fem sekunderna i SPEC-11.3.6.
3. **Två luckor i testerna.** `STALLED_MS = 0` och en borttagen `began` i `sound.rs` fäller inget test.

**Fanns i första omgången och är rättat.**

| Fynd | Så prövades rättningen |
| --- | --- |
| Testsidan i `sound.rs` nekades av ABI-kontrollen | testet är grönt |
| Inget test vaktade `Plays` mellan flik och fönster | meddelandet slängt: 10 tester faller; grupperingen av: 1 faller |
| Tre blandartester föll inte när koden bröts | alla tre mutationer faller, låset 10 gånger av 10 (förut 3 av 20) |
| En utgång som stannar höll kvar ljudet för evigt | falskt ALSA som hänger: ljudet tar slut. Wine med stoppad ljudserver: släpps och öppnas igen |
| Nedvridningen följde med till nästa flik | 100 % av styrkan efter 20 ms (förut 14 %) |
| `vy-cli sound` hörde fel efter `reinit` | utan `mixer.forget` faller testet |
| Specen lovade uttoning också i webbvisningen; utkastet till 1.10 teg om halvminuten och `snd_drop` | läst: texten stämmer nu |

**Bevis.**

- `vy-audio`: 23 av 23 på Linux, och 23 av 23 som Windows-program i Wine. `vy-ipc`: 7 av 7. Ljudtesterna i `vy-cli`:
  30 av 30. Clippy på `vy-audio` rent för Windows och macOS, format rent, `spec_trace.py` 439 av 439.
- Omkring 32 000 slumpade rundor efter rättningarna, med överspillskontroll: högsta prov 16 384, tyst efter 664 frames.
- COM-tabellernas index, signaturer och id stämmer med mingw:s headers och Microsofts `windows` 0.62.2.
- LUFS stämmer med ffmpeg på 0,1; toppen skilde som mest 0,2 dB.
- **Inte kört:** riktig Windows, macOS (bara typkontroll), Vy:s eget byte av förvald enhet, webbvisningens tester,
  hela sviten.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Fönstret prövar varje spelning i `Plays` för sig, och högst 64 ryms i ett meddelande.

**Rekommendation.** Merge när punkt 1 är rättad och någon har lyssnat på en riktig Windows och en Mac.

**Efter granskningen** (skrivet av den som skrev koden, inte prövat av granskaren). Punkt 1: `docs/SPEL.md` är tillbaka som
den var, handboken är omgjord och `cargo test -p vy-dev` är grönt. Punkt 2: väntetiden har en egen räknare. Punkt 3: båda
testerna faller nu när koden bryts på det sättet. Webbvisningens tester är körda: ljudet hörs i Chromium.
