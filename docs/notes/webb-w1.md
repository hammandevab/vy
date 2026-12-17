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
- En misslyckad `memory.grow` med konstant storlek kostar i båda bara sina instruktioner; W0.md:s
  förbehåll om den syns inte.
- `state_put` som vägras med `E_QUOTA` kopierar 1 MiB för 13 bränsle, också i klienten (se
  hotanalysen). Inte rättat: rättningen ändrar bränslet.

## Nästa del

W1 punkt 3: omskrivningen prövar bränslet efter kopiering, fyllning och `memory.grow` (fynd 4) och
skickar `f32` som bitar (fynd 3); provets kärna laddar genom `Runtime::load_with` med en motor för
JavaScript, så att fynd 2 blir grönt och provets egen anropsordning i `lib.rs` försvinner. För det
behöver `vy-runtime` gå att bygga utan wasmtime (wasmtime som en valfri del, utan nytt beroende).
