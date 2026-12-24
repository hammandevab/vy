# PR #117 – Kantljus i 3D-lagret (`dl_rim`), och Däckets figurer i motljus

Granskat: `e2724c0` mot `github/grafik-skarpa`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan ge en av sina bilder en ljus kant i solens färg, där ytan vänder sig bort från ögat och
solen står bakom den. Däckets fem figurer har det.

**Spec-id som berörs.** Nya: SPEC-L.10.1–L.10.5 och L.11.1. Ändrade: SPEC-9.3.3 och L.2.3. Inget fryst är rört.

**Risk.** Liten. En kant per bild, högst 64, är ett par räkningar till per pixel som ändå ritas.

## Fynd

Inga.

## Det jag prövade

- **Gränserna.** Bredden är minst 0,01, så ingen division med 0. En andra kant för samma bild nekas av importen, och den
  som ritar lämnar hela lagret oritat om en lista ändå har två.
- **Dubblettkontrollen** går igenom alla par, men först efter att antalet är prövat mot 64. En lista med 131 072 kanter
  nekades på 2 ms.
- **Vad som får kanten.** Glas, gnistor, band, vatten och `olyst` får ingen, i referensen och på grafikkortet lika.
- **Ett avsiktligt fel** (kanten avtar rakt i stället för i kvadrat) gick igenom `vy-render`s tester. GL-jämförelsen i CI
  tar det bara om felet finns på den ena vägen. Det är utseende, inte en gräns.

**Bevis.** CI är grön. GL-testets tre fall är gröna (Mesa): högst 0,002 % av pixlarna avviker. De slumpade listorna i
granskning 0155 hade med kantljus. Guldbilder: Däckets två, för att figurerna har fått kanten.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-kantljus.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Siffran 63 % av bränslet i PR-texten.

**Rekommendation.** Merge.
