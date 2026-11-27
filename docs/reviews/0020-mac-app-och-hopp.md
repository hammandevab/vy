# Granskning 0020 – Hopp (exempelsidan) och Vy.app för Mac

Gren `m5/integration`, commit `820af51`, `a03235f`, `d326e9b`, `dce0983`. Granskat: `modules/hopp/src/`
(alla fyra filerna, hela), de fem `hopp-*`-fallen och två av guldbilderna, avsnittet "Hopp" i
`docs/EXEMPEL.md`, `tools/macos_app.sh`, `tools/macos_smoke.sh`, `tools/macos/`,
`.github/workflows/macos-app.yml`, Mac-delarna av `release.yml` och `tools/build_release.sh`,
`docs/MAC.md` och artefakterna från körning 46033991572 i `/tmp/mac/`. Granskaren skrev ingen av
koden och har ingen Mac.

Två commit kom till medan jag granskade: `6c008f9` (nytt tangentskript) och `70a8bc4`
(noteringar, en ny rad i `docs/MAC.md`). Tangentskriptet har jag läst som det står efter
`6c008f9`, och ändringen i `docs/MAC.md` som diff. För att bedöma den nya raden har jag också
öppnat spelets bilder från körning 46041834222 (`dce0983`, det gamla skriptet; `/tmp/mac2/`) och
46044444972 (`70a8bc4`, det nya; `/tmp/mac3/`).

**Rekommendation.** **Klar efter U2** i uppföljningen sist på sidan: en mening om fyrens
ritordning är felvänd i två filer. Ändrad efter uppföljningen: de tre rättelserna nedan är
gjorda i `0f47e9e` och `f7d91ec`, och de nya reglerna höll för 5,6 miljoner egna slumpade steg.
Den första rekommendationen var **klar efter tre rättelser i text:**

1. Talet 163 stämmer inte (fynd 2).
2. "Exakt för lådor längs axlarna" behöver sitt förbehåll (fynd 3).
3. `docs/MAC.md`: första starten efter en hämtning och macOS 11–14 hör hemma under "Inte prövat"
   (fynd 4).

Spelets regler höll för allt jag prövade: 2,4 miljoner slumpade steg utan att figuren en enda
gång kom in i eller igenom en plattform. Ritordningen har ingen ring någonstans jag letade. Det
som återstår i spelet är två val för ägaren (fynd 1 och 5) och tester som vaktar mindre än de
ser ut att göra (fynd 9). På Mac visar bevisen det tabellen i `docs/MAC.md` säger. I den senaste
körningen landar tangentskriptet figuren på första plattformen på båda maskinerna, men med liten
marginal: i körningen före gav ett och samma skript två olika spel, och startprovet blev grönt
för båda (fynd 6).

**Vad ändrades.** En ny exempelsida, `modules/hopp`: ett litet plattformsspel i 3D med 16
plattformar och 12 mynt, 24 nativa tester och fem konformansfall. Och klienten paketerad som
`Vy.app` för Mac: två skript, ett nytt arbetsflöde, ett tillägg i releasen och `docs/MAC.md`.
Ingen klientkod är ändrad.

**Spec-id som berörs.** SPEC-2.1.5, SPEC-5.1.2, SPEC-5.2.2, SPEC-5.2.6, SPEC-5.3.3, SPEC-6.2.2
och SPEC-C.1.2 (modulens kommentarer och tester), SPEC-12.2.4 (påståendet i `conformance.rs` som
gick från ett fall till två), SPEC-12.3.1 och SPEC-9.7.1 (releasen). Ingen normativ mening och
inget i ABI:t är ändrat: commitens fillistor rör varken `SPEC.md` eller `crates/vy-abi`.

**Risk.** Hopp är en exempelsida utan capabilities; ett fel stannar i sidans sandlåda. Det som
drabbas är intrycket (sidan finns för att visa flytet) och förtroendet för det dokumentationen
lovar. Mac: ett fel i de nya Mac-stegen stoppar releasen för alla tre plattformarna (fynd 8), och
en trasig app möter den första Mac-användaren utan att någon i projektet kan se det.

**Bevis.** Eget: modulens 24 tester körda (24 av 24 går); tillfälliga tester i
`modules/hopp/src/tests.rs`, sedan återställd: 2 392 487 slumpade steg mot `world.rs`, 261 900
prov av ritordningen, botens spel genom sidan med ordningen kontrollerad i var och en av 1 378
bildrutor, 27 avsiktliga fel ett i taget, tangentskriptet spelat mot sidan. Mac: sju
skärmbilder öppnade (tre från första körningen, två från andra, två från tredje), första
körningens fyra bildpar jämförda pixel för pixel, den universella binärens två halvor lästa ur
filen. `gh run list` visar att alla tre körningarna av `macos-app` och torrkörningen av releasen
(46041918059) är gröna. Proven ligger i `/tmp/hopprev`. Inte kört: arbetsytans tester,
konformanssviten, budgettesterna (se sist).

