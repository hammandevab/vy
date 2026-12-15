# Granskning 0105 – bygghandbokens del 11, ett spel från grunden

Granskat: grenen `handbok-11`, ett commit (`eaecaa1`) ovanpå `81359c9`. Jag skrev inte texten och har
inte ändrat något utom den här sidan.

**Dom.** Slå ihop efter två korta rättningar (fynd 2 och 3). Det som står om hur Hopp 3D och Arena är
byggda stämmer nästan överallt med koden: filerna, namnen och talen finns. Handboken är aktuell, och
inget från ABI 1.6 står i den. Men:

- **Bör:** delen tar inte läsaren från en tom katalog till ett spel, som namnet lovar (fynd 1). Den
  säger att ljud är resurser i manifestet, vilket inte går (fynd 2). Den pekar på Arena, som på
  `main` kräver ABI 1.6 (fynd 3).
- **Liten:** rummets exporter är ofullständiga (fynd 4). Sju meningar är fel eller oklara (fynd 5).
  Hänvisningarna hålls inte av något test (fynd 6).
- **Ägarens beslut:** detaljer om Arena som granskning 0098 lämnade utanför handboken (fynd 7).

**Vad ändrades.** `docs/SPEL.md` (175 rader, ingen kod) beskriver ett spels delar efter Hopp 3D och
Arena: världen, tiden, ritningen, styrningen, ljudet, rummen och testerna, och ger en karta över
Arenas filer och åtta steg. Filen blir del 11 i `docs/BYGGHANDBOK.md`, och förordet pekar dit.

**Spec-id som berörs.** Inga ändrade. Fynd 5 gäller SPEC-5.3.3, SPEC-11.3.10 och SPEC-12.2.4.

**Risk.** Om delen är fel bygger en assistent fel, och användaren får skicka tillbaka felen. Ingen
klient, server eller sajt påverkas. Det dyraste är fynd 2 (en återvändsgränd) och fynd 3 (en sida
som ingen släppt klient kör).

**Bevis.**

- `cargo test -p vy-dev`: 43 tester gröna. Bland dem finns `the_handbook_in_docs_is_made_from_its_parts`
  (filen i repot är aktuell), `the_handbook_has_the_released_abi_and_no_more` och granskning 0098:s
  fem tester (statusraden i SPEC.md, och inga namn ur 1.6-listningen).
- Jag sökte i handboken efter 1.6, bilaga I, `SPEC-I`, `dl_shade`, `dl_grade`, `dl_relief`, `SHADE`,
  `GRADE`, `RELIEF`, skugga i vrår, solstrålar och relief. Jag fick inga träffar utom SPEC-5.1.6 och
  liknande.
- Jag kontrollerade dessa mot koden, och de stämmer:
  - Varje fil som delen nämner (också vid `865542b`, release-commiten för v0.8.0).
  - `STEP_MS = 4` (Hopp och Hopp 3D), `State::tick`, `next_event`, `advance` och `advance_by_ticks`.
  - `geo::M = 64 000`, `geo::isqrt`, `trig.rs`, `Solid`, `Body`, `Ground::step` och `index_of!`.
  - `Side::b`, `o`, `stair`, `ramp` och `both`, `LAG = 400`, `wire::VERSION` med `write_view` och
    `read_view`, och tio platser i ett rum.
  - Banornas tester (springor mellan 5 cm och 1,5 m) och testet där bottar spelar rundor.
  - Mockens `h.plays`, `examples/moment.rs` och Arenas fall i `cases.toml`.
  - Att Hopp 3D tar bort gräset först (rang 5) och molnen sedan (rang 4).
  - Hänvisningarna till delar: del 2 avsnitt 7 är tillgänglighet, och avsnitt 10 är testa nativt.
- `rustfmt --check` på `handbook.rs` är ren.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: bara text, ingen import och ingen kod i klienten.

## Fynd

**1 (bör). Delen tar inte läsaren från en tom katalog till ett spel.** Den har ingen kod och bara två
kommandon (`vy-cli render`, `--stats`). Avsnitt 10 (rad 162–175) består av åtta rubriker. Det här
saknas:

- `vy-dev new`, och hur världens crate och regelmodulen läggs till i mallens egen `[workspace]`.
  Arena gör det med `members = ["rules", "room"]`, `arena-rules = { path = "rules" }` och
  `crate-type = ["cdylib"]` för rummet.
