# Frysningen av ABI 1.2

Skrivet av byggagenten den 6 december 2026.

## Vad ägaren bad om

Ägaren bad den 6 december om Arena som ett spel i förstaperson, med köp i början av rundan och
skott som träffar direkt, och sa: "Gör release på allt du behöver för att få allt att funka!" Ett
spel i förstaperson kräver att musen kan låsas, och det är ABI 1.2 (SPEC bilaga E). En klient med
1.2 får inte släppas förrän bilagan är fryst (`release.yml`), så releasen kräver frysningen.

En frysning går inte att ta tillbaka. Efter den får bilagan bara tillägg under nya nummer i en ny
bilaga, aldrig rättelser. Därför granskades bilagan innan den frystes.

## Granskningen

Granskning 0049 (`docs/reviews/0049-abi-1.2-arena-fps.md`), skriven av en agent som inte skrev
koden, fann fem saker som måste rättas före frysningen och åtta till. Alla tretton är rättade
eller avgjorda; sidan har en tabell sist. De viktigaste ändringarna i bilagan:

- **Ett tryck, inte en gest.** Bara ett `POINTER_DOWN` eller ett `KEY_DOWN` som inte är en
  upprepning öppnar för låset. Förut räknades också ett släpp, och då kunde en sida låsa igen
  direkt efter Escape om användaren höll en tangent nere, eller efter en snabb Alt+Tab.
- **"Inte nu" och "aldrig" är två svar**: `b = 3` och `b = 4`. En sida kan be igen efter 3.
- **Rörelsen kommer som en summa omedelbart före nästa `vy_frame`**, och ingen när summan är noll.
- **Enheten är klientens eget mått** (SPEC-11.3.5, utanför bilagan), som 3D-lagrets mått.
  Fönstret delar systemets råa rörelse med sin skala.
- **Låset är ett uttryckligt undantag från SPEC-2.1.4**, som skrivningen till urklippet under en
  kopieringsgest (SPEC-8.2.4). Ingen capability och ingen fråga, så det fungerar också i
  begränsat läge.

## Vad som fryses

Det en sida kan bygga på: importen `pointer_lock` (nummer 38) och dess svar, händelserna
`POINTER_LOCK` (11) och `POINTER_DELTA` (12), värdena för `b`, tryckets fönster på en sekund, och
reglerna för vad som gäller under låset (SPEC-E.2.1–E.2.8).

Klientens eget mått för musens rörelse står utanför bilagan och får ändras (SPEC-11.3.5).
Bilagan hänvisar till den meningen, så den ska finnas kvar.

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att ABI 1.2 är fryst sedan v0.5.0, och SPEC-E.1.2 gäller.
- `docs/ABI-1.2.md` är låst till sin SHA-256 (`spec_e_1_2_abi_1_2_listing_is_frozen`), som
  listningarna för 1.0 och 1.1.
- `docs/SPEC-fryst.txt` har tolv nya rader för bilaga E: varje mening, tabellerna och hela
  delen. Inga gamla rader är ändrade.
- `an_abi_under_work_is_not_released` räknar 1.2 som fryst.
- Sajten publicerar sidor för 1.2 (`tools/publish_site.sh`), alltså Arena.

## Det som inte är prövat

**En riktig mus.** CI har ingen, och ingen människa har använt låset. Granskaren rekommenderade
att vänta med frysningen tills någon hade gjort det. Ägaren bad om en release av allt som behövs,
och det som skulle kunna gå fel med en riktig mus ligger i fönstret (att låsa och dölja pekaren,
att läsa och skala musens rörelse). Det står utanför bilagan och kan rättas i en senare klient
utan att något fryst ändras. Meningarna i bilagan är prövade i runtime, i huvudprocessen och
headless.
