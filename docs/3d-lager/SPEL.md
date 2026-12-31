# Ett tecknat 3D-spel från början till slut

Så bygger du ett spel som Kullen: från en modell i en fil till en strid som går att vinna och förlora.
Guiden är skriven för den som redan har gjort en sida med `docs/SDK.md`, människa eller maskin, och pekar
in i Kullen (`modules/kulle`), som är ett helt spel och går att kopiera ifrån.

**ABI 1.9 och 1.10** har VyberWeb från v0.9.0. Webbvisningen på en egen sajt har dem, och `vy-cli` ritar allt
utan fönster. Vad varje
del av lagret gör, med värden att börja med, står i `docs/3d-lager/MOTORN.md` (i handboken: del 12).

**Manifestet** säger `"abi": "1.9"` och `"memory_max": 128` (8 MB; en enhet är 64 KB). Mallen har `1.0` och 2 MB,
som är för lite för en värld med figurer.

## Börja från Kullen

```sh
vy-dev new mitt-spel --game
```

Det ger ett helt litet spel, inte en tom sida: `modules/kulle` fil för fil, med ditt namn. En figur går, hoppar,
rullar undan och slår. Vakter varnar innan de slår. Upp till fyra spelar i samma rum. Paus, ljud, sparning, telefon
och handkontroll fungerar, och fem som spelar utan bild går igenom reglerna när du kör proven. `CLAUDE.md` i
projektet säger var allt finns och hur de vanliga ändringarna görs. Att ändra en sak i taget i något som fungerar
går fortare än att bygga upp det, och det som saknas syns direkt.

Resten av guiden förklarar varför delarna är som de är. Kullen använder det mesta som står här och
kräver ABI 1.10; sidan `modules/lagret` ritar de delar av lagret som Kullen inte har, i en scen på en skärm.

## 1. Dela spelet i fem filer

| Fil | Vad den vet | Vad den aldrig gör |
| --- | --- | --- |
| `rules/src/lib.rs` | reglerna, i meter och sekunder på marken `[x, z]` | ritar, läser tangenter, vet var ögat är |
| `src/people.rs` | vilken pose varje figur har just nu | ändrar något i striden |
| `src/world.rs` | världen: mark, hus, träd, himmel | |
| `src/fx.rs` | varningar, gnistor, rök och ljus, räknade ur striden som den står | minns något själv |
| `src/lib.rs` | tangenter in, ett steg, ögat, listan, texten på skärmen, ljuden | regler |

Vinsten är att striden går att testa på bråkdelen av en sekund utan en enda bild. `modules/kulle/rules/src/tests.rs`
har testspelare som gör det en spelare ska göra. Testerna kräver att den vinner, att den
som står still förlorar och att samma steg ger samma strid. Skriv den spelaren först: hittar den inget
sätt att vinna gör ingen annan det heller.

Striden berättar vad som hänt genom en lista, `happened`, med vad, var och när. Bilden och ljuden läser
den och reglerna behöver inte veta att de finns.

## 2. Modellerna

```sh
vy-dev import svardsman.glb res                        # hela modellen
vy-dev import skugga.glb res --triangles 2500          # grövre, för många på en gång
vy-dev import trad.glb res --triangles 900 --name trad-langt   # en variant till ur samma fil
vy-dev import min.glb res --moves res/hjalte.vyt       # din figur, med alla rörelser som hjälten har
```

- glTF 2.0 (`.glb` eller `.gltf`), y uppåt och framåt längs +z, med färgen i en PNG vars sida är en
  2-potens på högst 1024. Skelett och klipp följer med, och klippens namn är de du ber om i sidan.
- `import` skriver en `.vyt` och bilden. Lägg båda i manifestets `resources`: bilden med sina mått,
  `.vyt`-filen utan. Sidan läser den med `vy_sdk::res` (SPEC bilaga L.32). Med `include_bytes!` hamnar
  den i modulen i stället, som får vara högst 8 MB; filerna får vara 32 MB var och 192 MB tillsammans med bilderna.
