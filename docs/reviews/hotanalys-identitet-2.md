# Hotanalys – identitet för sidor (`id_sign`, `ID_SIGNED`, capabilityn `identity`, ABI 1.4)

Skriven av den som föreslår importen (CLAUDE.md). Ägaren bad den 10 december 2026 om säker
identitet: "identifiera dig en gång" och sedan vara identifierad mot alla Vy-sidor, "likt tekniken
för cryptoWallets", med en säker pipa till sidans backend. Steg 1 (`docs/identitet/README.md`,
`docs/reviews/hotanalys-identitet.md`) gav kontot, nyckeln och ID-tjänsten. Det här är steg 2: hur en
sida får veta vem användaren är.

Bilagan (SPEC bilaga G) är under arbete tills ägaren beslutar att frysa den. Den byggdes i två
halvor. Först den som inte har något fönster: importen i körmiljön, SDK:t, manifestet, den
huvudlösa klienten och en referenssida. Sedan fönstrets: frågan till användaren, inloggningen i
klientens egen yta, och tråden som håller nyckeln. Vad som ändå inte är prövat står sist.

## Vad

En import, nummer 42, en event-typ, nummer 21, och en capability, nummer 7.

- `id_sign(ptr, len)`: sidan lämnar en fråga från sin server, 1–1 024 byte, och får ett nummer
  tillbaka. Klienten svarar senare med `ID_SIGNED`: ett intyg, eller en felkod.
- Intyget (`VYA1`) är användarens certifikat från ID-tjänsten och en signatur med användarens
  nyckel över tre saker: sidans origin, serverns fråga och certifikatets kontrollsumma. Sidan
  skickar det till sin server, som prövar det med `vy_id::verify_assertion` och då vet vem som
  sitter där.
- `identity` begärs i manifestet (`"abi": "1.4"` eller senare). Den beviljas aldrig när sidan
  laddas: klienten frågar användaren första gången sidan ber om ett intyg, och minns svaret för
  sajten.

Sidan får aldrig nyckeln, lösenordet eller något som gäller hos en annan sajt.

## Vem kan missbruka

1. **En sida som vill veta vem användaren är utan att användaren vill det**, eller följa samma
   person mellan sajter.
2. **En sida som lurar till sig ett intyg för en annan sajt:** den hämtar en fråga från banken,
   låter användarens klient signera den och visar upp intyget hos banken.
3. **Någon som avlyssnat eller sparat ett intyg** och visar upp det igen.
4. **En sida som använder klienten som signeringsmaskin:** väljer frågans byte så att signaturen
   går att visa upp som något annat – en begäran till ID-tjänsten om nytt lösenord, eller ett
   certifikat.
5. **En sida som tjatar eller lurar fram ett ja:** frågar gång på gång, frågar i samma ögonblick
   som användaren klickar på något annat, eller ritar över klientens fråga.
6. **En sida som ritar en egen inloggningsruta** som ser ut som klientens och får användaren att
   skriva sitt lösenord i den.
7. **En flikprocess som tagits över** (sandboxen har ett hål) och vill ha nyckeln, eller ett intyg
   för en annan sajt än den flik den kör.
8. **En sida som läser något ur svaren utan att ha fått ett ja:** om användaren alls har ett
   Vy-ID, eller vilken tjänst det ligger hos.
9. **En sida som äter tid eller minne:** tusentals begäranden, eller en `vy_alloc` som ger en
   pekare utanför minnet.
10. **En sida vars utgivare inte är bekräftad** (SPEC-7.4.7): någon som tagit över webbservern
    men inte domänen.
11. **En sidas server som slarvar:** litar på ett namn som sidan skickar i stället för att pröva
    intyget, eller återanvänder sin fråga.
12. **Den som kör sviten:** identiteten i ett konformansfall har nycklar som står i klartext i
    fallet.

## Hur begränsas det

1. Ingenting utan ett ja (SPEC-G.2.1, SPEC-8.2.5): utan `identity` i manifestet är svaret
   `E_DENIED`, capabilityn beviljas aldrig automatiskt och aldrig vid laddning, och klienten säger
   i frågan vilken sajt som frågar och vad den får veta. Ett ja gäller en origin. Kontots nummer
   är detsamma hos alla sajter som användaren säger ja till: två sajter som båda fått ett ja kan
   se att det är samma konto. Det är meningen (en identitet, inte en per sajt), och det står i
   frågan. En sajt som inte fått ett ja får ingenting.
