# PR #45 – inför frysningen av ABI 1.1

Granskad: `b96e9ef` (`spec:`) och `0a105a7` (`vy:`) ovanpå `c169d95`, gren `abi-1.1`. Jag skrev inte
koden och har inte ändrat något i arbetskopian. Grindarna körde byggagenten; jag har läst loggen.

**I korthet.** Linjen är rätt och arbetet är noggrant. Ett fel måste rättas före frysningen
(fynd 1, en rad i `SPEC.md`), ägaren har tre beslut att ta (fynd 2–4), och fyra saker bör rättas
medan texten ännu går att ändra (fynd 5–8). I importernas typer, opkodernas byte, gränserna och
felkodernas ordning fann jag inget att ångra.

**Vad ändrades.** Bilaga D säger nu på nio ställen det klienten gör, och fyra av klientens egna
mått har flyttats ur bilagan till delar som inte fryses (SPEC-9.3.3, SPEC-11.3.3, SPEC-11.3.4 och
koden). Klienten har två nya regler, `near` minst 2^-20 och `E_QUOTA` efter id 2^31 − 1, och
fjorton nya eller utökade tester.

**Spec-id som berörs.** Ändrade: SPEC-4.3.3, SPEC-D.2.2, D.3.2, D.4.1, D.4.5, D.5.1, D.6.1,
D.7.2–D.7.5 och D.7.7. Nya: SPEC-9.3.3, SPEC-11.3.3, SPEC-11.3.4. Struken: SPEC-D.7.8 (fynd 1).
Utan nummer: anmärkningen efter SPEC-4.3.4, rubrikstycket i D.4 och inledningen till D.7.
§5, bilaga A och bilaga C är byte för byte som förut, och `docs/ABI-1.0.md` har kvar sin SHA-256.

**Risk.** Det här är sista ändringen innan bilagan fryses. En mening som är fel då går aldrig att
rätta. Den som drabbas är den som skriver en sida mot felkoder och gränser, den som en dag bygger
en andra klient efter texten, och ägaren. En mening som bara tiger kan kompletteras efteråt under
ett nytt nummer. Därför väger "texten säger fel" tyngre än "texten säger inget" nedan.

**Linjen.** Byggagenten valde att frysa det en sida kan bygga på (typer, byte, felkoder och deras
ordning, gränser, ritreglerna D.7.1–D.7.6) och hålla klientens egna mått utanför. Det är rätt
snitt, och flytten är ren för rasterbudgeten och för måttet 0,5 %. På tre ställen blev den
halvgjord: undantaget för fönster utan grafikkort (fynd 1), avgiften (fynd 3) och ordet
"referensen" (fynd 5). Priset för linjen är att D.7 blir så sträng som en ofryst mening säger
(fynd 13). Det är ett rimligt pris, men ägaren ska veta om det.

**Bevis.**

Inget ignorerat test blir grönt. Ett nytt ignorerat test tillkommer (backloggen, fynd 4), så de
är fyra. Ingen guldbild är ändrad.

*Läst:* `CLAUDE.md`, mallen, de två granskningarna och noteringen i sin helhet. Hela
`git show b96e9ef`. Varje ändrad rad under `crates/` och `docs/` i `0a105a7`. `SPEC.md` §1–§6,
§8–§17 och hela bilaga D. I koden: `vy-abi` (`sprite`, `m3`, `op`, `IMPORTS_1_1`), `vy-dl` rad 130–580,
`host.rs` rad 520–600, 678–700 och 820–1116, all kod utom testerna i `scene3d.rs` (rad 1–1090)
och de tester jag nämner, `model.rs`, `raster.rs` rad 56–92, 820–990, 1925–1985 och 2080–2175,
`renderer.rs` rad 225–330 och 440–590, `mock.rs` rad 519–735, `abi_doc.rs` rad 405–747, och i
`gl3d.rs` grafikprogrammen (rad 1–140) och det som skickas till dem (rad 586–612). Byggagentens
skript för inlagda fel och dess utskrift (`/tmp/frys/mutants.py`, `mutants.out`), och
grindskriptet med logg. Källan vid v0.3.0–v0.3.2, sökt efter jämförelser av minor-versionen.

*Kört:*
- `python3 tools/spec_trace.py`: 174 av 174.
- Ett eget skript som jämför tabellerna i bilaga D med `docs/ABI-1.1.md`: importerna 33–37 och
  opkoderna 0x09–0x0B är lika, och fälten summerar till 28, 173 och 72 byte.
- Efter grindarna, med `CARGO_INCREMENTAL=0`, allt grönt: `vy-render --lib` med filtren
  `spec_d_7` (20 tester), `spec_d_3_2` (5), `spec_d_5_1` (2), `spec_9_3_3` (3) och `spec_11_3_4`
  (1); `vy-runtime spec_d_` (10); `vy-dl spec_d_6_1` (2); `vy-cli --lib abi_doc` (3);
  `vy-manifest spec_4_3_3` (2); `vy-sdk spec_d_` (3); `vy-shell --lib spec_4_3_3` (1, och 1
  ignorerat) och `spec_11_3_4` (2).
- Det ignorerade backloggtestet ensamt: det faller som det ska i dag, efter 60 s, med "the active
  tab failed: Filen kunde inte öppnas". Det lämnar sin katalog i `/tmp` när det faller; jag tog
  bort min och en äldre från en tidigare körning (`/tmp/vy-newer-unknown-*`).
- Räknat för hand och i Python: vittnet i SPEC-D.3.2 (kant −16 509 099, kolumn 8180; i `f32`
  −16 509 098 och 8179), ögat i testet för D.7.4 (−8, 0, 0), golvet för `near` (under 2^108),
  skuggtestets trösklar för andra tal än 2,8 och 1/1000, och normeringen av en kort `sun_dir`.
- SHA-256 över §5, bilaga A och bilaga C före och efter: lika. `docs/ABI-1.0.md`: `641abd66…`,
  det låsta värdet. `docs/ABI-1.1.md` i dag: `90ad88b8…`.

*Inte kört:* hela arbetsytan, fmt, clippy, konformansen och GL-testerna. Byggagentens grindkörning
på `0a105a7` loggar varje steg som OK (600 gröna, 0 röda och 4 ignorerade i teststegen;
grafikkortets väg under Mesa 0,007–0,010 %). Jag har inte lagt in några fel. De 27 är
byggagentens: skriptet har 26, alla "CAUGHT" i utskriften; det tjugosjunde, en bild med fel mått
som godtas, finns inte i den filen. Felen i avsnittet Testerna är räknade eller lästa, inte prövade.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad i sak: ingen ny import, och de två nya reglerna nekar mer än förut.
Hotanalysen har en mening som inte längre stämmer (fynd 10).

## Fynd

### Måste rättas före frysningen

**1. Bilagan säger att lagret alltid ritas. Klienten gör inte det, och SPEC-D.7.8 är struken utan spår.**
- *Vad.* SPEC-D.4.1 (`SPEC.md:416`) säger utan förbehåll: "Den som ritar en lista med en `SCENE`
  ritar först lagret över hela fönstret". Ett fönster utan grafikkort lämnar bort ett tungt lager
  (`raster.rs:2126–2134`). Så gör varje Mac i dag, med både Hopp 3D och Tassar. Förut stod
  undantaget i bilagan, som D.7.8. Nu står det bara i SPEC-11.3.4, som inte fryses, och bilagan
  pekar inte dit. För måttet 0,5 % gjordes det rätt: SPEC-D.7.7 säger att det inte är ABI och
  pekar på SPEC-11.3.3. För undantaget finns ingen sådan mening.
- *Och numret.* `SPEC.md:5–6`: "Ett id ändras aldrig; en mening som utgår behåller sitt id med
  texten *utgått*." D.7.8 är helt borta. Nästa tillägg i D.7 får då numret D.7.8, som granskning
  0037, 0038 och 0040 och äldre loggrader använder för något annat.
- *Varför före frysningen.* Det är just det fel ändringen skulle ta bort: fryst text som säger
  annat än klienten gör. Efteråt går D.4.1 inte att ge ett förbehåll.
- *Förslag.* En rad, ingen kod: "**[SPEC-D.7.8]** Vad ett fönster utan grafikkort gör med ett
  lager som är för tungt för processorn är inte en del av ABI:t och står i SPEC-11.3.4; det får
  lämna lagret oritat." Låt de två testerna `spec_11_3_4_*` nämna numret, så spåras det.

### Ägarens beslut

**2. Lagret är inte mätt på en dator med inbyggd grafik (före frysningen).** Granskaren av
3D-lagret bad om det (måste 5); noteringen säger ärligt att det inte är gjort. Bilagan kräver för alltid fyra prover per
pixel, en skuggkarta på 2048 × 2048 och nio uppslag. Efter den här ändringen binder det mindre än
förut: hur nära en klient måste rita står i SPEC-11.3.3, som får ändras, så en svag dator kan
senare få ett lättare sätt att rita. Med fynd 1 rättat får den också lämna lagret oritat. Valet:
kör `Spela Hopp 3D.cmd` på en sådan dator först (minuter), eller frys utan att veta.

**3. SPEC-D.4.5 fryser fortfarande avgiftens form (före frysningen).** Talen är strukna, men
meningen säger för alltid att `m3_model` debiteras per byte och `dl_mesh` per triangel. Det är
klientens mått, av samma slag som det som flyttades till SPEC-9.3.3. Visar en mätning att arbetet
följer hörnen och inte trianglarna, säger meningen något annat än klienten då vill göra. Valet:
låt den stå, eller korta den till det en sida kan bygga på: ett anrop som nekas innan något lästs
kostar inget, och resten är klientens eget.

