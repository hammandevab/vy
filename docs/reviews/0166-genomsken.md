# PR #127 – Genomsken i 3D-lagret (`dl_sheer`), och Däckets segel i motljus

Granskat: `c5cdb6e` mot `github/grafik-instanser`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan säga att en bild är tunn som tyg eller löv. Då lyser solen genom ytan bakifrån, och det som
skuggar baksidan håller ljuset borta.

**Spec-id som berörs.** Nya: SPEC-L.26.1–L.26.5 och L.27.1. Ändrade: SPEC-9.3.3, L.2.3, L.14.1, L.16.1 och L.17.1. Inget
fryst är rört.

**Risk.** Liten. Importen tar ett bildnummer och ett tal, och läser inget minne.

## Kan en sida få arbete gratis?

Nej. Hotanalysen säger att skuggan läses en gång till för varje pixel, men det är för försiktigt räknat: en yta får solen
antingen framifrån eller bakifrån, aldrig båda. En genomskinlig yta kostar därför aldrig mer än en solbelyst. Priset är låst
till exakt 64 enheter i ett test; jag tog bort det, och testet föll.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Regeln om skuggan på baksidan hålls inte av något test** (`scene3d.rs`, `shade_at(-1.0)`, SPEC-L.27.1). Specen säger att
   punkten ska flyttas ut på ytans baksida innan skuggan läses. Jag flyttade den ut på framsidan i referensen: alla 225 tester i `vy-render`
   var gröna, och GL-testet såg bara 0,175 % avvikelse, under gränsen 0,5 %. Med felet skuggar ett segel sig självt. Testets
   segel kastar ingen skugga; låt det göra det.
2. **Gränsen 64 prövas inte där lagret ritas** (`sheer_tests.rs`, `spec_l_26_4`, SPEC-L.26.4). Jag tog bort den, och allt var
   grönt. Vindens test har ett fall med 65; lägg till samma här. Importens gräns är testad.
3. **Böjda figurer med genomsken har inget test.** Jag stängde av det för dem, och allt var grönt. Koden är rätt: mina egna
   fall med böjda figurer gav högst 0,001 % avvikelse mellan grafikkortets väg och referensen.

**Bevis.** CI är grön. GL-testets två fall är gröna (Mesa): 0,001 % av pixlarna avviker. Guldbilder: Däckets två, för att
seglet lyser.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-genomsken.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Webbvisningen i Chrome.

**Rekommendation.** Merge. De tre testerna är några rader var och kan tas på toppen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `spec_l_27_1_a_sail_does_not_shade_its_own_back`: seglet kastar nu skugga i ett eget fall.
- **Fynd 2: rättat.** `spec_l_26_4` har ett fall med 64 och ett med 65.
- **Fynd 3: rättat.** `spec_l_27_1_a_bent_sail_lets_the_sun_through`.
