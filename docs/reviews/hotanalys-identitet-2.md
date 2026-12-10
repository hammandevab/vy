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

Den första halvan granskades av en agent som inte skrev den (`docs/reviews/0068-vy-id-2.md`).
Granskningen fann att tre punkter här lovade mer än koden höll (5, 8 och 10) och att två hot
saknades (13 och 14). Den andra halvan granskades sedan av en annan (`docs/reviews/0069-vy-id-2b.md`),
som fann att punkt 1, 6 och 8 fortfarande lovade för mycket och att tre hot till saknades (15–17).
Bilagan och koden ändrades efter båda, och den här sidan säger hur det är nu. Det sista fyndet,
att frågan låg över sidans yta, är rättat i en egen ändring: frågan står nu i klientens egen rad.
Den ändringen granskades i 0070 (`0070-fragan-i-raden.md`): tio fynd, där punkt 17 till 19 och
delar av 5, 6 och 16 kommer ifrån. Nästa, som flyttade inloggningen och de andra frågorna till
klientens egen yta, granskades i 0071 (`0071-allt-i-klientens-yta.md`): tio fynd till, i punkt
17, 18, 20 och 21.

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
13. **En sajt som visar upp intyget för någon annan:** intyget är en signatur som vem som helst
    kan pröva. Sajten kan visa en tredje part att kontot svarade på just dess fråga, och välja
    frågan så att den ser ut som en text användaren har godkänt.
14. **En annan sida på samma värd:** ett ja gäller en origin, och på en värd kan det ligga sidor
    av flera utgivare.
15. **En sajt som gör sig till ID-tjänst:** användaren skriver namn och lösenord mot den tjänst
    som står i rutan. En tjänst får aldrig lösenordet, men den väljer salt och kostnad och får en
    signatur gjord med nyckeln som lösenordet gav: nog för att pröva lösenord mot i lugn och ro.
16. **En sida som ritar klientens fråga:** den gula raden och rutan ligger över sidans övre del.
    När de inte visas ritar sidan där.
17. **En sajt med ett långt namn:** `bank.example.<femtio tecken>.annan.test` visas från början,
    och slutet, som säger vems sajten är, klipps. Eller tvärtom: `xxxxstorbanken.test` kapas
    mitt i ett ord, och det som står kvar läses som en annan sajts namn.
18. **En sida som får frågan att vänta osedd:** frågan göms medan användaren skriver en adress.
    En sida som frågar i det ögonblick Ctrl går ner (Ctrl+L) får en fråga som aldrig har synts,
    och som står under pekaren när den kommer fram.
19. **En sida som tränger undan adressen:** märkena i adressfältet är så många som sidan begär
    capabilities, och tar platsen där sajtens namn skulle stå.

## Hur begränsas det

1. Ingenting utan ett ja (SPEC-G.2.1, SPEC-8.2.5): utan `identity` i manifestet är svaret
   `E_DENIED`, capabilityn beviljas aldrig automatiskt och aldrig vid laddning, och klienten säger
   i frågan vilken sajt som frågar och vad den får veta. Ett ja gäller en origin och det konto
   det gavs för (SPEC-G.2.6): det glöms vid utloggning, och ett annat konto i samma klient har
   inget ja. Märket i adressfältet säger vad sidan har och ger aldrig något självt: ett klick där
   tar tillbaka ett ja eller ställer frågan igen. Kontots nummer är detsamma hos alla sajter som
   användaren säger ja till: två sajter som båda fått ett ja kan se att det är samma konto. Det
   är meningen (en identitet, inte en per sajt), och det står i frågan. Intyget bär mer än frågan
   räknar upp (SPEC-G.2.4): identitetens publika nyckel, som är lika beständig som kontots
   nummer, nivån, och på sekunden när certifikatet utfärdades, alltså när klienten senast loggade
   in eller förnyade det. En sajt som inte fått ett ja får ingenting.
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
5. Ett tryck räcker till en fråga (SPEC-G.2.2, SPEC-G.2.5). Klienten frågar bara direkt efter
   ett tryck som användaren gjorde i sidan och som sidan fick som den händelsen: inte en Tab,
   som är klientens, och inte en tangent som fönstersystemet hittar på när fönstret får fokus.
   Trycket är använt när det har lett till en fråga, så en ruta som användaren stänger kommer
   inte tillbaka av samma tryck. Ett ja räknas först när frågan har synts i 0,7 s utan avbrott
   (SPEC-11.3.8), alltså inte med det tryck som fick fram den; ett nej räknas genast, och ett
   klick som var på väg någon annanstans kan därför bli ett nej, som användaren tar tillbaka med
   märket `identity`. Bara en begäran i taget kan vänta (`E_RATE`), och
   ingenting frågas medan en annan fråga väntar, i en flik som inte visas eller i ett fönster
   utan fokus. Vem som helst kan svara nej, också den som inte har något Vy-ID, och ett nej minns
   klienten: sidan får `E_DENIED` utan att användaren störs igen. Frågan står i klientens egen
   yta, som sidan inte kan rita över (SPEC-9.6.1). Gränsen 30 id per minut räknas för instansen:
   en sida som laddar om sig själv får en ny kvot, men före ett ja kostar varje fråga ändå ett
   nytt tryck, och efter ett ja kostar en begäran klienten en signatur och sidan en laddning.