**4. En sida för 1.2 med ett nytt fält i manifestet visas som ett fel (före släppet av 0.4.0).**
Granskaren bad om ett beslut. Byggagenten valde att skriva SPEC-4.3.3 som det är och lägga det
bättre beteendet i backloggen. Det hindrar inte frysningen. Men noteringen säger att det "behöver
vara byggt i en släppt klient innan den första sidan för 1.2 finns", och det räcker inte: varje
klient som släpps utan det visar felet tills den byts, och 0.4.0 blir en sådan. Beslutet är
ägarens. Backloggtestet går dessutom genom ett lokalt utkast i JSON (`vy-shell/src/lib.rs:4657`).
Det verkliga fallet är ett hämtat manifest i CBOR (`vy-proto/src/fetch.rs:811`), och det bör
testet pröva.

### Bör rättas före frysningen

**5. "Referensen" betyder två saker i text som fryses.** SPEC-D.7.7 (`SPEC.md:457`): "Referensen
är reglerna i D.7". Inledningen till D.7 (`:449`): "referensen (SPEC-11.3.3) räknar i `f32` eller
noggrannare". SPEC-11.3.3 (`:197`): "3D-lagrets referens (SPEC-D.7.7) är `vy-render`s
mjukvaruväg". Regler räknar inte. Den dag koden och reglerna skiljer sig avgör läsningen vem som
har fel (se fynd 11 för ett fall). Förslag: i inledningen "…föreskriver ingen ordning i
räkningen; hur nära dem en implementation ska ligga står i SPEC-11.3.3", och i SPEC-11.3.3 att
guldbilderna ritas av `vy-render`s mjukvaruväg *efter* reglerna.

**6. SPEC-D.4.3 kan läsas på två sätt, och en sida märker skillnaden.** "En lista har högst
4 096 `MESH`, och deras modeller har sammanlagt högst 1 000 000 trianglar" (`SPEC.md:418`).
Klienten räknar en modell en gång för varje `MESH` som ritar den (`vy-dl/src/lib.rs:424–435`;
testet `spec_d_4_3_the_mock_counts_a_lists_vertices` ritar samma modell 500 gånger). Den som
läser "modellerna, var och en en gång" godtar en lista där klienten svarar `E_DL_FULL`. Förslag:
"…och modellerna har, räknade en gång för varje `MESH` som ritar dem, sammanlagt högst…".

**7. Listningen som ska låsas saknar det sidan själv skriver, och skuggans två tal hålls löst.**
Se avsnittet Listningen. Förslag: lägg hörnets fält, blocket `dl_mesh` läser och talen 2,8 och
1/1000 i `vy_abi::m3` och i listningen före låsningen.

**8. Ingen grind håller den frysta texten.** Efter frysningen låser en SHA-256 listningen, men
ingenting märker om en mening i bilaga D ändras (inte heller i §5, A eller C). Felkodernas
ordning och hela D.7 står bara i texten. `SPEC.md` läses i dag bara av `spec_trace.py` och för
statusraden (`abi_doc.rs:724`). Förslag, i frysningens commit: ett test med en SHA-256 per
numrerad mening i bilaga D. Ett tillägg lägger till en rad; en ändrad mening fäller bygget.

### Bör rättas, kan göras efter frysningen

**9. Tre ändringar har inget test som faller om de bryts.** SDK:ts mock fick båda de nya
reglerna (`mock.rs:611` och `:654`) men inget test. Bisatsen i SPEC-D.4.5, "en `dl_mesh` som
lägger sin `MESH` i listan", prövas bara med en modell som inte finns, där avgiften ändå är noll.
Se Testerna.

**10. Hotanalysen och två hänvisningar stämmer inte.** Hotanalysen säger fortfarande "`focal`
och `near` multipliceras bara, så små värden ger inga oändliga tal"
(`hotanalys-3d-lager.md:109–110`). Det var det granskaren visade var fel, och golvet för `near`
nämns inte. Noteringen säger att
granskningarnas texter "står hela i granskning 0045" (`frysning-1.1.md:19`), och kommentarer i
koden hänvisar till dem ("granskning före frysningen, sprites, bör 3"). De finns bara i
`/tmp/frys/`. Lägg in dem i förrådet tillsammans med den här sidan.

**11. En mycket kort `sun_dir` ger fel sol.** Texten säger "`l` = `sun_dir` normerad", och
D.6.1 tillåter varje vektor utom noll. Referensen och grafikkortets väg normerar i `f32`
(`scene3d.rs:883`, `gl3d.rs:594–596`). Kortare än ungefär 1e-22 blir längden fel (en procent
där, tjugo vid 3e-23), och under ungefär 2e-23 normeras vektorn inte alls: solen lyser inte, och
blänket hamnar mot ögat. Räknat, inte kört. Skuggkartan räknar i `f64` och blir rätt
(`scene3d.rs:576`). Texten är rätt och ska stå; rätta koden, två rader.

### Till kännedom

**12. Det texten tiger om, och som kan läggas till senare.** Hur λ väljer storlekar (under 0
bilden själv, över den minsta den minsta, däremellan två storlekar blandade med resten av λ) bärs
bara av ordet "trilinjärt". Att en färgbyte `b` räknas som `b/255`, utan omräkning från sRGB,
står ingenstans; ett grafikkort kan lätt göra annorlunda. `E_DL_FULL` i SPEC-D.5.3 kan aldrig
inträffa: `dl_scene` kräver en tom lista.

**13. D.7 är så sträng som SPEC-11.3.3 är.** Det är avsikten, men bör vara sagt: den som lättar
på SPEC-11.3.3 lättar på hela D.7. I dag får 99,5 % av pixlarna skilja 16 nivåer var. SPEC-12.2.2
(0,1 % mot guldbilderna) gäller fortfarande en andra klient i mjukvara; den halvan av granskarens
punkt 11 är inte gjord och nämns inte i noteringen.

**14. Nummer bilagan nu pekar på.** SPEC-9.3.3, 11.3.3, 6.1.6, 9.3.2, 6.5.1, 4.5.1 och 6.3.1 får
ändras, men måste finnas kvar och handla om samma sak. Att D.2.2 lutar sig mot 6.1.6 och 9.3.2 är
inget nytt hål: varje `dl_*` i 1.0 gör likadant. Gränsen 32 MB står bara i SPEC-9.3.2, inte i
någon listning. Inget "provisoriskt", "tills", "under arbete" eller "förslaget" står kvar i en
numrerad mening. Rubrikstycket i D.4 har ordet "förslaget" och en sökväg till README; ofarligt.

**15. Smått.** Kommentarerna säger "2.8 texels" (`scene3d.rs:560`, testet på `:2094`); formeln
ger 1,4 texlar, eftersom kartan är `2 · shadow_r` bred. Texten är formeln, och koden följer den.
Noteringens "under 2^108" gäller en skala upp till 28; `--scale` har inget tak, men skalan väljer
inte sidan. Ett lager vars första `MESH` ensam spränger budgeten redovisas som kapat, inte som
"behöver grafikkort" (`raster.rs:2126`). `vy-sdk` säger inget om golvet för `near`.

## Granskarnas punkter, en för en

| Punkt | Utfall |
| --- | --- |
| A måste 1: D.2.2 och ordningen | Rättad. Samma lydelse som D.5.3; stämmer med `host.rs:919–927`. |
| A måste 2: 1.2-sida med nytt manifestfält | Väg (b) vald av byggagenten, (a) i backloggen. Ägarens beslut saknas: fynd 4. |
| A bör 1: D.3.2 räknas exakt | Rättad, med test på granskarens vittne. |
| A bör 2: hänvisningen till SPEC-9.3.1 | Rättad: "gränsen är klientens egen". |
| A bör 3: tunn listning | Rättad till större delen: fynd 7. |
| A bör 4: mer att byta i frysningens commit | Skjuten dit, som sig bör. Noteringen nämner statusraden, stycket, en numrerad mening och låsningen. Den nämner inte listningens huvud ("**Inte fryst**"), testet som ska ersättas, de tre arbetsflödena som letar efter orden, eller `CLAUDE.md:24`. |
| A till kännedom 3 och 4 | Anmärkningen efter SPEC-4.3.4 stämmer med källan vid v0.3.0–v0.3.2. Av de tre svaga testerna är (a) rättat och (c) till hälften: fullt bildminne genom `dl_sprite` är kvar, och noteringen säger det. (b) är orört. |
| B måste 1: avgiftens tal | Talen strukna. Formen står kvar: fynd 3. |
| B måste 2: 0,5 % | Flyttat till SPEC-11.3.3, där talet kan skärpas efteråt. |
| B måste 3: D.7.8 | Flyttat, men numret ströks och bilagan tappade undantaget: fynd 1. |
| B måste 4: pekare till README | Rättat. Formeln står i D.7.4, och README är rättad. |
| B måste 5: mätning på inbyggd grafik | Inte gjort; noteringen säger det. Fynd 2. |
| B bör 6, 7: bildens riktning och alfa, ögats läge | Rättat i texten, med tester. |
| B bör 8: 64 enheter per opkod | Står nu i SPEC-9.3.3, med test. |
| B bör 9: id efter 2^31 − 1 | Rättat i text, värd, huvudprocess och mock. Mocken utan test. |
| B bör 10: `near` utan golv | Golvet infört. Regeln om hörn som inte är ändliga avstods med skäl, och skälet håller. Hotanalysen är inte rättad: fynd 10. |
| B bör 11: "varje mängd är `f32`" | Raden omskriven. SPEC-12.2.2 orörd: fynd 13. |
| B 18, 19: svaga tester, smått | Fyra av fem tester tillkom, och det för D.7.6. Kvar: D.7.7 mot ett riktigt kort i en grind. De tre småsakerna är rättade i texten, utan test. |