2. Intyget gäller en origin, och det är klienten som skriver den (SPEC-G.2.4, SPEC-G.2.5): origin
   är den värd och port klienten hämtade sidan från, aldrig något sidan uppger. Banken prövar mot
   sin egen origin, och ett intyg som bär den luriga sidans origin faller på signaturen.
3. Intyget gäller en fråga (SPEC-G.2.4): servern gör en ny slumpad fråga varje gång och tar emot
   den en gång. Ett sparat intyg svarar på en fråga som ingen längre ställer. Certifikatet i det
   har dessutom en tid, som servern prövar.
4. Det nyckeln signerar för en sida börjar alltid med `"vy-id assert 1"` och en nollbyte, och
   därefter origin och fråga med sina längder. Det nyckeln signerar för ID-tjänsten börjar med
   andra ord, och certifikat signeras med tjänstens nyckel, inte användarens. Ingen fråga kan
   väljas så att signaturen blir giltig som något annat.
5. Klienten frågar bara direkt efter ett tryck i sidan (`E_GESTURE` annars, SPEC-G.2.2), bara en
   begäran i taget kan vänta (`E_RATE`), högst 30 i minuten, och ett nej som användaren gett minns
   klienten: sidan får `E_DENIED` utan att användaren störs igen. Frågan står i klientens egen
   yta, som sidan inte kan rita över (SPEC-G.2.5, SPEC-9.6.1).
6. Lösenordet skrivs aldrig i en sidas yta (SPEC-G.2.5): inloggningen sker i en ruta som
   klienten lägger över sidan, ogenomskinlig, och som öppnas från knappen "Vy-ID" bredvid
   adressfältet – en plats ingen sida kan rita på. Medan ett av rutans fält har tangenterna når
   ingen tangent och ingen text sidan, lösenordet visas som en punkt per tecken, går inte att
   kopiera ut, och skrivs över i minnet när det lämnas vidare eller rutan stängs (SPEC-9.5.5).
   En sida har ingen import som tar emot ett lösenord. Mot en sida som ändå ritar en falsk ruta
   i sin egen yta hjälper bara att användaren vet var den riktiga sitter: rutan säger
   "Lösenordet skrivs bara här, aldrig i en sida", men det kan en falsk ruta också skriva. Det
   som inte går att förfalska är knappen i klientens rad. Det här är den svagaste punkten, och
   den delas med varje inloggning som sker med lösenord.
7. Nyckeln finns bara i den process som har fönstret (SPEC-G.2.5), och där i en enda tråd
   (`vy-shell`, `identity.rs`): resten av klienten ber den tråden om ett intyg och får veta vem
   som är inloggad, aldrig nyckeln. Körmiljön, som kör sidan, har ingen nyckel och gör inga
   intyg: den håller sidan till ordningen i SPEC-G.2.2 och lämnar frågan vidare. Fönstrets
   process signerar för den origin den själv hämtade sidan från, avgör själv ur manifestet och
   användarens svar om sidan alls får fråga, och prövar själv att den levererat ett tryck till
   just den fliken, att fliken är den som visas och att fönstret har fokus, innan den frågar
   användaren något – den tar inte flikprocessens ord för något av det. En övertagen
   flikprocess kan som mest få intyg för sin egen sidas origin, och bara om användaren redan
   sagt ja till den sajten. Identitetens fil (SPEC-9.5.5) kan den inte läsa där sandlådan är hel
   (SPEC-9.1.3); där klienten säger "sandlåda: delvis" är filen lika utsatt som användarens
   andra filer.
8. Före ett ja ser en sida med och en utan Vy-ID likadan ut: utan tryck `E_GESTURE`, med tryck
   ett nummer och sedan `E_DENIED` om användaren säger nej eller inte har och inte skaffar en
   identitet – samma kod för båda. Ett sparat nej ger `E_DENIED` direkt nästa gång, och det gör
   inte ett avbrutet "skaffa konto". En sida kan alltså efteråt skilja "sade uttryckligen nej"
   från "avbröt". Det är en bit, den kommer först efter att användaren själv valt, och
   alternativet (att också ett avbrott blir ett sparat nej) gör att den som tvekar första gången
   inte kan ångra sig utan att leta i adressfältet.
