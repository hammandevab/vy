# Vy ABI 1.6 – tillägg till 1.5

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.6`; testet \
`spec_i_1_1_abi_1_6_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.5.md` gäller oförändrat; det \
här är det 1.6 lägger till. ABI 1.6 är fryst sedan v0.9.0 (SPEC-I.1.2). Normativ \
text står i `SPEC.md` bilaga I; detta är registret.

- ABI-version: 1.6 (`abi_version()` returnerar 106; `vy_init` får `abi_minor` 6).

## Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 46 | `dl_shade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, hur ljuset faller (SPEC-I.2.2) |
| 47 | `dl_grade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, bildens färg (SPEC-I.2.3) |
| 48 | `dl_relief(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, relief i en bild (SPEC-I.2.4) |

## Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x0F | `SHADE` | ao_radius, ao_strength: f32; soft, sharp: u8; shafts: f32 | 15 |
| 0x10 | `GRADE` | saturation, contrast, warmth, vignette, sharpen: f32 | 21 |
| 0x11 | `RELIEF` | image: u16; depth: f32 | 7 |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `RELIEF` i en lista | högst 64, en för varje bild | SPEC-I.2.1 |
| vad `dl_shade`, `dl_grade` och `dl_relief` läser | 20, 20 och 8 byte | SPEC-I.2.2–I.2.4 |
| `dl_shade` läser | ao_radius, ao_strength: f32; soft, sharp: i32; shafts: f32 | SPEC-I.2.2 |
| `dl_relief` läser | image: i32; depth: f32 | SPEC-I.2.4 |
| `ao_radius`, `ao_strength` | 2^-20–16, 0–1 | SPEC-I.2.2 |
| `soft`, `sharp`, `shafts` | 0–4, 1–16, 0–4 | SPEC-I.2.2 |
| `saturation`, `contrast`, `warmth`, `vignette`, `sharpen` | 0–2, 0,5–2, −1–1, 0–1, 0–1 | SPEC-I.2.3 |
| reliefens `depth` | 2^-20–1 | SPEC-I.2.4 |
| skuggan i vrår och strålarna | 16 punkter i 16 vridningar (0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5), 32 steg | SPEC-I.3.2, SPEC-I.3.7 |