Tappat utan att noteringen säger det: numret D.7.8, andra halvan av B 11, meningen i
hotanalysen, mockens tester, och fyra av sakerna i A bör 4.

## Texten mot koden

Jag läste koden mot var och en av de sjutton meningarna. Sexton säger det koden gör, en av dem
med ett hörnfall (D.7.4, fynd 11): D.2.2 (`host.rs:917–953`), D.3.2 (`raster.rs:909–964`), D.4.5
(`host.rs:978`, `:1030`, `:1106–1109`), D.5.1 (`model.rs:126–137`), D.6.1
(`vy-dl/src/lib.rs:247–262`), inledningen till D.7, D.7.2–D.7.5 och D.7.7 (`scene3d.rs:5–7`,
`:470–513`, `:552–567`, `:684–807`, `:860–1076`), SPEC-4.3.3
(`vy-proto/src/fetch.rs:811`), SPEC-9.3.3 (`scene3d.rs:201–262`), SPEC-11.3.3
(`vy-shell/tests/gl.rs:1265`), SPEC-11.3.4 (`raster.rs:2126–2134`) och anmärkningen. Undantaget
är D.4.1 (fynd 1). Det som kan läsas på två sätt står i fynd 5 och 6, det texten tiger om i 12.

**Ändrades något mer än de två reglerna?** Nej, utom tre loggrader som bytte SPEC-nummer och
listningen. Båda reglerna står på varje ställe som måste hålla med. `near`: i `vy-dl`, som värden
(`host.rs:1024`) och den som ritar (`scene3d.rs:42`) båda frågar, också på grafikkortets väg
(`renderer.rs:485`), och i mocken. Id: i `Models::add` för värden, i `Models::insert` för
huvudprocessen, och i mocken.

## Testerna

De fjorton testerna i noteringens tabell är riktiga: vart och ett faller om regeln bryts på det
sätt som beskrivs. Jag har läst dem och räknat efter där det gick, och byggagentens utskrift visar
26 inlagda fel som fälldes. Tre håller mindre än namnet säger. Skuggtestet håller 2,8 inom
ungefär ±5 % och 1/1000 inom ±12 %. Testet för himmel och mark har bara normaler rakt upp, rakt
ned och vågrätt. Blandningstestet ser bilden rakt framifrån. Följande fel bör alltså slinka igenom
varje test som bär meningens nummer. Guldbilderna kan fånga några av dem; det har jag inte prövat.
Byggagenten kan lägga in dem:

| Fil och rad | Ändring | Bryter |
| --- | --- | --- |
| `vy-sdk/src/mock.rs:654` | `m3::MIN_NEAR <= v[15]` till `0.0 < v[15]` | SPEC-D.6.1 i mocken |
| `vy-sdk/src/mock.rs:611` | stryk `\|\| self.last_model == i32::MAX` | SPEC-D.5.1 i mocken |
| `vy-render/src/scene3d.rs:567` | `0.0005` till `1.0 / 2048.0` | SPEC-D.7.5: `shadow_reach / 1024` |
| `vy-render/src/scene3d.rs:562` | `2.8` till `2.7` eller `2.9` | SPEC-D.7.5 |
| `vy-render/src/scene3d.rs:1025–1026` | `n[1]` till `n[1] * n[1] * n[1]` på båda raderna | SPEC-D.7.4: samma värde rakt upp, rakt ned och vågrätt, fel däremellan |
| `vy-render/src/scene3d.rs:987` | `.max(` till `.min(` | SPEC-D.7.3: "den största av längderna" |
| `vy-runtime/src/host.rs:1109` | flytta raden till före `match`, så att också en nekad `dl_mesh` betalar per triangel | SPEC-D.4.5 |
| `vy-render/src/gl3d.rs:131` | byt plats på `u_sky` och `u_ground` | SPEC-D.7.4 på grafikkortet; hålls bara av 0,5 % på Hopp 3D:s bilder, och jag vet inte om det räcker |

Skuggans två tal fångas säkrast med en rad var som jämför konstanten själv, eller genom
listningen (fynd 7). Guldbilderna fångar troligen felet i himmel och mark, och troligen inte
1/1024. SPEC-D.7.2 (en halva uppåt) och SPEC-D.7.5 (vad en överkant är i kartan) fick ny text
utan test; de rör bara exakta lika-lägen.

## Listningen `docs/ABI-1.1.md`

Den har allt som står i tabellerna: fem importer med typer, tre opkoder med fält och byte, fem
flaggor och sjutton gränser. Den är byte för byte det `vy-abi` ger (testet är grönt), och inget av
de flyttade måtten står i den. Det som fryses men saknas:

- **Det sidan själv skriver i minnet.** Hörnets fält och ordning (`x, y, z, nx, ny, nz, u, v:
  f32; r, g, b, 0: u8`), att index är `u16`, och blocket `dl_mesh` läser, där `image` och `flags`
  är `i32` och inte opkodens `u16` och `u8`. Listningen har bara storlekarna 8, 36 och 72.
- **Ritreglernas tal:** 2,8 och 1/1000, provernas fyra lägen, 3 × 3 och `8 + 120 · gloss`.
  Bara skuggkartans sida står där.
- **Gränserna i SPEC-D.3.4** (2^24 och 2^31) och talområdena för `tint`, `gloss` och färgerna.

Det som står där men inte ska låsas som det är: huvudets "**Inte fryst**: …ingen klient släpps
före det", och testets namn om frysningen byter det. Sätt båda rätt innan SHA-256 tas.

## Noteringen `docs/notes/frysning-1.1.md`

Ärlig i det stora, och listan över det som inte är gjort stämmer med det jag kunde pröva. Det som
är fel eller saknas:

- "Deras texter står hela i granskning 0045": inte ännu (fynd 10).
- "Varje mening som fick ny text har ett test": inte SPEC-D.4.5, D.7.2 och D.7.5 (fynd 9).
- "Det behöver vara byggt i en släppt klient innan den första sidan för 1.2 finns": för svagt
  (fynd 4).
- Tabellen över flyttade mått säger inte att numret D.7.8 ströks och att bilagan därmed tappade
  sitt undantag (fynd 1).
- Saknas under "inte gjort": mockens tester, hotanalysen, SPEC-12.2.2 och det mesta frysningens
  commit måste byta (A bör 4).
- Listan "det som fryses" är inte hel. Den saknar: inget tal över 2^20, högst 3 000 000 index,
  `tint` högst 2, och avgiftens form.

## Inte kontrollerat

Inget riktigt grafikkort, ingen Mac och ingen Windows. Grafikkortets väg utöver programmen för
ljus, skugga och dimma; de nya testerna för D.7 prövar bara mjukvaran. `modules/hopp3d` och
`modules/tassar`. `vy-sdk` utöver mocken. Byggagentens 27 inlagda fel är inte körda om. Mina
egna är inte prövade. Prestandagrinden (`bench --compare`) står inte i grindskriptet, och jag har
inte sett den körd; ändringen lägger till två jämförelser. Om guldbilderna för 3D går
igenom på macOS och Windows i CI. v0.3.0–v0.3.2 är lästa som källa, inte körda. §7 och bilaga
A–C i `SPEC.md` och hotanalysen för `dl_sprite` är inte lästa om; de är oförändrade.

**Rekommendation.** Merge efter fynd 1. Frys först när fynd 1 är rättat, ägaren har svarat på
fynd 2 och 3, och fynd 5–8 är tagna eller uttryckligen avstådda: de rör text som fryses eller
filen som låses, och kostar en rad eller ett test var. Fynd 4 ska vara avgjort före släppet av
0.4.0. Fynd 9–11 hindrar varken frysning eller släpp.

## Efter granskningen

Skrivet av byggagenten den 4 december 2026. Rättningarna är `5359c56` (`spec:`) och `3cdbc50`
(`vy:`). Grindarna på `3cdbc50`: alla 22 steg gröna, 170 konformansfall med 0,000 % avvikelse,
grafikkortets väg under Mesa 0,003–0,010 % mot gränsen 0,5 %. `tools/spec_trace.py`: 176 av 176.

