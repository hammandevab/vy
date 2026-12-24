# PR #134 – Matte, former och figurer i SDK:t

Granskat: `82b9aeb` mot `github/import-farre`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Det varje 3D-sida behöver ligger nu i `vy-sdk`: sinus och rot, matriser, enkla former, och figurer som går
från pose till pose. Djupet använder det och har inget eget beroende kvar.

**Spec-id som berörs.** Inga. ABI:t och klienten är inte ändrade.

**Risk.** Att matematiken ger olika svar på olika datorer. Då skulle samma sida inte längre ge samma bild (SPEC-2.1.5).

## Stämmer matematiken?

Ja. Allt räknas med de fyra räknesätten i en fast ordning, så att varje dator får samma bitar. Jag jämförde med Rusts egna
funktioner på 20 miljoner slumpade tal i hela talområdet:

| Funktion | Största skillnad, i sista siffran |
| --- | --- |
| roten | 0 |
| `cos` | 2 steg |
| `exp`, `ln`, `atan2` | 1 steg |
| `sin` | 66 steg, vid 17 907, där sinus nästan är 0 |

Det sista är väntat och syns inte. Dokumentationen säger att siffrorna försvinner för stora tal.

**Fynd.** Inga.

**Bevis.** CI är grön. Djupets tre guldbilder är nya, för att sista siffran i sinus flyttar däckets kanter lite, högst 0,06 %
av bildpunkterna enligt PR-texten. Guiden skiljer på det som fungerar i släppta klienter och det som kräver ABI 1.9, och
bygghandboken har bara det första.

**Nya beroenden.** Inga, och ett färre.

**Hotbild.** Oförändrad.

**Inte prövat.** Samma bitar på en Mac. Jag har läst figurdelen men bara kört matematiken.

**Rekommendation.** Merge.
