# PR #70 – Brev steg 2: förseglad text (ABI 1.8)

Granskat: `fbad2d4..16ef611`, 23 commits, med specen i ett eget commit (`9407873`). Jag skrev inte
koden och har inte ändrat i den. Mina tester ligger i tre filer, och en rad i varje `lib.rs` tar in
dem:

- `crates/vy-cli/src/review_0116.rs`: tre tester (fynd 1, 2 och 4).
- `crates/vy-runtime/src/review_0116.rs`: ett test (fynd 3).
- `crates/vy-sealed/src/review_0116.rs`: ett test (fynd 5).

Alla fem är ignorerade och fäller med `--ignored`. Testet för fynd 4 blir grönt när jag rättar
konverteringen på prov (inte incheckat).

**Dom.** Slå ihop för ägarens prov när fynd 4 är rättat. ABI 1.8 är under arbete, och ingen klient
släpps. Rätta fynd 1 före frysningen. Fynd 2 och 3 gäller vad SPEC-K.2.11 och K.4.1 lovar, så de
måste avgöras innan bilaga K fryses. Efter frysningen går meningarna inte att ändra.

Det som håller:

- Texten kommer aldrig in i sidan i fallen, varken brevens text eller utkastet (`spec_k_2_13`,
  grönt).
- Måttet räknas i fönstrets eget förråd: fyra par per brev, bredd i steg om 64 från 192 och
  klientens egna fyra stilar. Höjden är antal rader gånger radhöjd, exakt i hundradelar. Samma
  kuvert kan inte hållas två gånger (dubbelspärren säger `OldMessage`), så sidan får inte fler par
  för samma text.
- En förseglad origin får aldrig klartext, varken i körmiljön eller i fönstret. Pinnen glöms inte
  vid utloggning.
- Den som ritar litar inte på listan.
- Inget fryst är rört.

Det som inte håller:

- **Bör, före provet:** Brevs skrivruta får aldrig klientens markör (fynd 4).
- **Bör:** fönstret prövar inte trycket för `msg_copy` (fynd 1).
- **Ditt beslut, före frysningen:**
  - `msg_copy` följt av Ctrl+V ger sidan brevet (fynd 2).
  - Sidan kan ta det användaren skriver från klientens ruta, och inget i klienten visar var man
    skriver (fynd 3).
- **Liten:** ett skickat utkast räknas två gånger mot taket på 16 MiB (fynd 5), och dokumenten
  (fynd 6).

**Vad ändrades.**

- Bilaga K och SPEC-8.2.7, 9.3.7, 9.5.7, 10.4.3 och 11.3.12.
- `vy-sealed`, den nya craten: förrådet, stilarna, skrivrutan och sökrutan.
- Värdsidan i `vy-runtime`.
- Opkoderna `LETTER`, `COMPOSE` och `FIND` i `vy-dl` och `vy-render`.
- Fönstrets del i `vy-shell` och svaren utan användare i `vy-cli`.
- `vy_sdk::sealed`.
- Sidan `modules/brev` som förseglad, och två fall med guldbilder.
- Fönstrets tester av lagring och vila är flyttade till `vy-cli`.

**Spec-id som berörs.**

- SPEC-K.1.1–K.5.1, SPEC-8.2.7, SPEC-9.3.7, SPEC-9.5.7, SPEC-10.4.3, SPEC-11.3.12 och statusraden.
- Orört: `docs/SPEC-fryst.txt`, §5, bilaga A och C–J, och `docs/ABI-1.0` till `1.7`.
- `spec_trace.py`: 297 av 297.

**Risk.**

- Fönstrets väg är inte prövad i ett fönster, varken mätning, ritning, tangenter eller Enter. Den är
  bara prövad utan användare och läst i koden. Ägarens prov blir första körningen.
- Fynd 2 och 3 gör löftet "sidan ser aldrig det du skriver" sant bara för en sida som inte vill se
  det.

**Bevis** (felsökningsbygge).

- `vy-sealed`: 14 gröna.
- `vy-runtime`: 150 gröna.
- `vy-dl`: 28 gröna.
- `vy-render`: 145 gröna, och 2 som redan var ignorerade.
- `vy-cli`: 67 gröna, varav 18 tester av det frysta, ABI-listningarna och tokentaket. Det gäller
  Brevs tester, de förseglade, de flyttade och `abi_doc`. Tre är ignorerade av författaren, som
  backlogg.
- `vy-cli conformance brev`: fyra fall, 0,000 % mot guldbilderna och högst 1 % av budgeten.
- Hela `vy-cli` körde jag inte klart. De långa budget- och pixeltesterna i debug tog för lång tid.
- `brev.wasm` är ombyggd i arbetskopian och har samma SHA-256.
- fmt är rent. clippy med `-D warnings` är rent för `vy-sealed`, `vy-runtime` och `vy-cli`.

