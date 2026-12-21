# Granskning 0150 – hud och leder i 3D-lagret (ABI 1.9, studiografik steg 1)

Granskat: `f1fb006` på grenen `grafik-studio`, nio commits ovanpå `f7601c5` (`origin/main`). Jag skrev
inte koden och har inte ändrat i den. Mina prov låg under `/tmp`; ett tillfälligt test i
`crates/vy-render/tests/` togs bort efter körningen och är inte incheckat.

**Dom. Slå ihop när fynd 1 och 2 är rättade.** Båda ligger i `vy-dev import`, verktyget på
utvecklarens dator, och är små. Klientens nya yta håller: jag hittade ingen väg till en panik, en
läsning utanför eller en olikhet mellan två körningar, de frysta delarna är orörda och grafikkortet
ligger långt inom SPEC-11.3.3. Fynd 3–5 bör tas innan bilaga L fryses.

**Vad ändrades.**

- Bilaga L (ABI 1.9, under arbete): `m3_skin` (import 62) laddar upp en modell vars hörn har fyra
  leder och fyra vikter. `dl_bend` (63) lägger opkoden `BEND` (0x15): en `MESH` med upp till 256
  ledmatriser. Referensen böjer hörnen på processorn. Grafikkortet böjer i sina tre hörnprogram,
  med lederna i en `RGBA32F`-textur, och webbvisningen får samma kod genom `gles.rs`.
- `vy-dev import`: glTF 2.0 till en `.vyt`-tillgång, med en egen parser. `vy_sdk::asset` läser
  tillgången och ritar den.
- `modules/dacket` (Däcket) med två konformansfall, och planen `docs/3d-lager/studio/README.md`.

**Spec-id som berörs.** Bilaga L är ny (L.1.1–L.3.1). Dessutom har SPEC-9.3.3, SPEC-9.3.4 och
SPEC-11.3.3 fått en mening var. De beskriver klientens egna mått och får ändras.

- `git diff origin/main..HEAD` rör inte §5, bilaga A eller C–H. Inte heller `docs/SPEC-fryst.txt`,
  `docs/ABI-1.0.md`–`1.8.md`, `.github/`, `docs/3d-lager/facit/` eller `modules/hopp`.
- `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`, listningstesterna och `the_3d_facit_is_pinned`
  är gröna.
- Statusraden säger "ABI 1.9 under arbete (bilaga L)", och `release.yml` vägrar fortfarande på det
  (rad 109).
- Importerna och opkoden har nya nummer, och ingen signatur är ändrad
  (`spec_l_1_1_abi_1_9_only_adds`). Ordningen i L.2.3 håller sig inom de frysta D.4.2 och H.2.1:
  `dl_glass` efter en opkod i 3D-delen.
- `spec:`-commitet `25a8687` innehåller bara specen, hotanalysen och de ignorerade testerna. Testerna
  är gröna i dag, och filen med dem är borta.

**Risk.** Klientens risk är huvudprocessens tid. Budgeten behöver de böjda trianglarna, så
huvudprocessen böjer upp till en miljon hörn i varje bild, också när grafikkortet ritar (fynd 3).
Verktygets risk är större. Den som lurar en utvecklare att importera en modell kan få filer
utanför modellens mapp inbakade i den sida utvecklaren publicerar (fynd 1).

**Bevis.**

- Format och lint:
  - `cargo fmt --all --check`: rent.
  - `cargo clippy --workspace --all-targets -- -D warnings`: rent.
- Tester:
  - `vy-abi`: 48 av 48.
  - `vy-dl`: 32 av 32.
  - `vy-ipc`: 7 av 7.
  - `vy-render`: 150 gröna. De 2 ignorerade fanns före grenen.
  - `vy-runtime`: 202 av 202.
  - `vy-sdk`: 84 av 84.
  - `vy-dev`: 37 enhetstester och integrationstesterna.
  - `vy-cli`: `abi_doc` 17 av 17, `koncept3d` 3 av 3, `--test release` 9 av 9. Resten av
    `vy-cli --lib`: se "Inte prövat".
- `python3 tools/spec_trace.py`: 317 av 317.
- Grafikkortet: `VY_GL_REQUIRED=1` under Xvfb med Mesa llvmpipe, `spec_11_3_2_gl_path` grön. Dess fyra
  fall med `BEND` har högst 0,004 % av pixlarna mer än 16 från referensen, och gränsen är 0,5 %.
