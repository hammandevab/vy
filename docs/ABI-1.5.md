# Vy ABI 1.5 – tillägg till 1.4

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.5`; testet \
`spec_h_1_1_abi_1_5_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.4.md` gäller oförändrat; det \
här är det 1.5 lägger till. ABI 1.5 är under arbete: listningen följer `vy-abi` tills \
bilagan fryses (SPEC-H.1.2), och ingen klient släpps med den före det. Normativ text \
står i `SPEC.md` bilaga H; detta är registret.

- ABI-version: 1.5 (`abi_version()` returnerar 105; `vy_init` får `abi_minor` 5).

## Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 43 | `dl_look(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret i linjärt ljus (SPEC-H.2.2) |
| 44 | `dl_light(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, punktljus (SPEC-H.2.3) |
| 45 | `dl_glass(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, glas (SPEC-H.2.4) |

## Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x0C | `LOOK` | exposure, bloom, bloom_from, haze: f32 | 17 |
| 0x0D | `LIGHT` | at[3], color[3], reach: f32 | 29 |
| 0x0E | `GLASS` | model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32; flags: u8 | 76 |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `LIGHT` i en lista | högst 16 | SPEC-H.2.1 |
| `MESH` och `GLASS` i en lista | högst 4096 tillsammans | SPEC-H.2.1 |
| vad `dl_look`, `dl_light` och `dl_glass` läser | 16, 28 och 76 byte | SPEC-H.2.2–H.2.4 |
| `dl_glass` läser | m[12]: f32; image: i32; tint[3], gloss, opacity: f32; flags: i32 | SPEC-H.2.4 |
| `exposure` | 2^-20–64 | SPEC-H.2.2 |
| `bloom`, `bloom_from`, `haze` | 0–1, 0–64, 0–4 | SPEC-H.2.2 |
| ljusets `color` och glasets `tint`, per kanal | 0–64 | SPEC-H.2.3, SPEC-H.2.4 |
| `GLASS`:s `flags` | bit 0 olyst (1), bit 1 adderande (2), bit 2 tar emot skugga (4) | SPEC-H.2.5 |
| glödens storlekar och vikter | 5, (1, 4, 6, 4, 1) / 16 | SPEC-H.3.4 |
