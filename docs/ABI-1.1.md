# Vy ABI 1.1 – tillägg till 1.0

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.1`; testet `spec_d_1_1_abi_1_1_listing` \
i `vy-cli` fallerar när filen avviker från konstanterna. Allt i `docs/ABI-1.0.md` gäller \
oförändrat; det här är bara det 1.1 lägger till (SPEC.md bilaga D). **Inte fryst**: \
bilagan fryses genom ett `spec:`-commit på ägarens beslut, och ingen klient släpps före det.

- ABI-version: 1.1 (`abi_version()` returnerar 101; `vy_init` får `abi_minor` 1).

## Importer (5)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list (SPEC-D.2.1) |
| 34 | `m3_model(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.1) |
| 35 | `m3_drop(model: i32) -> i32` | `(i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.1) |
| 36 | `dl_scene(ptr: i32) -> i32` | `(i32) -> i32` | display list, 3D-lagret (SPEC-D.4.2) |
| 37 | `dl_mesh(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | display list, 3D-lagret (SPEC-D.4.2) |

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
