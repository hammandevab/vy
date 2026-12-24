# PR #129 – Molnskugga i 3D-lagret (`dl_clouds`), och moln som driver över Däcket

Granskat: `ac9dae6` mot `github/grafik-vind`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan lägga en bild över solens ljus, så att marken får mindre sol där bilden är mörk. Sidan flyttar
bilden själv, så samma lista ger samma bild.

**Spec-id som berörs.** Nya: SPEC-L.30.1–L.30.5, L.31.1 och L.31.2. Ändrade: SPEC-9.3.3, L.2.3, L.14.1 och L.16.1. Inget
fryst är rört.

**Risk.** Sidan väljer hur utdragen bilden är. Ett mycket litet tal ger stora tal i räkningen, som inte får läsa utanför
bilden eller ge olika svar på olika datorer.

## Kan sidans tal ställa till det?

| Prov | Resultat |
| --- | --- |
| Läsa utanför bilden | Går inte. Läget slås runt bilden innan den läses, hur stort det än är |
| Dela med noll | Går inte. Solens höjd räknas som minst 1/16, och utdragningen är aldrig 0 |
| Solen vid horisonten, eller 5 000 enheter från origo | 0,000 % avviker mellan grafikkortets väg och referensen |
| Utdragning ned till 0,001 | 0,000 % avviker |
| Den minsta tillåtna utdragningen, 2^-20 | **33 % avviker** (fynd 1) |

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Den minsta utdragningen ger olika bild på grafikkortet** (SPEC-L.30.2 och `vy-abi`). SPEC-11.3.3 tillåter 0,5 %. Ingen
   sida har nytta av så små tal: hela molnbilden blir en miljondels enhet bred. Höj gränsen, till exempel till 0,01, innan
   bilaga L fryses. Efteråt går det inte. Det är samma sorts fynd som vattnets hastighet i 0158.
2. **Moln över genomsken har inget test** (`scene3d.rs`, `cloud_factor` i `shade_at`, SPEC-L.31.1). Jag lät molnen strunta i
   ljuset som går genom en yta, och alla 225 tester i `vy-render` var gröna. GL-testet har inget fall med båda. Koden är
   rätt: mina egna fall med båda gav 0,000 %.

**Bevis.** CI är grön. GL-testets tre fall är gröna (Mesa): 0,000 % av pixlarna avviker. Priset är låst till exakt 64 enheter;
jag tog bort det, och testet föll. Guldbilder: Däckets två, för att molnen ger skugga.

**Nya beroenden.** Inga. Däcket har en ny bild, `moln.png`, på 11 KB.

**Hotbild.** Ny ABI-import: `hotanalys-molnskugga.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort: räkningen med små tal kan vara sämre där än i Mesa. Webbvisningen i Chrome.

**Rekommendation.** Merge. Fynd 1 ska rättas före frysningen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Den minsta `scale` är 0,01 (SPEC-L.30.2).
- **Fynd 2: rättat.** `spec_l_27_1_the_clouds_shade_what_comes_through`.