6. Lösenordet skrivs aldrig i en sidas yta (SPEC-G.2.5): inloggningen ligger över klientens
   egna rader, flikraden och adressraden, från kant till kant och ogenomskinlig, där ingen sida
   ritar ens när inloggningen inte visas. Medan den är öppen går ingen tangent, ingen text
   och inget tryck till någon sida, vilket fält som än har tangenterna, och släppet av en tangent
   som trycktes där går inte heller dit när rutan har stängts. Lösenordet visas som en punkt per
   tecken, går inte att kopiera ut, ligger i ett enda block som aldrig växer och skrivs över när
   ett tecken tas bort, när det lämnas vidare och när rutan stängs (SPEC-9.5.5). Inmatningsmetoden
   är av i det fältet. En sida har ingen import som tar emot ett lösenord. Inloggningen står på
   samma plats och är lika stor vem som än är inloggad, och flyttar sig inte när en fråga eller
   sökfältet kommer eller går: sökfältet stängs när den öppnas, och den stängs när användaren
   börjar söka eller skriva en adress, så att det som skrivs alltid hamnar i ett fält som syns.
   En sida kan fortfarande rita ett lösenordsfält i sin egen yta (punkt 16), men aldrig där
   klientens står: regeln för användaren är att lösenordet bara skrivs överst i fönstret, där
   flikarna och adressen annars är.
   Det här är den svagaste punkten, och den delas med varje inloggning som sker med lösenord.
7. Nyckeln finns bara i den process som har fönstret (SPEC-G.2.5), och där i en enda tråd
   (`vy_id::wallet`, som `vy-shell` startar): resten av klienten ber den tråden om ett intyg och får veta vem
   som är inloggad, aldrig nyckeln. Körmiljön, som kör sidan, har ingen nyckel och gör inga
   intyg: den håller sidan till ordningen i SPEC-G.2.2 och lämnar frågan vidare. Fönstrets
   process signerar för den origin den själv hämtade sidan från, avgör själv ur manifestet och
   användarens svar om sidan alls får fråga, och prövar själv att den levererat ett tryck till
   just den fliken, att fliken är den som visas och att fönstret har fokus, innan den frågar
   användaren något – den tar inte flikprocessens ord för något av det. En övertagen
   flikprocess kan som mest få intyg för sin egen sidas origin, och bara om användaren redan
   sagt ja till den sajten. Identitetens fil (SPEC-9.5.5) kan den inte läsa där sandlådan är hel
   (SPEC-9.1.3); där klienten säger "sandlåda: delvis" är filen lika utsatt som användarens
   andra filer. Fönstrets process räknar själv sidans begäranden, 30 i minuten, så att en
   övertagen flikprocess inte kan fråga utan gräns, och plånboken lämnar en tjänst som inte
   svarar i fred en minut i stället för att försöka vid varje begäran.
