# PR #116 – Skärpedjup i 3D-lagret (`dl_focus`), och Däcket sett som konceptbilden

Granskat: `f3aa821` mot `github/dacket-fler`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan säga på vilket avstånd bilden är skarp; det som står närmare eller längre
bort blir mjukt, som genom en lins. Däcket ses nu lågt bakom svärdsmannen med mjuk bakgrund.

**Spec-id som berörs.** Nya: SPEC-L.8.1–L.8.5 och L.9.1–L.9.4. Ändrade: SPEC-9.3.3 och L.2.3. Inget fryst är rört.

**Risk.** Liten. Opkoden bär fem tal och ingen adress. Den kan bara göra bilden mjuk och kosta tid.

## Fynd

Inga.

## Det jag prövade

- **Talen.** Varje tal prövas när sidan ger det och igen av den som ritar. `NaN`, oändliga och för stora tal gav inget
  lager, eller nekades. Det mjuka fördelas med ett tal som kan vara 0; koden delar inte då.
- **Kostnaden.** Den räknas före ritningen: en enhet per pixel och förpasset, som specen säger. Testet jämför med exakta
  tal, inte bara "mer än förut".
- **Ett avsiktligt fel** (skarpt också framför avståndet) fångades av två tester.
- **Hela traven, för #116–#125.** 60 000 listor med opkoderna i slumpad ordning, dubblerade och borttagna: importerna och
  den som ritar var överens om varenda en. 980 listor med de största tillåtna talen, och nästan 3 000 med skräp inskrivet
  i byten, gav ingen krasch. Var sextonde ritades två gånger, med samma bild.

**Bevis.** CI är grön. `spec_trace.py` ger 439 av 439 på toppen. GL-testets fyra fall är gröna (Mesa, utan riktigt
grafikkort): 0,000 % av pixlarna avviker, värsta skillnaden 25 av 255. Guldbilder: Däckets två, för att kameran är flyttad.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-skarpedjup.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Siffrorna 63 % och 18 % för Däcket i PR-texten.

**Rekommendation.** Merge. Grenen saknar ett commit som #115 har fått efteråt; de går ihop utan konflikt.
