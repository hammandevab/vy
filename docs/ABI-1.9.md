# Vy ABI 1.9 – tillägg till 1.8

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.9`; testet \
`spec_l_1_2_bilaga_l_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.8.md` gäller \
oförändrat; det här är det 1.9 lägger till. ABI 1.9 är fryst sedan v0.9.0 (SPEC-L.1.2). \
Normativ text står i `SPEC.md` bilaga L; detta är registret.

- ABI-version: 1.9 (`abi_version()` returnerar 109; `vy_init` får `abi_minor` 9).
- Ingen ny capability: hud och leder, gnistor och band, ritstil, skärpedjup, kantljus, luft, vatten, många av samma och material i 3D-lagret, paketets egna filer och handkontrollen (SPEC bilaga L).

## Importer (19)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 62 | `m3_skin(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell med hud (SPEC-L.2.1) |
| 63 | `dl_bend(model: i32, ptr: i32, joints: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell böjd av sina leder (SPEC-L.2.2) |
| 64 | `dl_sparks(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, gnistor vända mot ögat (SPEC-L.4.1) |
| 65 | `dl_trail(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, ett band vänt mot ögat (SPEC-L.4.2) |
| 66 | `dl_toon(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret ritat tecknat, i toner med tuschlinjer (SPEC-L.6.2) |
| 67 | `dl_focus(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret skarpt på ett avstånd och mjukt framför och bakom (SPEC-L.8.2) |
| 68 | `dl_rim(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, kantljus i motljus på en bilds ytor (SPEC-L.10.2) |
| 69 | `dl_air(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, dimman och diset tunnare med höjden (SPEC-L.12.2) |
| 70 | `dl_water(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell ritad som vatten med vågor (SPEC-L.14.2) |
| 71 | `dl_many(model: i32, ptr: i32, count: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell ritad många gånger (SPEC-L.16.2) |
| 72 | `dl_matter(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, en bilds karta för glans och sken (SPEC-L.18.2) |
| 73 | `dl_cut(image: i32, edge: f32) -> i32` | `(i32, f32) -> i32` | 3D-lagret, hål i en bilds ytor där alfan är under en kant (SPEC-L.20.2) |
| 74 | `dl_mirror(height: f32, ripple: f32) -> i32` | `(f32, f32) -> i32` | 3D-lagret, vattnet speglar det som står över det (SPEC-L.22.2) |
| 75 | `dl_far(x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32` | `(f32, f32, f32, f32, f32) -> i32` | 3D-lagret, en andra skuggkarta där den första inte når (SPEC-L.24.2) |
| 76 | `dl_sheer(image: i32, amount: f32) -> i32` | `(i32, f32) -> i32` | 3D-lagret, solen genom en bilds ytor bakifrån (SPEC-L.26.2) |
| 77 | `dl_wind(image: i32, x: f32, z: f32, phase: f32) -> i32` | `(i32, f32, f32, f32) -> i32` | 3D-lagret, vinden flyttar en bilds hörn efter deras höjd (SPEC-L.28.2) |
| 78 | `dl_clouds(image: i32, scale: f32, x: f32, z: f32, strength: f32) -> i32` | `(i32, f32, f32, f32, f32) -> i32` | 3D-lagret, en bild över solens ljus, molnens skuggor (SPEC-L.30.2) |
| 79 | `res_read(id: i32, at: i32, dst_ptr: i32, max: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | paketets egna rådatafiler (SPEC-L.32.1) |
| 80 | `dl_picture(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, tint: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list, en del av en bild filtrerad och färgad (SPEC-L.34.1) |

## Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 13 | `PAD` | knappar | vänster spak: x, y | höger spak: x, y | avtryckare: vänster, höger |

### Handkontrollens knappar (`a` i `PAD`, SPEC-L.33.1)

| Bit | Knapp |
| --- | --- |
| 0 | nedre (A, kryss) |
| 1 | högra (B, cirkel) |
| 2 | vänstra (X, fyrkant) |
| 3 | övre (Y, triangel) |
| 4 | vänster axelknapp |
| 5 | höger axelknapp |
| 6 | den vänstra mittknappen (visa, välj) |
| 7 | den högra mittknappen (meny, start) |
| 8 | vänster spak intryckt |
| 9 | höger spak intryckt |
| 10 | styrkors upp |
| 11 | styrkors ned |
| 12 | styrkors vänster |
| 13 | styrkors höger |

En spak och paret avtryckare är två 16-bitarstal i ett: det första i de lägre bitarna. Spakarna går från −32767 till 32767, avtryckarna från 0 till 32767.

## Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x15 | `BEND` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8; joints: u16; joint[joints][12]: f32 | 74 + 48 · joints |
| 0x16 | `SPARKS` | image: u16; tint[3]: f32; cells, flags: u8; count: u16; spark[count]: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16 | 19 + 24 · count |
| 0x17 | `TRAIL` | image: u16; tint[3]: f32; flags: u8; count: u16; point[count]: x, y, z, width: f32; r, g, b, a: u8 | 18 + 20 · count |
| 0x18 | `TOON` | bands: u8; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32 | 46 |
| 0x19 | `FOCUS` | distance, sharp, range, blur: f32; size: u8 | 18 |
| 0x1A | `RIM` | image: u16; strength, width: f32 | 11 |
| 0x1B | `AIR` | base, falloff: f32 | 9 |
| 0x1C | `WATER` | model: u32; m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32 | 133 |
| 0x1D | `MANY` | model: u32; image: u16; gloss: f32; flags: u8; count: u16; instance[count]: m[12], tint[3]: f32 | 14 + 60 · count |
| 0x1E | `MATTER` | image, map: u16; glow: f32 | 9 |
| 0x1F | `CUT` | image: u16; edge: f32 | 7 |
| 0x20 | `MIRROR` | height, ripple: f32 | 9 |
| 0x21 | `FAR` | x, y, z, radius, reach: f32 | 21 |
| 0x22 | `SHEER` | image: u16; amount: f32 | 7 |
| 0x23 | `WIND` | image: u16; x: f32; z: f32; phase: f32 | 15 |
| 0x24 | `CLOUDS` | image: u16; scale: f32; x: f32; z: f32; strength: f32 | 19 |
| 0x25 | `PICTURE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; tint: u32 | 31 |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `m3_skin`: ett hörn | 44 byte: x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8; a0, a1, a2, a3: u8; b0, b1, b2, b3: u8 | SPEC-L.2.1 |
| `m3_skin`: `len` | 12–8883596 byte | SPEC-L.2.1 |
| leder i en modell och en `BEND` | 1–256; ett hörns fyra vikter summerar till 255 | SPEC-L.2.1, SPEC-L.2.2 |
| `dl_bend`: det den läser | 72 byte och 48 per led: m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32; joints × J[12]: f32 | SPEC-L.2.2 |
| `BEND` i en lista | högst 1024 med sammanlagt högst 65536 leder; var och en räknas som en `MESH` | SPEC-L.2.3 |
| `dl_sparks`: det den läser | 24 byte (image: i32; tint[3]: f32; cells: i32; flags: i32; count × spark) och 24 per gnista: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16 | SPEC-L.4.1 |
| `dl_trail`: det den läser | 20 byte (image: i32; tint[3]: f32; flags: i32; count × point) och 20 per punkt: x, y, z, width: f32; r, g, b, a: u8 | SPEC-L.4.2 |
| gnistor och punkter | 1–16384 gnistor i en `SPARKS`, i ett rutnät om 1–16 rutor per sida; 2–256 punkter i en `TRAIL` | SPEC-L.4.1, SPEC-L.4.2 |
| `SPARKS` och `TRAIL` i en lista | högst 65536 gnistor; var och en räknas som en `MESH` med 2 trianglar och 4 hörn per gnista och 2 · (count − 1) trianglar och 2 · count hörn per band | SPEC-L.4.3 |
| `dl_toon`: det den läser | 48 byte: bands: i32; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32; `bands` 0–4, `soft` 0–0,25, `shadow` 0–2, `flat` 0–1, `ink` 0–4, `ink_rgb` 0–1, `edge` 0,001–1, `crease` 0–180; högst en `TOON` i en lista, efter dess `LOOK` | SPEC-L.6.1, SPEC-L.6.2 |
| `dl_focus`: det den läser | 20 byte: distance, sharp, range, blur: f32; size: i32; `distance` och `sharp` 0–1000000, `range` 0,001–1000000, `blur` 0–1, `size` 1–4; högst en `FOCUS` i en lista, efter dess `LOOK` och `TOON` | SPEC-L.8.1, SPEC-L.8.2 |
| `dl_rim`: det den läser | 12 byte: image: i32; strength, width: f32; `strength` 0–16, `width` 0,01–1; högst 64 `RIM` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.10.1, SPEC-L.10.2 |
| `dl_air`: det den läser | 8 byte: base, falloff: f32; `base` ±1048576, `falloff` 0,001–1048576; högst en `AIR` i en lista, efter dess `LOOK` | SPEC-L.12.1, SPEC-L.12.2 |
| `dl_water`: det den läser | 128 byte: m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32; `m` och `time` ±1048576, `colour` 0–4, `angle` ±1000, `length` 0,01–100000, `height` 0–1000, `speed` ±100000; högst 16 `WATER` i en lista, efter dess `LOOK` och `BEND`, var och en räknad som en `MESH` | SPEC-L.14.1, SPEC-L.14.2 |
| `dl_many`: det den läser | 12 + 60 · count byte: image: i32; gloss: f32; flags: i32; count × (m[12]: f32; tint[3]: f32); count 1–4096, högst 65536 instanser i en lista, var och en räknad med modellens trianglar och hörn; `flags` som `dl_mesh`, och 8 `utan linjer` | SPEC-L.16.1, SPEC-L.16.2, SPEC-L.17.2 |
| `dl_matter`: det den läser | 12 byte: image, map: i32; glow: f32; `glow` 0–64; högst 64 `MATTER` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.18.1, SPEC-L.18.2 |
| `dl_cut`: det den tar | bildens nummer och `edge` 0.01–1, inget minne; högst 64 `CUT` i en lista, en för varje bild, utan krav på `LOOK` | SPEC-L.20.1, SPEC-L.20.2 |
| `dl_mirror`: det den tar | planets `height`, belopp högst 1048576, och `ripple` 0–64, inget minne; högst en `MIRROR` i en lista, efter dess `LOOK` | SPEC-L.22.1, SPEC-L.22.2 |
| `dl_far`: det den tar | kartans mitt, `radius` och `reach`, belopp högst 2^20 och `radius` och `reach` minst 2^-20, inget minne; högst en `FAR` i en lista | SPEC-L.24.1, SPEC-L.24.2 |
| `dl_sheer`: det den tar | bildens nummer och `amount` 0–4, inget minne; högst 64 `SHEER` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.26.1, SPEC-L.26.2 |
| `dl_wind`: det den tar | bildens nummer, `x` och `z` −1–1 och `phase` 0–6.2831855, inget minne; högst 64 `WIND` i en lista, en för varje bild, utan krav på `LOOK` | SPEC-L.28.1, SPEC-L.28.2 |
| `dl_clouds`: det den tar | bildens nummer, `scale` 0.01–1048576, `x`, `z` och `strength` 0–1, inget minne; högst en `CLOUDS` i en lista, utan krav på `LOOK` | SPEC-L.30.1, SPEC-L.30.2 |
| `res_read`: det den ger | högst `max` byte ur resursen `id` från byte `at`, eller hur mycket som är kvar med `max` 0; bara rådata, `application/octet-stream` | SPEC-L.32.1, SPEC-L.32.2 |
| `dl_picture`: det den tar | det `dl_sprite` tar med en färg `0xRRGGBBAA` i stället för `flags`; filtret når högst 4 källpixlar från målpixelns mitt | SPEC-L.34.2, SPEC-L.35.2, SPEC-L.35.4 |
