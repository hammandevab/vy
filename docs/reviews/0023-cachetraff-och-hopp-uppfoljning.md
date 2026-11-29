# Granskning 0023 – Cacheträffen med längd och CRC-32, och uppföljningen av Hopp

**A (huvudsaken):** commit `21527b6` ovanpå `79eb83b`, inte uppskickad. **B:** `0dd5c79` och
`79eb83b`, redan på `main`: rättningarna av U1–U6 ur granskning 0022. Granskaren skrev ingen av
koden.

Kört i en egen arbetskopia på `21527b6` (`/tmp/review23`, återställd och ren). Skript, sonder och
resultat ligger i `/tmp/r23work`; `README.txt` där säger hur de körs om.

**Rekommendation.** **Merge.** A får skickas upp som den är. B är klar. Inget fynd är högt; ett
är medel och gäller vad ägaren ska känna till, inte något som ska rättas först.

`main` är röd i dag: CI-körning 46215258132 föll i jobbet `bench` på `spec_13_1_4_compile_time`,
`hopp.wasm` ur cachen 1,07 ms (P95); alla andra jobb var gröna. Samma test är grönt på `21527b6`
här, 0,59 ms. Det ägaren behöver veta:

1. **Säkerheten är inte sämre mot någon som hotbilden räknar med.** Hashen låg i samma fil som
   koden och lästes av en enda funktion. Bytet kostar en sak: skada på disken som varken är en
   vänd bit, en kort skur eller en ändrad längd går igenom en gång på fyra miljarder, mot i
   praktiken aldrig förut (0023:1).
2. **En katalog från det gamla bygget töms.** Prövat med den gamla koden mot den nya, åt båda håll.
3. **Testet håller formatet.** De fel jag ombads lägga in fälls alla. Av 18 överlever två som
   säger något (0023:2).
4. **Talen i noteringen stämmer med filerna, och mina körningar ger samma bild.**
   Prestandagrinden går däremot inte att avgöra på den här maskinen: samma bygge mot sig självt
   fälls oftare än före mot efter (0023:3).
5. **Marginalen räcker till en modul på omkring 250 KB.** SPEC-13.1.4 säger 300 (0023:4).

**Vad ändrades.** A: posten i klientens kompileringscache kontrolleras med kodens längd och
CRC-32 i stället för SHA-256 (`VYCODE02`), så en träff för Hopp tar 0,6–0,7 ms (P95) mot 1,0–1,1.
B: sex små rättningar i Hopp: tangenterna efter ett klick, kortets höjd mätt med värdens text,
poängraden sist, hela kortet i det semantiska trädet, och texterna.

**Spec-id som berörs.** SPEC-13.1.4 (träffen), SPEC-9.4.2 (lagret; meningen talar om nyckelns
SHA-256 över modulen, som är orörd), SPEC-9.1.3 (sandlådan, som är gränsen), SPEC-12.2.3
(prestandagrinden). B: SPEC-10.1.1, SPEC-10.3.1, SPEC-5.3.3. `SPEC.md`, `crates/vy-abi` och
`docs/ABI-1.0.md` är orörda i alla tre commits. `tools/spec_trace.py`: 143 av 143.

**Risk.** Är A fel körs en trasig cachefil som maskinkod i en flik: sidan kraschar eller ritar
fel på den datorn tills posten är borta. Det stannar i flikens sandlåda och drabbar den som har
filen. Är mätningen fel blir `main` röd igen i samma jobb. B: fel stannar i en exempelsida.

**Bevis.** Eget, på `21527b6`:

- Tester: `vy-runtime` 72 av 72; `vy-shell --lib code_cache` 7 av 7 (riktiga flikprocesser);
  `cargo test --release -p vy-cli -- spec_13_1_4` grönt med Hopp 0,59 ms, `kalkyl` 0,39,
  `widgets` 0,25 (P95); Hopps 70 tester; `cargo fmt --all --check`.
- Binären: min `cargo build --release -p vy-cli` ur `21527b6` är byte för byte
  `/tmp/gate/vy-cli-after`, så mätningen gäller den incheckade koden. Den är 512 byte större än
  den före.