9. Frågan kopieras en gång, högst 1 024 byte, och debiteras frame-budgeten som annat värdarbete.
   Svaret läggs i modulens minne genom `vy_alloc` som texten i `TEXT_INPUT`; en pekare som inte
   rymmer intyget ger `ID_SIGNED` med `E_OOM` och ingenting skrivs (SPEC-G.2.3).
10. En sida i begränsat läge får aldrig `identity`, utom den vars nyckel dess origin serverar men
    DNS inte bekräftar (SPEC-7.4.7, SPEC-G.2.7). Den frågas om som andra, klienten säger att
    utgivaren inte är bekräftad, och svaret sparas för origin och nyckel tillsammans. Den som
    tagit över webbservern kan då be om ett intyg – för den origin den redan styr, där ingen
    annan server än dens egen prövar det. Det användaren riskerar är att ha sagt vem den är till
    fel part, och det är vad frågan varnar för.
11. Servern får ett verktyg som inte går att använda halvt: `verify_assertion` tar origin, fråga,
    tid och betrodda tjänster och prövar alltihop eller nekar. SDK:ts `id::said` läser vad ett
    intyg säger utan att pröva något, heter så, och är dokumenterad som en sak för att visa,
    aldrig för att avgöra. Referenssidan säger på skärmen att ingenting är prövat. Att en server
    litar på ett namn som sidan skickar kan ingen klient hindra.
12. Ett falls identitet är sin egen ID-tjänst med påhittade nycklar (SPEC-G.2.8). Ingen server
    litar på dem om den inte själv lagt in fallets tjänstenyckel. `Identity::told`, som gör en
    sådan identitet, signerar certifikatet med en nyckel som anroparen ger: en klient med användare
    har aldrig en tjänsts nyckel och kan inte göra ett certifikat som en riktig tjänsts servrar
    godtar.

## Test som bevisar begränsningen

