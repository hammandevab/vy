# Vy ABI 1.9 – tillägg till 1.8

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.9`; testet \
`spec_l_1_2_bilaga_l_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.8.md` gäller \
oförändrat; det här är det 1.9 lägger till. ABI 1.9 är under arbete (SPEC bilaga L). \
Normativ text står i `SPEC.md` bilaga L; detta är registret.

- ABI-version: 1.9 (`abi_version()` returnerar 109; `vy_init` får `abi_minor` 9).
- Ingen ny capability och ingen ny event-typ: hud och leder i 3D-lagret (SPEC bilaga L).

## Importer (2)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 62 | `m3_skin(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell med hud (SPEC-L.2.1) |
| 63 | `dl_bend(model: i32, ptr: i32, joints: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell böjd av sina leder (SPEC-L.2.2) |

## Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x15 | `BEND` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8; joints: u16; joint[joints][12]: f32 | 74 + 48 · joints |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `m3_skin`: ett hörn | 44 byte: x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8; a0, a1, a2, a3: u8; b0, b1, b2, b3: u8 | SPEC-L.2.1 |
| `m3_skin`: `len` | 12–8883596 byte | SPEC-L.2.1 |
| leder i en modell och en `BEND` | 1–256; ett hörns fyra vikter summerar till 255 | SPEC-L.2.1, SPEC-L.2.2 |
| `dl_bend`: det den läser | 72 byte och 48 per led: m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32; joints × J[12]: f32 | SPEC-L.2.2 |
| `BEND` i en lista | högst 1024 med sammanlagt högst 65536 leder; var och en räknas som en `MESH` | SPEC-L.2.3 |
