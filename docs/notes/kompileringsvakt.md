# Kompileringsvakten (SPEC-9.3.9)

Gren `klient-kompileringsvakt`, efter granskning 0126, fynd 4. Skrivet av byggagenten.

## Vad som hände

wasmtime med bränsle (`consume_fuel`, som klienten kör med för SPEC-5.3.3) kompilerar en
funktion på en tid som växer med kvadraten på antalet ställen där koden förgrenar sig.
Granskning 0126 visade en funktion av 80 000 `br_if` som tar 42 s i ett releasebygge: en sida på
några hundra KB kan hålla en flik i minuter innan den visar något, och ingen budget i klienten
räknar den tiden. Ägarens ombud beslutade att bygga en vakt i klienten före W2 och före en publik
lansering.

Vakten: när ABI-kontrollen validerar en modul räknar den, per funktion, de instruktioner som
den kompilerade koden förgrenar sig vid (lista i SPEC-9.3.9), och `Runtime::load_with` vägrar
modulen innan en motor startas när

| Gräns | Värde | Störst bland de riktiga sidorna | Marginal |
| --- | --- | --- | --- |
| i en funktion | 4 096 | 1 104 (Arena), 1 095 (Arenas regelmodul) | 3,7 gånger |
| funktionernas antal i kvadrat, summerade | 2^25 = 33 554 432 | 4 010 501 (Arena) | 8,4 gånger |
| i hela modulen | 2^17 = 131 072 | 15 457 (Arena) | 8,5 gånger |

(Talen efter granskning 0129, som också räknar målen i en `br_table`, `memory.grow` och block
med typ; se det avsnittet.) Felet säger vilken gräns, vilken funktion, med namnet ur
namnsektionen när modulen har ett, hur många, varför och vad som ska ändras, till exempel

```
module refused before compiling: function 6 ("game_step") has 4097 branching instructions (br,
br_if, the targets of a br_table, if, loop, typed blocks, call_indirect, table, memory.grow and
bulk memory instructions and the like); this client compiles at most 4096 in one function, since
the time to compile grows faster than their number (SPEC-9.3.9). Split the function into
smaller ones
```

## Hur det mättes

wasmtime 50.0.1 i release med klientens inställningar (bränsle, kanoniska NaN, utan relaxed
SIMD, utan parallell kompilering), en modul i taget, på byggagentens maskin med 2 kärnor. Tiden
är `Module::new`. Modulerna är gjorda av `kv gen` (ett verktyg utanför repot): en sida som inte
gör något, och en funktion av `n` av samma sak. Maskinen är brusig; där två körningar skiljer sig
står båda.

### Det som räknas

En funktion av `n` av samma instruktion, med bränsle och utan:

| Instruktion | n = 1 000 | 4 000–4 096 | 16 000 | utan bränsle, 4 096 / 16 000 |
| --- | --- | --- | --- | --- |
| `br_if` till samma block | 61 ms | 250 ms | 2,88 s | 12 / 58 ms |
| `br_if` tillbaka till en `loop` | 36 ms | 259 ms | 1,96 s | |
| `br_if`, var och en ur sitt block, inbäddade | 27 ms | 176 ms | 1,99 s | |
| `br_if`, var och en ur sitt block, efter varandra | 34 ms | 209 ms | 1,87 s | |
| `br` ur ett block | 37 ms | 192–236 ms | 1,96 s | |
| `if` efter varandra | 32 ms | 185–245 ms | 1,80 s | 29 / 115 ms |
| `if` med `else` | | 377 ms | 2,63 s | |
| `if` inbäddade | | 419 ms | 8,18 s | 26 / 69 ms |
| tom `loop` efter varandra | 42 ms | 317–387 ms | 5,20 s | |
| tom `loop` inbäddade | | 545 ms | 7,19 s | 15 / 50 ms |
| `br_table` med två mål, `n` av dem | | 393 ms | 3,57 s | 30 / 164 ms |
| `call_indirect` | | 450–1 060 ms | 5,99–7,65 s | 418–454 ms / 3,79–4,30 s |
| `table.get` | | 270 ms | 3,28 s | – / 2,39 s |
| `table.set` | | 82 ms | 418 ms | – / 406 ms |
| `table.grow` | | 405 ms | 3,35 s | – / 1,16 s |
| `table.fill` | | 68 ms | 481 ms | |
| `table.copy` | | 354 ms | 2,01 s | 359 ms / 1,64 s |
| `table.init` | | 246 ms | 1,38 s | 284 ms / 1,47 s |
| `memory.fill` | | 615 ms | 4,51 s | 57 / 204 ms |
| `memory.copy` | | 433 ms | 4,86 s | 61 / 247 ms |
| `memory.init` | | 413 ms | 4,29 s | |