- Riktvärden: huvudpersonen 6 000–14 000 trianglar, en av många 2 500, ett träd nära 2 400 och långt
  bort omkring 1 000.
- **Rörelserna finns redan.** `--moves <figur.vyt>` lägger en annan figurs klipp på din, om lederna heter lika (`Hips`,
  `Spine02`, `RightArm`, `LeftUpLeg` …, som figurer med skelett från Meshy har). Det är hur varje led är vriden som lånas,
  så din figur får vara längre, bredare och stå annorlunda i vila; höften går så långt som dess ben räcker. `--clips Ga,Snurr`
  tar bara några. Spelmallens `res/hjalte.vyt` har femton: vakt, stå, gå, springa, rusa, skydd, fyra hugg, nedslag, hopp,
  rulle, träff och fall. Du behöver alltså bara en figur med skelett, inte en enda köpt rörelse.
- **En ny figur från en bildtjänst** (till exempel Higgsfield): en bild av den rakt framifrån med armarna ut från kroppen,
  bild till 3D, skelett på, och hämta som `.glb` med bilden högst 1024 på sidan. Sedan raden ovan, och `vy-dev gait`
  för stegens längd. Det den håller i handen görs bäst för sig och sätts på `RightHand`.

## 3. Laddningen: så mycket en frame rymmer, plats för plats

En frame får kosta 8 000 000 bränsle, också medan sidan laddar, och klienten håller högst 64 MiB modeller. Låt SDK:t hålla
räkningen på båda:

- **Kroppar ur `vy-dev import`** lägger du i ett förråd, `vy_sdk::store::Store`, med namn och vilka platser som behöver dem.
  Förrådet läser och lämnar över så mycket varje frame rymmer, släpper det som bara andra platser behöver när det blir fullt,
  och vet själv vad varje steg kostar. En `Figure` eller `Things` som är gjord av en kropp gäller så länge sidan lever.
- **Det sidan bygger själv** (mark, murar, en egen fil) blir arbeten i `vy_sdk::load::Loader`. Vikterna mäter
  `vy-cli weigh` ur en körning. Skriv dem aldrig för hand.

```rust
self.store.goes(CAVE);                       // någon går dit
let spent = self.store.frame(0)?;            // varje frame: så mycket som ryms
if !self.store.is_there() { return self.curtain(f, self.store.share()); }
self.store.ahead(TOWN, spent + drawn)?;      // och medan man spelar: nästa plats i förväg
```

Ge en laddande frame inget annat att göra än ridån. Har sidan bara en plats och några få föremål räcker det gamla mönstret,
ett arbete per frame: `loads` i `modules/kulle/src/lib.rs`.

## 4. Figurerna

- **`figure::Figure`** för den som har en egen pose: `clip` ger posen, `go` tar figuren dit en bit i
  taget så att språng går över i hugg utan ryck, `meshes` och `bends` ritar.
- **Lägg klippets träff på reglernas träff.** Reglerna säger att hugget biter efter 0,18 s, klippet att
  svärdet är framme efter 0,56 s. `blow` i `modules/kulle/src/people.rs` spänner vakternas klipp mellan de
  två, så att det syns när det tar; hjältens gör `vy_sdk::moves` ("Kroppen i striden" nedan).
- **`figure::Crowd`** för många av samma: de som springer delar på fem eller sex poser, de som väntar
  likaså, och bara den som slår, träffas eller faller får en egen. Sortera efter pose.
- Marken är sällan platt. Låt en funktion, som `height` i `modules/kulle/rules/src/hill.rs`, svara på hur hög den
  är, och ställ allt på den. Reglerna behöver den inte.

### Fötter som står

Fötter som glider är det första ögat ser. Tre saker i `vy_sdk::gait` tar bort det, var och en för sig:

1. **Mät klippet.** `vy-dev gait res/hjalte.vyt` säger för varje klipp hur långt ett varv för kroppen, när varje
   fot sätts ned, hur mycket fötterna glider och hur högt sulorna är. `--out matt.rs` skriver samma tal som
   konstanter, att klippa ur till `src/steg.rs`. Gissa inte steglängden: svärdsmannens springklipp i `modules/kulle` är 3,7 m
   långt på 0,73 s.