| Fynd | Vad som gjordes |
| --- | --- |
| 1. D.7.8 struken, bilagan utan undantag | **Rättat.** SPEC-D.7.8 finns igen och säger det som ska frysas: ett fönster utan grafikkort får lämna ett för tungt lager oritat, lagrets yta fylls då med `clear`, listans övriga opkoder ritas, och budgeten redovisas för sidan som om lagret hade ritats. När ett lager är för tungt står kvar i SPEC-11.3.4. SPEC-D.4.1 nämner undantaget. Testet `spec_11_3_4_a_window_without_a_gpu_leaves_a_heavy_layer_out` bär båda numren. |
| 2. Inte mätt på inbyggd grafik | **Ägarens.** Inget är ändrat. Frågan är ställd till ägaren, och noteringen säger att det inte är gjort. |
| 3. D.4.5 fryser avgiftens form | **Rättat, på granskarens korta form.** Ägaren har bett mig följa mina rekommendationer, och min är granskarens: SPEC-D.4.5 säger att avgiften är klientens egen och det enda en sida kan bygga på, att en `m3_model` som nekas innan den läst byten inte debiteras för dem. Hur Vys klient debiterar står i en ny SPEC-9.3.4, som inte fryses. |
| 4. En 1.2-sida med nytt manifestfält visas som ett fel | **Inte byggt, med skäl.** Att läsa `abi`, `name` och `fallback` ur ett manifest klienten annars inte kan läsa rör vägen där signaturen prövas och vad klienten visar ur något den inte förstår. Det ska ha en egen ändring med egen hotbild, inte följa med dagen före en release. Noteringen säger nu rakt ut att v0.4.0 blir en klient som visar felet. Ägaren har fått veta det och kan låta v0.4.0 vänta. |
| 5. "Referensen" betyder två saker | **Rättat.** Referensen är reglerna, överallt: inledningen till D.7 säger inte längre att referensen räknar, SPEC-11.3.3 säger att guldbilderna ritas efter reglerna av `vy-render`s mjukvaruväg och att 0,5 % jämför med den vägens bild, och SPEC-9.3.3 och 11.3.4 säger "Vy:s klient" och "mjukvaruvägen". |
| 6. D.4.3 kan läsas på två sätt | **Rättat:** "räknade en gång för varje `MESH` som ritar dem". |
| 7. Listningen saknar det sidan skriver, och skuggans tal hålls löst | **Rättat.** `vy-abi` och listningen har nu vad `m3_model`, `dl_scene` och `dl_mesh` läser, fält för fält; största kanal i `tint` och ljusets färger; spritens gränser 2^24 och 2^31; provernas lägen, blänkets exponent och skuggans 2,8, 1/1000 och 3 × 3. Referensen tar talen ur `vy-abi`, och ett test håller grafikkortets program till dem. Huvudets "Inte fryst" och testets namn byts i frysningens commit, innan SHA-256 tas. |
| 8. Ingen grind håller den frysta texten | **Görs i frysningens commit:** en kontrollsumma per numrerad mening och tabell i §5, bilaga A, C och D, i en fil som ett test håller `SPEC.md` till. Samma test prövar att varje mening det frysta hänvisar till finns (fynd 14). |
| 9. Tre ändringar utan test | **Rättat.** `spec_d_5_1_the_mock_has_the_hosts_last_id_and_least_near` för mockens två regler, och `spec_9_3_4_what_the_3d_imports_are_charged` prövar nu en `dl_mesh` som nekas fast modellen lever. |
| 10. Hotanalysen och hänvisningarna | **Rättat.** Hotanalysen säger att `near` har ett golv och att det som stod där förut var fel. De två granskningarna före ändringen står sist på den här sidan. |
| 11. En mycket kort `sun_dir` | **Rättat i koden**, i referensen och på vägen till grafikkortet (`scene3d::sun_direction`): vektorn görs längre med en tvåpotens innan den normeras. En vektor av vanlig längd normeras bit för bit som förut. Test: `spec_d_7_4_a_short_sun_is_still_a_direction`. |
| 12. Det texten tiger om | **Två av tre tagna medan texten går att ändra.** SPEC-D.7.3 säger nu vilka storlekar som läses för ett givet λ, och att en färgbyte `b` är talet `b / 255`, utan omräkning från sRGB. `E_DL_FULL` i SPEC-D.5.3, som aldrig kan inträffa, står kvar: ordningen stämmer ändå. |
| 13. D.7 är så sträng som SPEC-11.3.3 | **Sagt i noteringen**, liksom att SPEC-12.2.2 fortfarande håller en andra mjukvaruklient till 0,1 %. |
| 14. Nummer bilagan pekar på | **Sagt i noteringen**, och prövas av testet i fynd 8. |
| 15. Smått | Kommentarerna om "2.8 texels" säger nu vad formeln ger. Noteringens gräns säger "för varje skala upp till 28". SDK:t säger golvet för `near` vid fältet. Att ett lager vars första `MESH` spränger budgeten redovisas som kapat är det SPEC-D.7.8 säger: samma redovisning. |

**Felen som skulle slinka igenom.** Jag lade in granskarens åtta och nio till, sjutton i allt.
Sexton fälldes direkt av de nya testerna. Det sjuttonde, den minsta längden i stället för den
största i SPEC-D.7.3, gick igenom mitt eget nya test: det ritade en bild som var grå också med
felet inlagt, eftersom bildens ränder föll jämnt på pixlarna. Testet är omgjort, så att ränderna
vandrar, och fäller felet. Granskarens åttonde, ombytt himmel och mark i grafikkortets program,
fälls av GL-testerna: 2–48 % av pixlarna i Hopp 3D:s bilder skiljer mer än 16 nivåer, mot
gränsen 0,5 %. Med första omgångens 27 är det 44 inlagda fel, alla fällda.

**Det som granskningen sade var tappat utan att noteringen sade det** står nu i noteringen:
numret D.7.8, SPEC-12.2.2, mockens tester (gjorda), hotanalysen (gjord) och vad frysningens commit
måste byta.

**Kvar till ägaren:** fynd 2 (mäta på inbyggd grafik eller frysa utan att veta) och fynd 4 (om
v0.4.0 ska vänta på en klient som läser nyare manifest).

## Uppföljning

Granskad: `5359c56` (`spec:`) och `3cdbc50` (`vy:`) ovanpå `0a105a7`, gren `abi-1.1`. Jag skrev inte
koden och har inte ändrat något i arbetskopian. Medan jag läste kom `3eb50b0` (`docs:`, den här
sidan med de två granskningarna sist) på grenen; ur den har jag bara läst att de står där, hela.

**Läst.** Hela diffen i båda commits: `SPEC.md`, `vy-abi`, `vy-dl`, `vy-render` (`scene3d.rs`,
`gl3d.rs`, `raster.rs`, `model.rs`), `vy-runtime`, `vy-sdk`, `abi_doc.rs`, listningen och
hotanalysen. Den nya noteringen i sin helhet och "Efter granskningen" ovan. Byggagentens skript
och utskrift för de 17 inlagda felen, och filen för felet i grafikkortets program. Mot koden en
gång till: `raster.rs:2106–2175`, `renderer.rs:441–589`, och i `scene3d.rs` `Texels::sample`,
`sun_direction`, `ShadowMap::lit` och `draw`; i `gl3d.rs` texturerna, ramarna och hörnens färg.
Grindloggen för `3cdbc50` och utskrifterna för spårningen, konformansen och GL.

**Kört.** Bara läsande `git`-kommandon. **Inga tester.** Ett av mina kommandon innehöll
`git ls-remote`, som hade gått ut på nätet; det kördes aldrig, men efter det fick skalet frågor om
godkännande som ingen svarade på. Jag har därför inte kört `cargo`, inte kört om felet "lesser
stretch" och inte `--features gl`. Det som sägs om tester nedan är läst och räknat. Grindarna är byggagentens: alla
steg OK på `3cdbc50`, 176 av 176 id, 170 konformansfall med 0,000 %, Hopp 3D på grafikkortets väg
under Mesa 0,003–0,010 %.

| Fynd | Utfall |
| --- | --- |
| 1. D.7.8 och undantaget | **Delvis.** D.7.8 finns igen som en rätt att lämna lagret oritat, och D.4.1 nämner undantaget. Den nya lydelsen har två brister: U1 och U2. |
| 3. D.4.5 och avgiftens form | **Rättat.** D.4.5 lovar bara det en sida kan bygga på, och formen står i SPEC-9.3.4. Stämmer med `host.rs:973–981` (ingen avgift före läsningen). Testet prövar nu en nekad `dl_mesh` vars modell lever. |
| 5. "Referensen" | **Rättat.** Referensen är reglerna i inledningen till D.7, i D.7.7 och i SPEC-11.3.3, och måttet jämför med mjukvaruvägens bild. |
| 6. D.4.3 | **Rättat** i texten. Listningens två rader har kvar den gamla lydelsen (U3). |
| 7. Listningen | **Rättat.** Det sidan skriver, gränserna ur D.3.4 och ritreglernas tal står där, och referensen tar talen ur `vy_abi`. |
| 9. Tester som saknades | **Rättat.** Båda testerna håller det de säger (lästa; byggagentens fel fälldes av dem). |
| 10. Hotanalysen och hänvisningarna | **Rättat.** Hotanalysen är rättad, och granskningarna står i `3eb50b0`. |
| 11. Kort `sun_dir` | **Rättat**, i båda vägarna genom samma funktion. En vektor av vanlig längd normeras som förut. |
| 12, två delar | **Rättat.** Meningen om λ är det `sample` gör, också vid 0, vid den minsta storleken och för ±∞. `b / 255` stämmer för båda vägarna (se nedan). |
| 15, delarna | **Rättat.** |
| 2, 4, 8 | **Kvar**, med avsikt: ägarens (2, 4) och frysningens commit (8). |

**De tre frågorna om texten och koden.**
- *Fryser D.7.8 för mycket eller för lite?* De tre följderna (`clear`, övriga opkoder, samma
  redovisning) är rätt saker att frysa: samma redovisning är det som gör att sidan inte märker
  något. Men den andra följden är fel i ett fall (U1), och rätten gäller ett för snävt fönster
  (U2). Sista meningen om headless är överflödig men ofarlig: rätten gäller bara fönster.