- Delarna för sig (release, Hopps kod 592 672 byte): SHA-256 303 µs, CRC-32 5 µs, SHA-256 över
  modulen 78 µs. Noteringen säger 311–333, 7 och 83.
- Träffen, 3 + 3 körningar i växlande ordning: Hopp P50 0,79–0,90 → 0,42–0,59 ms, P95 1,01–1,14 →
  0,59–0,73. Alla 20 träffrader har lägre median efter. Noteringens tabell och varje tal i
  stycket om grinden är räknade om ur författarens sex filer (`cmp.py`): de stämmer.
- Gamla kataloger: `compile_cache.rs` ur `79eb83b` lagd bredvid den nya i ett test
  (`r23_old_directory_…`). Det gamla bygget fyller en katalog (stämpel `VYCODE01 0.3.0`); när det
  nya öppnar den finns bara `VERSION` kvar, med `VYCODE02 0.3.0`. Samma modul får olika nyckel i
  de två byggena. En gammal post lagd under den nya nyckelns namn är en miss och tas bort. Åt
  andra hållet (det gamla bygget öppnar en ny katalog) likadant.
- Skada: 6 000 skadade Hopp-poster av tolv slag genom `CodeStore::get` (vända bitar, nollade
  block, block från annat ställe i filen, brus, avhuggna och förlängda med rättat huvud): ingen
  lästes som kod.
- Inlagda fel: 18 i cachen (0023:2), 15 i Hopp (0023:6).
- B, fynd för fynd mot åtgärden i 0022: U1 gjord, och mellanslag gör dessutom ingenting vid fyren
  och efter loppet; U2 gjord (raderna mäts med `text_measure`); U3 a–c gjorda; U4 texten rättad
  enligt åtgärdens andra väg, molnen inte ompassade, vilket sägs; U5 de tre testerna och ett
  fjärde; U6 a–c rättade. Guldbilderna `hopp-800x600@1-over`, `-unsaved` och
  `hopp-400x700@2-paused` öppnade: texten ryms i korten, poängraden står sist, inget är ritat
  över något annat utom det som står i 0023:5.

Från författaren, inte omkört: clippy, `cargo test --workspace`, konformanssviten, GL-testet.

**Nya beroenden.** `crc32fast 1` (1.5.4) direkt i `vy-runtime`. Motiveringen håller på alla tre
punkter som `CLAUDE.md` kräver. Kratten fanns redan (`cargo tree -i`: genom `png`, `flate2` och
`object`); `Cargo.lock` får en rad och har 437 paket före och efter; den drar bara in `cfg-if`.
"Varför inte 200 rader själv" mätte jag: en egen tabell-CRC tar 1 243 µs för Hopps kod med en
byte i taget och 305 µs med åtta, alltså lika mycket som den SHA-256 som togs bort.

**Hotbild.** Oförändrad mot dem hotbilden räknar med; ingen ny import, ingen ny IPC-ram.
`read_entry` var hashens enda läsare (sökt efter `VYCODE`, `sha256` och `CodeStore` i alla
kratter: skalet, devtools och benchen går alla genom `CodeStore::get`). Nyckeln, ägarkontrollen
vid varje läsning och skrivning, och regeln att bara en sandlådad flik deserialiserar är orörda.
Två nyanser står i 0023:1.

## Fynd