2. **Driv varvet med meter, inte med klockan.** `Stride::goes(meter, GÅ.round)` håller var i varvet han är, och
   `Stride::fell(förut, GÅ.falls)` säger när en fot kom ned, för ljudet och dammet.
3. **Håll fötterna när han står, vänder eller kliver åt sidan.** `Feet::new(Legs::usual(asset)?)` och
   `feet.stand(...)` efter att posen är tagen: en fot ligger kvar där den är tills kroppen har kommit för långt
   ifrån den, och tar då ett steg. I trappor sänks höften tills båda når.

`vy_sdk::limb` är samma böjning för sig: `Limb::reach` för en hand till ett rep eller en fot till en sten.

### Slagets takt

`vy_sdk::beat::Beat { warn, blow, open }` är ett slags tre tider. Reglerna frågar `went(förut, nu)`, som säger
`Bites` i exakt ett steg hur långt steget än är. Posen frågar `draws`, `lands` och `rests`: slaget dras tillbaka,
hålls, släpps och är snabbast just när det biter. `stop(hårt)` är hur länge båda står stilla vid träffen (det hör
till reglerna), `flinch` och `shake` är ryckt i kroppen och i ögat (låt spelaren stänga av det). `Tokens` håller hur
många som får slå samtidigt. `vy_sdk::ways` är vägen runt det som står emellan, ur några få punkter lagda för hand.

### Striden, färdig att ta

`vy_sdk::fight` är striden ur ett stort spel, med dess egna tal: hugg i rad, ett tungt som man håller och släpper, ett
skydd som parerar de första 0,2 sekunderna, en rulle som inget biter på, rusning, ett hugg ned ur ett språng, och en
andning som rulle, rusning, tungt hugg och ett buret slag tar av. Skriv inte om den: ta den, spela den, och ändra sedan talen.
`wards` vänder skyddet mot den som slår först, och `round_about` gör att ingen går igenom en annan eller trycks in i en mur.

- `Fighter::step(&Arms::SWORD, &ask, står_på_marken, dt)` säger vart kroppen ska och, i exakt ett steg, att ett hugg
  biter (`Out::hit`). Vem det når frågar spelet själv med `Hit::reaches`. `Fighter::takes(var, &Blow)` säger vad ett slag
  mot honom blev: förbi, i sista stund, parerat, buret eller träff.
- Det som gör att han lyder handen står redan i den: ett tryck lite för tidigt väntar, en rulle, ett språng och ett skydd
  tar honom ur ett hugg som inte har bitit, och nästa hugg i raden börjar innan det förra är hemma.
- `aims` väljer vem ett hugg gäller. `Poise` är fotfästet hos den som slås: är det slut raglar han, öppen för allt.
- `Arms` har svärd, tvåhandssvärd, hammare, spjut och nävar. Ett eget vapen är en rad tal.

### Kroppen i striden

`vy_sdk::moves::Moves` rör en figur efter en `Fighter`, med ett anrop per bild. Klippen är bara inspelningar; det som gör
dem levande läggs på här: hugget dras tillbaka, hålls ett andetag och släpps allt fortare tills det biter just när
reglerna säger det, höften går före axlarna, tyngden går bak och sedan fram över fötter som står, språnget lutar in i
svängen, landningen tas med knäna, och den som blir träffad kastas åt det håll slaget kom.

1. Figuren ska ha de vanliga namnen på lederna (`Hips`, `Spine02`, `Spine`, `Head`, `RightArm`, `LeftUpLeg` …).
2. `Clips::SWORD` säger vilka klipp som används och var i dem ett hugg börjar, är draget, biter och är över. Har figuren
   egna klipp skriver du en egen `Clips`. Ett klipp som saknas ersätts av vakten.
3. `Steps` är hur långt ett varv av gång, språng och rusning för honom: talen ur `vy-dev gait`.
4. `moves.frame(&mut figur, (&fighter, &Arms::SWORD), &Stands { at, y, calm }, &height, (tid, dt))`. Sedan säger
   `moves.cuts()` när bladet skär luften och `moves.fell()` vilken fot som kom ned.

