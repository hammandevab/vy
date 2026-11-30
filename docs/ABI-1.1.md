# Vy ABI 1.1 – tillägg till 1.0

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.1`; testet `spec_d_1_1_abi_1_1_listing` \
i `vy-cli` fallerar när filen avviker från konstanterna. Allt i `docs/ABI-1.0.md` gäller \
oförändrat; det här är bara det 1.1 lägger till (SPEC.md bilaga D). **Inte fryst**: \
bilagan fryses genom ett `spec:`-commit på ägarens beslut, och ingen klient släpps före det.

- ABI-version: 1.1 (`abi_version()` returnerar 101; `vy_init` får `abi_minor` 1).

## Importer (1)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list (SPEC-D.2.1) |

## Display list-opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x09 | `SPRITE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; flags: u8 | 28 |

## Argumentvärden

| Argument | Värde | Betydelse |
| --- | --- | --- |
| `dl_sprite.flags` | 1 | spegla vågrätt (SPEC-D.3.3) |
| `dl_sprite.flags` | 2 | spegla lodrätt (SPEC-D.3.3) |
