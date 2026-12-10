# Vy ABI 1.4 – tillägg till 1.3

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.4`; testet \
`spec_g_1_1_abi_1_4_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.3.md` gäller oförändrat; det \
här är det 1.4 lägger till. ABI 1.4 är under arbete: listningen följer `vy-abi` tills \
bilagan fryses (SPEC-G.1.2), och ingen klient släpps med den före det. Normativ text \
står i `SPEC.md` bilaga G; detta är registret.

- ABI-version: 1.4 (`abi_version()` returnerar 104; `vy_init` får `abi_minor` 4).

## Importer (1)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 42 | `id_sign(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | identitet, capability `identity` (SPEC-G.2.2) |

## Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 21 | `ID_SIGNED` | begärans id | 0, eller en felkod | ptr | len |

## Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 7 | `identity` |

## Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| frågans längd (`id_sign.len`) | 1–1024 byte | SPEC-G.2.2 |
| begäranden som väntar på svar | 1 | SPEC-G.2.2 |
| begäranden per minut | 30 | SPEC-G.2.2 |
| tryckets fönster när klienten behöver fråga | 1000 ms | SPEC-G.2.2 |
| intygets fyra första byte | `VYA1` | SPEC-G.2.4 |