- Modulgrinden för Däcket:
  - `tools/build_modules.sh dacket` gav samma 207 394 byte som förut.
  - `check-abi` säger "ABI 1.9: OK".
  - fmt, 3 nativa tester och wasm32-clippy är rena.
- Konformansen: `vy-cli conformance --stats dacket` gav två fall med 0,000 % diff och rätt
  semantiskt träd. Den dyraste framen tar 61 % av bränslet, och lagret 69 % respektive 39 % av
  rasteriseringens budget.
- Egna prov:
  - En referensrendering med 2^20 i varje led, matris, läge och normal, med och utan
    `LOOK`/`LIGHT`/`SHADE`. Alla 32 kombinationer gick utan panik och gav samma byte två gånger.
  - Vägen in i `vy-dev import` (fynd 1 och 2).
  - De tre hörnprogrammen med `BEND` kompilerade och länkade under WebGL 2 i Chrome
    (SwiftShader). Texturen om 768 × 1 024 i `RGBA32F` togs emot utan fel.

**Nya beroenden.** Inga nya paket. `vy-dev` beror nu på `vy-sdk`, en rad i `Cargo.lock`. Däcket
använder `libm =0.2.16`, som Arena, Hopp 3D och Tassar redan gör.

**Innehåll.** Däcket är eget: rör och klot som `res/figurer.py` räknar fram, och PNG-bilder som
`res/bilder.py` gör. Jag hittade inga varumärken. Ägarens konceptbild finns inte i repot. Ingen
bild i grenens historik är större än de två guldbilderna (1,4 MB och 0,7 MB), och inget har lagts
till och sedan tagits bort.

**Hotbild.** Två nya ABI-importer. Hotanalysen `hotanalys-hud-och-leder.md` skrevs i `spec:`-commitet
före koden och har de fyra rubrikerna. Alla 15 tester den nämner finns och är gröna. Den stämmer
med koden utom i fynd 1, 4 och 5.

## Fynd

