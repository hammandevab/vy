# Frysningen av ABI 1.5

Skrivet av byggagenten den 12 december 2026.

## Vad ägaren bad om

Ägaren skrev den 11 december att han ville ha "en dubbelt så snygg motor", med äkta
genomskinlighet och eld som lyser upp omgivningen, och: "Lägg inte så mycket fokus på att frysa
eller inte … just nu så har vi ju inte lanserat produkten alls så även senaste version med allt
där till och ABI uppdateringar vill vi köra på med för att bygga produkt och grund." Den 12
december, när Arena ritade med 1.5 på den publika servern före sin release: "Fixa nya klienten
nu." Det är beslutet att släppa en klient med 1.5, och en release fryser bilagan (SPEC-H.1.2).

En frysning går inte att ta tillbaka. Efter den får bilagan bara tillägg under nya nummer i en ny
bilaga, aldrig rättelser. Bilagan blir fryst på riktigt med den första klient som släpps med den,
v0.8.0.

## Granskningen

Bilagan har granskats tre gånger medan den byggdes, var gång av en agent som inte skrev koden:
0078 (`docs/reviews/0078-abi-1.5-ljus-och-glas.md`), 0080 (`0080-ljus-rackvidd.md`, ljusets
räckvidd i klientens mått) och, genom Arena som första sida med 1.5, 0079 (`0079-arena-16.md`).
Hotanalysen är `docs/reviews/hotanalys-ljus-och-glas.md`.

Granskning 0081 (`docs/reviews/0081-frysning-1.5.md`) läste bilagan som den skulle frysas. Det som
rättades står i `spec: bilaga H efter granskning 0081`, före frysningen, och raderna i
`SPEC-fryst.txt` är räknade ur den rättade texten:

- SPEC-H.2.1: `dl_glass` ger `E_DL_STATE` när listans senaste opkod inte hör till 3D-delen, i
  stället för en uppräkning; samma regel i 1.5, men en senare version kan lägga nya opkoder i
  3D-delen utan att meningen säger emot.
- SPEC-H.3.3: himlens spegling gäller med `LOOK` och läggs till före dimman, som ljusen.
- SPEC-H.3.4 och H.3.5: storlek 0 har ett namn, och tonkurvans kanal heter `q`.

Utanför bilagan rättades grafikkortet, som klämde glödens storlekar till 65 504 där referensen inte
gör det, och listningen fick ljusets minsta räckvidd.

## Vad som fryses

Det en sida kan bygga på: importerna `dl_look` (43), `dl_light` (44) och `dl_glass` (45),
opkoderna `LOOK` (0x0C), `LIGHT` (0x0D) och `GLASS` (0x0E) med sina byte, ordningen i 3D-delen,
gränserna (16 ljus, glas räknat som `MESH`), felkoderna, och hur lagret ritas: ljusets vikt,
glaset, det linjära ljuset med himlens spegling och dis, taket 65 504, glöden, tonkurvan och sRGB,
SPEC-H.1.1–H.3.5.

Utanför bilagan, och fritt att ändra i en senare klient: vad ljuset, glaset och bilden i linjärt
ljus kostar (SPEC-9.3.3, SPEC-9.3.4), hur nära grafikkortet ska komma referensen (SPEC-11.3.3) och
vad ett fönster utan grafikkort gör (SPEC-11.3.4). Bilagan hänvisar till fem meningar utanför de
frysta delarna, som ska finnas kvar och handla om samma sak: SPEC-6.1.6 och SPEC-9.3.2 (listans
plats), SPEC-6.5.1 (felkoderna), SPEC-9.3.3 (avgiften) och SPEC-11.3.3 (grafikkortets tolerans).

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att ABI 1.5 är fryst sedan v0.8.0, och SPEC-H.1.2 gäller (ett eget
  `spec:`-commit; ingen normativ mening är ändrad).
- `docs/ABI-1.5.md` är låst till sin SHA-256 (`spec_h_1_2_abi_1_5_listing_is_frozen`), som
  listningarna för 1.0 till 1.4.
- `docs/SPEC-fryst.txt` har sjutton nya rader för bilaga H: varje mening, tabellen och hela
  delen. Inga gamla rader är ändrade. Testet som håller filen räknar nu åtta delar och 122 rader.
- `an_abi_under_work_is_not_released` räknar 1.5 som fryst.
- Sajten publicerar sidor för 1.5 (`tools/publish_site.sh`), alltså Arena, och den publika
  serverns avbild namnger inte längre Arena före sin release (`Dockerfile`). Arenas reservtext
  säger att sidan kräver v0.8.0.
- Dokumenten säger samma sak: `CLAUDE.md`, `docs/RELEASING.md`, `docs/SDK.md` och texten i
  vy-dev:s projektmall.

## Det som inte är gjort

- Taggen v0.8.0, som görs när grenen är sammanslagen och är det som gör frysningen sann.
- En sida med 1.5 på macOS: klienten ritar där i mjukvara, och ett lager i linjärt ljus kostar mer
  än ett fönster har pixlar (SPEC-11.3.4), så Arena visar inte sin 3D-bild på Mac.
