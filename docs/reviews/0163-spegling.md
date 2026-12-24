# PR #124 – Spegling i vattnet (`dl_mirror`), och Däckets hav som speglar skeppet

Granskat: `f7325d2` mot `github/grafik-urklipp`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Vattnet speglar det som står över det. Klienten ritar först scenen en gång till, sedd genom vattenytan,
och vattnet läser den bilden.

**Spec-id som berörs.** Nya: SPEC-L.22.1–L.22.5, L.23.1 och L.23.2. Ändrade: SPEC-9.3.3, L.2.3, L.14.1, L.16.1 och
L.17.1. Inget fryst är rört.

**Risk.** Hela scenen ritas en gång till. Räknas inte det kan en sida dubbla arbetet gratis.

## Räknas allt i budgeten?

| Arbete | Räknas |
| --- | --- |
| Det som ritas i spegelbilden, med ljusen | **Ja**, lika på båda vägarna: en funktion prissätter innan någon ritar |
| Vatten, glas och gnistor | Ritas inte i spegelbilden och kostar inget där |
| Att tömma och slå ihop en bild till i fönstrets storlek | **Nej** (fynd 2) |
| Att prissätta själva speglingen | **Nej** (fynd 3) |

Taket för hela lagret är detsamma som förut, så en elak sida får inte mer ritat med spegling än utan.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Priset är inte låst** (`mirror_tests.rs`, `spec_l_22_5`). Testet kräver bara att en spegling kostar mer. Jag halverade
   priset och tog bort ljusens del, och alla 179 `spec_`-tester i `vy-render` var gröna båda gångerna. Det här priset är
   hela skyddet. Skriv ut talet.
2. **En bild till i fönstrets storlek kostar ingenting** (`scene3d.rs:1105`, SPEC-9.3.3). Utan en enda yta tog lagret 41 ms
   utan spegling och 78 ms med, i mjukvara vid 1280 × 800. Skärpedjup och linjer betalar en enhet per pixel för sådant.
   Minnet nämns inte i hotanalysen: omkring 460 MB på grafikkortet i ett 4K-fönster (räknat). Det släpps först när en bild
   helt saknar 3D (`gl3d.rs:3221`), också om sidan har slutat spegla.
3. **Prissättningen tar längre tid.** En miljon trianglar tog 42–116 ms att räkna utan spegling och 79–225 ms med, på två
   kärnor och innan något ritas. Hörnen räknas om för varje triangel (`scene3d.rs:1372`); bilden räknar dem en gång.
4. **Speglingen är bara provad i skala 1.** Jag tog bort skalan ur vågornas flytt utan att ett test i `vy-render` föll, och
   GL-testets fall för spegling kör skala 1. Koden är rätt: mina egna fall i skala 0,5 till 2 gav högst 0,006 %. Lägg till ett fall i skala 2.

**Bevis.** CI är grön. GL-testets tre fall är gröna (Mesa): 0,000 % av pixlarna avviker. Det som står under vattenytan syns
inte i spegeln (befintligt test). Guldbilder: Däckets två, för att havet speglar.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-spegling.md`. Den bör få med minnet och bilden i fynd 2.

**Inte prövat.** Ett riktigt grafikkort, så varken minnet eller tiden där. Webbvisningen i Chrome.

**Rekommendation.** Merge. Fynd 1 är några rader och kan tas på toppen direkt.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `spec_l_22_5` skriver ut talet: en åttondel av summan av fönstrets och spegelbildens rutor.
- **Fynd 2: rättat.** En `MIRROR` kostar nu också en enhet per pixel i fönstret (SPEC-9.3.3). Minnet släpps när en sida inte
  har speglat på 600 bilder, och skuggkartan för `FAR` likaså. Hotanalysen nämner båda.
- **Fynd 3: rättat.** Hörnen räknas en gång för varje kamera, spegelbilden och den andra skuggkartan med.
- **Fynd 4: rättat.** `spec_l_23_2_the_ripple_follows_the_scale` jämför skala 1 och 2.