För förgreningarna själva är det bränslet som gör tiden kvadratisk: utan det kompileras samma
funktioner på millisekunder. `call_indirect` och `table.get` växer lika fort utan bränsle,
`memory.fill`, `memory.copy` och `memory.init` bara med. `table.set`, `table.fill`, `table.copy`
och `table.init` växer något fortare än antalet. De räknas alla.

`br_on_null`, `br_on_non_null`, `br_on_cast`, `br_on_cast_fail`, `try_table`, `throw`,
`throw_ref` och `return_call_indirect` är inte mätta en och en: de är förgreningar och anrop av
samma slag, och räknas för att wasmparser godtar dem (GC och undantag kompileras inte av
klientens wasmtime i dag, men det kan ändras med en uppgradering).

Vid gränsen, `n` = 1 000 / 2 000 / 4 096 / 8 192:

| Instruktion | 1 000 | 2 000 | 4 096 | 8 192 |
| --- | --- | --- | --- | --- |
| tom `loop` | 43 ms | 159 ms | 357–387 ms | 1,56 s |
| `br_if` till samma block | 36 ms | 90 ms | 240–314 ms | 926 ms |
| `if` | 35 ms | 85 ms | 245 ms | 651 ms |
| `br` | 23 ms | 74 ms | 236 ms | 498 ms |
| `br_if`, inbäddade | 31 ms | 73 ms | 194 ms | 655 ms |
| en fjärdedel var av `br_if`, `if`, `loop`, `br` | 13 ms | 42 ms | 72 ms | 166 ms |

Den sämsta funktion klienten tar emot kompileras alltså på 0,2–0,6 s här (en körning av
`call_indirect` tog 1,06 s, tre andra 0,45–0,58 s).

### Det som inte räknas

En funktion av 4 096 / 16 000, med bränsle: en `br_table` med `n` mål 7 / 16 ms (en enda
`br_table`, hur många mål den än har, räknas en gång); `n` tomma block efter varandra 7 / 27 ms,
inbäddade 11 / 23 ms; `call` 25 / 103 ms; anrop av en import 28 / 142 ms; `call_ref` 96 /
346 ms; `select` 4 / 11 ms; `i32.load` 8 / 25 ms; `memory.grow` 29 / 99 ms; `ref.func` 22 /
85 ms; `table.size` 8 / 12 ms; `data.drop` 6 / 16 ms; `elem.drop` 24 / 102 ms;
`i32.trunc_f32_s` 7 / 12 ms; `i32.div_s` 5 / 8 ms; `f32.min` 9 / 31 ms; `return` i en `if` 278 ms /
2,47 s (som `if` räknas redan). Tiden växer med antalet, inte med dess kvadrat.

Två av dem räknas ändå efter granskning 0129: `memory.grow`, som här mättes med en konstant
storlek och med en storlek ur en lokal är kvadratisk, och målen i en `br_table`, som är det när
det finns många `br_table` (avsnittet nedan).

### Flera funktioner

Gränsen per funktion räcker inte ensam: 32 funktioner av 4 096 vore 32 gånger 0,4 s. Summan av
kvadraterna håller det, mätt med tomma `loop`:

| Funktioner × `loop` | Summa av kvadraterna | Tid |
| --- | --- | --- |
| 2 × 4 096 | 2^25 | 0,96–0,98 s |
| 8 × 2 048 | 2^25 | 1,04 s |
| 32 × 1 024 | 2^25 | 1,14 s |
| 128 × 512 | 2^25 | 1,80 s |
| 512 × 256 | 2^25 | 2,89 s |

