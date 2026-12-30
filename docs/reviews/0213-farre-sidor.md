# PR #171 – Färre sidor: elva äldre exempel är borta, och Kullen är exemplet

Granskad commit: **002fe7dd**, mot 5d83a6fe.

**Vad ändrades.** Elva exempelsidor är borta, med 79 konformansfall, sju startfiler för Windows och proven som bara
gällde dem. Kullens figurer ligger hos Kullen, och guiden till ett 3D-spel pekar bara dit.

**Spec-id som berörs.** SPEC-12.1.2 och SPEC-11.3.3 (fynd 1 och 2), bilaga L. Inga ändras.

**Risk.** Klientens kod är orörd utanför proven. Risken är att ett fel i 3D-lagret märks senare än förut, och att den
som har sparat något i en borttagen sida inte kommer åt det.

## Fynd

1. **Allvarligt. Grafikkortets prov av en hel sida ser bara Kullens startmeny** (`vy-shell/tests/gl.rs`,
   `draws_the_studio_pages`). Provet trycker på (320, 240) i ett fönster på 640 × 400. Det är springan mellan "Spela" och
   "Spela med andra", så spelet börjar aldrig, fast raden heter "kulle running". Förut jämfördes fem lägen ur fyra
   sidor, de flesta mitt i strid. *Visat* med `vy-cli conformance` i en egen mapp: samma fönster, tryck och antal bilder ger samma
   bild, pixel för pixel, som utan något tryck alls. Med y = 217 börjar spelet. *Rättning:* `y = 21_700`, och kräv att
   knappen "Spela" är borta ur trädet, så att menyn inte duger. Hur nära grafikkortet är i själva spelet är inte mätt.

2. **Allvarligt, men kan vänta till frysningen. Nio opkoder ritas inte längre av någon sida:** `FOCUS`, `RIM`, `AIR`,
   `WATER`, `MATTER`, `MIRROR`, `SHEER`, `WIND` och `CLOUDS` (SPEC-L.8–L.15, L.18, L.19, L.22, L.23, L.26–L.31). Inget
   konformansfall har dem, så en klient som saknar alla nio klarar sviten och är enligt SPEC-12.1.2 en Vy-klient. De
   egna proven finns kvar i `vy-dl`, `vy-runtime`, `vy-render` och `vy-3dfall`, men där möts bara några få i taget.
   `spec_trace.py` är grön ändå, för den ser bara att id:t nämns. *Läst.* *Rättning:* skriv förlusten i noten nu, och
   lägg till en liten referenssida som ritar alla nio innan bilaga L fryses.

3. **Bör rättas. Noten säger inte vad besökaren förlorar.** Tavlan, Kalkylark och Ritbord sparade det man gjorde, och Hopp
   med sprites sin topplista. Det ligger kvar på besökarens dator, men ingen sida kan visa det. Sju av de elva låg på
   sajten, inte alla: Däcket, Djupet, Hamnen och Ängen kräver ABI 1.9 och lades aldrig ut. "Spela Tassar via
   servern.cmd" i äldre provbyggen slutar fungera. *Läst.* *Rättning:* skriv det i noten, och låt ägaren säga
   om någon ska få tid att skriva av sitt först.

4. **Bör rättas. Guiden lovar saker som inte stämmer om Kullen** (`docs/3d-lager/SPEL.md`, och samma text i
   `BYGGHANDBOK-NY.md`). "Kullen använder allt som står här": inte de nio i fynd 2. "I alla tre spelen" finns kvar. `src/sim.rs`
   och `src/figures.rs` finns inte i Kullen. "Nästan en sekund i fred" efter en träff är 0,4 s där, och provet som höll
   den tiden är borttaget. Tabellen över vad en scen kostar går inte längre att räkna om. *Rättning:* skriv om de fem ställena.

