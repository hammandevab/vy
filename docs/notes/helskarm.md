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