8. En sida som inte har fått ett ja ser detsamma från den som har ett Vy-ID och den som inte
   har det. Utan tryck `E_GESTURE`, med tryck ett nummer. Båda får en fråga, och båda kan svara
   nej: den utan identitet får välja mellan att logga in och att säga nej. Ett nej ger `E_DENIED`
   på begäran och sedan `E_DENIED` direkt från `id_sign`, lika för båda, och sparas lika
   (SPEC-G.2.1). Ett nej säger alltså inte att det finns en identitet. Att stänga inloggningen
   är inget svar: frågan står kvar. Det enda svar som inte sparas är det klienten ger när den
   inte fick fråga (punkt 5), och det beror inte på vem användaren är. Hur länge svaret dröjer
   ser sidan, och den som först loggar in dröjer längre; det säger inte mer än att användaren
   dröjde. Den som loggar ut medan frågan står ger sidan ingenting: frågan blir frågan om att
   logga in. Rutan är lika stor för alla, så sidan ser inget på var pekaren lämnar dess yta. Först granskningen visade att det förra sättet (bara den med identitet kunde ge ett
   nej som sparades) avslöjade just det som användaren tackade nej till att säga.
9. Frågan kopieras en gång, högst 1 024 byte, och debiteras frame-budgeten som annat värdarbete.
   Svaret läggs i modulens minne genom `vy_alloc` som texten i `TEXT_INPUT`; en pekare som inte
   rymmer intyget ger `ID_SIGNED` med `E_OOM` och ingenting skrivs (SPEC-G.2.3).
10. En sida i begränsat läge får aldrig `identity`, utom den vars nyckel dess origin serverar men
    DNS inte bekräftar (SPEC-7.4.7, SPEC-G.2.7). Den frågas om som andra, klienten säger att
    utgivaren inte är bekräftad, och svaret sparas för origin och nyckel tillsammans. Den som
    tagit över webbservern kan då be om ett intyg för den origin den styr. Var det intyget
    prövas kan klienten inte veta: har sajten den server som prövar intyg på en annan maskin än
    den som lämnar ut sidan, får den som tagit över webbservern intyg som den servern godtar.
    För en sajt utan DNS-post vilar identiteten alltså på webbservern ensam. Det är vad frågan
    varnar för, och skälet för en sajt att lägga in sin DNS-post.
11. Servern får ett verktyg som inte går att använda halvt: `verify_assertion` tar origin, fråga,
    tid och betrodda tjänster och prövar alltihop eller nekar. SDK:ts `id::said` läser vad ett
    intyg säger utan att pröva något, heter så, och är dokumenterad som en sak för att visa,
    aldrig för att avgöra. Referenssidan säger på skärmen att ingenting är prövat. Att en server
    litar på ett namn som sidan skickar kan ingen klient hindra.
12. Ett falls identitet är sin egen ID-tjänst med påhittade nycklar (SPEC-G.2.8). Ingen server
    litar på dem om den inte själv lagt in fallets tjänstenyckel. `Identity::told`, som gör en
    sådan identitet, signerar certifikatet med en nyckel som anroparen ger: en klient med användare
    har aldrig en tjänsts nyckel och kan inte göra ett certifikat som en riktig tjänsts servrar
    godtar. Ett falls origin måste vara skriven som en klient skriver den (SPEC-G.2.4).
13. Ett intyg säger att klienten med identitetens nyckel svarade sidan vid en origin på en
    fråga, och ingenting annat (SPEC-G.2.4): aldrig att användaren har sett eller godkänt vad
    frågan innehåller. Användaren ser aldrig frågan. Det signaturen täcker börjar alltid med
    `"vy-id assert 1"`, så den som prövar den vet vad den är. Men den går inte att förneka: en
    sajt som fått ett intyg kan visa att kontot var där. Det följer av att intyget ska gå att
    pröva av en server som inte delar någon hemlighet med klienten, och det är samma sak som
    gäller en plånboks signatur.
14. Ett ja gäller origin: värd och port (SPEC-9.5.1), som lagring och nät. Alla sidor på en värd
    delar det, och frågan nämner värden, inte sidan. Sajtens server ser ändå bara origin och kan
    inte skilja sidorna åt. Den som lägger sidor av flera utgivare på en värd låter dem dela allt
    som är per origin; en utgivare som vill ha sitt eget har sin egen värd. Varje öppen flik med
    samma origin får veta när svaret ändras, och visar det.
