# Granskning 0127 – test-stabilitet: testkatalogerna och 0118 fynd 2

Granskat: `a45e746` och `81ab115` på grenen `test-stabilitet`, ovanpå `6ec5acb` (origin/main).
Jag skrev inte koden och har inte ändrat i den.

**Dom.** Slå ihop. Inget fynd blockerar.

**Vad ändrades.** Testhjälpen `site_dir()` i vy-serve ger varje testkatalog ett eget löpnummer
i namnet, utöver process-id och klockan. Granskning 0118:s test för fynd 2 är inte längre
ignorerat, eftersom Racet finns i Arenas meny sedan PR #72.

**Spec-id som berörs.** Inga. `spec_trace.py` ger 298 av 298.

**Risk.** Mycket låg. Bara testkod ändras. Klienten och servern är oförändrade.

**Bevis** (felsökningsbygge, Linux).
- `cargo fmt --all --check` är rent.
- vy-serve: 62 tester gröna, 3 ignorerade och 1 rött. Det röda är
  `room_tests::arena_is_played_over_a_socket`, som behöver `target/rooms/arena.wasm`. Den filen
  är inte byggd i min arbetskopia, så felet beror på miljön och inte på ändringen.
  `brev_tests` har 15 gröna, också testet som föll på Windows.
- vy-cli: alla fem `review_0118`-tester är gröna, och inget är ignorerat.
- Jag har inte kört clippy, hela arbetsytan eller Windows. Felet kommer och går och har bara synts
  på Windows, så det går inte att visa här att det är borta. Beviset är att namnen nu är unika.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Frågorna

1. **Stämmer diagnosen?** Ja. I PR #80:s Windows-körning föll bara ett test, med
   `KeyFile("no keys in file")`. Det felet kommer från `Site::open` när nyckelfilen är tom
   (`lib.rs` rad 413). `site_dir()` skriver nyckelfilen med `fs::write`, som först tömmer filen.
   Om två tester delar katalog kan det ena alltså läsa filen just när det andra har tömt den.
   Windows räknar tiden i steg om 100 ns, så två tester som startar samtidigt kan få samma
   namn. Ett trettiotal tester använder `site_dir()`. Med löpnumret blir varje namn unikt i
   processen, oavsett hur grov klockan är. Process-id:t skiljer processer åt, också de
   barnprocesser som några tester startar.
2. **De andra testkatalogerna i vy-serve.** Ingen av dem kan krocka i dag.
   - `review_0109.rs` och `brev_tests.rs` (1b) har ett namn per test. Barnprocessen får sökvägen
     av föräldern.
   - `review_0113.rs` har tre namn och `tests/id.rs` har 24, och alla är olika.
   - `tests/end_to_end.rs` har ett enda test, med två namn.
3. **Testet för 0118 fynd 2.** Testet är grönt och prövar det fyndet krävde: varje platta som
   säger "i Arenas meny" har ett namn som finns i Arenas meny. `"Racet"` står i `GAME_NAMES`
   (`modules/arena/src/menu.rs` rad 264), och det kom till main genom PR #72. Bara attributet och
   kommentaren ändrades.
4. **Inget annat ändrat.** Diffen mot origin/main gäller två filer: 9 rader in och 4 ut.
5. **Rasterbudgeten.** `spec_13_2_1_raster_budget` är inte ostadig, och utfallet var väntat.
   - Testet är ignorerat sedan M5 (spec-fråga 66) och hoppar över sig självt i ett
     felsökningsbygge. På CI körs det bara i ett informativt steg med `|| true`.
   - I PR #80 var det steget grönt. Bara steget Test var rött.
   - 10,2 ms ligger i linje med ignore-texten, som anger P95 11,9–16,9 ms.
   - Siffrorna står redan i ignore-texten, i `docs/notes/m5-gpu.md` och på M3-raden i
     `CLAUDE.md`. Det finns inget nytt att föra in.

## Fynd

1. **Lågt, blockerar inte – två hjälpare är beroende av att namnen väljs olika för hand.**
   `tests/id.rs` och `review_0113.rs` tar bort katalogen innan de skapar den. Om ett framtida
   test återanvänder ett namn kan det ta bort ett annat tests katalog medan det testet körs.
   Det kan inte hända i dag, eftersom alla namn är olika. Samma löpnummer skulle göra dem
   säkra, men det behövs inte nu.
2. **Lågt, blockerar inte – 0118-testet söker efter text.** Testet letar efter `"Racet"`
   någonstans i `menu.rs`, inte just i `GAME_NAMES`. I dag är `GAME_NAMES` det enda stället
   där ordet står, så testet räcker.