och 2 × 4 096 av `call_indirect` 1,05 s, av `memory.fill` 1,25 s, av `table.copy` 0,81 s.

Ju mindre funktionerna är, desto mer av tiden växer bara med antalet: i små funktioner kostar en
tom `loop` omkring 25 µs, en `memory.fill` 40 µs, en `table.copy` 57 µs och en `call_indirect`
70–90 µs. Det håller gränsen för hela modulen. Vid den, 2^17:

| Modul | Storlek | Tid |
| --- | --- | --- |
| 8 192 funktioner × 16 tomma `loop` | 426 KB | 3,22 s |
| 8 192 × 16 `memory.fill` | 1,2 MB | 5,07 s |
| 8 192 × 16 `table.copy` | 1,35 MB | 7,50 s |
| 8 192 × 16 `call_indirect` | 688 KB | 8,73 s |
| 32 768 × 4 `call_indirect` | 787 KB | 12,0 s |

och som jämförelse, utan något som räknas: 8 192 funktioner × 16 `select` (1,09 MB) 0,68 s, och
8 192 × 16 `call` (557 KB) 1,60 s.

### De riktiga sidorna

| Sida | Störst i en funktion | Summa av kvadraterna | Sammanlagt | Kompileras på |
| --- | --- | --- | --- | --- |
| `arena` (7,35 MB, mest data) | 999 | 3 349 607 | 14 217 | 976 ms |
| Arenas regelmodul (`target/rooms`) | 1 046 | 2 509 117 | 8 633 | |
| `hopp3d` (282 KB) | 831 | 1 318 111 | 6 165 | 453 ms |
| `tassar` | 679 | 1 144 594 | 3 214 | |
| `hopp` (158 KB) | 633 | 616 221 | 2 763 | 244 ms |
| `hoppsprite` | 568 | 537 902 | 2 686 | |

De andra 23 sidorna i `target/wasm` har högst 379 i en funktion. Testet
`spec_9_3_9_the_reference_pages_are_far_under_the_limits` håller varje sida under en tredjedel av
gränsen per funktion och under en åttondel av de två andra.

## Vad räkningen kostar

Den görs i ABI-kontrollens validering (`abi_check.rs`), som redan läste varje instruktion: före
varje instruktion tittar den på opkoden, utan att avkoda resten, och validatorn läser den sedan
som förut. Mätt i release, wasmparser 0.220.1, medel av 20:

| Modul | `validate_all` som förut | validering och räkning i ett pass | ett eget pass för räkningen |
| --- | --- | --- | --- |
| `hopp3d` | 1,4–2,2 ms | 1,7–2,1 ms | 1,5–2,4 ms till |
| `arena` | 3,4–6,2 ms | 4,9–5,0 ms | 3,5–5,7 ms till |

Ett eget pass hade fördubblat kontrollens tid, och i varje laddning, också vid en träff i
kompileringscachen (SPEC-13.1.4). Att avkoda varje instruktion i valideringen och jämföra den
med namnen kostade 50 % till. Ett test (`spec_9_3_9_the_count_is_of_the_instructions_named`)
håller opkodstabellen mot wasmparsers namn för varje instruktion som räknas och för dem bredvid,
och för varje riktig sida.

## Var vakten sitter

`Runtime::load_with`, efter hashen, ABI-kontrollen, versionen och `memory_max`, före `start`.
Fönstrets flikprocess, `vy-cli` (render, conformance, bench) och kompileringscachen laddar alla
genom den, och den enda `Module::new` i klienten (`compile_cache.rs`) nås bara därifrån. Testerna
visar att en modul över en gräns aldrig når `start`, som `review_0120_finding_2` gör för
`memory_max`.

Webbvisningen: sedan W1 steg 3 (PR 80) laddar webbvisningens kärna genom `Runtime::load_with`, i
`vy-runtime` utan wasmtime, så vakten gäller där utan ändring. Grenen är byggd om på `main` med
steg 3, och `granskning.mjs` har ett test: kärnan byggd för wasm32 vägrar en sida med en funktion
av 4 097 `loop` med klientens text, och tar 4 096.

## Efter granskning 0129

Granskningen hittade tre former av samma slag som inte räknades, och en sorts växt i minnet som
vakten inte mäter.

