# Grenen racet-sno – Arena 33: Lavinen, Racets andra bana

Granskad: `3497ccb..1a41741`, fem commits ovanpå main (`78e9c9e`): `3497ccb` (reglerna, banan och
skidorna), `d770c22` (stenarna i dalen), `b6eb1fe` (sidan), `46593fc` (bilderna) och `1a41741`
(dokumenten). Jag skrev inte koden och har inte ändrat i den. Mina prov körde jag i en kopia av
reglerna utanför förrådet; inget test av mig ligger på grenen.

**Dom.** Slå ihop när fynd 1 är rättat. Det du bad om finns: en bana i snö med skidor och en
släde bakom, åtta meter upp, en bro av is över den nedre filen, en klyfta att hoppa över, tre
hårnålar ner och en tunnel i S med genväg. Resten är Racet som förut: sex slädar med två på var,
åtta varv, byte varje varv, drönare, störsändare och butik. Virveln går som förut. Storleken,
rummets bränsle och alla tester håller. Men:

- **Bör, blockerar:** Klyftan kräver inget hopp. En boostplatta ligger tvärs över krönet strax
  före kanten, och den som kör över den flyger över klyftan av sig själv. Den som hoppar för
  tidigt faller ner (fynd 1).
- **Ditt beslut, inga fel:** de sex öppna punkterna i anteckningen (fynd 2–6).
- **Liten:** testet av hur ofta en spelare vinner sitter på gränsen (fynd 7).

**Vad ändrades.** Racets regler läser nu sin bana ur kartan (`race::Track`) i stället för ur
Virveln, och en ny karta, Lavinen (`lavinen.rs`, skriven av `tools/lavinen.py`), har ett eget spår
med skidor, en klyfta som slår ut och ramper som gör skidorna snabbare nerför och långsammare
uppför. Sidan ritar skidor, släde, is i stället för olja och tema 13, och tråden är version 31.

**Spec-id som berörs.** Inga ändras.
- SPEC-4.1.4: `arena.wasm` är 7 351 649 byte, byte för byte som författarens. Det är 48 351 byte
  under taket 7 400 000.
- SPEC-12.2.4: de tolv nya fallen kostar 59–85 % enligt författaren. Jag har inte mätt det.

**Risk.** Fynd 1 möter varje spelare varje varv: klyftan, banans kännetecken, straffar bara den som
hoppar för tidigt. Under storlekstaket finns 0,65 % kvar (1 % efter Virveln): nästa bana får inte
plats utan att något krymper.

**Bevis.**

- **Tester:**
  - Reglerna: 522 gröna och 8 ignorerade, både med `fine` i arbetsytan och ensamma. Inget
    `#[ignore]` har lagts till eller tagits bort. Av de 12 nya är alla gröna.
  - Sidan: 360 gröna och 2 ignorerade (3 nya).
  - fmt är rent i roten och i Arena. clippy för wasm32 och clippy med `--all-targets`, båda med
    `-D warnings`, är rena. `tools/spec_trace.py`: alla 297 id spårade.
- **Rummet:** jag byggde om `arena.wasm` och regelmodulen med `tools/build_modules.sh arena`. Båda
  blev byte för byte som författarens. `vy-room`s 24 Arena-tester är gröna mot dem.
  - Det dyraste anropet: 7,65 miljoner bränsle på Lavinen och 7,65 på Virveln (gränsen i testet är
    10).
  - Att komma ikapp 10 s på Lavinen: 28,7–29,9 miljoner av 100 (testet kräver under 40, och det är
    inte ignorerat). Virveln: 27,9–29,0.
- **Konformans:** inte körd av mig, se nedan. De tolv bilderna finns, och jag har tittat på tre
  (`lavinenslador`, `lavinenpassagerare`, `lavinenklyftan`): åkare med stavar, en släde i samma färg
  bakom med passageraren i, och klyftan med röd och vit kant.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: ingen ny import, bara en ny version av tråden.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Det ägaren bad om | Ja: snö, skidor, släde bak, nivåer (0, 2, 4 och 8 m), hopp och höjd. Samma koncept som Virveln: 8 varv, 6 slädar, byte varje varv, drönare, störsändare och butik (gruppen heter Släden, oljan heter is). Men hoppet behövs inte (fynd 1). |
