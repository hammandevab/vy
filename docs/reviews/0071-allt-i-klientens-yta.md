# Grenen `vyid5` – Vy-ID steg 2: allt klienten frågar står i klientens egen yta (ABI 1.4, under arbete)

Granskad: `082c585..69cf30a` på grenen `vyid5`, tre commits ovanpå `vyid4`. Jag skrev inte koden
och har inte ändrat i den. Mina tester ligger i `crates/vy-cli/src/review_0071.rs`: sjutton
stycken, åtta gröna och nio röda. Utanför den filen har jag lagt till tre saker:

- raden som tar in filen i `crates/vy-cli/src/lib.rs`,
- `accesskit` som test-beroende i `crates/vy-cli/Cargo.toml`, och
- en rad i `Cargo.lock` för det.

`accesskit` finns redan i trädet genom `vy-shell`. Det behövs för att ge skalet det ett hjälpmedel
begär (fynd 6).

**Dom.** Grenen kan slås ihop efter en rättning (fynd 1). Bilaga G ska inte frysas som den står.

Det ändringen skulle göra har den gjort, och jag har försökt slå sönder det:

- **Ingenting av inloggningen står där en sida kan rita.** Från flikradens första rad till sidans
  första är bilden klientens, med formuläret och med "inloggad som", i sex fönster från 480 till
  1 920 punkter vid skala 1 till 3. Under den raden är bilden densamma med inloggningen som utan.
- **Ett klick på inloggningen når bara dess egna delar.** Ett rutnät över hela ytan vid 480, 800
  och 1 920, över tre flikar, raden och en fråga som väntar under.
- **Varje fråga står i raden och nämner sajten:** capability, obekräftad utgivare, rensa lagring
  och identitet. En sida som är en fil frågas inte om något.
- **En fråga som inloggningen har legat över räknas som ny** när inloggningen går.
- **Ingen tangent når en sida medan formuläret är öppet,** och lösenordet når inte urklippet.
- **Inget fryst är rört.** I `SPEC.md` är två meningar ändrade, SPEC-G.2.5 och SPEC-11.3.8.

Före merge:

- **Rätta fynd 1.** I ett fönster med grafikkort syns inloggningen inte när den öppnas från
  knappen "Vy-ID". Formuläret är öppet och tar varje tangent, men bilden är den gamla.
  Rättningen är en rad.

Innan någon annan än ägaren får klienten:

- **Fynd 2.** I ett smalt fönster frågar `bank.example.attacker.international` som
  "bank.example.at… frågar vem du är."
- **Fynd 3–5.** Tre vägar runt det som ska skydda ett svar: pekarregeln, lösenordsfältet över
  svaren, och muslåset under formuläret.

Före frysning, och det är ägarens beslut:

- **Fynd 9.** Medan en fråga står, eller inloggningen är öppen, syns inte märket för en sida som
  låter. En fryst mening (SPEC-F.2.8) säger att klienten visar det.
- **Fynd 10.** Ställen där specen och dokumenten säger annat än koden gör.

## Fynd

Ett rött test är ignorerat, så att bygget är grönt. Det körs med
`cargo test -p vy-cli --lib -- --ignored <namn>`. Jag har kört vart och ett, i debug och i release,
och sett det falla av rätt skäl.

**1 (måste före merge). Där fönstret ritar sidan syns inte inloggningen.**

- Med grafikkort ritar fönstret sidan själv, under skalets bild (GL-vägen). Skalet låter då sin
  bild vara när dess egen ritlista är oförändrad och inget ligger över sidan.
- Inloggningen står inte i den listan och ligger inte över sidan. Öppnas den från knappen "Vy-ID"
  utan att en fråga står, ändras alltså ingenting skalet tittar på.
- Användaren klickar på "Vy-ID" och ser ingenting hända. Formuläret är öppet: tangenterna går
  dit, klick i klientens rader går dit, och sidan får inget. Det som skrivs syns inte heller.
