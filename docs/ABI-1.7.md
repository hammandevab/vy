# Vy ABI 1.7 – tillägg till 1.6

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.7`; testet \
`spec_j_1_1_abi_1_7_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.6.md` gäller oförändrat; det \
här är det 1.7 lägger till. ABI 1.7 är fryst sedan v0.9.0 (SPEC-J.1.2). Normativ \
text står i `SPEC.md` bilaga J; detta är registret.

- ABI-version: 1.7 (`abi_version()` returnerar 107; `vy_init` får `abi_minor` 7).

## Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 49 | `msg_device(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, enheten, capability `messaging` (SPEC-J.2.2) |
| 50 | `msg_seal(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, försegla, capability `messaging` (SPEC-J.2.3) |
| 51 | `msg_open(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, öppna, capability `messaging` (SPEC-J.2.4) |

## Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 22 | `MSG_DONE` | begärans id | 0, eller en felkod | ptr | len |

## Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 8 | `messaging` |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `msg_device`: åtgärden | 1 byte: 1 publicera, 2 bevisa | SPEC-J.2.2 |
| `msg_device`: frågan efter åtgärden | 1–1024 byte | SPEC-J.2.2 |
| `msg_seal`: mottagaren | 1 och ett nyckelpaket med längden i 2 byte, eller 2 och en session (16 byte) | SPEC-J.2.3 |
| `msg_seal` och `msg_open`: nyttolastens art | 1 byte: 0 text, 1 sidans data | SPEC-J.2.3 |
| `msg_seal`: texten, och allt `msg_seal` läser | högst 32768 byte, högst 40960 byte | SPEC-J.2.3 |
| `msg_open`: kuvertet | 1–34322 byte | SPEC-J.2.4 |
| lägen i svaret från `msg_open` | 0 skrivit till, 1 förfrågan, 2 ny nyckel eller enhet | SPEC-J.2.4 |
| begäranden som väntar på svar | högst 16 | SPEC-J.2.6 |
| begäranden per minut | 600 | SPEC-J.2.6 |
| tryckets fönster när klienten behöver fråga | 1000 ms | SPEC-J.2.2, SPEC-J.2.3 |