**Nya beroenden.** Inga. Modulen beror på `vy-sdk` och inget annat.

**Hotbild.** Oförändrad. Sidan begär ingen capability och sparar inget. `Vy.app` anmäler inget
adresschema och är ad hoc-signerad; vägen med Developer ID är läst, inte körd (fynd 8).

## Fynd

1. **Medel – ett högt hopp rakt upp på en plattform som rör sig landar bredvid den.** Figuren
   bärs bara medan den står; i luften får den inget av plattformens fart. Fall: stå mitt på
   plattform 5, håll mellanslag, rör ingen pil. Av 60 starttider över plattformens varv (var
   100:e ms) landar figuren inte på den igen i 28; på plattform 14 i 20 av 65. Ett kort tryck
   landar alltid (0 av 60 och 0 av 65). Faller den från plattform 5 börjar den om från första
   ön, eftersom flaggorna står på ö 0, 6 och 11. Boten ser det aldrig: den håller alltid en
   riktning. Det är inget brott mot något sidan lovar, men det är det en människa gör först på
   en plattform som åker. **Åtgärd (ägarens val):** låt figuren behålla plattformens fart tills
   den landar, eller skriv det i `docs/EXEMPEL.md` och sätt en flagga på ö 4. I båda fallen ett
   test: ett fullt hopp rakt upp landar på plattformen igen, vid varje starttid.