**Nya beroenden.** Inga utifrån. `vy-sealed` är ny i arbetsytan, och `zeroize` fanns redan i
`Cargo.lock`.

**Hotbild.** Tio nya importer, med hotanalysen `hotanalys-forseglad-text.md`. Punkt 4 stämmer inte
(fynd 2), och punkt 14 täcker bara det man läser, inte det man skriver (fynd 3).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Mått och höjder | Håller, se ovan. Det som läcker är antalet rader vid högst fyra bredder, som beslut 25 och 35 säger. |
| Handtag | Löpnummer per instans, och inget ur texten (grönt). |
| Trädet och AccessKit | Sidans träd har ingen text (grönt). Fönstret lämnar inte texterna till AccessKit än (README). Där läcker inget, men skärmläsaren får inget heller. |
| Urklipp | Fynd 1 och 2. |
| Sökning | Brev har ingen sökruta än. I `vy-sealed` får sidan bara `MSG_SHOW` (grönt). |
| Skrivrutan | Körmiljön tar tangenter, text och pekare medan noden är bunden (grönt), och fönstret tar tangenter och text (läst). `msg_talk` frågar som `msg_seal` (grönt). Sidan bestämmer bindningen (fynd 3), och markören saknas (fynd 4). |
| Tider och ordning | `MSG_SIZE` och svaret på `msg_hold` väntar till nästa `vy_frame` (grönt). Fönstret ritar om rutan i en egen bild för varje tangent, och det är K.3.2:s halva som README listar som kvar. Takten för `vy_frame` är fast, men omritningen kan skjuta nästa bild. |
| Felkoder | Inget beror på texten. `E_QUOTA` säger bara det kuvertens längd redan säger. |
| Display list | `LETTER` ritas bara med instansens handtag, ett mätt par och den mätta höjden (grönt i `vy-render`). |
| Devtools | En inspelning bär det fönstret skickar till fliken: handtag, höjder och kuvert, aldrig det man skriver (läst). En uppspelning ritar ingenting i ett brev. Testet för SPEC-9.5.7 är backlogg. |
| Förseglad origin | Kan inte bli oförseglad (grönt i fönstret och körmiljön). Användaren kan inte ta bort pinnen än (README). Att sidan kan rita falska brev (beslut 34) står inte i klientens yta (fynd 3). |
| Värdsidan och ritningen | Bränslet debiteras per läst byte och per byte i listan. Köerna har tak (`MAX_PENDING`). En `LETTER`, `COMPOSE` eller `FIND` kostar som en `RECT`, och GL lämnar dem till mjukvaran. Två körningar av ett fall ger samma pixlar (grönt). |
| Det frysta | Orört, och `ABI-1.8.md` stämmer med `vy-abi` (16 gröna i `abi_doc`). |
| Tak | Tokens: `vy-shell` har 389 094, alltså 10 906 kvar, och `vy-cli` har 317 254. 30 MB har jag inte mätt, eftersom jag inte byggde någon release. De flyttade testerna är oförändrade utom sökvägar och en rad rustfmt (diff). |
| Dokumenten | `CLAUDE.md` stämmer. README stämmer om vad som är byggt, men listan "Kvar i fönstret" saknar fynd 1 och 4. |
| Windows-provet | Startfilerna och `Instruktioner.txt` beskriver det nya flödet: tryck i fältet, svara ja i raden, skriv och tryck Enter. Provet kräver ett nytt provbygge med ABI 1.8 och den nya sidan på servern. Ett gammalt provbygge visar reservtexten. Utan markör (fynd 4) syns inte var man skriver. |

## Fynd

**1 (bör). Fönstret prövar inte trycket för `msg_copy`.**

- SPEC-K.2.13 säger att fönstrets process själv prövar K.2.1–K.2.12. `msg_copy` kräver ett tryck,
  en tangent eller en textinmatning inom 1 s (K.2.11).
- Bara körmiljön i flikprocessen prövar trycket. Fönstret prövar handtaget och att `messaging` är
  beviljad (`shell/brev.rs`, `msg_requested`).
- En övertagen flikprocess kan därför lägga vilket brev som helst i systemets urklipp, när som
  helst.
- Rättning: fönstret prövar flikens senaste gest, som det redan håller för frågorna.
- Test: `a_copy_without_a_gesture_leaves_the_clipboard_as_it_was` (`vy-cli`).

**2 (ditt beslut). `msg_copy` och Ctrl+V ger sidan brevet.**

- Hotanalysen, punkt 4, säger att sidan inte kan läsa tillbaka det `msg_copy` lade i urklippet. Den
  kan det:
  - Efter ett tryck var som helst kopierar sidan ett brev.
  - Nästa gång användaren trycker Ctrl+V i ett av sidans egna fält (Brev har ett för
    kontaktens namn) får sidan texten som `TEXT_INPUT` (SPEC-8.2.4).
