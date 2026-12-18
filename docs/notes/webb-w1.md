# Webbvisningen W1, första delen

Grenen `webb-w1` gör punkt 1, 2 och 4 i W1-listan i `docs/webb/W0.md`: hotanalysen, reglerna och
anropsordningen lösta från wasmtime, och ett test som låser bränslets prislista. Specen, ABI:t och
de frysta delarna är orörda. Inga nya beroenden.

## Gränssnitten

Båda står i `crates/vy-runtime/src/page.rs`.

- **`PageMemory`**, två funktioner: `read(ptr, len)` och `write(ptr, len, fill)`. Reglerna i
  `host.rs` och `sealed.rs` är vanliga funktioner av värdens tillstånd, sidans minne och importens
  argument, och når minnet bara genom dem; `slice` frågar först när längden är under taket. `write`
  tar en funktion som fyller destinationen, så att `random` inte gör några byte för ett anrop som
  vägras.
- **`Engine`**, det anropsordningen behöver av motorn: de sex exporterna som `Export`, värdens
  tillstånd och sidans minne. `Runtime<E: Engine = Wasmtime>`; `Runtime::load_with` prövar hash,
  ABI, minor-version och `memory_max` innan den startar en motor, och `Runtime::load` är den med
  `Wasmtime::start`.

`crates/vy-runtime/src/wasm.rs` är klientens motor och det enda bland reglerna som känner wasmtime:
länkningen av de 61 importerna, kompileringen, butikens gränser och bränslet.

## Provet

`tools/webb-prov` bygger nu `page.rs` med reglerna och länkar dem i `src/link.rs`, som `wasm.rs` gör
för wasmtime. Kärnan kopierar bara det en regel ber om (`JsMemory`), och alla 61 anrop finns, också
3D-lagrets åtta. `fuel.mjs`: 13 av 13 fall med klientens bränsle och 0 pixlar. `granskning.mjs`:
fynd 1 är grönt (0 byte kopierade för `log` över taket, `state_put` utan `storage` och `random` över
taket, mot 16 och 64 MiB förut). Fynd 2–4 står kvar märkta.

## Mätt

- Bränslet: `fuel_price_tests.rs` kör omskrivningen på de 14 referenssidorna och på en konstgjord
  modul, och varje anrop, `vy_init` också, har samma tal som wasmtimes. `text` kostar 726 258 i sin
  `vy_init`, mer än sju frames.
- En misslyckad `memory.grow` med konstant storlek över 128 sidor kostar i båda bara sina
  instruktioner. Med en storlek på högst 128 tar wasmtime betalt för sidorna ändå, och W0:s
  omskrivning gjorde det inte; det rättades i steg 3 (nedan).
- `state_put` som vägras med `E_QUOTA` kopierade 1 MiB för 13 bränsle, också i klienten (se
  hotanalysen). Rättat i `webb-lasbransle` (SPEC-9.3.8): kvoten prövas före värdet, och en läsning
  före en vägran betalas.

## Steg 3 (grenen `webb-w1-steg3`)

W1 punkt 3, i fyra commits:

- **`vy-runtime` utan wasmtime.** Funktionen `wasmtime` är på som standard. Utan den är craten
  reglerna, kontrollen och anropsordningen; `imports.rs` har de 61 importerna som en tabell för en
  motor som inte är wasmtime. Ett test kör de 14 referenssidorna med importerna länkade typade och
  genom tabellen, och bränslet och listorna är desamma. CI kör clippy utan wasmtime.
- **Provets kärna är `vy-runtime`.** `JsEngine` är en `page::Engine`; sidan laddas genom
  `Runtime::load_with` och körs i klientens anropsordning. Ersättningen för wasmtime, filerna genom
  `#[path]`, de kopierade konstanterna och provets egen anropsordning är borta, och så är
  `openPage({ fuel: false })`.
- **`f32` som bitar** (`instrument::for_web`) och **bränslet prövat där wasmtime prövar det**,
  med en konstant storlek sedd som cranelift ser den.

`granskning.mjs`: alla tester gröna, inga märkta (fynd 1–4 och 6, och att `openPage` inte har någon
väg förbi omskrivningen). `fuel.mjs` och `browser.mjs` (Chrome 153): 13 av 13 med klientens bränsle
och 0 pixlar.

Kvar av W1: att köra sidan i en Worker med en klocka som sista skydd, att läsa hela paketet
(manifest, resurser, bilder), fler referenssidor och Tab och fokus i en webbläsare, fart och storlek,
och testerna i CI. Steg 3 ligger ovanpå `webb-lasbransle` (PR #79, rättningen av en läsning före en
vägran), som ska vara inne före W2.