**0023:1 – Låg (text). "Skyddet är detsamma" är nästan sant.** Mot den som kan skriva katalogen
är det sant. Två saker skiljer ändå.
(a) *Skada av olyckshändelse.* En ändrad längd, en vänd bit och en skur upp till 32 bitar fångas
alltid. Annan skada går igenom en gång på 2³², mot i praktiken aldrig med SHA-256. 2⁻³² är rätt
tal för skada som är slump mot polynomet, och jag hittade inget vanligt slag av skada som är
något annat (de 6 000 ovan; det visar att inget hål är stort, inte talet). Vad en post som går
igenom gör prövade jag förbi lagret: 600 poster med en vänd bit i `hello`s kod, var och en given
till en laddning i en egen process. wasmtime avvisade 25. 69 dödade processen med en signal (57
SIGSEGV) och 3 slutade i en panik inne i wasmtime. 19 gav fel när sidan kördes, 13 ritade en
annan bild utan att något märktes, och 471 ritade rätt i två bilder. Posten tas bort
när processen dör eller koden avvisas (`shell.rs`), men inte när sidan ritar fel eller fäller:
då ligger den kvar tills cachen rensas eller modulen eller klientens version ändras. Noteringen
nämner bara fallet där fliken dör.
(b) *Den som kan vända enstaka bitar men inte skriva filer* (Rowhammer, ett trasigt
lagringsmedium) får lättare en CRC att stämma än en SHA-256. Hotbilden räknar inte med någon
sådan, och koden i flikens minne har aldrig haft någon kontroll, så jag ser det inte som en
försämring som ska hindra. Det bör stå.
Smått: noteringen skriver modulen som både 157 KB och 154 KB (157 222 byte).
**Åtgärd:** två meningar i `cache-traff.md` och en rad under "Kvarstående risk" i `m5-polish.md`.

**0023:2 – Låg. Två luckor i formatets test.** 18 inlagda fel (`mut.py`,
`results-mutants-cache.txt`), 13 fälls. De jag ombads pröva fälls alla av
`spec_9_4_2_code_store_keeps_bytes_under_module_keys`: längdkontrollen borta, CRC-kontrollen
borta, fel byteordning (längden och summan, i båda led och bara i `put`), summan över fel data
(allt utom sista byten, bara de första 4 096, magin). Fem överlever:
(1) magin ur nyckeln. Inget test håller "magin ingår i nyckeln". Ofarligt: stämpeln, postens
magi och längden stoppar var för sig en gammal post.
(2) `code.is_empty()` borta. Filen `VYCODE02` följd av tolv nollor läses då som kod om noll byte
(CRC-32 av ingenting är 0); fliken avvisar den sedan.
(3, 4) likvärdiga i praktiken: längden jämförd på fyra byte, och `VYCODE01` godtagen som magi
(den faller på längden).
(5) konstlat: en andra summa också godtagen.
**Åtgärd:** två rader i testet: `VYCODE02` och tolv nollor är en miss; samma modul får olika
nyckel under två magier.

**0023:3 – Låg, ägarens beslut. Prestandagrinden går inte att avgöra med ett `--compare` här.**
Författaren säger det och körde tre av varje i stället. Jag lade grindens egen regel (P50 mer än
5 % och 0,5 ms över) på hans sex filer, par för par. Före → efter fälls 0–6 rader, och åtta av
nio par fäller minst en. **Före → före, samma binär, fälls 1–13 rader**; efter → efter 2–5.
Raderna som sticker ut byts från gång till gång: hos honom `compile.dashboard`, `document`,
`form` och `widgets` (+6 till +11 %); i mina 2 + 2 körningar av de kalla raderna ligger de fyra
på −4 till +3 %, och i stället `compile.block` +11 % och `compile.chat` +7 %, som hos honom låg
lägre efter än före. Kall kompilering går inte genom den ändrade koden (`Runtime::load` med
cachen av). "Brus, ingen verklig regression" är alltså en ärlig slutsats och jag delar den. Men
grinden som den står i `CLAUDE.md` är inte passerad efter bokstaven, och kan inte bli det på den
här maskinen ens för en ändring som inte ändrar något.
**Åtgärd:** låt grinden säga hur brus avgörs (till exempel tre körningar av varje, och en rad
fälls när alla tre efter ligger över alla tre före), eller mät på ägarens dator.

