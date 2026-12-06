# Vy ABI 1.2 – tillägg till 1.1

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.2`; testet \
`spec_e_1_2_abi_1_2_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` och `docs/ABI-1.1.md` gäller oförändrat; det här \
är det 1.2 lägger till, och varje signatur, nummer och värde här ändras aldrig inom 1.x \
(SPEC-E.1.2). Normativ text står i `SPEC.md` bilaga E; detta är registret.

- ABI-version: 1.2 (`abi_version()` returnerar 102; `vy_init` får `abi_minor` 2).

## Importer (1)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 38 | `pointer_lock(on: i32) -> i32` | `(i32) -> i32` | muslåsning (SPEC-E.2.1) |

## Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 11 | `POINTER_LOCK` | 1 låst / 0 släppt | varför den släpptes | - | - |
| 12 | `POINTER_DELTA` | dx × 100 | dy × 100 | knappar | modifierare |

## Argumentvärden

| Argument | Värde | Betydelse |
| --- | --- | --- |
| `pointer_lock.on` | 1 | be om lås (SPEC-E.2.1) |
| `pointer_lock.on` | 0 | släpp låset (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 0 | sidan släppte låset, eller bad om det och släppte det igen innan det gavs (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 1 | användaren släppte det med Escape (SPEC-E.2.4) |
| `POINTER_LOCK.b` | 2 | klienten tog tillbaka musen: fönstret tappade fokus, fliken doldes eller byttes, eller klienten frågar användaren om något (SPEC-E.2.4) |
| `POINTER_LOCK.b` | 3 | låset kan inte ges nu (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 4 | låset kan inte ges i den här klienten (SPEC-E.2.2) |

## Gränser

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| tryckets fönster | 1000 ms | ett `POINTER_DOWN`, eller ett `KEY_DOWN` som inte är en upprepning, så här nära ger lås (SPEC-E.2.1) |
| `POINTER_DELTA` per frame | 1 | summan av rörelsen, omedelbart före nästa `vy_frame` (SPEC-E.2.3) |