15. Rutan fyller bara i den ID-tjänst användaren själv har valt: den som klienten startades för,
    annars den förra inloggningens. Aldrig värden för sidan som visas. Den som själv skriver en
    främmande tjänsts namn litar på den tjänsten; det kan klienten inte hindra. Kostnaden en
    tjänst kan begära har ett tak i klienten (steg 1).
16. Frågan om identitet står i klientens egen rad, över adressraden från kant till kant: där
    ritar ingen sida någonsin, så ingen sida kan måla en fråga där den riktiga står
    (SPEC-G.2.5). Det gäller varje fråga klienten ställer: också de om nät, urklipp, en
    obekräftad utgivare och att rensa lagring står i raden och nämner sajten (SPEC-11.3.8), så
    att en gul rad någon annanstans aldrig är klientens. Inloggningen öppnas bara från raden,
    från frågan eller från knappen "Vy-ID", och ligger sedan över flikraden och adressraden
    (granskning 0070, fynd 9): fälten, knapparna och det tjänsten svarar står alla där, och
    ingenting av inloggningen står i sidans yta. En sida som ritar ett eget lösenordsfält och
    får användaren att skriva i det kan ingen klient hindra, men den kan inte rita det där
    klientens står.
17. Frågan nämner alltid sajten. Ett namn som är för långt visas med "…" och sitt slut från en
    punkt i namnet, minst de två sista leden, aldrig kapat inne i ett led; ett led som ensamt är
    för långt visas med sin början, som `xxxxxxxxxx….test`, och när inte det ryms det sista
    ledet ensamt och helt, som `….international`: aldrig namnets början (SPEC-11.3.8;
    granskning 0071, fynd 2). Fönstret är aldrig smalare än 480 punkter, och där har frågans två
    rader plats för namn av vanlig bredd; en rad som ändå inte ryms kapas i slutet, efter
    sajtens namn. Adressfältet visar en lång
    adress med värden först och sökvägen kapad, en värd som inte får plats på samma sätt som
    frågan, och ett fält som användaren skriver i följer markören, så att slutet av en lång
    adress går att se.
18. En fråga som har varit gömd bakom adressfältet räknas som ny när den syns igen: ett ja
    räknas först 0,7 s efter det (SPEC-G.2.5, SPEC-11.3.8). Det gäller också en fråga som aldrig
    har synts. Frågan lägger sig över klientens egna knappar, så ett ja räknas inte heller
    medan pekaren står kvar där den stod när frågan kom fram: den som klickar en gång till på
    det som låg där har inte svarat. En fråga som följer på ett svar (inloggning och sedan
    frågan om sidan, eller två frågor i rad) kräver ingen flytt: där är det användaren själv
    som har ställt pekaren på svaret. Undantaget gäller bara så länge pekaren står stilla, ingen
    tangent har gått till en sida och ingen annan flik har visats (granskning 0071, fynd 3).
    Inloggningen gömmer frågan på samma sätt som adressfältet gör, och frågan räknas som ny när
    inloggningen går. Inget fält och ingen knapp i inloggningen står där ett svar står, så det
    pekaren står på när inloggningen försvinner är aldrig ett svar (fynd 4). Ett andra klick där
    inloggningen just stängdes når inte heller det som låg under den (fynd 8).
20. **En sida som låter medan klienten frågar**, eller som tar musen: märket för en sida som
    låter står kvar bredvid frågan och inloggningen, där ett klick tystar fliken (SPEC-F.2.8),
    och ingen sida får musen låst medan klienten frågar eller inloggningen är öppen
    (SPEC-E.2.2; fynd 5 och 9). Beskedet om Ctrl+W (SPEC-11.3.7) går före: frågan ställs undan
    och inloggningen stängs medan det visas.
21. **Ett hjälpmedel** som ber om fokus eller ett klick: medan formuläret är öppet når ingen
    sådan begäran en sida, och en begäran om adressfältet stänger inloggningen först, så att det
    som skrivs hamnar i ett fält som syns (fynd 6).