- Samma sak för "inloggad som". Provbyggets steg "knappen Vy-ID, där du loggar ut" visar då
  ingenting.
- Öppnad från frågan ("Logga in") syns inloggningen, för frågan står kvar under den (provat).
- I ett debug-bygge stannar klienten i stället: skalets egen kontroll av en orörd bild slår till.
- Före grenen lyste knappen, och då syntes rutan. Att det som skrivs inte syns är äldre (läst,
  inte kört mot `082c585`).
- Prövat i skalets modell av GL-vägen (`set_page_layer`), som är den bild fönstret får. Inte i ett
  riktigt fönster.
- Rättning: räkna inloggningen som något som ritas utanför listan (`plain_layer`).
- Rött test: `review_0071_the_login_shows_where_the_window_draws_the_page`.

**2 (bör). Ett namn vars sista led är långt visas med sin början.**

- SPEC-11.3.8: ett långt namn visas med sitt slut, från en punkt, så att det inte läses som en
  annan sajts. Början av ett namn väljer vem som helst.
- När sista ledet självt är långt har `host_tail` ingen plats för slutet. Då visas början av hela
  namnet. Det gäller en toppdomän från 8 tecken i den kortaste formuleringen. En port räknas till
  ledet: `test:8443` är nio tecken.
- `bank.example.attacker.international` vid 480 punkter: "bank.example.at… frågar vem du är.",
  "bank.example.at…: clipboard?" (sett i bild) och "Obekräftad: bank.example.at….".
- `bank.example.attacker.test:8443` med obekräftad utgivare vid 480: "Obekräftad: bank.exampl…
  frågar."
- Formuläret säger samma sak på sin första rad: "bank.example.at… frågar."
- Frågan om urklipp gör det upp till 520 punkter, den om ritning i bakgrunden upp till 640.
- Regeln är från steget före. Grenen lägger varje fråga och formulärets rad under den. Och en
  fråga som ställs när sidan laddas täcker adressen innan användaren har sett den: då är första
  raden det enda som säger var han är.
- Förslag: visa alltid sista ledet helt och kapa det näst sista hårdare, eller visa något som inte
  går att läsa som ett namn.
- Rött test: `review_0071_a_name_is_never_shown_by_its_start`.

**3 (bör). Efter ett svar gäller pekarregeln inte för nästa fråga, hur länge som helst.**

- SPEC-11.3.8: kommer frågan fram under pekaren räknas ett ja först när pekaren har flyttats,
  utom när trycket före var ett svar på en fråga.
- Skalet minns "trycket före var ett svar" (`answering`) tills nästa musknapp trycks. Tid, att
  pekaren flyttas och tangenter ändrar det inte (provat), inte heller flikbyten och nya sidor
  (läst).
- I testet: nej till urklipp, två minuter, pekaren förs till adressfältets högra del, en tangent
  i sidan. Sidan frågar vem användaren är, "Tillåt" kommer fram under pekaren, och ett klick där
  utan att röra pekaren är ett ja. Sidan fick identiteten.
- Utan svaret före är samma klick inget ja (författarens test
  `spec_11_3_8_a_click_where_the_pointer_stood_is_no_yes`).
- De 0,7 sekunderna gäller ändå. Det som faller är skyddet mot "ett andra klick på det frågan
  har lagt sig över".
- Rättning: nolla minnet när pekaren flyttas, vid en tangent och när en annan flik eller sida
  visas.
- Rött test: `review_0071_an_answer_long_ago_does_not_stand_in_for_a_move_of_the_pointer`.

**4 (bör). Lösenordsfältet ligger över båda svaren, och ett nej räknas genast.**

- Inloggningens knappar står i första raden och svaren i den andra: de ligger aldrig över
  varandra, vid någon bredd (prövat). Fälten gör det. Lösenordsfältet ligger över mitten av både
  "Tillåt" och "Neka" vid varje bredd från 480 till 1 920.
- Användaren svarar "Logga in", klickar i lösenordsfältet, skriver och trycker Enter. När
  inloggningen är klar försvinner formuläret, och frågan om sidan står där med ett svar under
  pekaren.
