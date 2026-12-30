# Vy ABI 1.8 – tillägg till 1.7

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.8`; testet \
`spec_k_1_2_bilaga_k_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.7.md` gäller \
oförändrat; det här är det 1.8 lägger till. ABI 1.8 är fryst sedan v0.9.0 (SPEC-K.1.2). \
Normativ text står i `SPEC.md` bilaga K; detta är registret.

- ABI-version: 1.8 (`abi_version()` returnerar 108; `vy_init` får `abi_minor` 8).
- Ingen ny capability: importerna gäller en förseglad sida, en med `messaging` {sealed: true} (SPEC-K.2.1, SPEC-8.2.7).

## Importer (10)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 52 | `msg_hold(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, ett brev som handtag (SPEC-K.2.3) |
| 53 | `msg_measure(letter: i32, w: f32, look: i32) -> i32` | `(i32, f32, i32) -> i32` | förseglad text, höjden i en fast stil (SPEC-K.2.4) |
| 54 | `dl_letter(letter: i32, x: f32, y: f32, w: f32, look: i32, color: i32, flags: i32) -> i32` | `(i32, f32, f32, f32, i32, i32, i32) -> i32` | förseglad text, ett brev i listan (SPEC-K.2.5) |
| 55 | `sem_letter(node_id: i32, letter: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, brevet i klientens träd (SPEC-K.2.6) |
| 56 | `msg_talk(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, ett samtal (SPEC-K.2.7) |
| 57 | `dl_compose(talk: i32, node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32, max: i32) -> i32` | `(i32, i32, f32, f32, f32, f32, i32, i32, i32) -> i32` | förseglad text, klientens skrivruta (SPEC-K.2.8) |
| 58 | `dl_find(node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32) -> i32` | `(i32, f32, f32, f32, f32, i32, i32) -> i32` | förseglad text, klientens sökruta (SPEC-K.2.9) |
| 59 | `msg_forward(letter: i32, talk: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, vidarebefordra (SPEC-K.2.10) |
| 60 | `msg_copy(letter: i32) -> i32` | `(i32) -> i32` | förseglad text, kopiera (SPEC-K.2.11) |
| 61 | `msg_drop(handle: i32) -> i32` | `(i32) -> i32` | förseglad text, släppa ett handtag (SPEC-K.2.12) |

## Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 23 | `MSG_SIZE` | begärans id | 0, eller en felkod | höjd × 100 | bredden den mättes vid |
| 24 | `MSG_SENT` | samtalets handtag | 0, eller en felkod | ptr | len |
| 25 | `MSG_SHOW` | brevets handtag | y × 100 i brevet | 0 | 0 |

## Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x12 | `LETTER` | x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8 | 27 |
| 0x13 | `COMPOSE` | x, y, w, h: f32; talk: u32; node: u32; look: u8; color: u32; max: u32 | 34 |
| 0x14 | `FIND` | x, y, w, h: f32; node: u32; look: u8; color: u32 | 26 |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| brev, samtal och text i en instans | högst 4096 brev, 64 samtal och 16 MiB | SPEC-K.2.2 |
| `msg_hold`: kuvertet | 1–40960 byte | SPEC-K.2.3 |
| de fasta stilarna (`look` 0–3) | rollen `ui`, vikten 400, 14, 16, 20, 24 logiska pixlar | SPEC-K.2.4 |
| `msg_measure`: bredden | 192–16384 logiska pixlar, avrundad nedåt till 64 | SPEC-K.2.4 |
| par av bredd och stil per brev | högst 4 | SPEC-K.2.4 |
| `dl_letter`: flaggor | bit 0 (1): användaren får markera | SPEC-K.2.5, SPEC-K.4.3 |
| `msg_talk`: mottagaren | högst 40960 byte, som i `msg_seal` | SPEC-K.2.7 |
| `dl_compose` och `dl_find`: rutan | minst 16 logiska pixlar åt varje håll; `max` 1–32768 byte | SPEC-K.2.8, SPEC-K.2.9 |
| begäranden | högst 16 som väntar och 600 i minuten, med bilaga J:s | SPEC-K.2.14 |