19. Adressen får den plats den behöver för att säga vems sajten är innan sidans märken får sin:
    märken som inte ryms viks ihop till ett antal ("+3"), och klientens knapp krymper till
    "Vy-ID". Märkena som klienten alltid visar (låst mus, ljud, otillgänglig, begränsat läge)
    viker inte.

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
| 5 | `review_0068_a_press_is_good_for_one_question`, `review_0068_a_key_the_page_never_got_is_no_press` | `vy-runtime` |
| 5 | `spec_g_2_2_thirty_requests_a_minute`; `review_0068_thirty_ids_a_minute_are_the_instances` (en ny instans börjar om) | `vy-runtime`, `vy-cli` |
| 5 | `spec_g_2_8_a_case_says_who_the_user_is` (efter ett nej: `E_DENIED`, också i en ny instans) | `vy-cli` |
| 1, 5 | `spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins` (ingen fråga vid laddning; frågan går inte att besvara med trycket som fick fram den; svaret gäller origin) | `vy-cli` |
| 1 | `spec_g_2_1_the_question_says_who_asks_and_what_is_told` (varje formulering säger namn, konto och tjänst) | `vy-shell` |
| 1 | `spec_g_2_6_taken_back_at_the_badge_and_by_logging_out`, `review_0068_the_identity_badge_never_says_granted` (märket ger inget självt; utloggning glömmer varje ja) | `vy-cli` |
| 1 | `spec_g_2_1_identity_is_not_granted_or_asked_at_load` (ett ja är kontots: ett annat konto har inget) | `vy-shell` |
| 5 | `spec_g_2_5_nothing_is_asked_while_another_question_waits` | `vy-cli` |
| 5, 8 | `spec_g_2_1_a_no_is_anybodys_and_a_login_is_not_a_yes` (nej utan identitet sparas; att stänga inloggningen är inget svar; frågan efter inloggningen kan inte besvaras direkt) | `vy-cli` |
| 8 | `spec_g_2_1_with_nobody_logged_in_the_answers_are_login_and_no` | `vy-shell` |
| 6 | `spec_g_2_5_what_is_typed_in_the_panel_never_reaches_a_page` (medan rutan är öppen: ingen tangent, ingen text, inget tryck) | `vy-cli` |
| 6 | `spec_g_2_5_the_login_form_keeps_the_password_to_itself`, `a_password_is_only_counted` | `vy-shell` |
| 6 | `spec_g_2_5_the_account_button_and_the_panel_are_the_shells` (rutan är ogenomskinlig och ritar bara punkter av lösenordet) | `vy-shell` |
| 6 | `review_0069_nothing_typed_reaches_a_page_while_the_login_form_is_open`, `review_0069_a_press_in_the_page_does_not_leave_the_form_open_and_deaf`, `review_0069_a_key_let_up_after_the_form_closed_is_not_the_pages` | `vy-cli` |
| 6 | `review_0069_a_password_typed_key_by_key_is_written_over`, `review_0069_a_password_handed_over_is_written_over` | `vy-shell` |
| 8 | `review_0069_the_panel_tells_a_page_nothing_of_who_is_logged_in` | `vy-cli` |
| 1, 14 | `review_0069_every_tab_of_the_origin_is_told_and_shows_what_it_has`, `review_0069_the_badge_asks_and_its_question_is_armed`, `review_0069_a_login_from_the_badge_over_a_no_is_followed_by_the_question` | `vy-cli` |
| 1 | `review_0069_a_file_of_answers_written_by_hand_gives_nothing_it_should_not` | `vy-cli` |
| 5 | `review_0069_no_question_outlives_the_page_that_asked` | `vy-cli` |
| 9 | `review_0069_a_renewal_the_service_refuses_is_not_the_users_no` (`E_NET`, inte användarens nej) | `vy-id` |
| 15 | `review_0069_the_login_form_names_no_service_the_user_did_not_choose` | `vy-cli` |
| 16 | `review_0069_where_the_question_stands_is_not_the_pages_to_paint`, `review_0070_no_page_draws_in_the_shells_row`, `review_0070_a_click_on_the_question_reaches_its_answers_and_nothing_under` | `vy-cli` |
| 16 | `review_0070_the_login_opens_from_the_row_alone`, `review_0070_the_panel_does_not_move_when_a_question_comes`, `review_0071_nothing_of_the_login_stands_where_a_page_paints`, `review_0071_the_login_shows_where_the_window_draws_the_page` | `vy-cli` |
| 16 | `review_0070_where_the_login_form_stands_is_not_the_pages_to_paint`, `review_0070_the_other_questions_stand_in_the_row_too`, `review_0071_the_other_questions_name_the_site_from_480_up`, `spec_8_2_3_a_capability_question_stands_in_the_row_and_arms_late`, `spec_g_2_5_the_account_button_and_the_panel_are_the_shells` | `vy-cli`, `vy-shell` |
| 17 | `review_0071_a_name_is_never_shown_by_its_start`, `review_0071_the_narrowest_login_says_what_it_says_whole`, `review_0071_the_form_says_what_the_wallet_says_and_whole` | `vy-cli` |
| 18 | `review_0071_an_answer_long_ago_does_not_stand_in_for_a_move_of_the_pointer`, `review_0071_a_click_where_the_password_was_typed_answers_nothing`, `review_0071_the_logins_buttons_stand_clear_of_the_answers`, `review_0071_a_second_click_on_avbryt_is_not_a_click_on_what_lies_under` | `vy-cli` |
| 20 | `review_0071_the_marks_of_the_row_are_in_sight_while_the_shell_asks`, `review_0071_no_page_takes_the_mouse_while_the_login_is_open` | `vy-cli` |
| 21, 6 | `review_0071_the_keys_stay_with_the_login_whatever_asks_for_them`, `review_0071_the_keys_are_the_logins_while_it_is_open` | `vy-cli` |
| 17 | `review_0069_the_question_says_who_asks_whatever_the_length_of_its_name`, `spec_g_2_1_a_long_name_is_named_by_its_end`, `spec_9_6_1_a_long_address_is_shown_by_the_end_of_its_host` | `vy-cli`, `vy-shell` |
| 17 | `review_0070_a_long_name_is_not_cut_to_another_sites_name`, `review_0070_the_first_line_names_the_site_from_480_up`, `review_0070_the_question_is_whole_in_any_window`, `spec_11_3_8_the_narrowest_window_has_room_for_the_question`, `review_0070_an_address_being_edited_can_be_seen_to_its_end`, `review_0070_the_address_field_shows_the_host_before_the_path` | `vy-cli`, `vy-shell` |
| 18 | `review_0070_no_click_answers_a_question_that_has_not_been_in_sight`, `review_0070_no_key_answers_a_question_and_it_comes_back_when_the_address_is_left`, `spec_11_3_8_a_click_where_the_pointer_stood_is_no_yes` | `vy-cli` |
| 19 | `review_0070_the_address_keeps_its_room_whatever_a_page_asks_for` | `vy-cli` |
| 7 | `spec_g_2_5_the_runtime_asks_and_never_signs` | `vy-runtime` |
| 5, 7 | `spec_g_2_5_the_main_process_decides_and_asks_only_after_its_own_press` (förfalskad begäran utan tryck, efter en Tab, efter en påhittad tangent, på ett använt tryck, från fel flik, utan fokus, för en sida som inte begär `identity`) | `vy-cli` |
| 7 | `spec_g_2_5_the_wallet_holds_the_identity_and_says_only_who`, `review_0069_the_thread_says_nothing_of_the_key_or_the_password` | `vy-id` |
| 7 | `review_0069_a_tab_process_gets_nothing_by_asking_twice_or_leaving` | `vy-cli` |
| 7 | `review_0069_a_service_that_is_away_is_not_asked_at_every_request`, `review_0069_a_file_that_is_no_identity_is_not_written_over_by_a_login` | `vy-id` |
| 2 | `spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins` (intyget håller för den origin skalet hämtade sidan från och ingen annan) | `vy-cli` |
| 8 | `review_0068_a_no_tells_the_page_nothing_about_the_user`, `spec_g_2_8_a_case_says_who_the_user_is` (ingen identitet och ett nej ger samma svar, också efteråt) | `vy-cli` |
| 9 | `spec_g_2_3_each_request_has_one_answer` (`vy_alloc` ger 0, en plats utanför minnet eller ett negativt tal: `E_OOM`) | `vy-runtime` |
| 9 | `review_0068_no_new_request_while_an_answer_is_on_its_way`, `review_0068_a_request_made_in_an_answer_is_answered_before_the_next_event` | `vy-runtime`, `vy-cli` |
| 9 | `spec_g_2_2_id_sign_is_tried_in_order` (0 byte, 1 025 byte, utanför minnet: `E_ARG`) | `vy-runtime` |
| 10 | `spec_8_2_5_identity_needs_abi_1_4_and_a_question` (`unconfirmed_grants`: fråga, aldrig mer) | `vy-manifest` |
| 10 | `spec_g_2_7_an_unconfirmed_publisher_is_said_in_the_question` (frågan säger det; svaret gäller origin och nyckel; annan begränsning ger ingenting) | `vy-cli` |
| 10 | `spec_7_4_7_an_unconfirmed_page_may_be_asked_who_the_user_is` | `vy-proto` |
| 11 | `spec_g_2_4_what_an_assertion_says` (läser, prövar inget, och säger ingenting om byte i annan form) | `vy-sdk` |
| 11 | `review_0068_said_reads_no_name_an_account_cannot_have`, `review_0068_said_takes_any_bytes` | `vy-sdk` |
| 11 | `spec_g_2_3_every_answer_has_its_words` (sidan säger att inget är prövat) | `modules/intyg` |
| 12 | `spec_g_2_8_a_case_names_an_identity`, `spec_g_2_4_an_assertion_is_these_bytes` (`told` ger samma identitet som delarna) | `vy-cli`, `vy-id` |
| 12 | `review_0068_a_case_names_an_origin_a_client_would_sign_for`, `review_0068_an_origin_has_one_spelling` | `vy-cli`, `vy-id` |
| 13 | `review_0068_what_a_page_has_signed_is_an_assertion_whatever_it_asks` (ingen fråga ger en signatur som gäller som något annat) | `vy-id` |
| 14 | `spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins` (en annan flik med samma origin har samma ja) | `vy-cli` |