| Punkt | Test | Var |
| --- | --- | --- |
| 1 | `spec_g_2_2_id_sign_is_tried_in_order` (utan capabilityn: `E_DENIED` före allt annat) | `vy-runtime` |
| 1 | `spec_8_2_5_identity_needs_abi_1_4_and_a_question` (aldrig `Auto`; utan förtroende ingenting) | `vy-manifest` |
| 1 | `spec_g_2_1_identity_is_not_granted_or_asked_at_load` | `vy-shell` |
| 2, 3 | `spec_g_2_4_an_assertion_is_these_bytes` (annan origin eller fråga: signaturen håller inte; efter tiden: `Expired`) | `vy-id` |
| 2, 3 | `an_assertion_holds_for_its_origin_and_challenge_only` (varje ändrad byte) | `vy-id` |
| 4 | `spec_g_2_4_a_page_cannot_have_a_request_signed` (en fråga som är en begäran till tjänsten: signaturen godtas inte som den) | `vy-id` |
| 4 | `a_signature_for_one_purpose_is_not_one_for_another` | `vy-id` |
| 5 | `spec_g_2_2_id_sign_is_tried_in_order` (`E_GESTURE` utan tryck, `E_RATE` medan en väntar) | `vy-runtime` |
| 5 | `spec_g_2_2_thirty_requests_a_minute` | `vy-runtime` |
| 5 | `spec_g_2_8_a_case_says_who_the_user_is` (efter ett nej: `E_DENIED`, också i en ny instans) | `vy-cli` |
| 1, 5 | `spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins` (ingen fråga vid laddning; frågan är beväpnad först efter en stund; svaret gäller origin) | `vy-shell` |
| 1 | `spec_g_2_1_the_question_says_who_asks_and_what_is_told` (varje formulering säger namn, konto och tjänst) | `vy-shell` |
| 5 | `spec_g_2_3_a_no_is_kept_and_a_closed_login_is_not` | `vy-shell` |
| 6 | `spec_g_2_5_what_is_typed_in_the_panel_never_reaches_a_page`, `spec_g_2_5_the_login_form_keeps_the_password_to_itself`, `a_password_is_only_counted` | `vy-shell` |
| 6 | `spec_g_2_5_the_account_button_and_the_panel_are_the_shells` (rutan är ogenomskinlig och ritar bara punkter av lösenordet) | `vy-shell` |
| 7 | `spec_g_2_5_the_runtime_asks_and_never_signs` | `vy-runtime` |
| 7 | `spec_g_2_5_the_main_process_decides_and_asks_only_after_its_own_press` (förfalskad begäran utan tryck, från fel flik, utan fokus, för en sida som inte begär `identity`) | `vy-shell` |
| 7 | `spec_g_2_5_the_wallet_holds_the_identity_and_says_only_who` | `vy-shell` |
| 2 | `spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins` (intyget håller för den origin skalet hämtade sidan från och ingen annan) | `vy-shell` |
| 8 | `spec_g_2_8_a_case_says_who_the_user_is` (ingen identitet och ett nej ger samma svar på begäran) | `vy-cli` |
| 9 | `spec_g_2_3_each_request_has_one_answer` (`vy_alloc` ger 0, en plats utanför minnet eller ett negativt tal: `E_OOM`) | `vy-runtime` |
| 9 | `spec_g_2_2_id_sign_is_tried_in_order` (0 byte, 1 025 byte, utanför minnet: `E_ARG`) | `vy-runtime` |
| 10 | `spec_8_2_5_identity_needs_abi_1_4_and_a_question` (`unconfirmed_grants`: fråga, aldrig mer) | `vy-manifest` |
| 10 | `spec_g_2_7_an_unconfirmed_publisher_is_said_in_the_question` (frågan säger det; svaret gäller origin och nyckel; annan begränsning ger ingenting) | `vy-shell` |
| 10 | `spec_7_4_7_an_unconfirmed_page_may_be_asked_who_the_user_is` | `vy-proto` |
| 11 | `spec_g_2_4_what_an_assertion_says` (läser, prövar inget, och säger ingenting om byte i annan form) | `vy-sdk` |
| 11 | `spec_g_2_3_every_answer_has_its_words` (sidan säger att inget är prövat) | `modules/intyg` |
| 12 | `spec_g_2_8_a_case_names_an_identity`, `spec_g_2_4_an_assertion_is_these_bytes` (`told` ger samma identitet som delarna) | `vy-cli`, `vy-id` |

Konformansfallen `intyg-800x600@1-ja`, `-nej`, `-nej-igen`, `-ingen` och `intyg-400x700@2-ja` kör
hela vägen i den huvudlösa klienten: tryck, fråga, svar, bild.

## Inte prövat

- **En falsk inloggningsruta som en sida ritar** (punkt 6). Inget test kan visa att en användare
  inte låter sig luras; det enda som skiljer den riktiga rutan är var den öppnas ifrån.
- **Rutan i ett riktigt fönster.** Testerna kör klientens modell utan fönster: samma kod som
  fönstret anropar, men ingen har tryckt på en riktig tangent i den. Ägaren är den första.
- **Rutan och frågan för den som använder skärmläsare.** Klientens tillgänglighetsträd har
  adressfältet och sidan, inte frågan, sökfältet eller den här rutan. Lösenordet finns därmed
  inte heller i trädet.
- **En inspelad session** (devtools) innehåller de intyg fliken fick, som den innehåller allt
  annat fliken fick. Ett intyg svarar på en fråga som redan är använd, men säger vem användaren
  är till den som läser filen.
- **En sidas server som faktiskt prövar ett intyg från en sida.** `verify_assertion` är prövad
  för sig; ingen server i trädet anropar den för en sidas räkning än, och rummen vet inte vem en
  spelare är.
- **Byte av en stulen identitet.** Den som har identitetsfilen kan förnya certifikatet för
  alltid; ett nytt lösenord hjälper inte, för nyckeln är densamma. Det stod öppet efter steg 1
  och gör det fortfarande.
- **Tid i den huvudlösa klienten:** den prövar inte om ett certifikat har gått ut och ger aldrig
  `E_NET`. Klienten med fönster gör det
  (`spec_g_2_3_a_certificate_that_has_run_out_is_renewed_or_e_net`).