Kullen (`modules/kullen`) är hela exemplet: `rules/src/lib.rs` har striden, `src/people.rs` kroppen, `src/fx.rs`
gnistorna och ljuset efter bladet, `src/lib.rs` skaket i ögat. Spelmallen (`modules/kulle`, det `vy-dev
new --game` ger) har samma strid. Rörelserna i `res/hjalte.vyt` läggs på en egen figur med `vy-dev import --moves`.

### Kameran bakom ryggen

`vy_sdk::follow::Follow` vrids av spelaren och hittar sin egen plats: tillbaka från axeln så långt det är fritt, över
den andra axeln när något är i vägen, upp när det inte finns plats alls. In går den fort och ut långsamt, och aldrig in
i en vägg. Den ställer en enda fråga till sidan, `open(p)`: får ögat vara här? Med `Held::foe` satt hålls en hög
motståndare i bild ända upp. `Veil` säger vilka saker som skymmer: rita dem som `Glass` med `veil.left(k)` som
täckning, och utan sitt `Mesh`, så länge talet är under 1. En `Shape` räknas en gång per modell, vid laddningen.

Tar det emot bakom honom provar ögat först sin egen axel, sedan de närmaste ställena åt sidan, och ju närmare det
måste vara desto mindre åt sidan står det, annars är han ur bild. `Eye::jolted(beat::jolt(ålder, hur_hårt))` är ett hårt
eget slag som känns i ögat, en decimeter in och tillbaka. Låt den som spelar stänga av det.

### Siktet

Med handkontroll och på telefon finns ingen mus att sikta med. `vy_sdk::aim::Aim` hittar den närmaste framför sig, och
först den som är på väg att slå. `strikes` låter ett slag gå till den vänster spak pekar på, inte till den ögat råkar vara
på. Ett ryck åt sidan med höger spak eller fingret går vidare till nästa på den sidan, en gång för varje ryck, och finns
ingen där är ögat ens eget en stund. `turns` vrider kameran mjukt, uppåt för den som flyger, och står stilla för den man
har vid tårna. `locks` låser blicken med en tangent. `closes` är hur långt ut hörnen runt den man siktar på är.

### Gnistor och det som hände

`vy_sdk::burst` är gnistor som följer av ett nummer och en ålder: reglernas lista över vad som hänt räcker, och inget
minns mellan två bilder. `Burst::air` faller, `Burst::water` stiger. `vy_sdk::once::Once` släpper igenom samma händelse
en gång, också när rummet rättar den, och `Takes` väljer en annan inspelning än den förra.

### Det spelaren gör

`vy_sdk::acts` är en lista över vad man kan göra, var och en med en tangent, en musknapp och en knapp på
handkontrollen: `Act::mouse("hew", button::PRIMARY).or(key::E).pad(pad::WEST)`. Sidan frågar efter handlingen och
aldrig efter knappen: `takes` en gång för varje tryck, `holds` så länge den hålls, `way` för åt vilket håll och
`looks` för musen eller spaken. `rests` när en meny öppnas gör att det som hölls då inte räknas förrän det släppts
och tryckts igen. En skärm som visar mer än sextio bilder i sekunden har bilder utan ett steg i reglerna: det som
trycktes ska vänta tills `Table::frame` har frågat efter det (`press` i Kullens `src/lib.rs`). `sign` ger knappens namn, för det spelaren använde sist, så att skärmen säger rätt. Spelaren kan
byta knappar (`sets`), och `kept` är vad som ska sparas av det. Telefonens knappar är handkontrollens
(`docs/SDK.md`, "Handkontroll").

### Det som sparas

