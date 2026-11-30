# PR #31 – vy: avgiften per byte, bildkanten i IMAGE och provbygget för Windows

Commits `fd4acf6..289af39` (sex stycken). Granskaren skrev ingen av koden. Allt kört i en egen
arbetskopia på `289af39` (`/tmp/review31`, ren efteråt); sonder och skript i `/tmp/r31work`.

**Vad ändrades.** Värden tar nu 8 bränsle i stället för 32 per byte av display listen. Formning av
text kostar 32 som förut. Hopp och Dockor räknar med 8, och deras guldbilder har en ny siffra på
raden nederst. En utsträckt bild (`IMAGE` med `fit` 2) täcker nu hela sin ruta. Ett nytt
arbetsflöde bygger klienten och sidan `sprites` för Windows, med en `.cmd` som säger om
grafikkortet ritade.

**Spec-id som berörs.** Ingen mening ändras: `SPEC.md`, ABI:t och alla `Cargo`-filer har 0 ändrade
rader. Prövat mot SPEC-5.3.3 (talet är runtimens egen konvention), SPEC-5.2.3 (`IMAGE`), SPEC-6.1.2
och SPEC-9.3.2 (hur stor en lista kan bli), och mot bilaga D ("ingen klient släpps med
`abi_version()` 101 före" frysningen). `tools/spec_trace.py`: 152 av 152.

**Risk.**
- **Avgiften.** En sida kan skicka fyra gånger så mycket per anrop. Huvudprocessen avkodar det i
  omkring 0,65 ns per byte, och rasteriseringen har en egen budget.
- **Bilden.** En bild med `contain` kan fortfarande tappa en kantkolumn (fynd 1).
- **Windows.** Ägarens prov kan ge fel besked, eller inte starta alls (fynd 3). Ett 1.1-bygge
  som inte är fryst ligger öppet i Actions (fynd 4).

Ingen sandlåda och ingen capability berörs.

**Bevis.** Det här har jag själv kört:

- **Guldbilderna.** `vy-cli conformance --update` skrev om alla 133 fall på `289af39`, och 0 filer
  ändrades, byte för byte. Det gäller alltså också `sprites`, som har en utsträckt bild: rättningen
  av bilden ändrar ingen guldbild. Hopps och Dockors bilder före och efter skiljer bara på raden
  nederst, i en remsa 10–32 bildpunkter hög (46–563 bildpunkter per bild). Jag har tittat på dem:
  bara "budget ≈ N %" och bredden på rutan bakom raden skiljer. I de semantiska träden skiljer bara
  radens text och bredd.
- **Talen i anteckningarna stämmer.** `conformance --stats` ger Dockor 0,45 / 0,81 / 1,53 / 2,05 /
  2,54 / 3,12 M och Hopp 2,84 M (36 %) och 3,21 M (40 %). Hopps egna tester ger 3,45 M och 3,78 M.
  Glittret ger 2 421 och 2 451 ritsteg, mot 1 500 och 1 791 med 32; det prövade jag genom att sätta
  Hopps `BYTE` till 32.
- **"0,5 ns per byte" håller.** Mitt eget program (vy-dl i release, 3 000 fyrhörningar) ger
  0,57 ns per debiterad byte i flikprocessen och 0,65 ns per byte när listan avkodas. En full lista
  med 65 535 `RECT` är 1,64 MB och kostar 13,1 M bränsle, som kommentaren säger.
- **Prestandagrinden.** Jag räknade om `/tmp/abi11/p2_*.json`, bästa körning mot bästa. Jag får
  samma spann som anteckningen, och 0 rader är över gränsen.
- **Testet för bilden fälls av den gamla räkningen.** Med den gamla koden fallerar det på
  `raster.rs:2429`, granskarens vittne.
- **Windows.** Körningen 46481623075 är grön. Jag laddade ned artefakten: `.cmd`- och `.txt`-filen
  är desamma som i repot, och `vy-shell.exe` är ett fönsterprogram (Windows GUI). Skärmbilden mot
  guldbilden `sprites-800x600@1` under verktygsraden: 0 av 417 600 bildpunkter skiljer.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. Arbetsflödet har bara läsrätt, och varje action är låst till en
bestämd version. Nyckeln skapas och raderas på byggmaskinen, och artefakten innehåller bara de
fyra filerna. Hur stor en lista kan bli: se fynd 2.

**Rekommendation.** **Merge** av del 2–5. Fynd 1–6 bör rättas efteråt, och fynd 3 innan ägaren
provar på Windows. Del 1 ligger redan på `main` (fynd 8).

## Fynd

1. **Bör rättas – `contain` tappar fortfarande en kantkolumn.** Rättningen gör det den lovar: vid
   `stretch` täcker bilden rutan, och vid `cover` och `contain` täcker den rutan längs den axel
   som skalan räknas från. Men den andra axeln kan fortfarande hamna en hårsmån innanför kanten.
   Det händer när bildens och rutans form är lika, så när som på ett avrundningsfel, och kanten
   ligger mitt på en bildpunkt.
   - **Vittne, kört i den riktiga koden.** En bild 300 × 200 med `contain`, i en ruta
     100 × (100·200/300) som börjar vid 0,5, ritas från bildpunkt 1 i stället för 0. Med `stretch`
     i samma ruta täcker den 0–100.
   - **Hur ofta.** Med rutor som en sida räknar fram i bildens form (höjd = bredd·ih/iw) tappade
     12–24 % av fallen en kantrad eller kantkolumn när kanten låg mitt på en bildpunkt. Före
     rättningen var det 15–25 %. Det är räknat i en f32-kopia av `place`
     (`scripts/place_freq.py`).
   - **Vad testet missar.** Det prövar bara kvadratiska bilder i rutor med tydligt annan form.
   - **Förslag.** Låt båda axlarna täcka rutan när kvoterna skiljer högst en avrundning, och pröva
     icke-kvadratiska bilder i rutor med bildens egen form.
2. **Bör rättas – en lista kan byggas över flera anrop, så avgiften sätter ingen gräns per bild.**
   - **Vad sonden visar.** En lista som påbörjas i `vy_event` förblir öppen genom flera händelser,
     och den lämnas sedan ut av en `vy_frame` som inte ritar något. Min sond: tre händelser med
     20 000 `RECT` var gav en bild med 1 500 001 byte och 60 000 opkoder.
   - **Vad som gränsar.** Per anrop gränsar avgiften: 64 M / 8 = 8 MB, och 4 MB för banor, vars
     kommandon betalas två gånger. Per bild finns bara taket i `ipc.rs` på 64 MB. Att avkoda 64 MB
     tar omkring 40 ms, utan budget.
   - **Varför nu.** Felet fanns före den här ändringen. Men en sida får nu skriva fyra gånger så
     mycket per anrop, och kommentaren som ändrades i `ipc.rs:31-34` resonerar bara per anrop.
   - **Inte mätt.** Hur många händelser per bild en sida kan få.
   - **Förslag.** Släng i stället för att stänga en lista som lämnats öppen före `vy_frame`
     (`lib.rs:634-643`), eller rätta kommentaren.
3. **Bör rättas (före ägarens prov) – `.cmd`-filen kan ge fel besked, och ingen har kört den.**
   - **Fel rubrik.** Den väljer "GRAFIKKORTET RITADE SPRITES" ur raden när fönstret öppnas, också
     om klienten senare skriver `GL failed …` och går över till processorn (`window.rs:256`). Leta
     efter "GL failed" först.
   - **Kan saknas på datorn.** `vy-shell.exe` behöver `VCRUNTIME140.dll`, enligt `objdump`, och
     ingenstans i repot länkas den in statiskt. På en dator utan Visual C++-paketet startar Vy
     inte, och då säger `.cmd`-filen bara "Vy skrev ingenting". Instruktionerna nämner inte det.
   - **Sista raden.** Där söker `findstr` på fyra strängar av olika längd utan `/i`. Det är ett
     känt fel i `findstr` att en sådan sökning kan missa en rad. `/i` undviker det.
   - **Aldrig körd.** CI kör `--screenshot` direkt, inte `.cmd`-filen, och kollar bara radslut.
     Att `cmd` väntar på ett fönsterprogram och att dess stderr hamnar i filen bör stämma, men det
     har inte prövats på Windows.
4. **Bör rättas (ägarens beslut) – ett bygge med ofryst 1.1 ligger alltid öppet.** `windows-prov`
   körs vid varje push till `main` och sparar en 1.1-klient i 30 dagar. Repot är publikt, så vem
   som helst med ett GitHub-konto kan ladda ned den. Det stämmer med Mac-bygget och
   `RELEASING.md`, men bilaga D säger att ingen sådan klient släpps. Ägarens behov är ett enda
   prov, så det räcker att köra arbetsflödet för hand (`workflow_dispatch`), eller bara när
   `tools/windows_prov/` ändras, som för Mac.
5. **Bör rättas – avgiften för klipp är inte prövad.** Jag lät `dl_clip_push` och `dl_clip_pop`
   ta 32 igen, och alla 76 tester i `vy-runtime` var ändå gröna. Hopp och Dockor klipper inte, så
   inte heller testerna i `vy-cli` kan märka det. Lägg till klippen i
   `spec_5_3_3_drawing_costs_a_quarter`.
6. **Bör rättas – text med gamla tal.**
   - `conformance/README.md:112`, som hör till den publicerade sviten, säger "32 per byte of text,
     path".
   - Överst i `modules/hopp/src/gfx.rs` står 32-talen (800, 3 232, 5 536).
   - `vy-runtime/src/tests.rs:890-893` kallar testets trekant (36 byte, 664) "a four-cornered face".
     En fyrhörning är 808.
   - Dyraste nivå 6-bilden står som 3,18 M i `EXEMPEL.md` och i anteckningen, men testet ger
     3 196 642 i 3440 × 1440.
   - Commit-texten och Hopps testkommentar säger att glittret inte längre hålls vid sin andel. I
     20 000 × 1 000 gör det fortfarande det: utan taket blev det 7 834 ritsteg och 6,80 M, över
     `ROOM`.
7. **Notering – rättningen i M3-rastreraren prövas inte.** Jag lade tillbaka den gamla räkningen i
   `raster_reference.rs`, och alla 59 tester i `vy-render` var ändå gröna. Inget jämförande test
   har en bildkant mitt på en bildpunkt. Filens rubrik säger fortfarande "kept byte for byte".
8. **Notering – process.**
   - `ca660d6` och `c64e784` pushades till `main` före granskningen: körning 46475310162 (röd) och
     46481623075 (grön), båda vid push. Artefakten är alltså redan ute, till 30 december.
   - `ci` på `main` är röd för `fd4acf6`, `ca660d6` och `c64e784`. Ett macOS-jobb avbröts efter
     15 minuter utan att något steg körts; det är maskinbrist och inte den här koden.
9. **Notering – testerna är meningsfulla men låsta vid dagens tal.**
   - Dockors högsta nivå ska ligga på 35–45 %; den ligger på 40,0 %. Hopps skillnad mellan
     20 000 och 5 120 i bredd får vara 2,5 %; den är 1,8 %. Båda fångar en avgift som glider.
   - Hopps egna tester är gröna också med `BYTE` = 32 (70 av 70). Det är bara testet i `vy-cli` som
     binder sidan till runtimen.
   - `PLAIN` (1,05 M) är nu 2,4 gånger det uppmätta 0,44 M. Det är generöst, men summan
     6,55 + 1,05 + 0,4 = 8,0 håller.

**Inte prövat.** `.cmd`-filen på Windows, GL-vägen på ett riktigt grafikkort, SmartScreens ord på
svenska, macOS. Jag har inte kört `vy-dev build`, och ingen nyckel har skrivits.
