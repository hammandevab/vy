# Vy ABI 1.1 – tillägg till 1.0

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.1`; testet \
`spec_d_1_2_abi_1_1_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` gäller oförändrat; det här är det 1.1 lägger till, \
och varje signatur, nummer, fält, gräns och tal här ändras aldrig inom 1.x (SPEC-D.1.2). \
Normativ text står i `SPEC.md` bilaga D; detta är registret.

- ABI-version: 1.1 (`abi_version()` returnerar 101; `vy_init` får `abi_minor` 1).

## Importer (5)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list (SPEC-D.2.1) |
| 34 | `m3_model(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.1) |
| 35 | `m3_drop(model: i32) -> i32` | `(i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.2) |
| 36 | `dl_scene(ptr: i32) -> i32` | `(i32) -> i32` | display list, 3D-lagret (SPEC-D.5.3) |
| 37 | `dl_mesh(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | display list, 3D-lagret (SPEC-D.5.4) |

## Display list-opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x09 | `SPRITE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; flags: u8 | 28 |
| 0x0A | `SCENE` | view[12], focal, cx, cy, near, far, sun_dir[3], sun[3], sky[3], ground[3], fog[3], fog_start, fog_full, fog_most, shadow_c[3], shadow_r, shadow_reach, clear[3]: f32 | 173 |
| 0x0B | `MESH` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8 | 72 |

## Argumentvärden

| Argument | Värde | Betydelse |
| --- | --- | --- |
| `dl_sprite.flags` | 1 | spegla vågrätt (SPEC-D.3.3) |
| `dl_sprite.flags` | 2 | spegla lodrätt (SPEC-D.3.3) |
| `dl_mesh.flags` | 1 | `olyst`: utan ljus och skugga (SPEC-D.7.4) |
| `dl_mesh.flags` | 2 | kastar skugga (SPEC-D.7.5) |
| `dl_mesh.flags` | 4 | tar emot skugga (SPEC-D.7.5) |

## Det sidan lägger i minnet

| Läses av | Fält, little-endian | Byte |
| --- | --- | --- |
| `m3_model` (SPEC-D.5.1) | n: u32; k: u32; n × hörn; k × index: u16 | 8 + 36·n + 2·k |
| ett hörn (SPEC-D.5.1) | x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8 | 36 |
| `dl_scene` (SPEC-D.5.3) | fälten i `SCENE` efter opkoden | 172 |
| `dl_mesh` (SPEC-D.5.4) | m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32 | 72 |

## Gränser (`vy_abi::m3`, `vy_abi::sprite`)

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| `MODEL_HEADER_BYTES` | 8 | en modells huvud: `n`, `k` (SPEC-D.5.1) |
| `VERTEX_BYTES` | 36 | ett hörn (SPEC-D.5.1) |
| `MAX_VERTICES` | 65536 | hörn i en modell (SPEC-D.5.1) |
| `MAX_INDICES` | 3000000 | index i en modell (SPEC-D.5.1) |
| `MAX_MODEL_BYTES` | 8359304 | största `len` till `m3_model` (SPEC-D.5.1) |
| `MAX_MAGNITUDE` | 1048576 | största belopp av ett läge, en normal, en bildkoordinat, ett matristal eller ett scenvärde: 2^20 (SPEC-D.5.1, SPEC-D.5.4, SPEC-D.6.1) |
| `LAST_MODEL_ID` | 2147483647 | det sista id `m3_model` ger: 2^31 − 1 (SPEC-D.5.1) |
| `MAX_MODELS` | 4096 | levande modeller i en instans (SPEC-D.4.4) |
| `MAX_MODELS_BYTES` | 67108864 | byte av levande modeller i en instans (SPEC-D.4.4) |
| `MAX_MESHES` | 4096 | `MESH` i en lista (SPEC-D.4.3) |
| `MAX_TRIANGLES` | 1000000 | trianglar i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3) |
| `MAX_LIST_VERTICES` | 1000000 | hörn i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3) |
| `SCENE_ARG_BYTES` | 172 | byte `dl_scene` läser (SPEC-D.5.3) |
| `MESH_ARG_BYTES` | 72 | byte `dl_mesh` läser (SPEC-D.5.4) |
| `MAX_IMAGE_SIDE` | 1024 | största sida av en bild på en `MESH` (SPEC-D.5.4) |
| `MAX_COLOUR` | 2 | största kanal i `tint`, `sun`, `sky`, `ground` och `fog`; `clear`, `gloss` och `fog_most` är högst 1 (SPEC-D.5.4, SPEC-D.6.1) |
| `MIN_NEAR, MIN_SHADOW_SIZE` | 9.536743e-7 | minsta `near`, `shadow_r` och `shadow_reach`: 2^-20 (SPEC-D.6.1) |
| `sprite::MAX_MAGNITUDE` | 16777216 | största belopp av `x`, `y`, `w` och `h` i en `SPRITE` som ritas: 2^24 (SPEC-D.3.4) |
| `sprite::MAX_EDGE` | 2147483648 | största belopp av en kant i fysiska pixlar i en `SPRITE` som ritas: 2^31 (SPEC-D.3.4) |

## Ritreglernas tal (`vy_abi::m3`, SPEC-D.7)

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| `SAMPLES` | (6, 14), (14, 10), (2, 6), (10, 2) | en pixels fyra prover, i sextondels pixlar från övre vänstra hörnet (SPEC-D.7.2) |
| `GLOSS_EXPONENT` | 8 + 120 · gloss | blänkets exponent (SPEC-D.7.4) |
| `SHADOW_MAP_SIDE` | 2048 | skuggkartans sida i texlar (SPEC-D.7.5) |
| `SHADOW_OFFSET` | 2.8 | punkten flyttas så många `shadow_r / SHADOW_MAP_SIDE` längs normalen (SPEC-D.7.5) |
| `SHADOW_MARGIN_DIVISOR` | 1000 | en texel skuggar en punkt som ligger mer än `shadow_reach` delat med talet bakom den (SPEC-D.7.5) |
| `SHADOW_TAPS` | 3 × 3 | texlarna kring punkten som skuggan är andelen av (SPEC-D.7.5) |