**Det som räknas nu också** (fynd 1):

- en `br_table` en gång för varje mål, standardmålet medräknat, i stället för en gång: varje mål
  är en väg ut, som en `br_if` (1 000 `br_table` med 128 mål tog 42 s);
- `memory.grow`, som är kvadratisk med bränsle när storleken kommer ur en lokal (32 768 tog
  28 s; med en konstant hade jag mätt den linjär);
- varje `block`, `loop` och `if` med parametrar eller resultat en gång till (32 768 `block (param
  i32)` tog 8,5 s). En `loop` eller `if` med typ räknas alltså två gånger.

**Vid gränsen**, en funktion som räknas till 4 096 (eller strax under), tre körningar. Mätt med
ett program byggt med klientens releaseprofil (thin LTO, en codegen-enhet). Det kompilerar
4 096 tomma `loop` på 0,18–0,24 s, där tabellerna ovan, med ett annat bygge och en annan dag,
har 0,36–0,39 s: jämför inom tabellen.

| Form | Räknas | Tid |
| --- | --- | --- |
| 31 `br_table`, var och en till 128 egna block | 3 999 | 11–20 ms |
| en `br_table` till 4 095 olika block | 4 096 | 10–18 ms |
| en `br_table` till 2 047 block med `(result i32)` | 4 095 | 67 ms |
| `memory.grow` med en storlek ur en lokal | 4 096 | 265–348 ms |
| `block (param i32)` | 4 096 | 182–188 ms |
| `block (result i32)` | 4 096 | 199–247 ms |
| `block (param i32) (result i32)` | 4 096 | 207–222 ms |
| 2 048 `loop (result i32)` | 4 096 | 92–107 ms |
| 2 048 `if (result i32)` med `else` | 4 096 | 34–46 ms |
| och som förut: tom `loop` | 4 096 | 183–242 ms |
| inbäddade `loop` | 4 096 | 202–253 ms |
| inbäddade `if` | 4 096 | 254–339 ms |
| `call_indirect` | 4 096 | 355–459 ms |
| `memory.fill` | 4 096 | 267–387 ms |

Två funktioner vid gränsen (summan av kvadraterna 2^25): `call_indirect` 0,77–0,82 s,
`memory.grow` 0,47–0,49 s, `block (result i32)` 0,42–0,44 s. De former granskningen mätte till
sekunder och minuter vägras alla: 1 000 `br_table` med 128 mål räknas till 129 000, och 32 768
`memory.grow` eller block med typ till 32 768.

**De riktiga sidorna** med den nya räkningen:

| Modul | Störst i en funktion | Summa av kvadraterna | Sammanlagt |
| --- | --- | --- | --- |
| `arena` | 1 104 | 4 010 501 | 15 457 |
| Arenas regelmodul | 1 095 | 2 994 277 | 9 483 |
| `hopp3d` | 875 | 2 005 982 | 7 434 |
| `tassar` | 739 | 1 312 157 | 3 537 |
| `hopp` | 658 | 1 027 936 | 3 724 |
| `hoppsprite` | 593 | 949 397 | 3 687 |

Testet håller nu varje sida under en tredjedel av gränsen per funktion och under en sjättedel
av de två andra (en åttondel hade lämnat Arenas kvadratsumma 4 % från testets gräns).
Sedan den 2 januari 2027 får summan vara en femtedel: Arena ritar tre banor med samma kod som
platserna och är på 22 764 av 131 072, och ägarens stora spel går på 126 000.

**Varje operator har en klass** (fynd 4). Testet `spec_9_3_9_every_operator_is_counted_or_not`
tar alla 618 operatorer ur wasmparsers `for_each_operator!` och kräver att var och en står i
listan över det som räknas eller i listan över det som inte räknas, och i bara en. En wasmparser
med en ny operator fäller testet tills den har mätts och förts in. Referensräkningen i testerna
använder samma listor.