1. **Hög (verktyget). `vy-dev import` läser filer utanför modellens mapp.**
   - Kontrollen i `import_file` (`gltf.rs`, rad 85) prövar adressen *före* procentavkodningen. Två
     adresser kommer därför förbi den:
     - `%2E%2E/secret.bin` blir `../secret.bin`;
     - `%2Ftmp%2F…` blir en absolut sökväg, och `dir.join` ersätter då mappen.
   - Jag lade en fil utanför mappen och lät en `.gltf` läsa den som `UNSIGNED_BYTE`-lägen.
     Tillgången fick filens första 36 byte som hörn, och de gick att läsa tillbaka.
   - På Windows kommer `\\värd\share\x.bin` förbi även utan kodning: det finns inget `..`, inget
     inledande `/` och inget `:`. Verktyget skulle då öppna en SMB-anslutning. Det har jag läst
     ur koden; jag har inte prövat det, för här finns ingen Windows.
   - Hotanalysen lovar "inga `..`, inga absoluta sökvägar". Testet prövar bara `../secret.bin`
     ordagrant.
   - Rätta så här: avkoda först, kräv att varje del av sökvägen är `Component::Normal`, vägra `\`
     och `:`, och pröva de kodade fallen i testet.
2. **Medel (verktyget). En liten fil får `vy-dev import` att ta slut på minne eller krascha.**
   - `Doc::accessor` reserverar `count × width` innan den prövar `count` mot buffertvyn. En
     accessor utan `bufferView` fylls med `count × width` nollor, utan någon gräns.
   - Jag provade med glTF-filer på några hundra byte:
     - `count` 3·10^8 utan vy ber om 3,6 GB (det avbröts under en gräns om 3 GB);
     - `count` 2^40 ger "memory allocation … failed" och avbrott;
     - `count` 6,1·10^18 ger "attempt to multiply with overflow", en panik i det felsökningsbygge
       som `cargo run -p vy-dev` kör.
   - Bildens buffertvy räknar dessutom `o + l` utan kontroll (rad 703).
   - Rätta så här: pröva slutet mot vyn före reservationen, sätt ett tak på `count` (till exempel
     65 536 hörn eller 3 000 000 index), och använd `checked_mul` och `checked_add`.
3. **Låg. Huvudprocessen böjer upp till en miljon hörn i varje bild, före budgeten.**
   - `scene3d::layer` böjer varje `BEND` innan `charge` avgör vilka som ryms. Gränsen är alltså
     SPEC-D.4.3:s miljon hörn, inte rasteriseringens budget.
   - Det sker också när grafikkortet ritar, och därtill kopieras modellens bildkoordinater,
     färger och index i varje bild.
   - Jag mätte i ett felsökningsbygge, 1280 × 800, med 15 `BEND` om 65 536 hörn: `layer` tog 83 ms
     och `layer` + `charge` 133 ms. Samma lista med `MESH` tog 46 ms. Byggagenten mätte 33 ms bara
     för böjningen i release.
   - En sida kan alltså ge huvudprocessen ungefär två bilders arbete i varje bild.
   - Mät det på referensdatorn innan bilagan fryses. Överväg att böja först när `charge` behöver
     en `BEND`, och att låna modellens fält i stället för att kopiera dem.
4. **Låg. Ledtexturen är fyra gånger så stor som hotanalysen säger.**
   - Varje `BEND` får en hel rad om 256 leder (12 KiB) i `gl3d.rs`, oavsett hur många leder den
     har. 1 024 `BEND` med en led var ger en textur om 12 MiB.
   - Texturen laddas upp i varje bild, och processorn bygger två lika stora buffertar för den.
     Hotanalysen säger "3 MB".
   - Måtten ryms i det WebGL 2 garanterar.
   - Rätta så här: packa lederna tätt med en startled per `BEND`, eller skriv 12 MiB i hotanalysen.
5. **Låg. Hotanalysens punkt 4 räknar lägen men inte normaler.**
   - Läget stannar kring 2^42, som analysen säger. En böjd normal kan däremot nå omkring 2^62, och
     efter `MESH`-matrisen omkring 2^105. Dess kvadrat flödar över i `f32` när den normeras.
   - Referensen klarar det: mitt prov gav varken panik eller olika bilder.
   - På grafikkortet är `normalize` av ett sådant tal odefinierat (NaN är möjligt), och inget
     GL-fall prövar extremvärden.
   - Lägg till ett sådant fall i `hud.rs`, eller normera den böjda normalen i `bent` och i
     `BEND`-programmet.
6. **Info. Webbvisningen ritar inte någon `BEND` i något prov.**
   - Hotanalysen säger det själv.
   - Mitt prov utesluter den större risken: programmen kompilerar under WebGL 2. Annars hade varje
     3D-sida i webbvisningen förlorat grafikkortet, eftersom `BEND`-koden ligger i alla tre
     hörnprogrammen.
   - Ritningen är fortfarande inte prövad.

## Inte prövat

- Ett riktigt grafikkort. Jag körde bara Mesa llvmpipe.
- Att WebGL 2 ritar en `BEND`. Jag prövade bara att programmen kompilerar och länkar.
- Prestandagrinden (`bench --compare`) och mätningar i release. Miljön hade omkring 3 GB fri disk.
  Siffrorna i fynd 3 är från ett felsökningsbygge.
- `cargo test --workspace` i sin helhet. Jag körde de berörda paketen ovan.
- Hela `vy-cli --lib`. Jag avbröt körningen efter 23 minuter, eftersom testerna som kör hela sviten
  gör det i ett felsökningsbygge. Ett test föll innan dess:
  `spec_10_4_2_ime_required_for_input`. Det föll på att `target/wasm/koppla.wasm` och
  `publicera.wasm` saknades i den här arbetskopian. Det är två moduler som grenen inte rör, och jag
  byggde dem inte av diskskäl. Däckets egna fall körde jag med `conformance` ovan.
- `tools/test_modules.sh` för andra moduler än Däcket, som grenen inte ändrar.

**Rekommendation.** Merge efter fynd 1 och 2.

## Efter rättningarna

Granskat: `3f6ef4d`, sju commits ovanpå `27473c9`. Jag har läst varje diff, kört de nya testerna och
prövat mina egna fientliga filer och värden igen.

**Frysta delar.** Inga frysta delar är ändrade:

- Inget av commitsen rör `docs/SPEC-fryst.txt`, `docs/ABI-1.*.md`, `docs/3d-lager/facit/`,
  `modules/hopp` eller `.github/`.
- `spec:`-commitet `9e0a178` ändrar bara SPEC-L.3.1, som hör till bilaga L och är under arbete,
  och hotanalysen. Inget annat commit rör `SPEC.md`.
- `abi_doc` (17 tester, där den frysta texten ingår) och `koncept3d` (3 tester, där facit ingår) är
  gröna.

**Grindar.** Alla grindar jag körde är gröna:

- `cargo fmt --all --check`, och workspacens clippy med `-D warnings`.
- `spec_trace.py`: 317 av 317.
- Tester: `vy-render` 150, de två `gl3d`-testerna med `--features gpu`, och `vy-dev --lib` 39.
- GL-testet med `VY_GL_REQUIRED=1` under Xvfb: alla fem `BEND`-fall ligger på högst 0,004 %.
- Däcket:
  - modulen är fortfarande 207 394 byte, och `check-abi` säger OK;
  - fmt, de 3 nativa testerna och wasm32-clippy är rena;
  - båda konformansfallen ger 0,000 % diff, och den dyraste framen tar 61 % av bränslet.

1. **Fynd 1: rättat.** Adressen avkodas nu innan den prövas, och varje del ska vara ett vanligt namn.
   Den färdiga sökvägen ska dessutom ligga i mappen.
   - Jag prövade 13 adresser. Tolv vägrades: `%2E%2E/`, `%2e%2e%2f`, `%2F…`, `sub/%2E%2E/%2E%2E/`,
     `\\värd\share`, `%5C%5C…`, `C%3A%5C`, en länk ut ur mappen, `%00` och `./`.
   - `inside.bin` lästes som det ska.
2. **Fynd 2: delvis rättat.**
   - Det som är rättat: mina tre filer ger nu rena fel. En accessor får hålla högst 2^24 tal, och
     aritmetiken är kontrollerad.
   - Det som är kvar: en animations kanaler hålls i minnet innan taket på 64 MiB prövas. En fil om
     3 KB med 40 kanaler på samma accessor utan buffertvy når 964 MB i minnet och 3,6 GB adressrymd
     innan felet kommer. Under en gräns om 3 GB avbryts den med "memory allocation failed".
   - Minnet växer med ungefär 24 MB per kanal. Några hundra kanaler skulle alltså räcka för att
     fylla en dator med 8 GB; det har jag räknat ut, inte kört.
   - Rätta så här: räkna varje kanals byte mot taket innan den sparas.
3. **Fynd 3: rättat.**
   - `layer` böjer inte längre. Budgeten böjer bara lägena, och referensen böjer hela modellen först
     när den ritar.
   - Jag mätte i ett felsökningsbygge under samma körning. 15 `BEND` om 65 536 hörn tar 28 ms för
     `layer` och `charge` tillsammans, mot 13,5 ms för samma lista som `MESH`. Budgetens enheter är
     desamma som förut.
   - Mätningen på referensdatorn hör till M3.
4. **Fynd 4: rättat.**
   - Lederna ligger nu tätt efter varandra, i en textur om högst 768 × 256 punkter, alltså 3 MiB.
   - Testet `spec_l_3_1_the_joints_lie_packed_in_their_texture` är grönt, och hotanalysen säger 3 MiB.
5. **Fynd 5: rättat.**
   - SPEC-L.3.1 säger nu att den böjda normalen normeras i hörnet. Referensen och hörnprogrammet
     delar den först med sitt största belopp, så att ingen kvadrat flödar över.
   - Ett nytt GL-fall prövar de största tal reglerna tillåter: 0,000 % av pixlarna är mer än 16 från
     referensen, och den värsta skillnaden är 20.
   - Mina 32 extrema kombinationer gav ingen panik och samma byte två gånger.
   - Däckets guldbilder ändrades i kodcommitet `3238505` (0,106 % och 0,274 % av pixlarna). Det är
     tillåtet, eftersom Däcket inte har något låst facit. Planen säger dock att guldbilder byts i ett
     eget `golden:`-commit.
6. **Fynd 6: kvar som dokumenterad lucka.** Hotanalysen nämner nu provet där programmen kompilerar
   under WebGL 2. Att webbvisningen ritar en `BEND` är fortfarande inte prövat.

**Ny dom.** Slå ihop när resten av fynd 2 är rättad: en animations kanaler ska räknas mot taket
innan de hålls i minnet. Det är några rader i `gltf.rs`. Allt annat håller.
