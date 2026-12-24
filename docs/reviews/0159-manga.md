# PR #120 – Många av samma i 3D-lagret (`dl_many`), och Däckets saker och kaj

Granskat: `224bbbb` mot `github/grafik-vatten`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan rita samma modell upp till 4 096 gånger i en opkod, var och en med sin plats och färgton.
Däckets tunnor och lådor ritas så.

**Spec-id som berörs.** Nya: SPEC-L.16.1–L.16.5 och L.17.1. Ändrade: SPEC-9.3.3, L.2.3 och L.14.1. Inget fryst är rört.

**Risk.** En liten opkod kan be om mycket arbete. Det är det farligaste med tillägget.

## Kan en liten lista ge obegränsat arbete?

Nej. Instanserna räknas mot samma tak som vanliga ytor, innan något ritas.

| Fråga | Svar |
| --- | --- |
| Trianglar och hörn | Räknas en gång per instans, högst en miljon av varje i en lista, som förut. |
| Instanser | Högst 65 536 i en lista. Både importen och den som ritar säger nej till fler. |
| Minne | Omkring 180 byte per instans i klienten och 96 på grafikkortet: högst 12 och 6 MB (räknat). |
| Skuggkartan | Varje instans som kastar skugga betalar för sin ruta där, som en vanlig yta. |
| Tid | 65 536 instanser med spegling och andra skuggkartan: 19 ms att läsa, 17 ms att prissätta. |
| Anrop till grafikkortet | Ett per instans i den här PR:en. På toppen ett per `MANY` och pass. |

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Inget test håller priset i bränsle per instans** (`host.rs:1816`, SPEC-9.3.4). Jag lät `dl_many` betala för en enda
   instans i stället för alla, och inget `spec_`-test i `vy-runtime` märkte det. Samma lucka gjorde att `dl_water` länge
   inte betalade för sina trianglar. Ett test som `spec_9_3_4_what_water_is_charged` räcker.

**Bevis.** CI är grön. Bilden blir densamma som med vanliga ytor, byte för byte, och budgeten skär av vid rätt instans. Två
avsiktliga fel, i gränsen för antalet instanser och i räkningen av trianglar, fångades. GL-testets två fall är gröna
(Mesa): 0,001 %. Egna fall med urklipp, spegling och två skuggkartor i skala 0,5 till 2: högst 0,006 %. Guldbilder:
Däckets två, för att kajen har fått fler saker.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-manga.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Siffran 78 % av bränslet i PR-texten.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** `spec_9_3_4_what_many_is_charged` håller priset per byte och per triangel för varje instans.