- Står pekaren i fältets högra halva är nästa klick där "Neka". Det sparas, och sajten han just
  loggade in för frågar inte mer.
- "Tillåt" hålls av de 0,7 sekunderna och pekarregeln (prövat). Men då händer ingenting när han
  klickar på "Tillåt" förrän han rör musen, och klienten säger inte varför.
- Förslag: låt ett nej vänta som ett ja när frågan kommer fram under pekaren. Eller ställ svaren
  där inget fält ligger.
- Rött test: `review_0071_a_click_where_the_password_was_typed_answers_nothing`.

**5 (bör; låset är äldre än grenen). En sida kan ta musen medan formuläret är öppet.**

- Skalet tar tillbaka musen när formuläret öppnas, och ger inget lås medan en fråga står. Men
  medan formuläret är öppet ges låset: en sida som fick en tangent strax före begär det och får det.
- Pekaren är då sidans. Ett klick på "Avbryt" blev ett tryck i sidan, och formuläret stod kvar.
  Tangenterna går fortfarande till formuläret, och Escape släpper låset (läst).
- Märket "musen är låst · Esc släpper" står i adressfältet, under formuläret. Det är det nya.
  SPEC-E.2.5, som är fryst, säger att klienten visar det medan musen är låst.
- Hotanalysens punkt 6: "inget tryck till någon sida". Det håller inte här.
- Rättning: ge inget lås medan inloggningen är öppen (`lock_may_hold`).
- Rött test: `review_0071_no_page_takes_the_mouse_while_the_login_is_open`.

**6 (liten). På ett hjälpmedels begäran tar adressfältet tangenterna under formuläret.**

- Klientens tillgänglighetsträd har adressfältet och sidan, inte formuläret. Författaren säger det.
- Ber ett hjälpmedel om fokus på adressfältet får fältet tangenterna medan formuläret ligger över
  det. Det som skrivs hamnar där, osett och i klartext. Enter laddar det som en adress, och det
  blir flikens namn (provat).
- Ett hjälpmedels klick på en knapp i sidan blev ett tryck i sidan, med formuläret öppet.
- Hotanalysens punkt 6 säger att det som skrivs alltid hamnar i ett fält som syns.
- Rött test: `review_0071_the_keys_stay_with_the_login_whatever_asks_for_them`.

**7 (liten). I det smalaste fönstret kapas fyra texter.**

- Formulärets egen första rad: "Logga in eller skapa ett ko…".
- Ett kontonamn på 20 tecken i "inloggad som".
- Ett namn på 16 tecken eller mer i namnfältet, när fältet inte har tangenterna:
  "abcdefghijklm…".
- Det som är fel med kontot: "ID-tjänsten ger inget nytt certifikat för kont…". Rådet "Logga ut
  och in igen." är kapat också vid 800 punkter.
- Lösenordsfältet rymmer 17 punkter vid 480. Av ett längre lösenord säger punkterna inget mer.
- Tjänstens åtta vanliga svar får plats hela vid 480 (prövat). Plånbokens två meddelanden med en
  sökväg i gör det inte ens vid 800.
- Rött test: `review_0071_the_narrowest_login_says_what_it_says_whole`.

**8 (liten). Ett dubbelklick på "Avbryt" når det som ligger under.**

- Inloggningens knappar ligger över flikarna. Det första klicket stänger inloggningen, och det
  andra träffar fliken under.
- Vid 480 punkter med tre flikar ligger vänstra delen av "Avbryt" över tredje flikens kryss:
  fliken stängdes. Högra delen ligger över "+".
- Frågan i raden hålls mot ett andra klick. Flikarna gör det inte.
- Rött test: `review_0071_a_second_click_on_avbryt_is_not_a_click_on_what_lies_under`.

**9 (beslut före frysning). Radens märken syns inte medan klienten frågar.**

