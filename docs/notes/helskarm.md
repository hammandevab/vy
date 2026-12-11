# Helskärm

Gren `helskarm`. Ägaren: "Ett helskärmsläge som man avslutar via menyn eller liknande."

En sida kan inte göra fönstret till helskärm: det finns ingen import för det i ABI 1.3, och den
publika Arena ska gå att ladda i den släppta klienten. Helskärmen är därför klientens, och bara
användaren slår på och av den (SPEC-11.3.9, ett nytt mått för klienten, utanför ABI:t).

## Hur den fungerar

- **F11**, eller **knappen längst till höger i flikraden** (fyra hörn som pekar ut), tar fönstret
  till helskärm: det fyller skärmen utan ram (`Fullscreen::Borderless`). Samma tangent och samma
  knapp (hörnen pekar in) tar det tillbaka. En tangent som hålls ner är ett tryck.
- I helskärm står raderna (flikar, adress) kvar så länge musen inte är låst. **Medan musen är låst**,
  och fönstret inte frågar något och inte har inloggningen, sökfältet, utvecklarverktygen eller
  adressfältet öppna, ger raderna vika och sidan får hela fönstret. Mitt i överkanten står då en
  rad som fönstret ritar över sidan: sidans värd, "musen är låst · Esc släpper" och, när sidan
  hörs, "ljud · Ctrl+M tystar" eller "tystad". Den raden är både låsets märke (SPEC-E.2.5) och
  ljudets (SPEC-F.2.8), som annars står i adressraden.
- **Escape** släpper musen som förut, och raderna kommer tillbaka, med knappen som lämnar
  helskärmen. En fråga från fönstret (SPEC-11.3.8) tar också tillbaka raderna: frågan står där.
- I Arena: Escape öppnar pausmenyn och släpper musen, så pausmenyn och Vys knapp för att lämna
  helskärmen syns samtidigt. Det är "via menyn eller liknande".

## Varför raderna bara ger vika medan musen är låst

En sida som har hela skärmen kan rita en falsk adressrad. Medan musen är låst kan användaren inte
klicka på något sidan ritar, och raden överst, som sidan inte kan rita över, säger vilken värd det
är. Så fort musen släpps står den riktiga adressraden där igen.

## Kod

- `vy-shell`: `Shell::toggle_fullscreen` och `Shell::fullscreen`, F11, knappen
  (`Layout::fullscreen`), och raden över sidan (`chrome::bare_line`, `chrome::draw_bare`,
  `Layout::bare`), ritad efter sidan som sökfältet och frågan. Fönstret (`window.rs`) gör det
  skalet säger med `set_fullscreen`. Flikarnas bredd lämnar plats till knappen (96 punkter i stället
  för 60 till höger); det ändrar bara flikar som redan är smalare än 184.
- Testerna står i `vy-cli` (`fullscreen_tests.rs`), inte i `vy-shell`, som är nära sin storlek:
  3 402 tokens kvar (5 189 före).
- De sex guldbilderna av skalet har knappen (0,1–1 % av bilden).

## Inte prövat

- Helskärm i ett riktigt fönster: på Windows, Linux och macOS. Testerna går genom skalets modell
  utan fönster; `set_fullscreen` är winits.
- Om något i operativsystemet lämnar helskärmen åt Vy (på macOS den gröna knappen): då tror Vy att
  det är i helskärm tills F11 eller knappen.

## Efter granskningen

Granskningen (`docs/reviews/0073-helskarm.md`) hade tre fynd som måste rättas före merge, ett som
borde, ett som var ägarens beslut och tre små. Rättat:

- **Fynd 1.** Sidan fick inte veta att den hade fått hela fönstret: den ritade vidare för ytan under
  raderna, och fönstrets nedersta 78 punkter blev vita. Nu får sidan sin storlek vid nästa tick när
  raderna ger vika eller kommer tillbaka (`Shell::bare_now`, `tick`), och `compose` säger den
  också när ytan har ändrats av något annat skäl.
- **Fynd 2.** Raden kapades i slutet: en lång värd trängde ut märkena och visades med sin början.
  Nu står märkena alltid hela och värden får det rum som är kvar, kapad som i adressraden
  (`host_shown`, SPEC-11.3.8). Ett `spec:`-commit säger det i SPEC-11.3.9.
- **Fynd 3.** Ett äldre test (granskning 0071:8) utgick från att den tredje flikens kryss låg under
  "Avbryt" i ett fönster 480 brett. Nu ligger "+" där. Testet letar upp det som ligger under knappen
  (ett kryss eller "+") och prövar som förut att ett andra klick inte ändrar flikarna.
- **Fynd 4.** Flikarnas bredd räknar nu med mellanrummen, "+" och knappen, så knappen står alltid
  i fönstret (som minst 40 punkter breda flikar i stället för 60).
- **Fynd 5, ägarens beslut som jag fattade.** Raden säger "begränsat läge" när sidan körs så, som
  adressraden. (Det står i SPEC-11.3.9.)
- **Fynd 6.** En F11 som fönstersystemet hittar på (när fönstret får fokus) slår inte på helskärm.
- **Fynd 7.** En länks adress visas inte längst ner medan musen är låst.
- **Fynd 8** (en inmatningsmetods ruta kan läggas över raden, äldre än grenen) är inte rättat: det
  kräver att sidan inte får placera rutan utanför sin yta, och det rör IME-vägen. Testet står kvar
  som ignorerat.

`vy-shell` har nu 2 834 tokens kvar.
