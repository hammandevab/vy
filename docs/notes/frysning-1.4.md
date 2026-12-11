# Frysningen av ABI 1.4

Skrivet av byggagenten den 11 december 2026.

## Vad ägaren bad om

Ägaren skrev den 10 december, i en lista om Arena: "Det går bra att låsa ABI så vi får köra på med
säkerhet och hantering för inlogg mm och lagring av användare/inställningar/mm." Det är beslutet
att frysa bilaga G (identitet), så att arbetet kan gå vidare med det som bygger på den: att en
sidas server prövar intyget, att Arena vet vem en spelare är, och att användare och inställningar
sparas.

En frysning går inte att ta tillbaka. Efter den får bilagan bara tillägg under nya nummer i en ny
bilaga, aldrig rättelser. Bilagan blir fryst på riktigt med den första klient som släpps med den
(SPEC-G.1.2), v0.7.0, och den releasen gör ägaren.

## Granskningen

Bilagan har granskats fyra gånger medan den byggdes, var gång av en agent som inte skrev koden:
0068 (`docs/reviews/0068-vy-id-2.md`), 0069 (`0069-vy-id-2b.md`), 0070 (`0070-fragan-i-raden.md`)
och 0071 (`0071-allt-i-klientens-yta.md`). Det som rättades efter dem står i `spec:`-commits med
granskningens nummer. Hotanalysen är `docs/reviews/hotanalys-identitet-2.md`.

Granskning 0076 (`docs/reviews/0076-frysning-1.4.md`) läste bilagan som den skulle frysas och fann
fyra meningar att rätta. De rättades i `spec: bilaga G efter granskning 0076`, före frysningen,
och raderna i `SPEC-fryst.txt` är räknade ur den rättade texten:

- SPEC-G.2.2: Tab är aldrig ett tryck, också när sidan får den medan musen är låst.
- SPEC-G.2.8: ett fall kan ange certifikatets nivå, 1 när det inte anger någon (`level`).
- SPEC-G.2.5: fönstrets process svarar `E_DENIED` på den begäran som går över 30 på en minut.
- SPEC-G.2.6: det är klienten som visar att `identity` är beviljad.

Granskningen fann också att sajten inte får Intyg före releasen (fynd 3): därför står
`release: v0.7.0` i samma gren, som `release: v0.6.0` gjorde för 1.3.

## Vad som fryses

Det en sida kan bygga på: importen `id_sign` (nummer 42), händelsen `ID_SIGNED` (21) och
capabilityn `identity` (7), med frågans längd, takten, trycket som behövs när klienten måste fråga
och intygets form (`VYA1`), SPEC-G.1.1–G.2.8.

Utanför bilagan, och fritt att ändra i en senare klient: hur klienten frågar användaren
(SPEC-11.3.8), var identiteten sparas (SPEC-9.5.5), inloggningen och ID-tjänsten. Bilagan hänvisar
till åtta meningar utanför sig, som ska finnas kvar och handla om samma sak: SPEC-7.4.3 och
SPEC-7.4.7 (begränsat läge, som G.2.7 bygger på), SPEC-8.2.5 (frågan om en capability, som G.2.1
bygger på), SPEC-9.2.1 (det sidan har fått), SPEC-9.5.1 (det klienten sparar), SPEC-9.6.1
(klientens egen yta), SPEC-10.3.1 (Tab) och SPEC-11.3.8 (hur klienten frågar).

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att ABI 1.4 är fryst sedan v0.7.0, och SPEC-G.1.2 gäller (ett
  eget `spec:`-commit; ingen normativ mening är ändrad).
- `docs/ABI-1.4.md` är låst till sin SHA-256 (`spec_g_1_2_abi_1_4_listing_is_frozen`), som
  listningarna för 1.0 till 1.3.
- `docs/SPEC-fryst.txt` har tretton nya rader för bilaga G: varje mening, tabellen och hela
  delen. Inga gamla rader är ändrade. Testet som håller filen räknar nu sju delar och 106 rader.
- `an_abi_under_work_is_not_released` räknar 1.4 som fryst.
- Sajten publicerar sidor för 1.4 (`tools/publish_site.sh`), alltså referenssidan Intyg.
- Dokumenten säger samma sak: `CLAUDE.md`, `README.md`, `docs/RELEASING.md`, `docs/SDK.md`,
  `docs/identitet/README.md` och texten i vy-dev:s projektmall.

## Det som inte är gjort

- Taggen v0.7.0. Ägaren sade ja till releasen den 11 december; den görs när grenen är
  sammanslagen, och är det som gör frysningen sann.
- Att en sidas server prövar intyget, och att Arena vet vem en spelare är (steg 2 i
  `docs/identitet/README.md`). Det kräver inget nytt i ABI:t.