- Märket för en sida som låter och "Ctrl+W igen stänger fliken" står i adressfältet. En fråga
  ligger över fältet från kant till kant, och det gör inloggningen också. Då syns märkena inte och
  går inte att klicka på. Ctrl+M tystar ändå.
- SPEC-F.2.8, fryst: klienten visar att sidan låter, "och användaren kan där tysta fliken".
  SPEC-E.2.5, fryst: se fynd 5.
- För frågan om identitet var det så redan. Den kommer vid ett tryck och besvaras snart.
- Grenen för dit frågorna från sidans laddning. De kräver inget tryck och står så länge
  användaren låter dem stå, medan sidan körs och låter som vanligt under. Och inloggningen: med
  "inloggad som" öppen har sidan både tangenter och klick.
- Beslut: lämna plats i frågan för de märken klienten alltid visar. Eller skriv i SPEC-11.3.8 att
  de viker medan klienten frågar, och väg det mot de frysta meningarna.
- Prövat i kromets layout, inte med en sida som låter.
- Rött test: `review_0071_the_marks_of_the_row_are_in_sight_while_the_shell_asks`.

**10 (text, före frysning). Ställen där specen och dokumenten säger annat än koden gör.**

- SPEC-11.3.8 säger inte vad som visas när sista ledet inte får plats (fynd 2).
- SPEC-11.3.8: vid 480 har frågans två rader plats. Inte för ett namn av breda bokstäver: där
  blir första raden "Obekräftad: ….wwwwww….mw frå…" (provat).
- SPEC-G.2.5 säger att frågan inte visas medan en adress skrivs. Den visas inte heller medan
  inloggningen är öppen.
- SPEC-11.3.8 ändrades till att gälla varje fråga. Testerna som bär dess id
  (`spec_11_3_8_*`) prövar fortfarande bara frågan om identitet. Mina gröna tester prövar de andra.
- Guiden, första punkten under "I klienten": "Ett klick öppnar en ruta över sidan". Det gör det
  inte längre.
- Hotanalysen: punkt 6 lovar för mycket (fynd 5 och 6), punkt 17 också (fynd 2 och de breda
  bokstäverna). Punkt 18 nämner inte att inloggningen gömmer frågan. Hoten i fynd 3, 4 och 9 saknas.
