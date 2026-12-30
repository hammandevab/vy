# Vy ABI 1.10 – tillägg till 1.9

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.10`; testet \
`spec_m_1_2_bilaga_m_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.9.md` gäller \
oförändrat; det här är det 1.10 lägger till. ABI 1.10 är fryst sedan v0.9.0 (SPEC-M.1.2). \
Normativ text står i `SPEC.md` bilaga M; detta är registret.

- ABI-version: 1.10 (`abi_version()` returnerar 110; `vy_init` får `abi_minor` 10).
- Ingen ny capability, händelse eller opkod: ljud ur paketet och en ljudlista med plats, slingor och eko (SPEC bilaga M).

## Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 81 | `snd_open(id: i32) -> i32` | `(i32) -> i32` | ljud ur en QOA-fil i paketet (SPEC-M.2.1) |
| 82 | `snd_scene(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | ljudlistan: lyssnaren, ekot och rösterna (SPEC-M.3.1) |
| 83 | `res_ready(id: i32) -> i32` | `(i32) -> i32` | om en av paketets filer har kommit (SPEC-M.4.1) |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `snd_scene`: det den läser | 40 byte och 64 per röst; fälten och deras värden står i tabellerna i M.3 | SPEC-M.3.1 |
| röster i en lista | 0–256; högst 64 hörs samtidigt | SPEC-M.3.2, SPEC-M.3.7 |
| listor mellan två frames | 8 | SPEC-M.3.2 |
| en slinga | minst 64 prover | SPEC-M.3.1 |
| ekots längd | 0–10000 ms | SPEC-M.3.1 |
| platser, riktningar och avstånd | belopp högst 1048576; `near` minst 0.015625 | SPEC-M.3.1 |
| levande ljud, med dem ur paketet | 256 | SPEC-M.2.2 |