**0023:4 – Medel, för ägarens kännedom; inget fel i ändringen. Träffen håller för de moduler
som finns, inte för meningens 300 KB.** P95 för Hopp (157 222 byte) är 0,59–0,73 ms här efter
ändringen, alltså 27–41 % under gränsen; CI:s maskin låg före ändringen som den här (1,07 där,
1,01–1,14 här). Med `hello` som andra punkt växer träffen omkring 3,7 µs per KB: 1 ms nås vid
omkring 250 KB, och 300 KB ger 1,1–1,3 ms (P95). Det är uträknat, inte mätt. Noteringens
"omkring 1 ms" är P50, och testet mäter P95. Testet faller alltså igen när en modul blir drygt
hälften större än Hopp. `CLAUDE.md` nämner bara SPEC-13.1.4:s kalla halva som öppen under M3.
Nästa steg är känt och litet: modulens SHA-256 räknas två gånger (78 µs för Hopp).
**Åtgärd:** ägaren avgör om M3-raden ska nämna träffen vid 300 KB; nyckelns hash blir en egen
ändring innan nästa modul växer.

**0023:5 – Låg (B, text). Startkortet i 800 × 600 slutar fyra pixlar in i figuren, inte ovanför
den.** `hopp-spel.md` säger "slutar nu ovanför figuren". I guldbilden
`hopp-800x600@1-unsaved.png` går kortets nederkant vid y 354,5; antennen börjar vid 345 och
huvudet vid 350 (`unsaved-zoom.png`). Förut gick kanten vid 392, så det U2 gällde är borta: hela
figuren syns.
**Åtgärd:** rätta meningen, eller låt kortet sluta åtta pixlar högre.

**0023:6 – Låg (B). Tre av femton inlagda fel i Hopp överlever modulens tester.** (`hmut.py`,
`hmut.out`.) De tre jag ombads pröva fälls: `by_keys = false` vid `PointerDown` borta
(`the_cards_keys_after_a_click`), kortets höjd ur den gamla uppskattningen och inga noder för
överhoppade rader (`the_card_holds_its_lines`). Fälls gör också: mellanslag inte taget vid fyren,
höjden räknad på en rad eller 12 pixlar för hög per rad, raden nederst och sidans namn utan nod,
alltid rubrik, fall gratis efter en träff, "Framme!" utan klarad bana, tom plats med bana.
Överlever:
(1) kortets rubrik utan nod i det lägsta fönstret. Testet kräver "Hopp" i trädet, och det är
också sidans namn; "Paus", "Slut" och "Bana n klar" krävs inte.
(2, 3) poängraden inte sist, efter loppet och vid fyren. Inget test i modulen ser vilken rad som
blir kvar i ett lågt fönster. Ordningen står i de förväntade träden `hopp-over.json` och
`hopp-course3-cleared.json`, så konformanssviten bör fälla felet; det körde jag inte.
**Åtgärd:** kräv kortets egen rubrik i trädet, och att den sista ritade raden i ett lågt fönster
börjar med "Poäng".

## Inte prövat

- Binären före är inte byggd om av mig. De två som författaren byggde är lika byte för byte,
  innehåller `VYCODE01`, och CI:s logg ger samma tal före som de ger här.
- Hela benchen är inte körd om: jag körde de 20 träffraderna (3 + 3) och de 20 kalla (2 + 2, 50
  körningar). De övriga 33 raderna är bara lästa ur författarens filer.
- `Module::deserialize` (234–292 µs) och kopian (12 µs) är inte mätta för sig. Ingen processor
  utan SHA- eller PCLMULQDQ-instruktioner, ingen ARM64, ingen Windows eller macOS: allt är kört
  på en Linux-maskin med två kärnor.
- Ingen riktig krasch eller strömlös disk. Skadan är lagd i filen av ett test, och 2⁻³² går inte
  att pröva.
- Sonden med vända bitar gäller `hello` (42 440 byte kod) och två bilder, inte Hopp.
- `cargo test --workspace`, arbetsytans clippy, konformanssviten och GL är inte körda om.
  Konformanssviten är inte körd mot de inlagda felen i Hopp.
- B: bränsletabellen i `EXEMPEL.md` och talen 4,5, 4,9 och 5,8 är inte mätta om; budgettestet i
  320 × 196 är inte kört av mig. Ingen har sett bilden röra sig.