- Tolv kommentarer beskriver det gamla: modulens inledning i `account.rs` ("It lies over the
  page area"), `DIALOG_H`, `Ask`, `Layout::panel`, `Shell::question`, `form_open`,
  `ask_clear_storage`, en rad i `compose`, och fyra testkommentarer.
- Fyra testnamn säger det gamla, bland dem `spec_8_2_3_capability_question_overlays_and_arms_late`
  och `review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so`.

**Smått.**

- Medan formuläret är öppet får sidan fortfarande pekarens rörelser och rullning (provat).
- F5, F12, zoom, Ctrl+M, Alt+vänster, Ctrl+Tab och Ctrl+W verkar på fliken under formuläret,
  osett (provat). Formuläret står kvar.
- Ett tryck på "Avbryt" som släpps i sidan ger sidan släppet ensamt (provat). Ett släpp räknas
  som användarens tryck för att öppna en yttre adress (läst; äldre).
- `plain_layer` räknar fortfarande en fråga som något över sidan. Det kostar bara tid.
- Noteringen säger att en sida som är en fil heter "Sidan" i frågan. En fil frågas aldrig om
  något (provat), så den formuleringen visas inte.
- Spec-commiten ändrar bara `SPEC.md`. Testerna ändras i commiten efter.

## Granskarens tester som författaren ändrade

| Test | Prövar det något nu? |
| --- | --- |
| `review_0070_where_the_login_form_stands_is_not_the_pages_to_paint` | Ja, men en bildpunkt, mitt i adressraden. Mitt test prövar hela ytan. |
| `review_0070_the_other_questions_stand_in_the_row_too` | Ja. Omskrivet till motsatsen, som granskningen rådde. |
| `review_0070_an_open_panel_has_its_sign_in_the_row` | Nej. Det som krävs är nu 78 ≤ 78, i varje läge. Fyndet det stod för är borta med rutan. |
| `review_0070_the_lit_button_says_what_the_button_says` | Nej. Knappen lyser inte, och inloggningen ändrar inget i kromets lista. Det är samma egenskap som ger fynd 1. |
| `review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so` | Till hälften. Att inget en sida gör öppnar inloggningen prövas. "The row says so" är en fast rektangel. |
| `review_0069_the_panel_tells_a_page_nothing_of_who_is_logged_in` | Nej. Det jämför två lika körningar. Egenskapen håller av hur det är byggt; kommentaren talar om 268 och 122 punkter. |
| `review_0070_the_question_is_whole_in_any_window` (steget före) | Ja, för två namn från 480. Inget av dem har breda bokstäver eller ett långt sista led. |
| `review_0070_the_first_line_names_the_site_from_480_up` (steget före) | Svagt. Det känner igen sajten på "en av formerna `host_tail` ger": facit är funktionen som prövas. "bank.example.at…" godtas som namnet i fynd 2 (läst). |
| `review_0070_the_address_field_shows_the_host_before_the_path` (steget före) | Ja. |

## Det ägaren bör veta innan bilaga G fryses

- **Fynd 1 ska vara rättat innan provbygget provas** på en dator med grafikkort. Ingen har sett
  formuläret i ett riktigt fönster, och det här är just vad ett riktigt fönster hade visat.
- **Raden är nu den enda plats som säger var användaren är medan en fråga står.** En fråga vid
  laddningen täcker adressen direkt. Första raden säger värden, inte sökvägen, och fel i ett smalt
  fönster (fynd 2). Flikens namn väljer sidan. Ctrl+L visar adressen.
- **Utan tangentbord kommer användaren inte förbi en fråga utan att svara,** annat än genom att
  stänga eller byta flik. Bakåt, ladda om och adressen ligger under. Ett nej som ges för att bli
  av med frågan sparas.
- **Medan formuläret är öppet syns inga flikar.** Det är författarens beslut, och det säger han.
- **Fynd 9 rör frysta meningar.** Bestäm vad som gäller för märkena medan klienten frågar.
- **Två grindar är trånga.** `vy-shell` har 6 931 tokens och klientens binär 31 544 byte kvar.
  Rättningarna ska rymmas där.
- **En skärmläsare når varken frågan eller formuläret.** Den som behöver en kan i dag inte logga
  in, och fynd 6 är vad som händer när han försöker.
- **Kvar från 0069:** intygets byte fryses innan någon server har prövat ett intyg från en sida.

## Prövat och i ordning

**Vad ändrades.** Inloggningen ligger över flikraden och adressraden, från kant till kant och 78
punkter hög, i stället för som en ruta över sidans hörn. Frågorna om capability, obekräftad
utgivare och att rensa lagring står i raden som frågan om identitet, i två rader som nämner sajten.

**Spec-id som berörs.** Ändrade: SPEC-G.2.5 och SPEC-11.3.8. Berörda: SPEC-8.2.3, SPEC-7.4.7,
SPEC-9.6.1, och de frysta SPEC-E.2.5 och SPEC-F.2.8 (fynd 5 och 9). `tools/spec_trace.py`: 217 av
217.

**Risk.** Liten i dag: ingen klient släpps med 1.4. Risken ligger i en inloggning som inte syns
(fynd 1), i ett namn som läses fel på den enda plats som säger var man är (fynd 2), i ett svar
ingen menade (fynd 3 och 4) och i texten som fryses (fynd 9 och 10).

**Bevis.** Kört av mig, med mina tester:

- `vy-shell`: 165 gröna, 2 ignorerade (äldre, inte om identitet).
- `vy-cli` utan budgettesterna och konformanstesterna: 93 gröna, 11 ignorerade (nio mina, två
  äldre om SPEC-13.1.4). Där ingår testerna av det frysta.
- Mina sjutton: 8 gröna, 9 ignorerade och röda, i debug och i release. Inget test gick från
  ignorerat till grönt i den här granskningen. Ett gjorde det i grenen:
  `review_0070_where_the_login_form_stands_is_not_the_pages_to_paint`.
- `cargo fmt --all --check` och `cargo clippy -p vy-shell -p vy-cli --all-targets -- -D warnings`:
  rena.
- `spec_12_3_1`, i release med `--locked`: grön. Klientens binär mättes som författaren byggde
  den; jag byggde inte om den.
- Guldbilder: inga ändrade i grenen. Jag har inte kört sviten.

**Nya beroenden.** Inga i grenen. Mitt test-beroende står överst.

**Hotbild.** `docs/reviews/hotanalys-identitet-2.md` är uppdaterad (punkt 6 och 16). Vad den lovar
för mycket och vad som saknas står i fynd 10.

| Det jag skulle pröva | Vad jag fann |
| --- | --- |
| 1 Står något av inloggningen där en sida kan rita | Nej. Varje del ligger över 78 punkter, och under den raden är bilden densamma med och utan: fälten överfulla, text markerad, markören sist i ett långt lösenord, devtools, zoom, skala 1 till 3. Kvar: fynd 1. |
| 2 Klick | Håller: varje tredje punkt på varje rad av inloggningen, vid 480, 800 och 1 920. Bara dess egna knappar stänger den. Med formuläret får sidan inget tryck, inte heller ett som börjar på formuläret och släpps i sidan eller tvärtom. Med "inloggad som" klickas sidan som vanligt. Kvar: fynd 5, 6 och 8. |
| 3 Frågan under panelen | Knapparna ligger aldrig över svaren, från 480 till 1 920. En fråga under inloggningen räknas som ny när den går: med egen knapp, med Escape och när inloggningen blir klar. Kvar: fynd 3 och 4. |
| 4 Tangentbordet | Ingen tangent, text eller släpp når en sida. Ctrl+L, Ctrl+F och Ctrl+T stänger formuläret, och det som skrivs sedan syns. Ctrl+Tab och Ctrl+W byter och stänger fliken under; formuläret står kvar. Stängs fliken som frågade blir formuläret användarens eget. Lösenordet når inte urklippet. IME är läst, inte kört. Kvar: fynd 6. |
| 5 Fälten | Ett fält med tangenterna håller markören i sikte, också sist i ett namn på 96 tecken. Utan tangenterna visas en lång tjänst med sitt slut. Tjänsten som fylls i är den användaren valde sist, inte sajten som frågar (mitt test och `review_0069_the_login_form_names_no_service_the_user_did_not_choose`). Kvar: fynd 7. |
| 6 Det tjänsten svarar | Tjänsten väljer bland plånbokens åtta meningar, och ett tal i en av dem. Ingen text från tjänsten eller en sida kommer dit (läst). Alla åtta ritas hela vid 480. Fel lösenord och en tjänst som inte går att nå sägs i formuläret, som står kvar. |
| 7 De andra frågorna | Står i raden vid 480 och 1 920, nämner sajten, och ritas inte i sidans yta. "Inte bekräftad" står i varje formulering av den frågan; en sida med obekräftad utgivare frågas bara om nät och identitet (läst). Första raden är hel från 480 för sex slags namn. Två frågor i rad lämnas utan svar med kryss, Ctrl+W eller Ctrl+L, och inget sparas. Hur svar sparas och begränsat läge är orört (läst mot `082c585`; författarens tester gröna). Kvar: fynd 2 och 9. |
| 8 Det som togs bort | `Ask::in_row`, vägen över sidan och knappen som lyste är borta ur koden. Sökfältet står där det stod utan fråga; devtools är orört. Kvar: kommentarer och namn i fynd 10. |
| 9 Specen mot koden | Inget fryst är rört: `SPEC.md` skiljer sig i två rader, och `docs/SPEC-fryst.txt`, `docs/ABI-1.0.md`–`ABI-1.4.md`, `crates/vy-abi` och `conformance/` har ingen diff. Två frysta meningar hålls inte i allt: fynd 5 och 9. Resten i fynd 10. |
| 10 De ändrade testerna | Fyra prövar något, ett till hälften, ett svagt och tre inte. Se tabellen ovan. |
| 11 Dokumenten | Guiden, hotanalysen och provbyggets instruktioner stämmer med klienten, utom meningarna i fynd 10 och steget som fynd 1 fäller. |

## Det jag inte prövade

- Ett riktigt fönster, GL-vägen i fönstret, IME och skärmläsare. Allt är kört i klientens modell
  utan fönster, med flikar som trådar, på Linux.
- Provbygget och `Prova Vy-ID.cmd` på Windows.
- Koden vid `082c585`. Det jag säger är äldre än grenen har jag läst, inte kört.
- En ID-tjänst som svarar fientligt över nätet. Jag har läst hur plånboken gör ord av svaren och
  kört provtjänstens två fel.
- En sida som låter, under en fråga (fynd 9 är prövat i layouten).
- Ett fönster som systemet gör smalare än 480 punkter.
- Hur en människa läser "bank.example.at…".
- Ett fönster utan fokus som får fokus genom ett klick på ett svar. Äldre än grenen.
- Hela grinden: `cargo test --workspace`, konformanssviten, budgettesterna, modulernas grind,
  GL-testerna och prestandan. Jag körde `vy-shell` och `vy-cli` som ovan.

## Mina tester

De nio röda står under sina fynd. De åtta gröna:

| Test | Vad det visar |
| --- | --- |
| `review_0071_nothing_of_the_login_stands_where_a_page_paints` | med formuläret och med "inloggad som", i sex fönster: varje del ligger i klientens rader; raderna är täta och utan något sidan målat; under dem är bilden densamma med inloggningen som utan; med en fråga under är GL-vägens bild densamma som den skalet ritar själv |
| `review_0071_a_click_on_the_login_reaches_its_own_parts_and_nothing_under` | över 10 000 klick per bredd ändrar ingenting; egna knappar gör det de säger; med formuläret får sidan inget tryck, med "inloggad som" får den det |
| `review_0071_the_logins_buttons_stand_clear_of_the_answers` | vid varje bredd från 480 till 1 920 ligger ingen av inloggningens knappar över ett svar; lösenordsfältet ligger över mitten av båda |
| `review_0071_a_question_under_the_login_is_new_when_the_login_goes` | en fråga som väntat under inloggningen går inte att besvara med ja direkt, och inte utan att pekaren flyttas: stängd med knappen, med Escape, och när inloggningen blir klar |
| `review_0071_the_keys_are_the_logins_while_it_is_open` | ingen tangent, text eller släpp når någon av tre sidor; lösenordet når inte urklippet; Enter med ett tomt fält skickar inget; Ctrl+Tab, Ctrl+W, Escape, Ctrl+L, Ctrl+F och Ctrl+T gör det de ska |
| `review_0071_the_form_says_what_the_wallet_says_and_whole` | plånbokens åtta meningar ritas hela vid 480 i stället för fältens namn; markören hålls i sikte; fel lösenord och en tjänst som inte svarar sägs i formuläret; inloggningen går till tjänsten användaren valde |
| `review_0071_every_question_stands_in_the_row_and_names_its_site` | fyra slags frågor genom skalet, vid 480 och 1 920: i raden, över sidan, med sajtens namn, och inte en bildpunkt i sidans yta; en fil frågas inte; tre vägar ut utan svar, och inget sparas |
| `review_0071_the_other_questions_name_the_site_from_480_up` | capability, obekräftad utgivare och rensa lagring, sex namn, sju bredder: första raden är en hel formulering och visar namnets slut; raderna slutar före svaren |

**Rekommendation.** Merge efter fynd 1. Fynd 2–5 rättas innan någon annan än ägaren får klienten.
Fynd 9 och 10 avgörs innan bilaga G fryses. Fynd 6–8 kan rättas när som helst före frysningen.