`vy_sdk::keep::Saves` skriver ett nummer före det som sparas, som säger vilken form det har. Nästa gång formen ändras
får den ett nytt nummer, och en funktion läser den gamla. Det som ingen kan läsa läggs åt sidan under ett eget namn
och skrivs aldrig över; finns ingen plats att lägga det på sparas inget nytt, och `Loaded::Stays` säger det. `takes_up` låter det gå vidare när mer var gjort i det än i det nya. `Shelf` håller samma sak under spelarens Vy-ID på sidans egen sajt, så att den som byter dator
hittar sitt spel. Har båda ställena gått vidare var för sig frågar den vilket som ska gälla och rör inget tills den
fått svar. Manifestet ska begära `storage`, och för Vy-ID `identity` och `net` mot den egna sajten.

## 5. Listan, i ordning

Lagret tar sina delar i en bestämd ordning och vägrar en som kommer för sent (`E_DL_STATE`):

`scene` · `mesh` · `look` · `light` · `shade` · `grade` · `relief` · `toon` · `focus` · `rim` · `air` ·
`matter` · `cut` · `mirror` · `far` · `sheer` · `wind` · `clouds` · `bend` och `many` · `water` ·
`glass` · `sparks` · `trail`

Allt utom `scene` går att hoppa över. En delning som brukar bli rätt: himmel, mark och det figurerna håller
som `mesh`, figurer som `bend`, allt annat som `many`.

## 6. Så blir det tecknat

Måtten är prövade i flera spel och är nästan desamma i alla. Börja med dem och ändra färgerna, inte linjerna.

| Del | Mått | Vad som händer annars |
| --- | --- | --- |
| `Toon` | `bands: 2`, `soft: 0.05`, `flat: 0.66`, `ink: 1.4`, `edge: 0.015`, `crease: 55.0` | utan `flat` ser målade ytor ut som plast |
| `Toon::shadow` | en kall färg: `[0.62, 0.53, 0.86]` i solnedgång, `[0.62, 0.66, 0.9]` i morgonljus | grå skuggor ser smutsiga ut |
| `Shade` | `ao_radius: 0.6`, `ao_strength: 0.6–0.75`, `soft: 2`, `sharp: 8` | figurerna svävar |
| `Look` | `bloom: 0.3–0.4` från `1.1` | det som lyser ser ut som papper |
| `Focus` | figurerna skarpa, `blur: 0.55–0.7` långt bort | bakgrunden stör striden |
| `Scene` | dimma i himlens färg, `fog_most` 0,36–0,6 ute | världen tar slut i en kant |

- **Solen snett mot ögat** ger långa skuggor och ljusa kanter. Då behöver huvudpersonen ett eget svagt
  ljus över axeln, annars är ryggen svart.
- **`Many { lined: false }`** för gräs, blad och skog långt bort. En linje runt varje strå är svart kludd.
- **Kantljus (`rim`)** bara på figurer som är stora i bild. På små blir det vita prickar.
- **Himlen** är en målad bild på en kupol runt ögat. Ett varv räcker sällan till: lägg bilden fyra
  gånger, varannan spegelvänd, så är den skarp och utan skarv.
- **Skuggan** har två kartor: `Scene::shadow_radius` 12–13 m runt striden, och `far` för hus och träd.

## 7. Att det är rättvist

- Varje slag varnar först, och varningen är formen på det som kommer. Kullens vakter varnar i knappt
  en sekund; något stort behöver mer.
- Alla får komma nära men bara en till fyra slå på samma gång. De andra håller en ring.
- Mitt i en rullning träffar ingenting, och efter en träff får spelaren en stund i fred: 0,4 s i Kullen, mer där många slår.
- Spara en tangent som trycks för tidigt: 0,22 s i `vy_sdk::fight`. Utan det känns spelet segt.
- Håll allt stilla i tre hundradelar när svärdet tar. Det är den billigaste kraften som finns.

### Någon som spelar utan bild

`vy_rules::trial::plays` låter någon spela reglerna från början till slut, många gånger, så sent och så förstrött som en
människa: `Human::NEW` svarar efter fyra tiondelar och tänker på annat en fjärdedel av tiden, `USUAL` och `GOOD` är
snabbare, och `POOR` är sju tiondelar sen: det den inte kommer igenom är en vägg. `trial::Minds` låter den bestämma sig en
gång för varje slag den ser, så ofta som du säger. Utan det kastar den tärning varje steg och kommer undan förr eller
senare, som ingen människa gör. Den säger hur många som vann, hur lång tid det tog och hur många gånger de föll. Skriv testspelaren före
grafiken, och kör om den varje gång en siffra ändras. `trial::corners` går in i varje hörn av en plats och säger var man
kommer in och inte ut. Kullens `rules/src/tests.rs` har båda.