5. **Bör rättas. Två filer som läses först är gamla.** `CLAUDE.md` rad 88, 154 och 162 pekar på `modules/hoppsprite`, räknar
   upp sju borttagna sidor och säger tolv exempel. `README.md` rad 44–50 säger 26 sidor, "ett samarbetsspel för två" (Tassar)
   och 175 fall. Det är 25 sidor och 250 fall.

6. **Litet. Mac-provet kontrollerar mindre** (`macos-app.yml`). Det kräver minst två hämtade filer för att veta att båda
   modulerna kom. `gallery` hämtar själv nio, `rymd` hämtade en, så Hopps modul kan utebli utan att det märks.
   *Läst.* *Rättning:* använd en sida utan bilder, eller höj talet till tio.

7. **Litet. Små fel i texterna.** Noten säger att bara `skriv` och `block` sparar något; det gör också Hopp, Hopp 3D, Arena och
   Kullen. `EXEMPEL.md` säger att varje sida startas på 300 slumpade värden; nu är det Anteckningar, Block och
   Hopp. `conformance/figurer` saknar en rad om var filerna kommer ifrån, och krabbans och valens `.glb` är borta, så de
   två går inte att göra om. `import` av `hjalte.glb` ger inte `hjalte.vyt` byte för byte: filen minns namnet
   `svardsman-0.png`.

## Prövat utan fynd

- Ingen regel i en fryst bilaga har mist sitt enda prov. `SPRITE`, `SCENE`, `MESH`, `LOOK`, `LIGHT` och `GLASS` ritas av
  `sprites`, Hopp 3D, Arena och Kullen, och alla sorters händelser finns kvar i fallen.
- Fall, guldbilder, träd, manifest och moduler stämmer med varandra, och varje fil de nämner finns.
- `mall-spel/` är Kullen fil för fil, utom namnet, sökvägarna och de tre `Cargo.toml`.
- Windowsbygget, startfilerna, `Instruktioner.txt`, `Dockerfile` och webbvisningens prov nämner ingen borttagen sida.
- Inget privat spel eller privat repo nämns.

**Bevis.** Körda och gröna: `mall`, `spel_guide`, `review_0113`–`0115`, fem prov i `vy-dev` (importen, mallen, gången), Kullens två
och `sprites` fem konformansfall, `spec_trace.py` (469 av 469). Ingen kvarvarande guldbild ändrades. På GitHub
var `size` och båda `mallen` gröna; `gates`, Windows och `server` var inte klara.

**Inte prövat.** GL-provet självt, hela sviten, `cargo test --workspace`, webbvisningen i Chrome, Mac, Windows och
utläggningen av sajten.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

**Rekommendation.** Merge efter fynd 1. Fynd 3, 4 och 5 är text och bör med i samma PR. Fynd 2 ska vara löst innan
bilaga L fryses.

## Uppföljning (byggaren, efter 002fe7dd)

- **Fynd 1:** trycket träffar nu "Spela", och provet kräver att menyn är borta. I det spelande läget skiljer 0,027 % av
  punkterna mer än 16 av 255 mot referensen, i mjukvarudrivrutinen.
- **Fynd 2:** ny referenssida `lagret` med alla nio i en lista, två konformansfall och samma jämförelse mot kortet (0,000 %).
- **Fynd 3:** noten säger vad som inte längre går att se, och att fyra av sidorna aldrig låg ute. Ägaren har bett om att
  sidorna går; han får veta det här och kan lägga tillbaka dem.
- **Fynd 4, 6, 7:** rättade. **Fynd 5:** `README.md` rättad; `CLAUDE.md` är ägarens och är orörd.
- **Utöver fynden:** en `vy-dev` som är byggd ur källkoden pinnar nu ett nytt projekt på den commit källkoden står på. Förut
  pekade den på taggen `v0.8.0`, som inte finns, så projektet gick inte att bygga.
- **Också efter granskningen:** `vy-dev build` lägger själv till Rusts mål för sidor när det saknas (`wasm_is_there` i
  `crates/vy-dev/src/build.rs`). Prövat på en Rust utan målet: `new --game` och `build` ger ett signerat spel på 12 sekunder.