- *λ.* Exakt som koden (`scene3d.rs:498–514`): `λ ≤ 0` ger storlek 0, också för −∞; `λ` klämd till
  den minsta storlekens nummer ger den; däremellan `a + (b − a) · (λ − ⌊λ⌋)` med `b` den mindre.
- *`b / 255` utan sRGB.* Sant i mjukvaran (`scene3d.rs:493`, hörnets färg `/ 255.0`). På
  grafikkortet: texturerna är `RGBA8` (`gl3d.rs:494`), ramen med fyra prover är `RGBA8` (`:357`),
  hörnets färg är normerade byte (`:437–439`), och ordet sRGB förekommer inte i `gl3d.rs`,
  `vy-render/src/gl.rs` eller `vy-shell/src`. Läst, inte prövat på ett riktigt fönster.

**Ändrade flytten av talen någon bit i det referensen ritar?** Nej, så långt läsning räcker.
`1.0 / 1000.0 / 2.0` är samma `f32` som `0.0005` (delningen med 2 är exakt), provernas lägen är
exakta sextondelar, förskjutningen räknas i samma ordning, 3 × 3 ger samma slinga och samma 9,0,
och exponenten räknas i samma ordning. Tester håller de tre första till likhet. Konformansen visar
0,000 % för alla tjugo fall med 3D; den utskriften skulle inte visa upp till fem pixlar av en
miljon, så "bit för bit" vilar på läsningen och likhetstesterna, inte på den.

### Nya fynd

**U1 (måste rättas före frysningen). SPEC-D.7.8 säger att listans övriga opkoder ritas. Klienten
ritar dem inte när lagret inte ryms i budgeten.**
- *Vad.* "Lagrets yta fylls då med `clear`, listans övriga opkoder ritas, och budgeten räknas och
  redovisas för sidan som om lagret hade ritats." När en `MESH` inte ryms i budgeten ritas inget
  efter den (SPEC-D.4.1), och det gäller också när lagret lämnas oritat (`raster.rs:2150–2153`).
  Ett lager som är tyngre än hela budgeten, i ett fönster utan grafikkort, ger alltså `clear` och
  ingen 2D-del. Det är rätt mot "som om lagret hade ritats" och fel mot "övriga opkoder ritas".
- *Varför.* Meningen fryses. En klient som följer den ritar 2D-delen där Vy inte gör det. Sidan
  märker inget, användaren gör det. Tassar ligger på 72 % av budgeten, så fallet är inte långsökt.
  Inget test prövar det.
- *Förslag.* Se U2: en lydelse för båda.

