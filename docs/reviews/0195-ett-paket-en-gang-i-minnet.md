# PR #152 – ett paket hålls en gång i minnet, inte fem

Granskat: `c0bd560` ovanpå `4c811a5`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En server som signerar om ett stort paket när den startar höll flera kopior av det samtidigt. Nu komprimeras
paketet en fil i taget, varje kopia släpps när nästa är gjord, och servern flyttar innehållet i stället för att kopiera det.

**Spec-id som berörs.** SPEC-4.4.1 (paketets form). Ingen mening är ändrad.

**Risk.** Att ett paket får andra byte än förut. Då byter det kontrollsumma, och ett reproducerbart bygge stämmer inte längre.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Är bytena desamma, för alla storlekar? | **Ja, i allt jag prövade.** 60 slumpade paket packade på det gamla och det nya sättet gav samma byte. Där fanns tomma filer och längder precis under, på och över 512 byte, 128 KB, 256 KB och 1 MB, med brus, nollor och text. |
| Tar packningen mindre minne? | **Ja.** För ett paket på 16 MB tog den 12 MB utöver paketet, mot 28 förut. Skillnaden är arkivet, som inte längre byggs i minnet. |
| Släpper `vy-dev host` det den ska? | **Ja, läst i koden.** Filens byte släpps när de är uppackade, och det uppackade innan det nya skrivs till disk. |
| Kan servern lämna ut något annat än förut? | **Nej.** Identiteten och listan över vad modulen använder räknas ut innan innehållet flyttas. |

## Fynd

Inget som stoppar, och inget som bör rättas i den här PR:en.

**Kan vänta**

1. **"En gång" är två gånger i servern** (`vy-serve/src/lib.rs:969`). *Allvar: lågt.* Den håller paketet både packat och
   uppackat. Kommentaren i koden säger det, men rubriken på ändringen gör det inte. För en liten värd är det dubbla talet det
   som gäller.
2. **Gamla versioner släpps aldrig** (`vy-serve/src/lib.rs:976`). *Allvar: lågt för en värd som startas om vid varje
   publicering, medel för en som inte gör det.* Publiceras ett stort paket igen medan servern går, ligger den förra versionens
   modul och resurser kvar tills servern startas om. Så var det före ändringen också. *Rättning:* ta bort det som inget laddat
   paket längre nämner.

**Bevis.** `spec_4_4_1_package_framing` är grön och jämför nu med det gamla sättet att packa. Av testerna i `vy-serve` är 138
gröna. Två föll för att min kopia saknade byggda filer, inte för ändringen. De tre testerna för `vy-dev host` är gröna.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad.

**Inte prövat.** Siffrorna 489, 321 och 253 MB i ändringens text har jag inte mätt om. Hela testsviten, konformanssviten och
provet av reproducerbara byggen har jag inte kört.

**Rekommendation.** Merge.