Testerna av klientens beslut ligger i `vy-cli` (`identity_tests.rs`, `review_0069.rs`,
`review_0070.rs`, `review_0071.rs`) och kör
`vy-shell` utifrån: skalet ligger nära sitt tak i SPEC-12.3.1.

Konformansfallen `intyg-800x600@1-ja`, `-nej`, `-nej-igen`, `-ingen` och `intyg-400x700@2-ja` kör
hela vägen i den huvudlösa klienten: tryck, fråga, svar, bild.

## Inte prövat

- **Den som inte vet var Vy frågar.** Allt klienten frågar och inloggningen står nu överst i
  fönstret, där ingen sida ritar. Det hjälper den som vet det; en sida kan fortfarande rita
  en gul rad eller ett lösenordsfält i sin egen yta, och inget test kan visa att ingen låter
  sig luras.
- **Ett fönster som systemet gör smalare än 480 punkter** trots klientens minsta mått: där kapas
  frågans rader i slutet.
- **Ett ja sparas med kontots nummer, inte med tjänsten.** Två tjänster kan ge samma nummer. Det
  nås bara om identitetsfilen byts medan klienten är stängd, och sajtens server godtar ändå bara
  de tjänster den litar på.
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
- **Att ett intyg inte går att förneka** (punkt 13) är en egenskap, inte något ett test kan ta
  bort. Det står här för att ägaren ska veta det innan bilagan fryses.
- **Tiden i certifikatet** (punkt 1) säger sajten när klienten senast förnyade det. ID-tjänsten
  skulle kunna runda den; det är inte gjort.
- **Den som byter identitetsfilen på disken** får sina egna ja, inte den förres: ett ja är kontots.
  Men den som kan skriva i klientens datakatalog kan mer än så.
- **Tid i den huvudlösa klienten:** den prövar inte om ett certifikat har gått ut och ger aldrig
  `E_NET`. Klienten med fönster gör det
  (`spec_g_2_3_a_certificate_that_has_run_out_is_renewed_or_e_net`).