| Virveln som förut | Ja. Inga guldbilder har ändrats, tolv har tillkommit. I de 100 fall som har rummets svar inspelade skiljer bara första byten (versionen, 30 till 31). I Virvelns nio fall tillkommer två byte per cykel, och alla sex är 1000: takten, som alltid är 1 på cyklar. Allt annat i svaren är byte för byte detsamma. Bottarnas nya slags punkter finns inte på Virvelns linje, och skidornas takt räknas bara på en bana med skidor (grönt test). |
| Trådversionen | 31 överallt: `wire::VERSION`, `ci.yml` och `windows-prov.yml` (" 31 0" och texten), och testerna i `tests2` och `review_0103`. Inget " 30 0" finns kvar. `vy-room`s test som jämför arbetsflödena med versionen är grönt. |
| Rummets kostnad | Testerna finns, är inte ignorerade och är gröna. Siffrorna under Bevis stämmer med författarens. |
| Storlek | 7 351 649 byte, ombyggd och jämförd byte för byte. Regelmodulen 1 237 316 byte. |
| Bildbudget | Inte körd. `vy-cli` i `vy-p7` är byggd 14 december av källor som skiljer sig från grenens i 127 filer. Ingen nyare release-build fanns. |
| Namn, Hopp och 3D-facit | Namnen är svenska ord: Lavinen, Backen, Krönet, Isbron, Klyftan, Serpentinerna, Toppen, gruvgången, gruvtull. Inga varumärken. `modules/hopp` och `docs/3d-lager/facit` är orörda. |
| Frysta delar och beroenden | `SPEC.md`, `docs/SPEC-fryst.txt` och `docs/ABI-*` är orörda. Inga `Cargo.toml` eller `Cargo.lock` har ändrats. |
| Generatorn | `tools/lavinen.py rust` skriver exakt dagens `lavinen.rs`. |

## Fynd

**1 (bör, blockerar). Klyftan kräver inget hopp.**

- Krönets sista boostplatta ligger vid x −34 till −31 m och täcker filen från kant till kant, utom
  0,4 m på var sida. Kanten är vid x −38, alltså 4–7 m efter plattan. En platta ger boost i 1,1 s.
- Jag lät en människa köra västerut längs krönet från x −25 utan att hoppa, i fem spår tvärs över
  filen. Alla hade boostens takt vid kanten och landade på hyllan fyra meter ner.
- Den som startade efter plattan (x −36) föll ner. Den som hoppade vid x −29 flög över plattan,
  fick ingen boost och föll ner.
- Den som gör som du ville, och hoppar, straffas alltså om den hoppar för tidigt. Den som inte
  hoppar straffas aldrig.
- Författarens tester missar det: ett prövar marken utan plattor, och ett annat ställer cykeln
  direkt i klyftan. EXEMPEL.md och anteckningen säger att den som kör över kanten utan att hoppa
  faller ner. I ett lopp gör den inte det.
- Rättning: ta bort plattan från krönet, eller flytta den minst 20 m före kanten så att boosten
  har tagit slut där, eller till hyllan efter klyftan. Räkna sedan igen hur ofta bottarna faller.
- Test att lägga till: en cykel som kör längs krönet över plattan utan att hoppa hamnar i klyftan.

**2 (ditt beslut). Varvet är 41 s, och ett lopp tar 5,5 minuter.** Inget fel. Lopp avgörs ändå
efter tio minuter, så det finns marginal. Jag skulle behålla åtta varv, eftersom du bad om samma
koncept, och korta först om det känns segt när du spelar.

**3 (ditt beslut). Passagerarens öga sitter över åkarens huvud, men släden ritas bakom.** Inget
fel. En passagerare kan inte träffas, så ingen blir skjuten där den inte syns. Det enda som skiljer
är att skotten ser ut att komma från åkaren i stället för släden. Sänks ögat ner i släden skymmer
åkaren sikten. Behåll som det är.

**4 (inte den här grenen). Fjällets skidor låter fortfarande som cykeldäck.** Snöljudet gäller bara
racet. Rätt att inte röra Fjället här; det kan bli en egen liten ändring.

**5 (ditt beslut). Genvägen sparar 0,9 s betald och kostar 0,5 s och 30 i skada obetald.** Inget
fel. Den följer regeln från granskning 0117: obetald är långsammare än S:et. 0,9 s av ett varv på
41 s är ungefär lika mycket som Virvelns 0,5 av 27. Tullen täcker hela gruvgången, så ingen kör
förbi den.