### Bilderna och texterna

`vy-cli shots sida.vyp lista.txt --out bilder` tar många bilder ur ett bygge och skriver vad varje bildruta kostade. En
rad är en bild: ett namn, ett fönster och vad som görs.

```text
# namn     fönster      vad som görs
strid      1280x800     until:Spela tap:Spela mouse:235,0 down:W wait265 up:W press:E wait12 shot
telefon    844x390@2    until:Spela pad:START wait2 pad:left=0.3,-1 wait150
```

`until:` väntar på en text, `tap:` trycker på en, `down:`, `up:` och `press:` är tangenter, `mouse:` är den låsta musen,
`pad:` handkontrollen, `size:` ett annat fönster, och `again` stänger sidan och öppnar den med det den sparat. `--against <katalog>` jämför med bilderna från förra gången. Bygg
med funktionen `shots` i `vy-sdk` så kan raden också säga `plats=grottan`, och sidan frågar med
`vy_sdk::shots::said("plats")`.

`mock::with(|m| m.crowds(fönster, 24.0))` i ett prov säger vilka texter och knappar som ligger på varandra, sticker ut
ur fönstret eller är för små att trycka på. Gå igenom varje meny i fyra fönster: datorns, telefonens på sidan, en liten
telefon och en som hålls upp. `Table::alters` ställer spelet i det läge menyn hör till.

## 8. Vad det kostar

En triangel kostar 8 bränsle, en byte i listan 8, en byte i en modell som laddas upp 4 och en byte som
läses ur en fil 1, av 8 000 000 per frame.

| Scen | Dyraste bilden | Vad som kostar mest |
| --- | --- | --- |
| en boss på några tusen trianglar i en sal | 47 % | figurerna och salen |
| en trängsel | 70 % | 44 figurer på 2 500 trianglar |
| en äng med skog | 79 % | omkring 300 tuvor gräs och 116 träd |

`vy-cli conformance --stats` skriver talen för varje fall. Rita bara det ögat ser: räkna gräset
per tuva, och de utanför bilden kommer aldrig i listan. För sakerna i en värld gör SDK:t det:
`sight::Sight::new` en gång per frame och `Things::draw_seen` i stället för `draw`
(`docs/SDK.md`, del 2 i handboken).

## 9. Fel som är lätta att göra

- **Ett fel mitt i en bild avbryter resten av den**, och bilden ser ändå ut som en bild. `vy-cli render`
  och `vy-cli conformance` skriver vad sidan loggade. Läs det varje gång.
- `tint` på `mesh`, `bend` och `many` ligger i 0–2. Ett träffsken på 2,5 vägras, och då försvinner allt
  som skulle ha ritats efter. På `glass` och `sparks` går det till 64.
- Färger i `tint` är ljus, inte en färgs byte: 0,5 är inte halvvägs till vitt för ögat.
- En knapps nod-id ska vara negativt, annars finns knappen inte för musen.
- Ett ljud på en sekund är för mycket för en frame. Räkna några tusen sampel åt gången.
- En klippningsrörelse som själv går framåt flyttar figuren två gånger. Namnge höften i `clip`.
- Bygg inte upp en modell varje frame. Ladda upp den en gång och flytta dess matris.

## 10. Klart är det när

1. testspelaren vinner, den nya klarar det också till slut, och den som står still förlorar,
2. sidan har minst tre fall i `conformance/cases.toml`: starten, mitt i striden och den dyraste bilden,
3. inget fall loggar fel och ingen frame är över budgeten,
4. knappen går att klicka på och hela spelet går att spela med tangentbordet,
5. `Role::Image` på hela sidan beskriver scenen för den som inte ser den.
