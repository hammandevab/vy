# Vy ABI 1.3 – tillägg till 1.2

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.3`; testet \
`spec_f_1_1_abi_1_3_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md`, `docs/ABI-1.1.md` och `docs/ABI-1.2.md` gäller \
oförändrat; det här är det 1.3 lägger till. ABI 1.3 är under arbete: listningen \
följer `vy-abi` tills bilagan fryses (SPEC-F.1.2). Normativ text står i `SPEC.md` \
bilaga F; detta är registret.

- ABI-version: 1.3 (`abi_version()` returnerar 103; `vy_init` får `abi_minor` 3).

## Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 39 | `snd_sample(ptr: i32, len: i32, rate: i32) -> i32` | `(i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |
| 40 | `snd_drop(sound: i32) -> i32` | `(i32) -> i32` | ljud (SPEC-F.2.1) |
| 41 | `snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| ett ljuds längd | 2–4194304 byte, jämnt antal | SPEC-F.2.2 |
| ett ljuds takt | 8000–48000 prover/s | SPEC-F.2.2 |
| levande ljud per instans | 256 | SPEC-F.2.2 |
| ljudens längd tillsammans | 16777216 byte | SPEC-F.2.2 |
| `snd_play.left`, `snd_play.right` | 0–1000 tusendelar | SPEC-F.2.4 |
| `snd_play.pitch` | 250–4000 tusendelar | SPEC-F.2.4 |
| spelningar per frame | 64 | SPEC-F.2.4 |
| spelningar som ljuder samtidigt | 32 | SPEC-F.2.6 |