- Texten hamnar också i systemets urklippshistorik.
- Val:
  - (a) `msg_copy` kopierar bara efter klientens egen bekräftelse, eller utgår till förmån för
    K.4.3.
  - (b) Fönstret klistrar aldrig in i en förseglad sidas egna fält en text det har kopierat ur
    sidans brev.
  - (c) Godta det, och skriv det i punkt 4 och 13.
- Test: `a_copied_letter_does_not_reach_the_page_by_a_paste` (`vy-cli`).

**3 (ditt beslut). Sidan kan ta det användaren skriver från klientens ruta.**

- Fönstret ger tangenterna till klienten bara medan noden som har fokus är bunden till en
  `COMPOSE` i den senaste listan. Bindningen bestämmer sidan.
- Användaren ger rutan fokus och skriver. Sidan slutar sedan binda rutan i en egen bild, utan att
  användaren gör något. Noden är kvar som `textbox`, och fokus följer med. Allt användaren skriver
  efter det går till sidan.
- Sidan kan rita en egen ruta på samma plats, i samma roll `ui` och storlek, eller rita en egen ruta
  från början. Det gäller också före rutan: det som skrivs efter trycket men innan samtalet finns
  går till sidan. Brev kastar det, men det har legat i modulens minne.
- Inget i klientens yta skiljer de två rutorna åt:
  - Klientens rad säger inte att sidan är förseglad.
  - Frågan om `messaging` är densamma för en sida för 1.7, och den säger "sajten ser bara
    förseglade brev".
  - Det enda som säger att texten stannar i klienten ritar sidan själv, i sin rubrik.
- Beslut 34 och punkt 14 täcker falska brev, inte falska rutor. Mot en elak version av sidan
  (punkt 1) håller därför inte "skyddar det användaren skriver".
- Val:
  - (a) K.4.1 säger att tangenterna stannar hos klienten tills användaren flyttar fokus.
  - (b) Ett märke i klientens rad, som sidan inte kan rita (SPEC-9.6.1), medan användaren skriver
    i klientens ruta, och ett ord om förseglad sida i frågan.
  - (c) Utvidga beslut 34 och punkt 14 till rutor, och säg det i klientens inställningar.
- Test: `text_written_after_the_page_unbinds_its_box_stays_out_of_the_page` (`vy-runtime`). Det
  prövar (a).

**4 (bör, före provet). Brevs skrivruta får aldrig klientens markör.**

- Brevs nod för skrivfältet är −1003.
- Fönstret (`sealed_redraw`) och körningen utan användare (`sealed_pixels`) gör fokus till `u32`
  med `try_from`. Det misslyckas för ett negativt id, så ingen markör ritas.
- Tangenterna använder i stället `as u32` och når rutan, så användaren skriver utan markör.
- Guldbilden `brev2-800x600@1-skriv` har ingen markör och måste göras om med rättningen.
- Test: `the_compose_box_of_brev_has_the_clients_caret` (`vy-cli`). Det blir grönt med `as u32`
  (prövat).

**5 (liten). Ett skickat utkast räknas två gånger mot taket på 16 MiB.**

- Enter tar utkastet utan att dra av dess byte. Sedan räknas det skickade brevet en gång till.
- När en inklistring inte ryms tas bara det sista tecknet bort, och räkningen glider.
- Test: `a_sent_draft_counts_once_in_the_quota` (`vy-sealed`).

**6 (liten). Dokumenten.**

- `cases.toml` kallar fallet `brev` för ABI 1.7, men sidan är den förseglade för 1.8.
- README:s lista "Kvar i fönstret" saknar trycket för `msg_copy` och markören.
- Hotanalysen, punkt 4 och 14: se fynd 2 och 3.

**Rekommendation.** Merge efter fynd 4. Fynd 1, 2 och 3 före frysningen av bilaga K.

## Efter granskningen

Koordinatorn rättade fynd 4 och 6 i commitet efter den här sidan. Brev steg 2 slås ihop för ägarens
prov.

- **Fynd 4.** Fokus görs till `u32` med samma bitar som tangenterna tar (`as u32`), både i fönstret och
  i körningen utan användare. Testet är grönt. Guldbilderna `brev2-800x600@1-skriv` och `-samtal`
  är gjorda om, nu med klientens markör i rutan.
- **Fynd 6.** `cases.toml` säger ABI 1.8, och README:s lista över det som är kvar i fönstret har
  trycket före `msg_copy`.
- **Fynd 1, 2 och 3** avgörs och rättas före frysningen av bilaga K. Deras tester står ignorerade.
  Ägarens ombud tar ställning när fönsterdelen byggs vidare.
- **Fynd 5** står kvar med sitt test.
