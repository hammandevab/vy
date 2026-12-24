# PR #142 – Handkontroll: händelsen `PAD` (ABI 1.9)

Granskat: `fbaa3f4` mot `github/abi-filer`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida får veta vad användaren gör på sin handkontroll: fjorton knappar, två spakar och två avtryckare,
högst en gång per bild. Windows läses genom XInput, Linux genom `/dev/input/js0`–`js3`, macOS inte alls.

**Spec-id som berörs.** Nya: SPEC-L.33.1–L.33.6 och SPEC-11.3.14. Inget fryst är rört.

**Risk.** Att en sida känner igen datorn på kontrollen, lyssnar när den inte visas, eller lånar ett knapptryck till något
annat.

## Håller spärrarna?

| Fråga | Svar |
| --- | --- |
| Ser en sida att en kontroll finns? | Nej, inte före ett knapptryck. En spak räcker inte. |
| Hör en sida i en annan flik något? | Nej. Turen tar slut när fliken eller fokus byts, och sena värden kastas. |
| Räknas en knapp som redan hölls nere? | Nej. |
| Öppnar trycket något? | Bara ljudet. Inte musen, urklipp eller identitet. |
| Kan en trasig enhet låsa klienten? | Nej: högst 256 ändringar per titt, och talen skärs till sina gränser. |

## Fynd

**Rättas före merge.** Inga.

**Avgörs innan bilaga L fryses**

1. **Spakens värde är finare än ett spel behöver** (`pad.rs:71`). Vilan i mitten döljer en sliten spak, som hotanalysen
   säger. Men när spaken används får sidan alla 65 535 steg. Hur långt just den här spaken når åt varje håll kan vara eget
   för kontrollen, och det säger hotanalysen inget om. Avrunda till omkring 127 steg åt varje håll. Det ändrar inget i ABI:t
   och märks inte i ett spel. Jag har inte mätt hur mycket riktiga kontroller skiljer sig.

**Kan vänta**

2. **En PlayStation-kontroll på Linux ger fel knappar** (`pad.rs`, `Joystick::BUTTONS`). Numren tolkas alltid som en
   Xbox-kontrolls. På PlayStations drivrutin är nummer 6 och 7 avtryckarna, så de blir "visa" och "meny", och triangel blir
   den vänstra knappen. SPEC-11.3.14 säger att ordningen är Xbox-drivrutinens, men spelaren ser bara fel knapp. Jag vet
   ordningen från Linuxkärnan och har inte provat den. Läs enhetens egen knappkarta, eller lämna okända kontroller olästa.
3. **Tråden vaknar 250 gånger i sekunden utan kontroll** (`pad.rs`, `watch`). Det gäller så länge en sida för 1.9 visas. Den
   letar bara en gång i sekunden och kan sova däremellan.

**Bevis.** CI är grön. Jag lät en spak räknas som ett tryck, och lät sidan behålla kontrollen när den göms. Båda felen
fångades av testerna i `vy-runtime`.

**Nya beroenden.** Inga nya paket. Två delar till av `windows-sys` är påslagna.

**Hotbild.** Ingen ny import: `hotanalys-handkontroll.md`. Den stämmer, men saknar fynd 1.

**Inte prövat.** En riktig kontroll, och Windows. PR-texten säger samma sak. Bör provas av ägaren före frysningen.

**Rekommendation.** Merge. Fynd 1 före frysningen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: avgjort.** Spakar och avtryckare ges i 127 steg åt varje håll (SPEC-11.3.14).
- **Fynd 2: rättat.** Sonys kontroller känns igen på sin tillverkares nummer och har sin egen ordning. Inte provat med en
  riktig kontroll.
- **Fynd 3: rättat.** Utan kontroll sover tråden tills den ska leta igen, en gång i sekunden.