2. **Låg, krävs – "högst 163 operationer genom hela banan" stämmer inte.** Står i `d326e9b`, i
   `docs/EXEMPEL.md` och nu också i `docs/notes/hopp.md`. Författarens eget test skriver ut 169
   vid 1280 × 800. Mitt: 169 vid 800 × 600, 1280 × 800 och 2560 × 1440, och 203 i det smala
   fönstret 400 × 700. Testet kräver bara under 420. **Åtgärd:** rätta talet ("omkring 170, 203
   i ett smalt fönster") och sänk testets gräns till strax över, så att texten har en vakt.

3. **Låg, krävs – "exakt för lådor längs axlarna" gäller med tre förbehåll.** Regeln för två
   lådor är rätt, och jag hittade ingen ring (område 2). Men:
   (a) Lådor som går in i varandra ordnas efter nummer. På botens väg korsar figurens låda ett
   mynts i 11 bildrutor av 1 378 och fyrens i 11.
   (b) Allt som ritas ligger inte i sin låda. Flaggan (1,15 hög) ritas med sin ö, och figuren
   kommer alltid efter ön den står på: står figuren bakom stången ritas den över flaggan. Läst,
   inte ritat; på botens väg går figuren genom stången i en bildruta (642, ö 6). Figurens delar
   är vridna lådor som ordnas efter mittpunktens djup, med huvudet alltid sist, och deras hörn
   når upp till 0,33 från mitten mot lådans 0,3.
   (c) Ringar går inte att utesluta för en annan bana; då ritas lägsta nummer först.
   **Åtgärd:** skriv "exakt för lådor som inte går in i varandra och inte skymmer varandra i
   ring; flaggor och figurens delar ordnas enklare" i `docs/EXEMPEL.md` och i huvudkommentaren i
   `lib.rs`. **Ägarens val:** gör flaggan till en egen sak i ordningen, som fyren.

4. **Låg, krävs – `docs/MAC.md` säger inte att första starten efter en hämtning är oprövad.**
   Steg 3 i "Hämta och starta" (varningen, "Öppna ändå", `xattr`-raden) är det första ägaren
   möter. CI:s app bär aldrig karantänmärkningen, och `spctl --assess` skrivs bara i loggen
   (`|| true`), så stegen bygger på kunskap om macOS, inte på en körning. "Inte prövat" nämner
   det inte, inte heller efter `70a8bc4`. "Kräver macOS 11 eller senare" är vad `Info.plist` och
   binärerna anger som lägst (Apple Silicon-halvan 11.0, Intel-halvan 10.12), men appen har bara
   gått på 15.7 och 26.7. `open -a Vy --args <adress>` lämnar enligt `open`s dokumentation inte
   adressen till en app som redan är i gång. **Åtgärd:** lägg första starten och macOS 11–14
   under "Inte prövat", och skriv `open -n` eller förbehållet vid Terminal-raden.

5. **Låg – vid fyren står figuren inne i sockeln.** Fyren är inte fast, och vinsten kräver att
   figuren landat inom 1,0 från öns mitt. Den som går dit vinner innan den når sockeln. Den som
   hoppar dit från sista plattformen landar i den: botens eget spel slutar 0,004 och 0,18 från
   mitten, och sockeln är 0,4 åt varje håll. Lådorna korsar varandra, fyren ritas efter figuren,
   och bilden "Framme!" står sedan still med sockeln målad över robotens ben. Ingen guldbild
   visar slutet. **Åtgärd:** gör sockeln fast (en låda till i `collide`) eller räkna vinsten när
   figuren rör fyrens låda; lägg till ett konformansfall för "Framme!".

6. **Låg – tangentskriptet landar med liten marginal, och startprovet ser inte om det missar.**
   Körning 46041834222 (skriptet från `a03235f`): på Apple Silicon står det "Mynt 1 av 12 ·
   Tid 0:02 · Fall 0" och figuren är ur bild; på Intel "Mynt 0 av 12 · Tid 0:02 · Fall 1" och
   figuren står åter vid flaggan. Samma skript, två spel, båda stegen gröna med raden "keys
   pressed". `6c008f9` säger att figuren tog myntet på båda maskinerna i den körningen; det
   gäller bara Apple Silicon. Körning 46044444972 (skriptet från `6c008f9`): "Mynt 1 av 12 ·
   Tid 0:02 · Fall 0" på båda, med figuren stående på plattform 1, som skriptets kommentar
   säger. Men marginalen är liten. `key code 49` är ett tryck som släpps direkt, alltså det
   korta hoppet, som bara nätt och jämnt når över glappet. Spelat mot sidan med exakt skriptets
   tider (W i 0,6 s, hopp, W i 0,45 s till) landar figuren i glappet och faller ("Mynt 0,
   Fall 1"); med 0,55 s likadant; med 0,65 s och 0,70 s landar den. Körningen gick alltså bra
   därför att väntan i verkligheten blir något längre än 0,6 s. Hålls mellanslag i 0,45 s landar
   figuren i alla fyra fallen. **Åtgärd:** `key down` och `key up` för mellanslag runt väntan;
   skriv raden ur sidans fält i noteringen, för varje maskin och körning.

7. **Låg – startprovet kan gå igenom utan att sidan laddats.** Det bedömer fyra saker: raden
   `presentation:` på stderr, minst två processer, att de dör av SIGTERM, och att stderr saknar
   tre varningar. Fall: servern kommer inte upp (väntslingan i arbetsflödet går vidare ändå),
   signaturen nekas eller sidan trappar; klienten visar sitt fel i ett fönster med en
   flikprocess, och steget blir grönt. I körningarna laddades sidan: `serve.log` har
   `GET /rymd 200` och pakethämtningen, och bilderna visar scenen. Två rader visar mindre än de
   ser ut att göra. "the two pictures differ" jämför hela skärmen: för Komponenter på Apple
   Silicon skiljer 151 pixlar, alla i menyraden. Och SIGTERM avslutar varje program som inte
   fångar signalen. "keys pressed" betyder att `osascript` slutade med 0 (fynd 6).
   **Åtgärd:** fäll steget om servern inte svarar; kräv en rad från klienten när sidans första
   bild visats; jämför bara fönstrets yta.

8. **Låg – ett Mac-steg vaktar nu hela releasen, och en förhandsversion fäller det.** `sums`
   kräver hela `binaries` och `release` kräver `sums`: går `lipo`, `iconutil`, Intel-bygget
   eller `codesign` fel publiceras ingenting, inte heller Linux och Windows. Ingenting
   halvpubliceras, vilket är bra. Torrkörningen 46041918059 är grön, och enligt
   `docs/notes/mac-app.md` byggde den appens zip med rad i `SHA256SUMS`; jag har sett körningen
   i listan, inte dess artefakter. Ett säkert fall som återstår: versionsjobbet godtar
   `v0.4.0-rc.1`, men `tools/macos_app.sh` kräver "digits and dots only" och avbryter, och
   `sed`-uttrycket i `macos-app.yml` hittar ingen version i en sådan rad.
   Den signerade vägen, läst: ordningen är rätt (binärerna signeras, appen byggs och signeras med
   samma identitet, nyckelring, härdade körtid och rättigheter, allt notariseras i en zip, appen
   får biljetten häftad, verifieras och zippas därefter). Det läsning inte kan säga: om Apple
   godtar zippen, om klienten och dess flikprocess går under den härdade körtiden med bara
   `allow-unsigned-executable-memory`, och om Gatekeeper sedan släpper igenom appen utan fråga.
   **Åtgärd:** låt `macos_app.sh` skära bort allt efter första bindestrecket till
   `CFBundleVersion`, eller neka förhandsversioner redan i versionsjobbet. **Ägarens val:** bygg
   appen i ett eget jobb som `release` inte kräver.

9. **Låg – testerna vaktar att banan går att spela, inte var reglernas gränser går.** Av 27
   avsiktliga fel fälldes 4 (område 3). Tyngst: sidan kan rita i nummerordning i stället för i
   `order()` utan att något av de 24 testerna märker det. Guldbilderna gör det troligen, men det
   är inte kört av mig. **Åtgärd:** ett test som går igenom en bildrutas operationer och kräver
   öns yta före figurens; en övre gräns för mynt (ett mynt 1,0 bort tas inte), för vinsten och
   för hoppminnet; vänsterpil och S genom sidan, som inget prövar i dag (D prövas bara av en
   guldbild).

10. **Notering – fyra småsaker i spelet, och två i texten.**
    (a) Kontrollpunkten är den senast landade, inte den längst fram: efter ö 6 och en landning på
    ö 0 igen är den 0 (kört). (b) Ett hopptryck överlever en paus: mellanslag, Esc, en minut,
    Esc, och figuren hoppar (kört). (c) "Samma tangenter vid samma tider ger samma spel på varje
    maskin" (`world.rs`) gäller när bildrutorna kommer vid samma tider. Tangenter läses en gång
    per bildruta: samma tryck ger x = 1,907 efter 1 200 ms med rutor om 16 ms, 1,952 med 8 ms
    och 1,977 med 20 ms. SPEC-2.1.5 hålls, eftersom `dt_ms` är indata, men meningen lovar mer;
    den andra körningen i fynd 6 är samma sak på två riktiga maskiner. (d) `BUDGET` sänker
    detaljerna för gott: de kommer inte tillbaka, inte heller efter "Börja om" eller "Spela
    igen" (läst). (e) `CLAUDE.md` säger fortfarande "de sex exempelsidorna" om
    `docs/EXEMPEL.md`; README säger sju. (f) `sed` skriver versionen också i kommentaren i
    `Info.plist` ("writes the version in for 0.3.0").

## 1. Spelets regler (`world.rs`)

**Inget fel hittat i kollisionerna, bärandet, hoppen, mynten eller vinsten.** Fynd 1, 5 och 10
är val, inte brott mot reglerna.

Prövat, med 8 000 slumpade början runt alla 16 plattformarna (bredvid, över och under dem,
fallfart upp till 30, fart uppåt upp till 16, plattformarna vid slumpade tider) och sedan 300
steg med slumpade tangenter och hopptryck:

| Efter vart och ett av 2 392 487 steg | Utfall |
| --- | --- |
| figuren mer än 0,002 inne i en plattform | 0 gånger; djupast 0,0009, under kodens egen marginal |
| `ground` är en plattform som inte ligger under fötterna | 0 |
| figuren över en plattform och sedan under den, utan att ha lämnat dess yta | 0 |
| någon står på fjädern | 0 steg |

4 647 fall och 44 vinster på vägen. 200 varv stillastående på plattform 5 flyttar figuren högst
0,0008 från dess mitt.

Läst utan anmärkning: `PUSH_MAX` kan inte släppa igenom något, eftersom ett steg flyttar figuren
högst 0,12 och plattformarna högst 0,015; fjädern nollar coyote-tiden, så den ger inget extra
hopp; ett hopp i luften kräver att figuren nyss gått av en kant; ett mynt kan inte tas genom ett
golv; ett fall nollar fart, hoppminne och kamera; "Börja om" och "Spela igen" bygger en ny värld,
och bara detaljnivån överlever (fynd 10 d). Undersidor nås aldrig i den här banan: ingen
plattform ligger över en annans yta, och efter fjädern når figuren sidan av plattform 13 innan
huvudet når dess undersida. Den grenen i `collide` är alltså oprövad av allt, också av mig.

## 2. Ritordningen (`view.rs`, `lib.rs`)

**Regeln för två lådor är rätt som den står:** ligger ett plan mellan dem och ögat på den enas
sida kan bara den skymma den andra, och gäller det åt båda håll kan ingen skymma någon.

**Ingen ring hittad.** 37 500 prov med figuren stående (varje plattform, 25 platser, kameran upp
till 2 efter, 20 tider för plattformarna som rör sig) och 224 400 i luften runt hela banan, också
fallande under den. Mynten, fyren och figurens högre låda var med, och sidans egen bortsortering
av det som inte syns. Dessutom sidans faktiska ordning i varje bildruta av botens spel: ingen
låda före en som bara den kan skymma. Författarens test ser bara plattformarna och figuren längs
botens väg, var 40:e steg; kommentaren "the level has none" håller så långt jag kunde leta.

Förbehållen står i fynd 3. Skuggan ligger i öns övre yta och är rätt mot allt utom flaggan på
samma ö, som den ritas efter.

## 3. Testerna

27 fel, ett i taget, mot de 24 testerna:

| Utfall | Avsiktligt fel |
| --- | --- |
| **fälldes (4)** | plattformen bär inte; lådor som rör varandra räknas inte som åtskilda; `VISIBILITY` pausar inte; `BUDGET` sänker ingenting |
| överlever, reglernas gränser (6) | coyote-tiden 200 ms i stället för 100; hoppminnet 1 000 ms i stället för 132; mynt tas på 2,0 i stället för 0,75; vinst var som helst på sista ön; styrningen i luften 44 i stället för 24; kontrollpunkten går bara framåt |
| överlever, kollisionens inre (5) | `PUSH_MAX` 10; `SKIN` 0; axlarna i ordningen y, x, z; huvudet stoppas inte av en undersida; fallfarten utan tak |
| överlever, utan följd (2) | hoppminnet nollas inte vid ett fall; fjädern nollar inte coyote-tiden |
| överlever, ögat (2) | klippningen flyttar inte hörnen i x och y; en ring ritas högsta nummer först |
| överlever, sidan och bilden (8) | ritar i nummerordning, inte i `order()`; mellanslag räknas alltid som hållet; vänsterpil gör inget; D gör inget; skuggan ritas inte; figurens delar sorteras inte; ett klick på första kortet startar inte; kameran följer inte i djupled |

Vad det betyder: testerna visar att banan går att spela från början till slut och att vila,
paus, budget och fokus fungerar. De låser inte reglernas tal, och de ser inte bilden; den vaktas
bara av de fem guldbilderna. De fem i kollisionens inre överlever därför att botens väg aldrig
kommer dit, och mitt slumpade prov fann inget fel där.

| Påstående (`d326e9b`, `docs/EXEMPEL.md`) | Bedömning |
| --- | --- |
| 24 tester | **Stämmer.** 24 av 24 går. |
| högst 163 operationer | **Stämmer inte** (fynd 2): 169, och 203 smalt. |
| varje hopp inom tre fjärdedelar av räckvidden | **Stämmer** som testet räknar: glappet mellan ytorna när de är närmast mot farten gånger tiden i luften. Figurens bredd räknas inte med, åt det försiktiga hållet. |
| boten: tolv mynt, inga fall, sidans egna tangenthändelser, 60 Hz | **Stämmer.** Testet kräver (12, 0); 1 378 bildrutor om 16, 17, 17 ms. |
| samma spel två gånger ger samma frames | **Stämmer som upprepning** i samma process. Boten läser världen, så testet visar inte att två maskiner är överens; det vilar på guldbilderna. |
| ordningen sätter aldrig en låda före en som bara den kan skymma | **Stämmer för `order()`**, och mitt prov vidgar det. Att sidan ritar så prövas inte (fynd 9). |
| en långsam bild trycker inte figuren genom ett golv | **Stämmer** (område 1). |

## 4. Mac

Öppnade bilder från första körningen: `address-rymd-1.png` (Apple Silicon: fönster med flik,
adressen `vy://localhost:8090/rymd`, scenen ritad, "Bildtid: 16 ms", Vy i Dock),
`intel-widgets-1.png` (Intel: fönstret "Komponenter – Vy", `widgets.vyp`, "begränsat läge", sidan
ritad) och `rosetta-hello.png` (utan fönster: "Hej från Vy" ritad under klientens flikrad). Från
andra och tredje körningen: `address-hopp-1.png` och `intel-hopp-1.png` (fynd 6).

| Rad i `docs/MAC.md` | Vad artefakterna visar | Bedömning |
| --- | --- | --- |
| startar genom LaunchServices | `open -n`; klienten har förälder 1 i processlistorna | stämmer |
| fönstret visas och sidan ritas | bilderna ovan | stämmer |
| flikens sandlådade process lever | `vy-shell --tab` under klienten; "sandlådad" vilar på att stderr saknar varningen, som finns i klientens kod | stämmer, med det förbehållet |
| `vy://`-adress och paketfil | `serve.log`: `GET /rymd 200`, paketet och nyckeln hämtade; Intel bara filer, som tabellen säger | stämmer |
| animering | Rymd: 68 034 pixlar skiljer på Apple Silicon och 90 786 på Intel, över scenen | stämmer för Rymd (fynd 7) |
| tangenter når sidan (ny i `70a8bc4`) | spelet startat och tiden går, på båda maskinerna i båda körningarna; i den tredje står figuren på plattform 1 med "Mynt 1 av 12" på båda | stämmer (fynd 6 om marginalen) |
| avslutas när den blir ombedd | SIGTERM, inom 10 s | stämmer, visar lite (fynd 7) |
| Intel-halvan under Rosetta | `rosetta-hello.png`, 800 × 600: klientens flik och adressfält, `hello.vyp` ritad | stämmer; att det var Intel-halvan som körde syns bara i arbetsflödets kommando |
| 35 MB: 15,7 och 19,4 | 35 178 000 byte: 15 730 192 och 19 428 896 | stämmer |

Tabellen påstår alltså inget som bevisen inte visar. Det som saknas står i fynd 4.
Kortkommandona (Cmd som Ctrl) och mappen `~/Library/Application Support/vy` stämmer med
klientens kod (`shell.rs`, `paths.rs`), läst.

Skripten: `tools/macos_app.sh` gör det kommentaren säger; `lipo` bara med två binärer,
`codesign --verify --strict` sist, och arbetsflödet kräver båda arkitekturerna. Appen i
artefakten har två halvor, var och en med signatur. `tools/macos_smoke.sh`: fynd 6 och 7.
`release.yml`: fynd 8.

## 5. Figuren och världen

Det jag ser i guldbilderna och koden: en kantig robot av fem lådor (två orange fötter, turkos
kropp, en orange ryggsäck, ett gräddvitt huvud med två ögon) och en antenn med gul knopp, sedd
bakifrån; platta mintgröna öar med blåvioletta sidor i en ljusblå himmel med vita moln; orange
plattformar som rör sig, en rosa fjäderplatta, guldmynt ritade som åttahörningar som vrider sig,
vimplar på stång som kontrollpunkter och en ädelsten över en sockel som mål. Allt ritas som
enfärgade ytor ur tal i koden; det finns inga bilder, ljud eller typsnitt i modulen, och varken
koden, manifestet eller texterna nämner något annat spel. Figuren liknar inte Mario: ingen
människa, ingen mössa, mustasch eller snickarbyxa, och inga frågetecknsblock, rör, svampar eller
fiender. Det som delas med förebilden delas med hela genren: guldmynt som snurrar, flaggor som
kontrollpunkter, svävande plattformar, en fjäder, hopp som blir högre när knappen hålls, skuggan
under figuren och blå himmel med vita moln. Av dem är mynten det som ligger närmast. Banans
uppläggning har jag inte jämfört med någon bana i ett befintligt spel, och detta är en
beskrivning, ingen rättslig bedömning.

## Inte kontrollerat

- `cargo test --workspace`, konformanssviten (också de fem `hopp-*`-fallen och deras guldbilder
  mot en omritning), `spec_5_3_3_hopp_keeps_the_budget_through_a_run` och talen 1,0 M bränsle,
  0,97–1,26 M och 34 060 byte: författarens.
- Format, clippy (också wasm32), spec-spårning och `tools/test_modules.sh`.
- Modulen körd som wasm; allt eget är nativt.
- Om guldbilderna fäller felet "sidan ritar i nummerordning" (fynd 9).
- Flaggan bakom figuren som bild (fynd 3 b är läst), och bilden "Framme!" som bild (fynd 5 är
  kört som lådor och ordning).
- Allt på en Mac. Jag har läst skripten och sett artefakter från tre körningar; loggarna har
  jag inte sett.
- Torrkörningens artefakter (46041918059), den signerade vägen, Gatekeeper och macOS 11–14.
- De övriga skärmbilderna som bilder: sex från första körningen (dess fyra par är jämförda
  pixel för pixel) och allt från andra och tredje körningen utom de fyra bilderna av Hopp.
- `docs/notes/hopp.md` och `docs/notes/mac-app.md` i övrigt. Den första säger att `/hopp` ligger
  på den publika sajten och att sajtens nyckel byts vid varje deploy, eftersom Railway saknar
  `VY_KEY`. Det ligger utanför den här granskningen, men ägaren bör läsa det stycket.

## Uppföljning (0f47e9e, f7d91ec)

**Bedömning.** **Klar efter U2**, en mening i två filer. De nya reglerna höll: inget fel hittat i
farten från plattformen, i fyrens räckvidd eller i flaggan som bara går framåt, varken vid
läsning eller i 5,6 miljoner egna slumpade steg. Av de tio fynden är sex rättade (1, 2, 3, 4, 6
och 8, med ägarens val kvar i 1, 3 och 8), tre delvis (5, 7 och 9) och det tionde rättat utom en
mening. Tre nya fynd: U1 låg (figuren hänger i luften vid fyren), U2 låg och krävs (en felvänd
mening), U3 notering (ett ryck runt ett hörn, äldre än ändringen).

**Läst.** `git diff 70a8bc4 0f47e9e` för `world.rs`, `lib.rs` och `tests.rs` i sin helhet;
`git diff 0f47e9e f7d91ec` för Mac-skripten, arbetsflödet och `docs/MAC.md`; texterna som de står
nu. Det jag försökte fälla:

- **`drift`.** Sätts varje steg figuren står: plattformens fart, och noll på en ö som står
  still. Den kan alltså inte överleva en landning. I luften läggs den på läget innan väggarna
  rättas, högst 0,015 per steg ovanpå figurens egna 0,022, långt under `PUSH_MAX`. En vägg
  nollar den inte: figuren trycks mot väggen tills den fallit förbi, utan att komma in.
  Nollningen i `respawn` gör ingen skillnad (felet utan den överlever), eftersom figuren står
  efter omstarten och nästa steg sätter farten ändå. Fjädern rör den inte; i banan nås fjädern
  bara från en ö som står still.
- **Fyren.** Cylindern med radie 1,0 ligger helt över ön. Höjdbandet upp till 2,6 täcker allt
  en figur kan nå (ett hopp ger 1,89), så ingen kan komma in ovanifrån och sjunka ned i sockeln.
- **Flaggan.** Flaggorna står på öarna 0, 6 och 11, som står still. Omstarten ställer figuren
  mitt på ön, och vägen vidare därifrån beror inte på något som kan ha gått förlorat. Den som
  går tillbaka efter ett mynt och faller ställs längst fram igen. Ingen väg att bli strandsatt.
- **Mac.** `macos_app.sh` tar `given` före `shift`, så en ensam binär går fortfarande.
  Hämtningskravet finns bara i Apple Silicon-jobbet; Intel-jobbet startar från filer.

**Kört.** Modulens 29 tester går. Egna tillfälliga tester i `tests.rs`, sedan återställd; proven
ligger i `/tmp/rev20`.

| Prov | Utfall |
| --- | --- |
| 8 000 början i luften runt alla plattformar, 2 396 538 steg (förra provet igen) | inget fel: djupast 0,0009 inne i en plattform, `ground` alltid under fötterna, inget igenom |
| 6 000 början stående på plattform 5 eller 14, 2 397 339 steg | inget fel, samma mått |
| 3 000 början på sista ön, 795 160 steg | inget fel, samma mått |
| de 668 vinsterna i proven | närmast fyrens mitt 0,978; ingen i sockeln; 615 i luften, högst 1,87 över ön (U1) |
| hopp rakt upp från plattformens mitt, var 100:e ms | 0 av 60 och 0 av 65 missar (förut 28 och 20); kort tryck 0 |
| samma, 0,6 och 0,9 från mitten längs färden | plattform 5: 6 och 15 av 60; plattform 14: 0 och 7 av 65 |
| gå av plattform 5 i full fart, åt fyra håll | farten över världen är densamma steget före och efter kanten |
| landa på ö 6 från plattform 5 i full fart, stå, hoppa rakt upp | 0 i sidled: farten följer inte med till en ö som står still |
| av sidan ut i tomma luften, omstart, hoppa rakt upp | 3,62 i sidled per sekund hela fallet; efter omstarten 0 |
| hopp vidare från plattformarna med bara "bortåt" hållen | 30 av 60 och 26 av 65 starttider når fram; utan den nya regeln 29 och 24 |
| operationer per bildruta | 169 vid tre storlekar, 203 vid 400 × 700: som texten nu säger |
| tangentskriptet mot sidan, W i 300–900 ms före hoppet | faller bara vid 300; landar vid 400–900, med myntet vid 500–700 |
| mellanslag, Esc, en minut, Esc | inget hopp |
| 29 avsiktliga fel | se raden för 0020:9 |

Körning 46049745196 av `macos-app` (`f7d91ec`) är grön. Jag hämtade dess artefakter och öppnade
de två bilderna av Hopp: "Mynt 1 av 12 · Tid 0:03 · Fall 0" och figuren stående på plattform 1,
på båda maskinerna. `serve.log` har `GET /rymd 200`, `GET /hopp 200` och två modulhämtningar, så
det nya kravet uppfylldes av riktiga hämtningar.

| Fynd | Bedömning |
| --- | --- |
| 0020:1 hoppet på en plattform som rör sig | **Rättat.** Från mitten landar varje hopp (raderna ovan), och hoppen vidare blev inte svårare. Kvar, och rimligt: nära kanten missar ett fullt hopp medan plattformen startar eller stannar, så "landar på den" i `docs/EXEMPEL.md` gäller från mitten. Flaggan på ö 4 är inte satt: ägarens val. |
| 0020:2 talet 163 | **Rättat.** 169 och 203 i `docs/EXEMPEL.md` och `docs/notes/hopp.md`, omkört; testet kräver nu högst 180 och 215. |
| 0020:3 "exakt för lådor längs axlarna" | **Rättat**, med förbehållen i `docs/EXEMPEL.md` och `lib.rs`. En av de nya meningarna är felvänd: U2. Flaggan som egen sak i ordningen är inte gjord: ägarens val, och texten säger hur det är. |
| 0020:4 `docs/MAC.md` | **Rättat.** Första starten efter en hämtning och macOS 11–14 står under "Inte prövat", och Terminal-raden har `-n` med förklaring. |
| 0020:5 figuren i sockeln | **Delvis.** Ingen vinst i sockeln längre: botens spel slutar 0,99 från mitten. Men figuren står nu still i luften (U1), och ingen guldbild visar "Framme!". |
| 0020:6 tangentskriptet | **Rättat.** Mellanslag hålls, och marginalen är ±100 ms för myntet mot förut under 50 ms för att alls landa. Fjärde körningen visar myntet och inget fall på båda maskinerna. Noteringen säger vad varje maskin visade, och att `6c008f9` sade fel om Intel. |
| 0020:7 startprovet utan laddad sida | **Delvis.** Steget fälls om servern inte svarar, och kräver hämtningarna i serverns logg. Det gäller sidorna från adress på Apple Silicon; start från fil och hela Intel-jobbet bedöms som förut, och en sida som trappar efter hämtningen går igenom. Skriptets kommentar säger nu vad det inte bedömer. Jämförelsen av hela skärmen är kvar. |
| 0020:8 Mac-steget och förhandsversioner | **Rättat** för förhandsversioner: `0.4.0-rc.1` ger appen `0.4.0`, i skriptet och i arbetsflödets `sed` (läst, inte kört). Att Mac-steget vaktar hela releasen är oförändrat: ägarens val. Den signerade vägen är fortfarande inte körd. |
| 0020:9 testerna | **Delvis, och det jag bad om är gjort.** Av de 23 fel som överlevde körde jag om 19: 6 fälls nu (hoppminnet, mynt på 2,0, kameran, nummerordningen, vänsterpilen, flaggan bakåt) och 13 överlever (coyote-tiden 200 ms, kollisionens inre, styrningen i luften, klippningen, hållet mellanslag, D, skuggan, figurens delar, klicket, och vinsten på långt håll). Av tio nya fel (nio i de nya reglerna och ett för S-tangenten) fälls åtta. De två som överlever är nollningen vid omstart, som inget ändrar, och vinst underifrån, som inte går att nå. Vinsten på långt håll: `BEACON_REACH` 3,0 går igenom, eftersom testet mäter mot konstanten; ett tal i testet låser den. |
| 0020:10 småsakerna | **(a), (b), (e), (f) rättade**, de två första med test. **(c) delvis:** `world.rs` och "Gränser" i `docs/EXEMPEL.md` säger det rätt, men den gamla meningen står kvar i `lib.rs` rad 9, i första stycket i `docs/EXEMPEL.md` och i manifestets sammanfattning. **(d) ägarens val**, nu utskrivet i `lib.rs` och `docs/EXEMPEL.md`. |

### Nya fynd

U1. **Låg – vid fyren står figuren still i luften.** Nytt i `0f47e9e`: vinsten räknas också i
    luften, och världen stannar i samma steg. Fall: botens eget spel, och varje spelare som
    hoppar från sista plattformen mot fyren. Spelet slutar 0,99 framför fyren och 1,76 över ön,
    med figuren på väg nedåt i 2,6 per sekund, och så står bilden "Framme!" kvar. Den som går
    fram till fyren vinner på marken. Det är bättre än sockeln, men det syns i spelets sista
    bild, som fortfarande saknar guldbild. **Åtgärd:** nolla farten i sidled vid vinsten (också
    den från plattformen) och låt världen gå utan tangenter tills figuren står, och vila först
    då; den landar i så fall 0,98 från fyrens mitt eller längre ut, utanför sockeln. Lägg till
    konformansfallet för "Framme!".

U2. **Låg, krävs – den nya meningen säger att fyren ritas före figuren; den ritas efter.**
    `docs/EXEMPEL.md` ("ett mynt eller fyren vars låda figurens låda går in i ritas före
    figuren") och huvudkommentaren i `lib.rs`. Sidan lägger mynten före figuren och fyren efter,
    och det är den ordningen som gäller när lådorna korsar varandra. Ställt på tre platser snett
    intill fyren: figuren som nummer 2, fyren som nummer 3. För mynt stämmer meningen (11 av 11
    bildrutor på botens väg). Med den nya räckvidden händer det bara snett framifrån eller
    bakifrån, 1,00–1,06 från fyrens mitt, och i slutbilden därifrån. **Åtgärd:** "ett mynt ritas
    före figuren och fyren efter" i båda filerna.

U3. **Notering – ett steg kan flytta figuren 0,26 i sidled runt ett hörn.** Inte nytt:
    `collide` är densamma som före `0f47e9e`. Jag mätte inte stegens längd i första omgången.
    Fall: figuren faller bredvid plattform 13 och trycks mot dess bortre sida, 0,24 in från
    hörnet. I nästa steg står den 0,26 längre ut (x från 5,043 till 5,300), eftersom x rättas
    före z och allt upp till `PUSH_MAX` räknas som x:s sak. 19 steg av 5,6 miljoner flyttade
    figuren mer än 0,06; ett vanligt steg är högst 0,04. Figuren kommer aldrig in i något, och
    den faller redan, men rycket syns. **Åtgärd (ägarens val):** rätta den av x och z där
    figuren är minst inne, eller ha en mindre gräns i sidled än i höjdled.

### Inte kontrollerat i uppföljningen

- `cargo test --workspace`, konformanssviten och budgettesterna. Att guldbilderna inte ändrades
  är författarens uppgift.
- Format, clippy (också wasm32), spec-spårning och modulen körd som wasm.
- Mac-skripten körda av mig: jag har läst dem och sett den fjärde körningens artefakter. Om det
  hållna mellanslaget eller skriptets reservväg gav hoppet går inte att se i en bild; myntet
  visar att figuren hoppade.
- En förhandsversion genom `release.yml`, och den signerade vägen.
- Bilden "Framme!" som bild (U1 är kört som tal).
- Fyra av förra omgångens överlevande fel (hoppminnet vid fall, fjäderns coyote-tid, fallfarten
  utan tak, ringens reservordning) är inte körda om.
- `docs/notes/hopp.md` och `docs/notes/mac-app.md` utöver raderna om fynden.
