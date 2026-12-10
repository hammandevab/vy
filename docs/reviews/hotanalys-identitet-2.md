# Hotanalys – identitet för sidor (`id_sign`, `ID_SIGNED`, capabilityn `identity`, ABI 1.4)

Skriven av den som föreslår importen (CLAUDE.md). Ägaren bad den 10 december 2026 om säker
identitet: "identifiera dig en gång" och sedan vara identifierad mot alla Vy-sidor, "likt tekniken
för cryptoWallets", med en säker pipa till sidans backend. Steg 1 (`docs/identitet/README.md`,
`docs/reviews/hotanalys-identitet.md`) gav kontot, nyckeln och ID-tjänsten. Det här är steg 2: hur en
sida får veta vem användaren är.

Bilagan (SPEC bilaga G) är under arbete tills ägaren beslutar att frysa den. **Det här steget bygger
den halva som inte har något fönster:** importen i körmiljön, SDK:t, manifestet, den huvudlösa
klienten och en referenssida. Fönstrets halva – frågan till användaren, inloggningen i klientens
egen yta och var nyckeln ligger – är inte byggd. Tills den är det svarar klienten med fönster nej
(`E_DENIED`) på varje `id_sign`. Vad som därför inte är prövat står sist.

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
6. Lösenordet skrivs aldrig i en sidas yta (SPEC-G.2.5): inloggningen sker i klientens egen yta,
   och en sida har ingen import som tar emot ett lösenord. Mot en sida som ändå ritar en falsk
   ruta hjälper bara att användaren vet det. Därför ska klienten säga det där man loggar in. Det
   är inte byggt (se sist).
7. Nyckeln finns bara i den process som har fönstret (SPEC-G.2.5). Körmiljön, som kör sidan,
   har ingen nyckel och gör inga intyg: den håller sidan till ordningen i SPEC-G.2.2 och lämnar
   frågan vidare. Fönstrets process signerar för den origin den själv hämtade sidan från, och
   prövar själv att ett tryck har levererats innan den frågar användaren något – den tar inte
   flikprocessens ord för det. En övertagen flikprocess kan som mest få intyg för sin egen sidas
   origin, och bara om användaren redan sagt ja till den sajten.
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
| 7 | `spec_g_2_5_the_runtime_asks_and_never_signs` | `vy-runtime` |
| 8 | `spec_g_2_8_a_case_says_who_the_user_is` (ingen identitet och ett nej ger samma svar på begäran) | `vy-cli` |
| 9 | `spec_g_2_3_each_request_has_one_answer` (`vy_alloc` ger 0, en plats utanför minnet eller ett negativt tal: `E_OOM`) | `vy-runtime` |
| 9 | `spec_g_2_2_id_sign_is_tried_in_order` (0 byte, 1 025 byte, utanför minnet: `E_ARG`) | `vy-runtime` |
| 10 | `spec_8_2_5_identity_needs_abi_1_4_and_a_question` (`unconfirmed_grants`: fråga, aldrig mer) | `vy-manifest` |
| 11 | `spec_g_2_4_what_an_assertion_says` (läser, prövar inget, och säger ingenting om byte i annan form) | `vy-sdk` |
| 11 | `spec_g_2_3_every_answer_has_its_words` (sidan säger att inget är prövat) | `modules/intyg` |
| 12 | `spec_g_2_8_a_case_names_an_identity`, `spec_g_2_4_an_assertion_is_these_bytes` (`told` ger samma identitet som delarna) | `vy-cli`, `vy-id` |

Konformansfallen `intyg-800x600@1-ja`, `-nej`, `-nej-igen`, `-ingen` och `intyg-400x700@2-ja` kör
hela vägen i den huvudlösa klienten: tryck, fråga, svar, bild.

## Inte prövat, för att det inte är byggt

Allt som hör till fönstret. Bilagan ska inte frysas förrän det finns och har sina tester:

- Frågan till användaren: att den säger sajt, namn, kontonummer och tjänst (punkt 1), att den
  säger när utgivaren inte är bekräftad (punkt 10), och att sidan inte kan rita över den
  (punkt 5).
- Att fönstrets process själv prövar trycket och själv väljer origin (punkt 2 och 7), och att
  nyckeln aldrig lämnar den. I dag finns bara körmiljöns halva: den signerar aldrig.
- Inloggningen i klientens egen yta, och texten där om att ett lösenord aldrig skrivs i en sida
  (punkt 6).
- Att ett ja och ett nej sparas per origin, går att ta tillbaka i klientens yta, och att
  utloggning tar tillbaka `identity` från varje sida (SPEC-G.2.6). Körmiljön har vägen
  (`spec_g_2_6_capability_seven_is_told`); ingen klient går den än.
- Förnyelsen av ett certifikat som gått ut, och `E_NET` när tjänsten inte svarar. Den huvudlösa
  klienten har ingen klocka och ingen tjänst och prövar ingen tid.
- En sidas server som faktiskt prövar ett intyg från en sida. `verify_assertion` är prövad för
  sig; ingen server i trädet anropar den för en sidas räkning än.