**6 (ditt beslut). 2 av 8 vunna lopp mot 4 av 8 på Virveln är slumpen.** Jag körde samma spelare i
40 lopp per bana (frö 20–59): Lavinen 25 av 40 och Virveln 23 av 40. Frö 20–27 råkar vara dåliga
på Lavinen. Inget fel, och ingen anledning att ändra bottarna.

**7 (liten). Testet av vinster sitter på gränsen.** `a_player_wins_some_races_on_lavinen` kräver
minst 2 vinster av 8 och får exakt 2. Det håller, för reglerna ger samma resultat varje gång. Men
nästa ändring som flyttar ett enda lopp fäller det, fast inget är fel. Förslag: 40 frön och en
gräns kring 15. Det tar under två sekunder.

Att Lavinen inte har någon förgrening som Virvelns bro och tunnel är ett val, inget fel.

## Det jag inte prövade

- Konformansen och bildbudgeten för de tolv nya fallen och för Virvelns gamla. Virvelns bilder är
  oförändrade, och författaren säger att alla Arenas fall går igenom.
- Fönstret, GL-vägen, macOS och Windows. Jag spelade inte och hörde inte ljuden.
- Om släden ritas genom väggen i hårnålarna och i S:et.
- `cargo test --workspace` i roten och prestandagrinden. Arenas arbetsyta och `vy-room`s
  Arena-tester körde jag helt.

## Rekommendation

- Rätta fynd 1 och lägg till testet. Mät bottarnas fall i klyftan igen.
- Fynd 2–6 kan stå som de är tills du har spelat banan.
- Fynd 7 kan följa med eller vänta till nästa vända.

## Efter rättningen

Granskad: `ba2c9d1` (reglerna) och `39e3f45` (dokumenten) ovanpå granskningssidan, efter att
grenen flyttats till main `b180f8a`.

**Ny dom.** Slå ihop. Fynd 1 är rättat: krönet har ingen boostplatta längre. Plattan ligger på
hyllan efter klyftan, och racinglinjens boostpunkt har flyttat till första benets topp. Fynd 7
är också rättat. Fynd 2–6 väntar på att du spelar banan.

- **Mitt eget prov, igen:** samma ritt västerut längs krönet i fem spår tvärs över filen.
  - Utan hopp har åkaren sin egen takt (1 500) vid kanten och faller ner i klyftan, i alla fem
    spåren.
  - Med ett hopp 0,7 m eller 1,5 m före kanten landar den på hyllan fyra meter ner, i alla fem.
  - Krönets plattor är borta. De fyra som finns ligger i backen, på hyllan och i norra dalen,
    långt från kanten.
- **De nya testerna:** `only_a_jump_takes_a_bike_over_the_gorge` och
  `the_pad_past_the_gorge_boosts_who_has_landed` är gröna och inte ignorerade. Bottarnas test
  kräver nu sex lopp och högst ett fall per tio vägar över klyftan. Testet av vinster kör 40 lopp
  och kräver 15.
- **Bilderna:** bara `lavinenklyftan` har ritats om. De andra elva bilderna från Lavinen är byte
  för byte som före rättningen, och Virvelns och alla andra är som på main.
  - Jag körde rummets ögonblick igen för Lavinens tolv fall och Virvelns nio med de rättade
    reglerna. Alla svar är byte för byte de som står i `cases.toml`.
- **Tester och grindar:** reglerna har 524 gröna och 8 ignorerade, både med `fine` och ensamma.
  Sidan har 360 gröna och 2 ignorerade.
  - fmt är rent i roten och i Arena, och båda clippy-körningarna är rena. `spec_trace.py` är grön.
  - `tools/lavinen.py rust` skriver exakt dagens `lavinen.rs`.
- **Storlek och rummet:**
  - `arena.wasm` är ombyggd och fortfarande 7 351 649 byte. Regelmodulen är 1 237 316 byte.
  - `vy-room`s 24 Arena-tester är gröna. Det dyraste anropet på Lavinen kostar 7,50 miljoner
    bränsle. Att komma ikapp 10 s kostar 27,7–31,1 miljoner av 100.
- **Liten rest:** anteckningen säger på ett ställe att cyklarna kom över klyftan 271 gånger och
  på ett annat att bottarna föll 5 gånger av 276. Det ändrar inget.
- **Fortfarande inte prövat:** konformansen och bildbudgeten, av samma skäl som förut.