**GC och undantag.** En GC-typ (`struct`, `array`) vägras redan av ABI-kontrollen. `ref.test`,
`ref.cast`, `br_on_cast`, `any.convert_extern` och `try_table` passerar kontrollen men vägras av
klientens wasmtime, som saknar `gc`. Men `ref.i31`, `i31.get_s`, `i31.get_u`, `ref.eq` och
`extern.convert_any` kompileras, och de är linjära: 4 096 / 16 384 på 9 / 22, 11 / 34, 12 / 33,
19 / 57 och 7 / 18 ms. Testet `spec_9_3_9_what_the_client_compiles_of_gc_and_exceptions` håller
just det, och faller om wasmtime börjar kompilera något av det som vägras.

**Författaren.** `vy-cli check-abi` skriver nu talen på en egen rad och vägrar en modul som
klienten vägrar, med klientens text och kod 1. `vy-publish build` vägrade den redan, eftersom
den laddar modulen genom `Runtime::load`, och `vy-dev build` skriver felet som en varning. Felet
namnger funktionen ur namnsektionen när den finns. Namnet är sidans eget, så det står inom
citattecken och kortas till 80 tecken.

**Det som inte räknas** (fynd 2). Minnet när en funktion kompileras växer med antalet lokaler
gånger antalet block: granskningen mätte 16 000 lokaler efter 4 096 `br_if`, vid gränsen, till
6,8 s och 1,8 GB. Vakten mäter det inte. SPEC-9.3.9 säger nu vad gränserna håller, den del av
tiden som växer snabbare än antalet av det som räknas, och att resten hålls av flikprocessens
tidsgräns och minnestak för laddningen. De byggs i nästa gren; i dag har flikprocessen ett tak
för minnet bara i Windows (jobbets `memory_max` plus 1 GB).

## Det som är kvar

- **Tiden som växer med antalet.** Gränserna tar bort det kvadratiska, men en modul får vara
  8 MiB (SPEC-4.1.4), och en modul tar tid i proportion till sin storlek: de riktiga sidorna
  1,6 ms per KB kod här, små funktioner utan något som räknas omkring 80 µs styck. Den sämsta
  modul vakten släpper igenom tar därför fortfarande sekunder (tabellerna ovan: upp till 12 s för
  131 072 `call_indirect` i 787 KB), och 8 MiB av `call` i små funktioner, räknat från
  8 192 × 16 (557 KB, 1,60 s), omkring 24 s.
  Det är samma fråga som den kalla halvan av SPEC-13.1.4, som är öppen i M3. Ägarens ombud har
  valt granskning 0129:s förslag: en tidsgräns för laddningen, där huvudprocessen avslutar
  flikprocessen, och ett minnestak för flikprocessen (`RLIMIT_DATA` i Linux). Det är nästa gren,
  och det tar också minnet i fynd 2.
- **Arenas regelmodul.** `vy-room` kompilerar rummens regelmoduler med bränsle i en egen motor
  och laddar inte genom `vy-runtime`, så vakten gäller inte där. Regelmodulen kommer från sidans
  egen server, men en sådan server som tar emot moduler från andra behöver samma vakt.
- **`vy-dev build`** skriver vaktens fel som en varning och bygger ändå; `check-abi` och
  `vy-publish build` vägrar.

## Iakttagelse om wasmtime (inte rapporterad)

Skriven här för ägaren; ingen utanför projektet är kontaktad.

Med `Config::consume_fuel(true)` växer kompileringstiden i wasmtime 50.0.1
med kvadraten på antalet `br`, `br_if`, `br_table`, `if` och `loop` i en funktion, och på
antalet `memory.fill`, `memory.copy`, `memory.init` och `memory.grow` med en storlek ur en lokal,
och på antalet block med parametrar eller resultat. Utan bränsle är samma funktioner
linjära: 16 000 `br_if` till samma block 58 ms mot 2,88 s, 16 000 inbäddade `loop` 50 ms mot
7,19 s. Troligen är det bränslevariabeln som skrivs vid varje sådan instruktion och följer med
som blockparameter genom alla block efter den. `call_indirect` och `table.get` (lata
funcref-tabeller) är kvadratiska också utan bränsle: 16 000 `call_indirect` 3,8–4,3 s. Block
med resultat tar minne som växer med kvadraten, med eller utan bränsle (granskning 0129: 32 768
`block (result i32)` 2,3 GB). Den som vill rapportera det har modulerna att återskapa av
tabellerna ovan.