- Manifestet: `"abi"` efter det högsta sidan använder, och `memory_max` i sidor om 64 KB. Mallen har
  32, alltså 2 MB. Hopp 3D har 512 och Arena 192.
- `storage` för sparade tangenter, och publiceringen, som bara står i förordet.

Rättning: skriv avsnitt 10 som steg med kommandon och det man ska se, med hänvisningar till förordet
och till del 2, avsnitt 4, 8 och 10. Lägg till ett litet skelett för fasta steg som ett test bygger,
som `sdk_guide_example_builds`. Eller ge delen ett namn efter vad den är: "Hur Hopp 3D och Arena är
byggda".

**2 (bör). Ljud kan inte vara en resurs i manifestet.** Rad 80 säger: "Texturer och ljud är resurser
i manifestet (PNG och QOA)". Rad 97 och 100–101 säger samma sak.

- Inget anrop i ABI 1.0–1.5 läser en resurs som byte. Resurser är bilder och typsnitt.
- Arena bygger in sina ljud i modulen (`include_bytes!("../res/ljud.vyl")`, `sound.rs` rad 350),
  avkodar dem och lämnar dem till klienten med `snd::sample`, som del 2 visar.

Rättning: "Bilder är resurser i manifestet (PNG). Ljud byggs in i modulen som QOA med
`include_bytes!`, avkodas med `vy_sdk::qoa` och lämnas till klienten en gång (del 2, 'Ljud')." På
rad 101 blir det: "packar dem i en fil som byggs in i sidan".

**3 (bör). Förebilden Arena kräver ABI 1.6 på `main`.**

- `conformance/manifests/arena.json` har `"abi": "1.6"`.
- `src/three.rs` anropar `f.shade`, `f.grade` och `f.relief` strax ovanför `three::weather`, som
  rad 77 pekar på.
- Förordet säger att exemplen ska läsas på taggen för versionen. SPEL.md säger det inte (rad 3).
- Vid `865542b` (v0.8.0) finns varken `.ramp` (rad 46), det som går sönder (rad 56–57) eller
  minorna (rad 125–126).

Rättning: lägg en mening överst som inte nämner versionsnumret, eftersom handboken annars tar bort
den eller testet fäller den: "Arena på `main` kan kräva en ABI som ingen släppt klient kör (se
förordet). Läs källorna på taggen för din version. Ramperna, det som går sönder och minorna kom
efter v0.8.0."

**4 (liten). Rummets exporter (rad 110–111).** Delen räknar upp fem. Servern kräver sex: `room_abi`,
`room_alloc`, `room_open`, `room_join`, `room_sync` och `room_leave`. `room_info` får saknas (del 9,
"Regelmodulen", och `room/src/lib.rs` rad 1–2). Rättning: räkna upp alla, eller hänvisa till
tabellen i del 9.

**5 (liten). Meningar som är fel eller oklara.**

- Rad 70–71, "stängs av för att den tar för lång tid": så fungerar det inte.
  - Fönstret stoppar aldrig en sida som har startat (SPEC-11.3.10).
  - Det andra överskridandet i rad ger ett tvingande `vy_suspend` och 250 ms vila (SPEC-5.3.3).
  - En frame som når den hårda gränsen ger ingen bild.
  - Konformansfallet underkänns (SPEC-12.2.4).
- Rad 72, "(del 4)": att en triangel kostar bränsle står i del 2, avsnitt 4. Del 4 säger det inte.
- Rad 47, `.both()` "speglar": koden vrider sidan ett halvt varv (`maps.rs` rad 464). Det ger en
  annan bana.
- Rad 51–52, "ner annars": `Ground::step` går upp eller ner högst ett steg och börjar annars falla.
  Det som är högre stoppar figuren.
- Rad 37–38, "flyttal kan skilja mellan maskiner": del 9 ger det verkliga skälet. Med heltal är
  `a + k · s` exakt, så `advance` blir lika med `advance_by_ticks`. Hopp 3D räknar i `f32`
  (`world.rs` rad 17). Rad 164 bör säga att heltal behövs när reglerna hoppar i tid eller körs i
  ett rum.
