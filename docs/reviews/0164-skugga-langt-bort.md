# PR #125 – Skugga långt bort (`dl_far`), och Däckets hus som kastar skugga

Granskat: `a342339` mot `github/grafik-spegel`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan ge en andra, större skuggkarta. Det som ligger utanför den första får sin skugga ur den
andra, så att figurerna har skarp skugga och husen långt bort också har en.

**Spec-id som berörs.** Nya: SPEC-L.24.1–L.24.5, L.25.1 och L.25.2. Ändrade: SPEC-9.3.3, L.2.3, L.14.1, L.16.1 och
L.17.1. Reglerna för den första kartan är frysta och orörda.

**Risk.** Allt som kastar skugga ritas en gång till, i en karta på 2048 × 2048.

## Räknas allt i budgeten?

Ja, det som ritas. Varje yta som kastar skugga betalar för sin ruta i båda kartorna, i samma funktion för båda vägarna,
innan något ritas. Det som inte kastar skugga kostar inget extra. Kartan har fast storlek, omkring 17 MB, så sidan kan inte
göra den större. En lista får ha en.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Priset är inte låst** (`far_tests.rs`, `spec_l_24_5`). Testet kräver bara att den andra kartan kostar mer. Jag lät
   den räknas som om kartan hade halva sidan, och alla 179 `spec_`-tester i `vy-render` var gröna. Det är samma lucka som för spegling och vatten (0163 och 0158); ta dem tillsammans.
2. **Två regler saknar egna tester** (SPEC-L.25.1 och L.25.2, `scene3d.rs:2284`). Jag tog bort hålen från urklipp i den andra
   kartan, och lät punkten flyttas efter den första kartans radie. Inget test i `vy-render` föll. Koden är rätt. GL-testet
   jämför de två vägarna och bör ta flytten, men har inget fall med urklipp i den andra kartan.

**Bevis.** CI är grön. GL-testets två fall är gröna (Mesa): 0,000 % av pixlarna avviker, värsta skillnaden 17 av 255. Mina
egna fall, med urklippta instanser som den första kartan bara delvis når, gav högst 0,006 %. De minsta och största tillåtna talen
för radie och räckvidd gav ingen krasch. Guldbilder: Däckets två, för att husen har fått skugga.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-skugga-langt-bort.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Webbvisningen i Chrome. Siffran 25 % av budgeten i PR-texten.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `spec_l_24_5` skriver ut talet.
- **Fynd 2: rättat för urklippen** (`spec_l_25_1_a_cut_has_its_holes_in_the_second_map`). Flytten längs normalen hålls av
  GL-testet.
