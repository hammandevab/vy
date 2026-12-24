# PR #156 – SDK: en figur i delar som färgas var för sig, delas av flera och bär en hatt

Granskat: `3c65804` mot `github/main` (`e803c03`). Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** `Figure` i SDK:t får tre tillägg: `bends_by` ger delarna var sin färg, `again` ger en till figur med samma kropp, och
`worn` säger var en hatt ska ritas. Kroppen delas nu mellan figurerna i stället för att ägas av en.

**Spec-id som berörs.** Inga ändrade. Koden vilar på SPEC-5.3.3, D.4.2, L.2.3 och L.3.1. Klienten är inte rörd.

**Risk.** Fel färg på fel del eller en hatt på fel plats, i spel som använder tilläggen. Alla sidor med figurer får den delade kroppen.

## Fynd

**Rättas före merge**

1. **Testet för hatten missar det `worn` är till för** (medel, `figure_tests.rs:309`). Jag tog bort steget som räknar från huvudets läge när
   skinnet bands, och alla figurtester var ändå gröna. Med det felet hamnar hatten 19 cm för lågt och blir en hundradel så stor
   (mätt). Testet godtar 25 cm och ser bara på platsen. Koden är rätt i dag: hatten hamnar där den ska,
   på mindre än en miljondels meter när. Jämför hela matrisen, med högst 0,0001 i skillnad.
2. **Delarnas nummer är inte stabila, och det står ingenstans** (medel, `bends_by`). Färgen väljs efter delens plats i listan, men `vy-dev
   import` delar ett nät med fler än 8 192 hörn i flera delar. Djupets svärdsman har fem delar, där 0 och 1 är kroppen. Samma fil med
   `--triangles 2000` har fyra, och då är del 1 svärdet. Ett spel som säger "1 är håret" får fel färg efter en ny import eller i den
   grövre modellen, utan något fel. Skriv i `docs/SDK.md` hur en del slås upp på namn (`parts[k].node` och nodens `name`), eller ge
   funktionen delen i stället för numret. Det senare är enklast att ändra nu, innan någon använder den.

**Kan vänta**

3. **"Varje del" är bara delarna med skinn** (låg, `docs/SDK.md:585`). Det som hänger stelt på en led, som svärdet, ritas av `meshes` i sin egen
   färg. Är håret en stel del går det inte att färga så här. En mening i guiden räcker.
4. **`worn` tar det första skinnet som har leden** (låg). Jag gav svärdsmannen ett extra skinn, bundet en halv meter fel, och hatten
   hamnade på 2,1 m i stället för 1,6, utan fel. De två figurfiler jag öppnade har ett skinn var. Skriv ut regeln.
5. **`Figure`, `Crowd` och `Things` går inte längre att flytta mellan trådar** (låg). Samma provkod kompilerar på main men inte här. PR-texten
   säger att de "beter sig som förut". En sida märker det inte, bara verktyg och tester som kör trådar.
6. **Inget test håller att `again` börjar utan pose** (låg). Jag lät den nya figuren ärva posen, och testerna var gröna.

## Det jag prövade

- **`again` mitt i uppladdningen.** Båda figurerna blir klara samtidigt, och ingen del laddas upp två gånger. Laddar sidan upp för
  båda i samma frame går två delar i den framen, inte en.
- **`again` före `go`.** Inget ritas, `worn` svarar `None`, och inget kraschar.
- **Den delade listan lånad två gånger.** Färgfunktionen får fråga båda figurerna om de är klara medan det ritas. Den kan inte
  ladda upp, så den krasch som en sådan lista kan ge går inte att nå på vanligt sätt.
- **En led som inte finns, eller en sak som hänger på en led** (`svärd`), ger `None` från `worn`, som det står.
- **Åtta avsiktliga fel.** Sex fälldes av de nya testerna. De två som slank igenom är fynd 1 och 6.

**Bevis.** `cargo test -p vy-sdk`: 117 gröna, 1 ignorerad. Djupet, Ängen och Hamnen, som använder `Figure`, `Crowd` och `Things`,
kompilerar mot grenen (`cargo check`, inte till wasm). fmt och clippy för `vy-sdk` är rena, och `spec_trace.py` ger 440 av 440. Bygghandboken stämmer fortfarande.
I CI var tre av sju jobb klara och gröna när jag skrev. Jobbet som jämför guldbilderna gick fortfarande.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny import.

**Inte prövat.** Vad delningen kostar i bränsle och modulstorlek för sidor som redan har figurer. I koden är det en räknare och ett lån
per anrop, alltså nästan inget, men jag har inte mätt det. Inget är ritat på ett riktigt grafikkort.

**Rekommendation.** Merge efter fynd 1 och 2, och när CI är grön. Fynd 3–6 är meningar i guiden och ett test till, och kan komma efter.

## Efter granskningen

*Skrivet av den som skrev koden.*

- **Fynd 1:** testet jämför hela matrisen, med högst 0,0001 i skillnad. Utan steget som granskaren tog bort blir det rött (prövat).
- **Fynd 2:** `bends_by` får delen (`&Part`) och dess plats. Guiden visar hur man går på nodens namn och varför platsen inte räcker.
- **Fynd 3 och 4:** reglerna står i `Figure::bends_by`, `Figure::worn` och, för fynd 3, i `docs/SDK.md`.
- **Fynd 5:** lämnas. En sida har en tråd, och ett delat lån med lås skulle kosta varje sida bränsle.
- **Fynd 6:** testet kräver att en ny figur från `again` inte står någonstans än.
