# Cacheträffen och en modul på 157 KB

Gren `hopp/spel`, efter granskning 0022. Skrivet av byggagenten.

## Vad som hände

Hopp som helt spel är 157 222 byte (112 849 förut). När det kom till `main` föll CI-jobbet
`bench` på `spec_13_1_4_compile_time`: `hopp.wasm` ur skalets cache tog 1,07 ms (P95) på GitHubs
maskin, och testet kräver under 1 ms för varje modul (SPEC-13.1.4: "0 ms vid
kompileringscache-träff", i hela millisekunder). Granskning 0022:4 hade sett att det var nära
(0,95–0,97 ms här); jag skickade upp ändå och det höll inte där.

Felet är inte spelets. SPEC-13.1.4 talar om en modul på 300 KB, och en träff kostade i
proportion till modulens storlek: 0,48 ms för `kalkyl` (66 KB) och 1,07 ms för Hopp på samma
maskin.

## Var tiden gick

Mätt för sig på den här maskinen, P50 över 200 körningar, för Hopp (modulen 157 222 byte,
maskinkoden 592 672 byte):

| Del | Var | Tid |
| --- | --- | --- |
| SHA-256 över modulen, för nyckeln (SPEC-9.4.2) | huvudprocessen | 83 µs |
| SHA-256 över maskinkoden, för att se att posten är hel | huvudprocessen | 311–333 µs |
| en kopia av maskinkoden (posten ur filen, ramen till fliken) | huvudprocessen | 12 µs per kopia |
| `Module::deserialize` | flikprocessen | 234–292 µs |

Resten av de 0,8–0,9 ms är läsningen av filen och minnet för kopiorna. En dryg tredjedel av
träffen var alltså en kryptografisk hash vars enda uppgift var att upptäcka en trasig fil.

## Vad som ändrades

Posten i `CodeStore` (`crates/vy-runtime/src/compile_cache.rs`) är nu `VYCODE02`, kodens längd
(8 byte), kodens CRC-32 (4 byte) och koden. Förut var den `VYCODE01`, SHA-256 av koden och koden.
CRC-32 över Hopps maskinkod tar 7 µs.

Skyddet är detsamma, och det är skälet till att bytet går att göra:

- Hashen låg i samma fil som koden. Den som kan skriva katalogen kunde skriva en ny hash med, så
  den skyddade aldrig mot någon; det stod redan i modulens kommentar och i hotbilden
  (`docs/notes/m5-polish.md`). Det som håller andra ute är katalogens ägare och läge, som prövas
  vid varje läsning och skrivning, och det är orört.
- Det hashen gjorde var att fånga en avhuggen eller skadad fil. Längden fångar varje fil som är
  kortare eller längre. CRC-32 fångar varje fel på en bit och varje skur upp till 32 bitar, och
  annan skada utom i ett fall på fyra miljarder.
- En skadad post som ändå går igenom är maskinkod i en flikprocess i OS-sandlådan (SPEC-9.1.3):
  samma gräns som gäller för det en flik själv har lämnat. Dör fliken tas posten bort
  (`CodeCache::forget`).

Magin ingår i nyckeln och i katalogens stämpel (`VERSION`). En katalog som ett äldre bygge har
fyllt töms därför första gången det nya öppnar den, och ingen gammal post läses som en ny.
Testet `spec_9_4_2_code_store_keeps_bytes_under_module_keys` håller formatet och prövar nu en
vänd bit i magin, längden, summan och på tre ställen i koden, en fil som är en byte kortare eller
längre (med och utan rätt längd i huvudet), nollor där koden stod, och en post i det gamla
formatet.

**Nytt direkt beroende:** `crc32fast` 1 i `vy-runtime`. Kratten finns redan i trädet två gånger
om (`png` genom `flate2`, `wasmtime` genom `object`), så `Cargo.lock` får en rad i `vy-runtime`
och ingen ny krate, och binären ingen ny kod. Den räknar CRC-32 med processorns egna
instruktioner (PCLMULQDQ på x86-64, CRC på ARM64). En egen CRC på 200 rader går med tabell, en
eller några byte i taget; jag har inte mätt en sådan, men den tar i storleksordningen tiondels
millisekunder för Hopps kod, och då vore det mesta av vinsten borta. Kratten drar in `cfg-if`,
som också redan finns.

## Mätning

Det gamla och det nya bygget, byggda på samma sätt (`cargo build --release -p vy-cli`) ur
`79eb83b` och ur ändringen. Hela `vy-cli bench --runs 100` tre gånger var, i växlande ordning i
samma session. Millisekunder, de tre körningarna var för sig.

| Rad | Före, P50 | Före, P95 | Efter, P50 | Efter, P95 |
| --- | --- | --- | --- | --- |
| `compile-hit.hopp` (154 KB) | 0,88 0,88 0,80 | 1,13 1,03 1,01 | 0,59 0,46 0,46 | 0,68 0,61 0,62 |
| `compile-hit.kalkyl` (65 KB) | 0,38 0,39 0,48 | 0,44 0,48 0,55 | 0,29 0,26 0,24 | 0,39 0,32 0,29 |
| `compile-hit.widgets` (57 KB) | 0,33 0,40 0,36 | 0,38 0,53 0,41 | 0,22 0,25 0,22 | 0,30 0,29 0,28 |
| `compile-hit.hello` (6 KB) | 0,09 0,10 0,09 | 0,11 0,14 0,11 | 0,06 0,07 0,06 | 0,09 0,09 0,09 |

Träffen för Hopp låg alltså över gränsen också här före ändringen (P95 1,01–1,13), och ligger nu
på 0,61–0,68. Alla tjugo träffrader har en median mer än 5 % under den förra.

**Prestandagrinden (SPEC-12.2.3).** Ingen av de 73 raderna ligger högre i alla tre körningarna
efter än i alla tre före. Fyra rader har en median mer än 5 % över: `compile.dashboard` (+7 %),
`compile.document` (+11 %), `compile.form` (+6 %) och `compile.widgets` (+6 %). Det är kall
kompilering, som ändringen inte rör, och körningarnas spann går in i varandra (för `document`
30,9–34,7 ms före och 32,9–34,5 efter). Åt andra hållet har 24 rader som ändringen inte heller
rör en median mer än 5 % under. Maskinen ger alltså 5–10 % brus mellan två körningar av samma
kod, och en enda `--compare` säger lite här; därför tre av varje.

En första jämförelse gäller inte och står här för att den inte ska göras om: jag byggde det nya
bygget med `-p vy-cli -p vy-shell`, vilket slår på `vy-shell`s standardfunktioner och ger en
annan binär än grindens kommando. Mot den pekade `--compare` ut åtta rader.

## Inte gjort

- **300 KB.** SPEC-13.1.4 säger 0 ms för en modul på 300 KB. Dras linjen ut från Hopp blir en
  träff för en sådan modul omkring 1 ms nu (omkring 1,5 förut). Det är en uträkning, ingen
  mätning: det finns ingen referensmodul på 300 KB, och testet prövar de moduler som finns.
- **Nyckelns hash.** Huvudprocessen räknar SHA-256 över modulen vid varje uppslag, fast den
  redan har räknat den när paketet verifierades: 83 µs för Hopp. Att återanvända den ändrar hur
  nyckeln kommer till (granskning 0014:1 handlade om just det), så det hör till en egen ändring.
- **Deserialiseringen** i fliken är wasmtimes och orörd. Den är nu den största delen av träffen.
- **Kall kompilering** av Hopp tar 170–200 ms här mot budgetens 60 för 300 KB. Det är M3:s öppna
  grind och granskning 0022:4, och den här ändringen rör den inte.