- Rad 114, "sidans tid": Arena stämplar ett drag med rummets tid, så som sidan räknar den
  (`client.rs`, huvudet). Med sidans egen klocka kan rummet inte jämföra.
- Rad 141–142: nämn fältet `fetch = [{url, status, hex}]`. Det står bara i repots `cases.toml`.

**6 (liten). Inget test håller hänvisningarna.** "Del 2", "del 4" och så vidare gäller bara så länge
`PARTS` har samma ordning. Arena har fått 67 commits sedan v0.8.0. Rättning: ett test som prövar att
varje sökväg i backticks i SPEL.md finns och att varje "del N" har den titel som texten menar.

**7 (ägarens beslut). Arenas detaljer.** Granskning 0098 (fynd 8) lämnade avsnittet "Arena" i del 9
utanför handboken, eftersom det var skrivet för projektet. Del 11 tar in privata namn ur Arena igen:
filkartan (rad 144–160), `index_of!`, `Side::new().b(...)` och `wire::VERSION`. Kartan hjälper en
assistent att be om rätt fil, men avvägningen är densamma som i 0098.

**Utanför grenen.** v0.8.0 har ingen tagg och ingen release på GitHub. Den senaste releasen är v0.7.0
(11 december, läst 15 december), och release-commiten `865542b` ligger bara på `frysning-1.5`. Statusraden säger ändå
att ABI 1.5 är fryst sedan v0.8.0, och förordets "taggen för din version" går inte att följa för
1.5. Dessutom säger SDK.md att `sound.rs` "räknar fram" ljuden, men de är inspelade QOA.

## Det jag inte prövade

Delen har inget kodexempel, så jag hade inget att kompilera. Jag har inte låtit en assistent bygga
ett spel ur handboken och inte byggt något till wasm. Jag körde inte `cargo test --workspace`,
clippy, konformansen eller Arenas och Hopp 3D:s tester. De påståenden som gäller testerna
kontrollerade jag genom att läsa testernas namn och kod, inte genom att köra dem.

## Rekommendation

Slå ihop efter fynd 2 och 3, som är några meningar var. Ta fynd 1 innan handboken ges till någon
utanför projektet som vägen till ett eget spel, eller byt namn på delen till dess. Fynd 4–6 kan tas
när som helst. Fynd 7 är ditt beslut.

## Efter granskningen

Byggaren rättade fynd 1–6 och beslutade om fynd 7.

- **1.** Avsnitt 10 tar nu ett litet spel, Undan, från `vy-dev new` till ett paket i sju steg med
  kommandon och vad man ska se: världen som en modul i heltal med fast steg, sidan som ritar och
  styrs med `key_down`, manifestet (`abi`, `memory_max`, `storage`) och `vy-dev build`. Hela
  sidan står i delen med sina tre tester. `game_guide_example_builds` bygger den till wasm utan
  varningar, kör den i klienten med höger nedtryckt i 2,4 s, läser "Undan: 2 s" i trädet och kör
  dess egna tester.
- **2.** Ljud står nu som inbyggt i modulen (`include_bytes!`, `vy_sdk::qoa`, `snd::sample`), och
  bilder som resurser.
- **3.** En mening överst säger att Arena och Hopp 3D på `main` kan kräva en ABI som ingen släppt
  klient kör, och att ramperna, det som går sönder och minorna kom efter v0.8.0.
- **4.** Alla sex exporter står, och att `room_info` får saknas.
- **5.** De sju meningarna är rättade: vad en för dyr bild ger, del 2 avsnitt 4, `.both()` som
  vrider, `Ground::step`, skälet till heltal (och att Hopp 3D räknar i `f32`), rummets tid och
  fältet `fetch`.
- **6.** `the_game_part_names_parts_and_files_that_are_there` prövar att varje "del N" i SPEL.md är
  den del texten menar och att varje sökväg finns.
- **7.** Byggarens beslut: kartan över Arena blir kvar. Ägaren bad om ett uppslag som en assistent
  kan bygga ett helt spel efter, och kartan visar vilken fil den ska be om. Meningen överst säger
  att namnen är Arenas egna och kan ändras.

`cargo test -p vy-dev` är grönt (43 tester och de två nya), clippy och rustfmt rena, och
`docs/BYGGHANDBOK.md` är gjord om.