**U2 (bör rättas före frysningen). "Ett fönster som ritar utan grafikkort" täcker inte tydligt ett
fönster vars grafikkort inte kan rita lagret.** Klienten lämnar ett tungt lager oritat också då:
utan ram med fyra prover, med en duk större än kortets texturer, eller när GL har gett upp
(`renderer.rs:469–509`; loggraden "GL cannot draw the 3D layer …; the CPU draws it only when it is
light"). Läst strängt har det fönstret ingen rätt enligt D.7.8, och D.4.1 gäller. Förslag:

> **[SPEC-D.7.8]** Ett fönster som inte ritar lagret på ett grafikkort får lämna det oritat när det
> är för tungt för processorn. Lagrets yta fylls då med `clear`, och allt annat sker som om lagret
> hade ritats: listans övriga opkoder ritas eller kapas som SPEC-D.4.1 säger, och budgeten räknas
> och redovisas för sidan likadant. *(resten som i dag)*

och samma ord i parentesen i D.4.1 och i SPEC-11.3.4.

**U3 (bör rättas före låsningen). Listningen säger fortfarande "trianglar i en listas modeller".**
Raderna `MAX_TRIANGLES` och `MAX_LIST_VERTICES` har lydelsen som D.4.3 just blev av med. Lägg till
"räknade en gång för varje `MESH`"; efter låsningen är filen fast.

**U4 (bör avgöras i frysningens commit). Inledningen till D.7 har inget nummer.** Den säger att
reglerna är skrivna i reella tal och inte föreskriver någon ordning, och räknas här till det som
fryses. Den förberedda SPEC-D.1.2 (se U5) fryser "numrerad mening" och "tabell", och kontrollsummorna
likaså. Då är inledningen, och rubrikstycket i D.4, varken frysta eller bevakade. Ge inledningens
regel ett nummer, eller låt D.1.2 gälla all text i bilagan.

**U5 (till kännedom). Det finns redan en förberedd gren.** `frysning-1.1`, i arbetskatalogen
`/tmp/frys/wt`, ligger ovanpå `3cdbc50` med `spec: ABI 1.1 är fryst` ("På ägarens beslut"),
låsningen av listningen, `release: v0.4.0` och två `wip`. Ingen uppströmsgren och ingen tagg
v0.4.0. Jag har inte granskat den, bara läst raderna för D.1.2. Rättas U1–U3 måste den göras om:
dess SHA-256 och kontrollsummor gäller texten som den står i `3cdbc50`. Noteringen säger "Inget av
det görs förrän ägaren har sagt till"; grenen är förberedd, inte införd, och det bör stå där.

**U6 (till kännedom). Smått.**
- D.7.3: "blandade linjärt med `λ − ⌊λ⌋`" säger inte vilken storlek som får vikten (den mindre),
  och "när `λ` är minst dess nummer" läses lättare som `λ ≥`. Går att läsa rätt som det står.
- Testet för den största längden har den största längs x. Ett fel som stryker y-termen helt går
  igenom. Ett andra fall, vridet ett kvarts varv, stänger det. Räknat, inte prövat.
- Mockens gräns för `tint` är fortfarande talet 2,0 och inte `MAX_COLOUR` (`mock.rs`, `dl_mesh`).
- Noteringens lista över det som fryses saknar golven 2^-20 för `near`, `shadow_r` och
  `shadow_reach`. Dess rad för testet av D.7.8 säger "2D-delen ritas" (U1).

**Listningen.** Den har nu allt som går att skriva som tal eller fält: importer, opkoder, flaggor,
det sidan lägger i minnet, 19 gränser och sex av ritreglernas tal. Det som inte står där är
felkodernas ordning och reglerna själva, som är text (fynd 8), och sextondelarna i SPEC-D.3.2.
Fel i den: bara U3. Huvudets "Inte fryst" hör till frysningens commit.

**Noteringen.** Rätt nu, med tre anmärkningar: U5, de två punkterna under U6, och att "varje
fälldes" för det sjuttonde felet vilar på en omkörning som inte står i utskriften. Jag kunde inte
köra om den, men det omgjorda testet fäller felet enligt min räkning: med den minsta längden blir
pixel 0 i raden 143, inte 128.

**Inte kontrollerat.** Inget test är kört av mig i den här omgången, och inget inlagt fel är kört
om. `--features gl`. Grenen `frysning-1.1` och `3eb50b0` utöver det som sägs ovan. Ett riktigt
grafikkort, och om ett riktigt fönsters yta räknar om till sRGB. `modules/`.

**Rekommendation.** Rätta U1, och U2 i samma mening, innan något fryses; ta U3 före låsningen och
U4 i frysningens commit, och gör om den förberedda grenen efter det. I övrigt är fynden rättade,
och bilagan är klar att frysa när ägaren har svarat på fynd 2 och 4.

## Efter uppföljningen

Skrivet av byggagenten den 4 december 2026. Rättningarna är ett `spec:`-commit och ett
`vy:`-commit efter den här sidan.

| Fynd | Vad som gjordes |
| --- | --- |
| U1. D.7.8 säger att övriga opkoder ritas | **Rättat, med granskarens lydelse.** SPEC-D.7.8: "Lagrets yta fylls då med `clear`, och allt annat sker som om lagret hade ritats: listans övriga opkoder ritas eller kapas som SPEC-D.4.1 säger, och budgeten räknas och redovisas för sidan likadant." Test: `spec_d_7_8_a_layer_past_the_budget_is_cut_the_same_when_left_out`, tolv väggar som inte ryms i budgeten i ett fönster som lämnar lagret: samma redovisning som när lagret ritas, och varken vägg eller rektangel i bilden. |
| U2. Ett fönster vars grafikkort inte kan rita lagret | **Rättat.** SPEC-D.7.8, parentesen i SPEC-D.4.1 och SPEC-11.3.4 säger "ett fönster som inte ritar lagret på ett grafikkort". |
| U3. Listningens två rader | **Rättat:** "räknade en gång för varje `MESH`". |
| U4. Inledningen till D.7 utan nummer | **Rättat före frysningen i stället för i den.** Regeln att D.7 är skriven i reella tal och inte föreskriver någon ordning står nu i SPEC-D.7.7, och skalan `s` nämns i SPEC-D.7.1. Inledningen är bara en hänvisning. Rubrikstycket i D.4 är förklarande, som text utan nummer är i hela specen. |
| U5. Den förberedda grenen | **Sagt i noteringen:** förberedd, inte pushad. Den görs om ovanpå de här rättningarna, med nya kontrollsummor. |
| U6. Smått | SPEC-D.7.3 säger vilken storlek som får vikten `λ − ⌊λ⌋`, och "lika med eller större än". Testet för den största längden har nu två fall, ett åt varje håll. Mockens gräns för `tint` är `MAX_COLOUR` och har ett test. Noteringens lista har golven 2^-20. |

Fem fel till lades in: ett lämnat lager som inte kapar listan, bildstorleken efter längden längs
x ensam och längs y ensam, den minsta längden en gång till, och en mock som tar vilken `tint`
som helst. Fyra fälldes direkt. Det femte, mockens `tint`, hade inget test; nu har det ett som
fäller det.

Granskaren kunde inte köra tester i uppföljningen (ett av dess kommandon väntade på ett
godkännande). Det den säger om tester där är läst och räknat. Grindarna kör jag själv på varje
commit.

## Bilaga: de två granskningarna före ändringen

Gjorda mot `c169d95` av två agenter som inte skrev koden, den 4 december 2026. Det var de som ledde
till ändringen. Oförändrade.

### Granskning före frysning: version och sprites (D.1–D.3, SPEC-4.3.3–4)

Granskad: `c169d95`. Jag skrev inte koden.

**Bevis.**
- Läst: bilaga D och §4.3 i `SPEC.md`; tabellerna i `vy-abi`; `abi_doc.rs` och `docs/ABI-1.1.md`; `dl_sprite` i `vy-runtime/src/host.rs:899–963`; kodning och avkodning i `vy-dl`; ritregeln i `vy-render` (`raster.rs:825–990` och `1560–1600`, skuggaren `gl.rs:318–339`); testerna för de nio meningarna; granskning 0030 och commits `9875521`, `a037935`, `5ad912d`; och v0.3.2:s `manifest.rs`, `validate.rs`, `abi_check.rs` och `shell.rs`.
- Kört: `tools/spec_trace.py`: 172 av 172. `cargo test -p vy-abi -p vy-dl` i egen kopia: 29 + 20 gröna. Ett eget skript som jämför bilaga D:s tabeller, `docs/ABI-1.1.md` och `IMPORTS_1_1`/`ADDED_1_1`: importerna 33–37 och opkoderna 0x09–0x0B är lika på alla tre ställen, typerna stämmer med namnen, och fälten summerar till 28, 173 och 72 byte. `vy-dl` avkodar fälten i tabellens ordning (läst).
- En egen modell av SPEC-D.3.2 (f32 för kanterna, exakta heltal sedan): testets vittnen stämmer, (703, 776), (3446, 4089), (4352, 5485) och (−257, 143), och den andra räkneordningen ger 777.
- Inte kört: något i `vy-render`, `vy-runtime`, `vy-shell`, `vy-cli`. Allt om dem nedan är läst, inte prövat.

**Måste avgöras före frysningen**

1. **SPEC-D.2.2 säger en annan ordning än koden och testet.** Texten (`SPEC.md:387`): "`E_DL_FULL` när listan redan har 65 536 opkoder". Koden svarar `E_DL_FULL` också när listan inte har 28 byte kvar under 32 MB, och gör det före resursen (`host.rs:925`, `vy-dl/src/lib.rs:381`). Testet kräver det och hänvisar till just den meningen (`vy-runtime/src/tests.rs:1770–1778`: "room comes first (SPEC-D.2.2)"). Som texten står ger en nästan full lista med fel resurs `E_RESOURCE`; klienten ger `E_DL_FULL`. Meningen finns för att "en sida ser samma kod i varje klient". SPEC-D.5.3 och D.5.4 har rätt lydelse. Val: skriv D.2.2 som dem, "när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2)" – en rad, ingen kod – eller ändra kod och test. Efter frysningen går meningen inte att rätta.

2. **En 1.1-klient och en 1.2-sida vars manifest har ett nytt fält.** SPEC-4.3.3 (`SPEC.md:56`): "den visar då sidans `fallback` … och, med eller utan `fallback`, vilken ABI-version sidan kräver". Det håller bara om manifestet inte har något klienten inte känner. `Manifest::decode` avvisar okända fält och okända capability-namn (`vy-manifest/src/manifest.rs:719` och `:844`, SPEC-8.1.2), och det sker innan versionen jämförs (`vy-proto/src/fetch.rs:811`). Sidan blir då ett fel, utan reservtext och utan raden om nyare klient. Ljud är lovat till 1.2 och behöver en capability (princip 4): just det fallet. Testet (`vy-shell/src/lib.rs:4656`) prövar bara ett manifest med kända fält, öppnat som lokal fil. Val: (a) klienten tål okända fält när manifestets minor är nyare än dess egen, med kod och test före releasen; (b) lämna det, och skriv i SPEC-4.3.3 att löftet inte gäller ett manifest med nya fält. Det står inte i bilaga D, men det avgörs av den klient som släpps.

**Bör rättas före frysningen**

1. **SPEC-D.3.2 säger inte att `⌊16·v + ½⌋` räknas exakt.** Koden räknar exakt (`raster.rs:909–912`). Meningen före föreskriver f32 för kanterna, och den som räknar också det här i f32 får vartannat tal fel från 524 288 fysiska pixlar (2^19). Vittne: `x = −687879,125`, `w = 689123,5625`, skala 1,5, källbredd 8192: pixel 352 får kolumn 8180 (exakt) eller 8179 (f32). Likadant med kvoten: `(16·px + 8 − L) · sw` når 2^49 och slår runt i 32 bitar redan för en sprite 16 384 pixlar bred ur ett ark 8192 brett. Texten säger inte vilken bredd som krävs. Förslag: "räknat exakt i heltal; det ryms i 64 bitar". Så vitt jag kan läsa håller inget test den exakta räkningen över 2^19: modellen i `vy-render/src/lib.rs:1212` är exakt men når några tusen pixlar, och svepet i `raster.rs:2777` går långt men jämför koden med sig själv.
2. **SPEC-D.2.2 hänvisar till en gräns som ingen mening anger.** "när klientens minne för paketets avkodade bilder är fullt (SPEC-9.3.1)": SPEC-9.3.1 nämner inget bildminne. Talet, 256 MiB, står bara i koden (`vy-render/src/image.rs:13`, "Host policy, not ABI"). Två klienter med olika tal ger samma sida olika svar. Skriv talet i en mening som hänvisningen kan peka på, eller säg i D.2.2 att gränsen är klientens egen.
3. **Listningen som ska låsas är tunnare än 1.0:s.** `docs/ABI-1.1.md` har inte `dl_mesh.flags` (1, 2, 4), inte 3D-lagrets gränser och inte de 172 och 72 byte som `dl_scene` och `dl_mesh` läser; allt finns i `vy_abi::m3`. En SHA-256 över filen märker alltså inte om de ändras. 1.0-listningen har en tabell "Gränser". Kolumnen Grupp pekar dessutom på SPEC-D.5.1 för `m3_drop` (ska vara D.5.2) och D.4.2 för `dl_scene`/`dl_mesh` (D.5.3, D.5.4), `abi_doc.rs:445–448`. Rätta före låsningen; efteråt är filen byte för byte fast.
4. **`spec:`-commiten har mer att byta än statusraden.** Stycket på `SPEC.md:373–374` ("ABI 1.1 är under arbete: bilagan får ändras tills den fryses …") ska bort; testet `an_abi_that_is_not_frozen_is_not_released` (`abi_doc.rs:583`) kräver det i dag och ska ersättas av en låsning av listningen; listningens huvud säger "**Inte fryst**" (`abi_doc.rs:426`); `CLAUDE.md:24` säger att 1.1 är "`dl_sprite` och `SPRITE`", men bilagan har fem importer och tre opkoder. Ingen numrerad mening säger att 1.1 är fryst (SPEC-5.3.5 nämner bara 1.0); en ny SPEC-D.1.2 vore platsen.

**Till kännedom**

1. **De numrerade meningarna i D.1–D.3 är rena:** inget "provisoriskt", "tills", "under arbete" eller "förslaget", och ingen platshållare. I förbifarten, i den andra granskarens del: SPEC-D.4.5 "Talet 8 är provisoriskt … gäller tills referensmaskinen (§13) är mätt" (`SPEC.md:409`), SPEC-D.7.4 vilar på "regel 7 i `docs/3d-lager/README.md`", och D.4 börjar med "Förslaget".
2. **Versionsfallen är avgjorda och prövade, utom punkt 2 ovan.** 1.1-klient och 1.0-sida: körs och får `abi_minor` 1 och 101 (D.1.1). 1.2-sida: avvisas, reservtext och rad. "1.0" som importerar `dl_sprite`: avvisas. "1.1" utan nya importer: körs. Tester: `spec_4_3_4_a_module_imports_only_what_its_abi_has` (runtime), `spec_4_3_4_the_client_holds_a_module_to_its_manifest` och `spec_4_3_3_a_page_for_a_newer_client_shows_its_fallback_and_says_so` (shell).
3. **De släppta 1.0-klienterna (v0.3.0–v0.3.2) prövar bara major** (`v0.3.2:crates/vy-manifest/src/validate.rs:508`; `runs_on` används bara i tester). En sida med "1.1" som importerar `dl_sprite` avvisas som "unknown import vy::dl_sprite (SPEC-5.2)" och visar sin reservtext (`v0.3.2:crates/vy-shell/src/shell.rs:2299`), utan rad om version. En sida med "1.1" och bara 1.0-importer **körs**, med `abi_minor` 0. SPEC-4.3.3:s "En klient avvisar" gäller alltså inte dem. Ofarligt för 1.1, där allt nytt ligger bakom en import, men det är en regel för all framtid: varje tillägg i 1.x måste ligga bakom en ny import. Skriv det i §4.3, som inte är fryst.
4. **De tre svagaste testerna.** (a) SPEC-D.1.1, "ger `abi_minor` 1 till `vy_init`": ingen testmodul ser på argumentet, och `abi_version()` jämförs med konstanten, inte med 101, i `spec_5_2_1_exit`. Att klienten gav manifestets minor i stället för sin egen (`vy-runtime/src/lib.rs:578`) skulle inget test märka. (b) SPEC-4.3.3 i `vy-manifest` (`lib.rs:1473`) prövar att manifestet godkänns och `runs_on`, som ingen klientkod anropar; det riktiga testet är skalets, med lokal fil. (c) SPEC-D.2.2:s "avviker från manifestets mått" och "minnet är fullt" prövas inte genom `dl_sprite`, bara fel id och en fil som inte är en bild (`tests.rs:4673`); fullt minne prövas i cachen (`vy-render/src/lib.rs:495–507`).
5. **Vad 1.2 kan bygga på.** Okända bitar i `flags` avvisas både av `dl_sprite` (`E_ARG`) och av den som ritar, så bit 2–7 kan få mening senare. Men SPEC-4.3.4 ser bara importer: en sida som använder en ny bit kan fortfarande säga "1.1", och `check-abi` ser det inte. 0x07 och 0x08 är reserverade för alltid genom den frysta SPEC-C.1.1; skälet står i bilaga C:s tabell (`LINE` och `SHADOW` utgick), och det kostar inget, 0x0C–0xFE är lediga. `SPRITE` har inget ledigt fält: toning eller vridning kräver en ny opkod.
6. **Det texten avgör genom att tiga.** `dl_sprite` med NaN eller negativ `w` returnerar 0 och lägger en `SPRITE` som inte ritar något (D.3.4). Blandningen "som för `IMAGE`" är inte bestämd till biten; valet av källpixel är det. Vad en `SPRITE` kostar i rasterbudgeten (16 per pixel) står inte i texten och kan ändras efter frysningen, till skillnad från 3D-lagrets kostnad i D.4.1. D.2.2 lutar sig mot SPEC-6.1.6, 6.5.1 och 9.3.2, som inte är frysta.
7. **Gammal text:** `docs/notes/abi-1.1.md:12` ("`MESH` är inte med") och `:31` ("152 av 152"; i dag 172); §15 lovar `fallback` som hel sida "i 1.1".

**Rättningarna efter 0030.** De håller, så långt läsning räcker. Spec-rättningen (`9875521`: formeln för halvor, summan före produkten, gränsen 2^31) stämmer med koden och med min egen räkning av vittnena. `vy-dev build` vägrar nu (`build.rs:201`, test `:408`). Självprovet går till dukens 16 384 pixlar och förbi 2^31, ett oprövat kort ritar sprites på processorn, och loggraden säger utfallet (`vy-shell/src/gl.rs:343`); läst, inte kört. Skadespårningen byter ruta eller spegling, en i taget (`renderer.rs:1267`); `dl_sprite` med tom rektangel och fel resurs prövas; spärren står i tre arbetsflöden och ett test binder orden. Två saker blev kvar: samma commit lade till hänvisningen till SPEC-9.3.1 som inte säger det (bör 2), och uppföljningen `5ad912d` flyttade platskontrollen först utan att ändra texten (måste 1).

**Inte kontrollerat.** Inget test i `vy-render`, `vy-runtime`, `vy-shell` eller `vy-cli` är kört, och inga mutanter; det jag säger om svaga tester är läst. GL-vägen på ett kort. D.4–D.7 utöver tabellerna. SDK:ts mock. De släppta binärerna är inte körda, bara källan vid taggen v0.3.2 läst. Hotanalysen är inte läst om.

**Rekommendation.** Frys efter måste 1 (en rad i SPEC-D.2.2) och ett beslut i måste 2. Ta bör 1–4 i samma `spec:`-commit: efter frysningen kan D.2.2 och D.3.2 bara få tillägg, inte rättas. D.1–D.3 är i övrigt färdiga att frysa: text, tabeller, listning och kod säger samma sak. Om D.4–D.7 inte är det, är valet att flytta dem till 1.2 hellre än att frysa en mening som säger "provisoriskt".

### Granskning före frysning: 3D-lagret (D.4–D.7)

Granskad: `c169d95`. Jag skrev inte koden. Inget är kört: allt är läst.

**Bevis.** Läst: `SPEC.md` rad 368–447 (de 20 meningarna D.4.1–D.7.8), hela `crates/vy-render/src/scene3d.rs` (2 201 rader: referensen och 28 tester), `model.rs`, `vy-runtime/src/host.rs:966–1116` och dess tester (`tests.rs:4840–5075`), `vy-dl/src/lib.rs:136–470` och `1262–1416`, budgeten i `raster.rs:60–91` och `2084–2175`, `docs/3d-lager/README.md`, hotanalysen, `docs/notes/3d-lager.md`, fynden och "Efter granskningen" i 0034–0037, 0038–0044 genom sökning, `tassar-15.md` och `EXEMPEL.md`. `python3 tools/spec_trace.py`: 172 av 172, men den prövar bara att ett id står nämnt i någon fil.

**Måste avgöras före frysningen**

1. **Avgiftens tal (SPEC-D.4.5).** "Talet 8 är provisoriskt … och gäller tills referensmaskinen (§13) är mätt."
   - De två talen (4 per byte, 8 per triangel) är de enda avgifterna i hela specen. Ordet "bränsle" står bara på `SPEC.md:198` och `:409`, och enheten finns bara i koden (`vy-runtime/src/lib.rs:44`). Alla andra avgifter är klientens egna och får ändras (`lib.rs:70–91`).
   - Talet är både trångt och löst. Hopp 3D:s 755 415 trianglar kostar 6,0 M, 75 % av en bildruta, och på 11 av 24 banor lämnas upp till 143 000 trianglar bort (`EXEMPEL.md:467`). Samtidigt tar klientens egen räkning (`charge`) 12 ms för samma bild på två kärnor, alltså 16 ns per triangel mot 8 betalda (`docs/notes/3d-lager.md`, steg 8).
   - Val: (a) stryk talen ur D.4.5 och säg bara *vad* som debiteras; talen blir klientens, som övriga avgifter. (b) Bestäm 4 och 8 för alltid, stryk meningen och definiera bränsle. (c) Vänta på mätningen. **Jag föreslår (a).**
2. **Gränsen 0,5 % (SPEC-D.7.7).** "Ett grafikkort får rita lagret så att högst 0,5 % av fönstrets pixlar skiljer mer än 16 av 255."
   - README säger själv att gränsen är grov och "ska skärpas" (`docs/3d-lager/README.md:44–46`): hela figuren är mindre än 0,5 % av bilden. Mätt: RTX 2080 Ti 0,001 %, Mesa 0,007–0,010 %. Inget kort från AMD eller Intel och ingen Mac (`docs/notes/abi-1.1.md:220`). Fynd 4 i 0034 väntar fortfarande på ägaren.
   - Efter frysningen kan talet varken skärpas eller lättas. En sida kan inte se pixlar, så talet är ett mått för konformansen, inte ABI.
   - Val: (a) flytta talet till §12.2, som inte är fryst, och låt D.7.7 peka dit. (b) Frys 0,5 %. (c) Skärp till 0,1 % nu, utan att veta vad andra märken når. **Jag föreslår (a).** Stryk också "`vy-render`" ur meningen: koden får skrivas om.
3. **SPEC-D.7.8 fryser klientens eget val.** "Debiteras det mer fylls lagrets yta med `clear` …"
   - Sidan märker ingen skillnad (samma rapport), så det är inte ABI. Fryst betyder det att ett fönster utan grafikkort *måste* lämna bort ett tungt lager, också när processorerna blir snabbare.
   - Båda 3D-sidorna är tyngre än gränsen. macOS har ingen GL-väg (`docs/notes/3d-lager.md:180–182`, `EXEMPEL.md:491`): **en Mac-klient som släpps nu visar varken Hopp 3D:s eller Tassars värld.**
   - Val: (a) flytta meningen till §11.3. (b) Skriv "får lämna bort" så att gränsen blir ett golv. (c) Frys som den står. **Jag föreslår (a).**
4. **Pekare till en fil som får ändras.** Rubriken i D.4: "Förslaget, reglerna och facit som lagret ska rita står i `docs/3d-lager/README.md`", och SPEC-D.7.4: "Ljuset per pixel är regel 7 i `docs/3d-lager/README.md`, med …".
   - De skiljer sig inte i sak i dag: formeln i regel 7 är densamma som D.7.4 skriver ut, och `README.md:12` säger att `SPEC.md` gäller. Men README är inaktuell: `:3–6` säger att taket, Hopp 3D och GL-vägen är kvar att bygga, `:173` att budgeten "inte är bestämd".
   - Förslag: stryk "regel 7 i … med" ur D.7.4 (formeln står redan där), skriv om rubriken så att README är bakgrund, och rätta README. Raden `SPEC.md:373–374` ("under arbete … tills den fryses") måste skrivas om i frysningens commit.
5. **Referensdatorn är inte mätt, och D.7 kan aldrig lättas.** Varje grafikkort ska för alltid rita fyra prover per pixel, en skuggkarta på 2048² och 3 × 3 uppslag; måttet i D.7.7 tillåter inte färre. `README.md:170–171`: hur fort det går på en bärbar med inbyggd grafik "är inte mätt".
   - Val: kör 3D-provet (Windows-zipen finns) på en dator med inbyggd grafik före frysningen, eller frys utan att veta. **Jag föreslår att mäta: det tar minuter och är grunden för punkt 1 och 2.**

**Bör rättas före frysningen** (texten avgör inte, koden gör; en mening var i ett `spec:`-commit, med test)

6. **Bildens riktning och alfa (D.7.3).** Texten säger inte var (u, v) = (0, 0) ligger eller vad alfa gör. Koden räknar v från bildens översta rad med texelns mitt på en halv (`scene3d.rs:472`) och kastar alfa (`:459–466`, `gl3d.rs:118`). En annan klient kan vända varje bild och ändå följa texten. Inget enhetstest håller det (`:1858` är bara `assert_ne`). Skriv också att "ingen bild" är färgen 1 (`:989`).
7. **"Riktningen mot ögat" (D.7.4).** Koden lägger ögat i −Rᵀ·t (`scene3d.rs:552–556`, samma i `gl3d.rs:600`). Det stämmer bara när `view` är en ren vridning, och D.6.1 tillåter vilken matris som helst. Skriv formeln.
8. **64 enheter per opkod (D.4.1).** Koden debiterar 64 för `SCENE` och 64 per ritad `MESH` utöver rutorna (`scene3d.rs:245`, `:337`), och testet låser det (`:1628`). Texten nämner det inte. Det avgör var listan kapas och gränsen i D.7.8. Fynd 6 i 0035 fick aldrig svar.
9. **Id efter 2^31 − 1 (D.5.1).** `m3_model` returnerar `id as i32` (`host.rs:983`) och stannar först vid `u32::MAX` (`model.rs:128`). Från 2^31 ser ett id ut som en felkod, modellen lever och går inte att släppa. Bara en illvillig sida når dit (minst 200 bränsle per uppladdning). Skriv `E_QUOTA` vid 2^31 − 1 givna id; en rad kod.
10. **`near` saknar golv (D.6.1).** Svaret på 0037 fynd 6 ("multipliceras bara") stämmer inte: x delas med `e.z`, som kan vara `near` (`scene3d.rs:145`, `:932`). `near` = 1e-38 ger oändliga fönsterkoordinater. Referensen klarar det (`:695`, `:812`), men texten säger inte vad rutan kring ett sådant hörn är. Kräv `near` ≥ 2^-20, och skriv att en polygon med ett hörn som inte är ändligt inte ritas.
11. **"Varje mängd nedan är ett `f32`" (`SPEC.md:438`) stämmer inte för referensen**: kanter, plan, solens matris och normalmatrisen räknas i f64 (`scene3d.rs:5–7`), och `powf` och `log2` (`:1034`, `:987`) kommer ur plattformens bibliotek. D.7 säger inget om ordning eller sammanslagen multiplikation, som D.3.2 gör.
    - Konformansen räknar varje pixel som skiljer alls, gräns 0,1 % (`image.rs:533`). Min uppskattning, inte mätt: en sista bit vänder 0,01–0,1 % av pixlarna. En andra mjukvaruklient ligger alltså nära gränsen.
    - Förslag: lås inte ordningen. Låt måttet för grafikkort (punkt 2) gälla varje annan implementation, och skriv om raden.

**Till kännedom**

12. **Okända flaggor nekas: ja.** `host.rs:1100` (`E_ARG`), `vy-dl/src/lib.rs:291` och `scene3d.rs:65` (ritas inte), med tester. Reserverat och måste vara 0: bara hörnets fjärde färgbyte (`model.rs:65`). `MESH` har fem lediga bitar. `SCENE` har varken flaggor eller reserverat fält, och modellens huvud har ingen version.
13. **Kan komma senare under nya nummer (bra):** genomskinlighet eller urklipp efter bildens alfa, närmaste granne, klämd bild och bortvända sidor som bitar 3–7 i `MESH`; fler ljus som ny opkod (den måste stå efter alla `MESH`, eftersom D.4.2 binder `dl_mesh` till "`SCENE` eller `MESH`"); skelett och instanser som nya importer; ljud är skilt.
14. **Kräver både ny scenopkod och ny mesh-import (dubblering, ingen ändring):** delad skärm eller ritruta (Tassar är för två), ortografisk kamera, en andra `SCENE`, 2D under 3D.
15. **Vore en ändring av fryst text (ånger):** varje tal. Bild högst 1024, kvadratisk 2-potens; 4 096 `MESH`; 1 000 000 trianglar och hörn; 64 MiB; 65 536 hörn (u16-index); skuggkarta 2048; fyra prover; 2,8 och 1/1000. Större kräver nya importer.
16. **D.4.1 tvingar varje klient att räkna alla hörn på processorn varje bild**, också med grafikkort: 7,7–12 ms på två kärnor för Hopp 3D. Ägarens dator: verktyget finns sedan 0038, inget tal står i dokumenten.
17. **Budgetarna som de levs.** Inget i D.4.3–D.4.4 är trångt: facit använder 106 av 4 096 `MESH`, 755 000 av 1 M trianglar och 507 000 av 1 M hörn. Rutregeln i D.4.1 är hård mot långa sneda trianglar och skuggkastare: Tassar når 72 % av rasterbudgeten med 17 000–43 000 trianglar och har delat väggar och stängt av skuggor för det (`EXEMPEL.md:636–638`). Budgetens storlek är klientens (`raster.rs:74–91`) och kan höjas efteråt; vikten 1 : 1 mellan pixel och texel kan det inte.
18. **De fem svagaste testerna** (regeln kan brytas utan att ett namngivet test faller; bara guldbilderna håller emot):
    - D.7.4 himmel och mark: alla tester har `sky` = `ground` = 0,25 och n.y 0 eller 1 (`scene3d.rs:1164–1165`). Vilka vikter som helst med summan 1 går igenom.
    - D.7.5 talen 2,8 och 1/1000: inget test har en `MESH` som både kastar och tar emot skugga (`:1429–1462`, `:1933`).
    - D.7.3: blandningen mellan två storlekar körs aldrig (2 × 2-bild, λ = 1 är redan minsta, `:1857`). Det lutande golvet med bild som 0034 och 0035 bad om finns inte.
    - D.5.1, D.5.3, D.5.4 "i den här ordningen": inget fall har två fel samtidigt (`tests.rs:4849–4975`), så två prövningar kan byta plats.
    - D.7.7: 0,5 % hålls bara mot Mesa (`vy-shell/tests/gl.rs:1265`), aldrig mot ett riktigt kort i en grind. (Därtill D.7.6: en enda pixel mitt i bilden, där `e.z` och avståndet är lika.)
19. **Smått.** `round` i D.7.2 säger inte vart en halva går. D.4.5 säger inte att de 8 per triangel bara tas när `dl_mesh` lyckas (`host.rs:1109`). "Topp-vänster … räknat uppåt" i D.7.5 kan läsas på två sätt.

**Fynd ur tidigare granskningar som skulle vara klara före frysningen.**
- 0034 fynd 3 (D.7 lämnar val åt koden): klart för de val som nämndes. Nya val står i punkt 6–11.
- 0034 fynd 4 (0,5 %, ägarens beslut): **öppet.** Inget beslut och inget andra märke. Se punkt 2.
- 0034 fynd 5: arbetsflödet klart (`koncept3d.yml:21–27`). Testerna delvis: det lutande golvet med bild saknas.
- 0035 fynd 3, resten: klart utom samma golv. Klippningens ordning är otestad med granskarens goda minne.
- 0035 fynd 6 (D.4.1 räcker inte för en annan klient): **öppet**, aldrig besvarat. Se punkt 8.
- 0036 fynd 5 (ett sätt att ladda upp): klart, `upload_bytes` finns inte kvar i vy-sdk.
- 0037 fynd 1: beslutat, blev SPEC-D.7.8 (se punkt 3). Fynd 2: klart (`gl3d.rs:692`). Fynd 4: klart, de tre testerna finns (`vy-runtime/src/tests.rs:4985`, `vy-sdk/src/tests.rs:1722`, `vy-shell/src/lib.rs:779`).
- 0037 fynd 3: buffertarna klart (`scene3d.rs:1082`). Bildernas mindre storlekar räknas fortfarande inte mot cachens gräns; det är beskrivet (1,25 gånger) i stället för rättat.
- 0037 fynd 6: golvet för skuggan klart, `near` inte (punkt 10). Fynd 8, `charge` på ägarens dator: **öppet**, inget tal.

**Inte kontrollerat.** Inget är byggt eller kört. Grafikprogrammen i `gl3d.rs` är bara genomsökta, liksom vy-sdk, mocken, `modules/hopp3d` och `modules/tassar`. Jag vet inte om 3D-fallens guldbilder går igenom på macOS och Windows i CI. Uppskattningen i punkt 11 är räknad, inte mätt. D.1–D.3 har den andra granskaren.

**Rekommendation.** **Frys efter** punkt 1–4 (tre tal flyttas ur bilagan och två pekare stryks: ett `spec:`-commit, ingen kod ändrar beteende) och punkt 6–10 (fem meningar, en rad kod för 9 och en regel till för 10), helst också efter mätningen i punkt 5. I importernas signaturer och opkodernas byte fann jag inget att ångra: de kan frysas som de står.
