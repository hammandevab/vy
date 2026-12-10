# Grenen `vyid4` – Vy-ID steg 2: frågan i klientens egen rad (ABI 1.4, under arbete)

Granskad: `3be245c..cf29b0e` på grenen `vyid4`, tre commits ovanpå PR #21. Ingen PR är öppnad än.
Jag skrev inte koden och har inte ändrat i den. Mina tester ligger i
`crates/vy-cli/src/review_0070.rs`: arton stycken, nio gröna och nio röda. Utanför den filen har
jag lagt till en rad, den som tar in filen i `crates/vy-cli/src/lib.rs`.

Grenen skrevs om medan jag granskade. Jag körde mot `c058fe7..78f8599`, som har samma innehåll,
fil för fil. En fjärde commit kom under tiden, `d70faf0`: den ändrar provbyggets arbetsflöde för
Windows och ingen kod. Jag har läst den, och den ingår inte i granskningen. Mina tester ligger
ovanpå den och är körda där.

**Dom.** Grenen kan slås ihop efter en rättning (fynd 1). Bilaga G ska inte frysas som den står.

Det ändringen skulle göra har den gjort, och jag har försökt slå sönder det:

- **Ingen sida ritar i klientens rad.** En sida som målar långt utanför sin yta åt alla håll
  lämnar inte en bildpunkt ovanför den. Prövat i fönster från 320 till 1 920 punkter, vid skala 1
  till 3, i sju lägen, också så som GL-vägen modelleras.
- **Ett klick på frågan når dess två svar och inget under.** Ett rutnät av klick över hela raden,
  vid fem bredder.
- **Inloggningen öppnas bara från raden.** Ingenting en sida gör öppnar den.
- **Inget fryst är rört.** I `SPEC.md` är två meningar ändrade, SPEC-G.2.1 och SPEC-G.2.5.

Före merge:

- **Rätta fynd 1.** Två klick på knappen "Vy-ID" kan ge sidan användarens identitet, utan att
  frågan har synts i mer än ett ögonblick. Det är den enda vägen jag fann till ett ja som
  användaren inte har gett. Några rader.

Innan någon annan än ägaren får klienten:

- **Fynd 2 och 3.** Ett långt namn kapas mitt i ett ord, så att en annan sajts namn står kvar. Och
  den som vill se adressen medan frågan står får se början av den, inte slutet.

Före frysning, och det är ägarens beslut:

- **Fynd 9.** Rutan där lösenordet skrivs står kvar över sidans yta. Det är den halva av fynd 10 i
  0069 som är kvar. Testet som blev grönt prövade aldrig rutan.
- **Fynd 10.** Bilagan säger inte att frågan göms medan en adress skrivs.

## Fynd

Ett rött test är ignorerat, så att bygget är grönt. Det körs med
`cargo test -p vy-cli --lib -- --ignored <namn>`. Jag har kört vart och ett och sett det falla av
rätt skäl.

**1 (måste före merge). En fråga som har väntat gömd går att besvara i samma ögonblick som den syns.**

- Frågan göms medan adressfältet har tangenterna. Tiden den väntar där räknas som tid den har
  stått framme. När fältet lämnas står frågan i raden igen, och "Tillåt" gäller på en gång.
- Knappen "Vy-ID" ligger under frågans svar. Ett klick på knappen öppnar rutan, tar tangenterna
  från adressfältet och ställer frågan under pekaren. Nästa klick på samma ställe är ett svar.
- En sida kan dessutom få frågan att födas gömd. Den frågar när Ctrl går ner, alltså när
  användaren trycker Ctrl+L. Frågan har då aldrig synts.
- I testet: inloggad som `ada_lovelace`, sidan frågar vid Ctrl, två klick på knappens vänstra del
  med 150 ms emellan. Sidan fick identiteten. Frågan hade synts i 150 ms.
- Med ett kort namn (`ada`), eller ingen inloggad, ligger "Neka" där i stället. Två klick sparar
  då ett nej, och sidan frågas inte mer (provat).
- Samma sak händer utan sidans hjälp: frågan står, användaren trycker Ctrl+L för att se adressen,
  klickar på "Vy-ID" för att se vem han är och klickar igen för att stänga (provat).
- SPEC-G.2.5 säger bara "inte med det tryck som fick fram den". Hotanalysens punkt 5 säger
  "förrän den har stått en stund". Det senare håller inte.
- Rättning: räkna tiden från att frågan syns, varje gång den kommer tillbaka. Bättre också: låt
  inte svaren stå över något som går att klicka på.
- Rött test: `review_0070_no_click_answers_a_question_that_has_not_been_in_sight`.

**2 (bör). Ett långt namn kapas mitt i ett ord.**

- Ett långt namn visas med "…" och sina sista tecken. Var snittet hamnar avgörs av antalet tecken
  (frågan: 47, 31, 23, 15 eller 11) eller av platsen (adressfältet), inte av punkterna i namnet.
- Sajten `xxxxxxxxxxxxxxxxxxxxstorbanken.test` frågar i ett fönster på 480 punkter som
  "…storbanken.test frågar vem du är." Adressfältet visar `vy://…storbanken.test` vid 448.
- Det läses som en sajt under storbanken.test. Det är en annan sajt.
- I adressfältet styr sidan platsen själv, med hur många märken den har (fynd 5).
- Förslag: kapa vid en punkt, så att det som står efter "…" är hela led. Får inte ens de sista
  leden plats: visa det så att det inte går att läsa som ett namn.
- Rött test: `review_0070_a_long_name_is_not_cut_to_another_sites_name`.

**3 (bör). Medan frågan står går adressen inte att se, och Ctrl+L visar början av den.**

- Frågan täcker adressfältet. Enda sättet att se adressen är Ctrl+L, som gömmer frågan.
- Ett fält med tangenterna ritar adressen från början och kan inte visa resten. Markören, som
  står sist, ritas utanför fältet: i testet 692 punkter in i ett fält som visar 570.
- För `spel.example.aaaa….annan.test` ser användaren då `vy://spel.example.aaaa`: den del vem som
  helst kan välja. Frågan, som sade "….annan.test", är borta.
- I ett fönster på 480 punkter visar fältet `vy://sp` för `vy://spel.example/` (sett i bild).
- Fältet har aldrig kunnat rulla. Det nya är att frågan skickar användaren dit.
- Förslag: låt fältet följa markören. Eller låt frågan stå kvar medan adressen skrivs.
- Rött test: `review_0070_an_address_being_edited_can_be_seen_to_its_end`.

**4 (liten). Under 480 punkters bredd kapas frågan.**

- Fönstret får vara 320 punkter brett. Författarens tester prövar 480, 800 och 1 280.
- Vid 320: "Obekräftad: …", utan sajt, och "Namn (ada), ko…". Vid 360: "Obekräftad: spel.e…".
  Vid 400 och 440 är första raden kapad ("spel.example frågar ve…").
- Vid 480, med ett kontonamn på 20 tecken: "Namn (abcdefghijklmnopqrst), konto, ID-tj…".
- SPEC-G.2.1 säger att frågan säger vilken sajt som frågar och de tre saker sajten får veta.
  Hotanalysens punkt 17 säger "vid varje bredd".
- Med 200–300 % skalning är ett fönster på 1 280 bildpunkter 427–640 punkter brett.
- Rött test: `review_0070_the_question_is_whole_in_any_window`.

**5 (liten; äldre än grenen). En sidas märken tar adressens plats.**

- Märkena står i adressfältet och tar sin plats först. Hur många de är avgör sidan: ett för varje
  capability i manifestet, ett när den låter, ett när den saknar semantiskt träd.
- Sju capabilities, ljud och inget träd: i ett fönster på 800 punkter syns ingen adress alls.
  Vid 1 024, som fönstret har när det öppnas, står `vy://…tacker.test` för
  `bank.example.attacker.test`.
- När inte ens slutet får plats ritar den nya koden adressen från början.
- Förslag: adressen får sin minsta plats först, och märkena viker sig.
- Rött test: `review_0070_the_address_keeps_its_room_whatever_a_page_asks_for`.

**6 (liten). Med sökfältet öppet flyttar sig rutan 40 punkter när en fråga över sidan kommer.**

- Rutan hänger under sökfältet när det är öppet, och sökfältet flyttar sig för en fråga om nät
  eller urklipp. En sida får en sådan fråga att komma genom att gå till en sida som ställer den
  när den laddas. Det kräver inget tryck (läst).
- 40 punkter är nästan ett fält: pekaren som stod över "Lösenord" står över "Namn".
- Noteringen och hotanalysens punkt 6 säger att rutan inte flyttar sig.
- Rött test: `review_0070_the_panel_does_not_move_when_a_question_comes`.

**7 (liten). I ett smalt fönster kan rutan stå öppen utan något tecken i raden.**

- Det som skiljer klientens ruta från en som en sida ritar är raden ovanför: frågan där, eller
  knappen som lyser.
- Under 362 punkters bredd finns ingen knapp. Rutan öppnas då från frågan. När sidan som frågade
  går sin väg, eller dess process dör, försvinner frågan och rutan står kvar.
- När rutan öppnas från frågan syns knappen inte vid någon bredd: frågan täcker den. Guiden säger
  om knappen att "en ruta som dyker upp utan det är inte Vys". Det stämmer inte för den vägen.
- Rött test: `review_0070_an_open_panel_has_its_sign_in_the_row`.

**8 (liten). Knappen kapar sin text medan den lyser.**

- "Vy-ID: ada" blir "Vy-ID: a…", och "Vy-ID: logga in" blir "Vy-ID: logga…". Bredden mäts för
  vanlig text, och texten som lyser är fet.
- Rött test: `review_0070_the_lit_button_says_what_the_button_says`.

**9 (beslut före frysning). Rutan där lösenordet skrivs står kvar över sidans yta.**

- Fynd 10 i 0069 gällde frågan och rutan. Frågan flyttade. Rutan gjorde det inte. Det är
  författarens val, med skäl (den ryms inte i raden), och hotanalysen säger att det inte är
  avgjort.
- Testet från 0069 som blev grönt prövar en bildpunkt där frågan står. Det prövade aldrig rutan.
- När rutan inte visas ritar sidan där. I testet målar den platsen röd.
- En sida kan alltså rita en gul rad överst i sin yta, där frågorna om nät och urklipp
  fortfarande står på riktigt, och en ruta på exakt den plats där den riktiga hänger. Det som
  skiljer är att raden ovanför inte är gul och att knappen inte lyser.
- SPEC-G.2.5: "Ett lösenord skrivs aldrig i en sidas yta."
- Beslut: ge rutan en plats där ingen sida ritar. Eller skriv meningen så som det är byggt.
- Rött test: `review_0070_where_the_login_form_stands_is_not_the_pages_to_paint`.

**10 (text, före frysning). Ställen där bilagan och dokumenten säger annat än koden gör.**

- SPEC-G.2.1 och G.2.5 säger inte att frågan göms medan en adress skrivs. Säg det, och vad som
  gäller när den kommer tillbaka (fynd 1). Eller göm den inte.
- SPEC-G.2.5, "går inte att besvara med det tryck som fick fram den", är allt bilagan säger om
  tid. Klientens 0,7 sekunder står ingenstans i specen.
- SPEC-G.2.1 lovar sajten och tre uppgifter i frågan. Under 480 punkter hålls det inte (fynd 4).
- Guiden: "en fråga som står någon annanstans är inte Vys". Instruktionerna: "en fråga som står
  nere i sidan är inte Vys". Frågorna om nät, urklipp och lagring står där, och de är Vys. Samma
  instruktioner beskriver en sådan fråga för Arena.
- Hotanalysen: punkt 5 (fynd 1), punkt 6 (fynd 6) och punkt 17 (fynd 4) lovar för mycket. Hoten i
  fynd 1 och 2 saknas.
- De två nya leden i SPEC-G.2.5 fick inget nytt test i grenen. Var frågan står prövas bara av
  bildpunkten från 0069, och att inloggningen öppnas *bara* från raden av ingenting. Mina gröna
  tester prövar båda nu.

**Smått.**

- Pekaren är ett textstreck över frågan, också över "Tillåt" där adressfältet ligger under
  (provat).
- "Neka" väntar inte, som förut. Men nu står frågan över klientens egna knappar: ett klick på
  väg mot "Vy-ID" i det ögonblick frågan kommer sparar ett nej (läst).
- Ett klick på märket `identity` ställer frågan med "Tillåt" rakt över märket. Ett dubbelklick
  hålls av de 0,7 sekunderna (testet från 0069). Ett långsammare andra klick är ett ja.
- Medan frågan står går bakåt, ladda om, märkena och "Vy-ID" inte att nå med musen. Flikarna och
  tangentbordet fungerar. Det är som författaren säger.
- Ctrl+L och Ctrl+F fungerar medan rutan är öppen. Det som sedan skrivs hamnar i adressfältet
  eller sökfältet, i klartext (läst; äldre än grenen).
- Kommentarerna i `chrome.rs` säger på fyra ställen att frågan står över sidan eller under
  adressfältet: modulens inledning, `Ask::Identity`, `View::ask` och `Layout::dialog`.
- Spec-commiten ändrar bara `SPEC.md`. Testerna ändras i commiten efter.

## Det ägaren bör veta innan bilaga G fryses

- **Två meningar ändrades, och två fynd rör deras text:** 9 och 10. Resten är kod och dokument som
  går att rätta efteråt.
- **Fynd 9 är samma beslut som förra gången, till hälften fattat.** Meningen "Ett lösenord skrivs
  aldrig i en sidas yta" blir kvar. Välj vad den ska betyda.
- **Klienten har nu två platser för frågor.** Identitet frågas i raden. Nät, urklipp och lagring
  frågas över sidan, där en sida kan rita en likadan rad. Den som har lärt sig att en gul rad
  överst i sidan är Vys kommer att lita på en ritad. Jag skulle flytta alla frågor till raden
  innan någon annan än ägaren får klienten. Bilagans ord "i sin egen rad" väger mer då.
- **Raden är 44 punkter hög.** Under 480 punkters bredd ryms inte det SPEC-G.2.1 kräver. Välj ett
  minsta fönster, en fråga på fler rader, eller en mening om det smala fönstret.
- **Ingen har sett frågan i ett riktigt fönster, och en skärmläsare når den inte.** Författaren
  säger båda. Prova provbygget före frysning.
- **Kvar från 0069:** intygets byte fryses innan någon server har prövat ett intyg från en sida.

## Prövat och i ordning

**Vad ändrades.** Frågan om en sida får veta vem användaren är ritas i klientens egen rad, över
adressraden, i två rader text med två svar, och göms medan en adress skrivs. Inloggningsrutan
hänger under raden, knappen "Vy-ID" lyser medan den är öppen, och adressfältet visar en lång
adress med värden före sökvägen och en lång värd med sitt slut.

**Spec-id som berörs.** Ändrade: SPEC-G.2.1 och SPEC-G.2.5. Berörda: SPEC-9.6.1 och SPEC-G.2.7.
`tools/spec_trace.py`: 216 av 216.

**Risk.** Liten i dag: ingen klient släpps med 1.4. Risken ligger i ett ja som ingen har gett
(fynd 1), i ett namn som läses fel (fynd 2 och 3) och i texten som fryses (fynd 9 och 10).

**Bevis.** Kört av mig, med mina tester:

- vy-shell, före `d70faf0`: 164 gröna, 2 ignorerade (äldre, inte om identitet).
- vy-cli utan budgettesterna och de två testerna som kör hela sviten, före `d70faf0`: 84 gröna,
  11 ignorerade (nio mina, två äldre om SPEC-13.1.4).
- Mina arton, också ovanpå `d70faf0`: 9 gröna, 9 ignorerade och röda. Inget test gick från
  ignorerat till grönt i den här granskningen. Ett gjorde det i grenen:
  `review_0069_where_the_question_stands_is_not_the_pages_to_paint`.
- `cargo fmt --all --check` och `cargo clippy -p vy-shell -p vy-cli --all-targets -- -D warnings`:
  rena, också ovanpå `d70faf0`.
- `spec_12_3_1_codebase_tokens`, i release, före `d70faf0`: grön. `vy-shell` har 9 317 tokens
  kvar, som före mina tester, som ligger i `vy-cli` (177 475 av 400 000). Klientens binär mättes
  som den låg i den delade byggkatalogen, 36 024 byte under taket; jag byggde inte om den.
- Guldbilder: inga ändrade i grenen. Jag har inte kört sviten.

**Nya beroenden.** Inga.

**Hotbild.** `docs/reviews/hotanalys-identitet-2.md` är uppdaterad (punkt 16 och 17). Vad den lovar
för mycket och vad som saknas står i fynd 10.

| Det jag skulle pröva | Vad jag fann |
| --- | --- |
| 1 Kan en sida rita där frågan står | Nej. Raden ritas alltid, är alltid 44 punkter hög, och sidans yta börjar under den. Frågan står helt ovanför sidans yta vid varje skala. Helskärm finns inte i klienten. Under muslåsning: frågan tar musen tillbaka när den ställs, och ingen låsning ges medan den står. 3D-lagret är inte prövat. |
| 2 Klick | Håller: varje punkt i raden, kanterna, mellanrummet, vid 480, 640, 800, 1 280 och 1 920. Trycket som fick fram frågan besvarar den inte, inte heller ett tryck som börjar i sidan och släpps på svaret. Flikar går att byta, stänga och öppna; frågan väntar med sin flik, går inte att besvara direkt när fliken visas igen, och går med en stängd flik utan att något sparas. Kvar: fynd 1. |
| 3 Tangentbordet | Ingen tangent besvarar frågan, synlig eller gömd: Enter, Esc, Tab, mellanslag, bokstav. Frågan kommer tillbaka när fältet lämnas (Esc, Enter i tomt fält, tryck i sidan, klick på fliken). En sida kan inte ge adressfältet tangenterna, men kan fråga just när användaren gör det (fynd 1). Frågan väntar osedd så länge fältet har tangenterna, inte längre. |
| 4 Texten | Från 480 punkter nämner första raden alltid sajten: korta och långa namn, många led, punycode, IPv4 och IPv6 med port. "Obekräftad" står i varje formulering av första raden. Raderna når aldrig svaren, vid någon bredd. Det enda en sida väljer är värdnamnet med sin port: a–z, 0–9, bindestreck och punkt, eller en IP-adress. Kvar: fynd 2 och 4. |
| 5 Adressfältet | Värden visas före sökvägen, en sökväg med en annan adress i kapas bort, porten följer värden. `@`, `#`, mellanslag och tecken utanför ASCII är ingen adress. `https://` öppnas utanför klienten (läst). Med tangenterna visar fältet adressen som den är. Kvar: fynd 2, 3 och 5. |
| 6 Rutan | Öppnas bara från frågan eller knappen. Knappen lyser med rutan och aldrig annars. Rutan hänger på samma plats med och utan fråga i raden. Kvar: fynd 6, 7, 8 och 9. |
| 7 De andra frågorna | Står där de stod, med svaren på samma plats, och sökfältet under. En fråga om identitet medan en sådan väntar blir ett nej som inte sparas, som förut. En sak är ny och avsedd: rutan hänger nu över deras svar, och ett klick där är rutans. |
| 8 Specen mot koden | Inget fryst är rört: `SPEC.md` skiljer sig från `3be245c` i två rader, och `docs/SPEC-fryst.txt`, `docs/ABI-1.0.md`–`ABI-1.4.md` och `crates/vy-abi` har ingen diff. Resten i fynd 10. |
| 9 Dokumenten | Guiden, hotanalysen och instruktionerna stämmer med klienten, utom meningarna i fynd 7 och 10. I `Prova Vy-ID.cmd` är två textrader ändrade (läst). |
| 10 Fynd 10 från 0069 | Till hälften rättat. Frågan står i raden, och det är prövat på riktigt nu. Rutan står kvar: fynd 9. |

## Det jag inte prövade

- Ett riktigt fönster, GL-vägen i fönstret, IME och skärmläsare. Allt är kört i klientens modell
  utan fönster, med flikar som trådar, på Linux.
- 3D-lagret under frågan. Jag har läst att sidans bild klipps till sin yta på båda vägarna.
- Provbygget och `Prova Vy-ID.cmd` på Windows.
- Hur en människa läser "…storbanken.test", eller en ruta som en sida har ritat.
- Ett fönster utan fokus som får fokus genom ett klick på ett svar. Det gäller alla frågor och är
  äldre än grenen.
- En lokal fil med ett namn som liknar en adress. Den har inget origin och kan inte fråga.
- Hela grinden: `cargo test --workspace`, konformanssviten, budgettesterna, modulernas grind och
  prestandan. Jag körde `vy-shell` och `vy-cli` som ovan.

## Mina tester

De nio röda står under sina fynd. De nio gröna:

| Test | Vad det visar |
| --- | --- |
| `review_0070_no_page_draws_in_the_shells_row` | en sida som målar rött långt utanför sin yta lämnar ingen bildpunkt ovanför den: fem storlekar från 320 till 1 920 punkter vid skala 1 till 3, utan fråga, med frågan, med adressfältet i bruk, sökfältet, devtools, inloggningsrutan och förstorad sida; där fönstret ritar sidan under bilden är bilden tät ovanför sidans yta |
| `review_0070_a_click_on_the_question_reaches_its_answers_and_nothing_under` | ett klick på varje punkt i raden som inte är ett svar ändrar ingenting, vid fem bredder; inte heller ett klick strax utanför ett svar, ett för tidigt klick eller ett tryck som släpps på svaret; sedan är "Tillåt" ett ja |
| `review_0070_the_tabs_are_the_users_while_a_question_stands` | ny flik, byte och stängning fungerar medan frågan står; frågan väntar med sin flik och går inte att besvara direkt när den visas igen; en flik som stängs tar sin fråga med sig, och inget sparas |
| `review_0070_no_key_answers_a_question_and_it_comes_back_when_the_address_is_left` | ingen tangent besvarar frågan, synlig eller gömd, och den syns igen på fyra sätt att lämna adressfältet |
| `review_0070_a_question_takes_the_mouse_back_and_no_lock_is_given_under_it` | en sida som håller musen låst och frågar förlorar låsningen, och får ingen ny medan frågan står |
| `review_0070_the_first_line_names_the_site_from_480_up` | första raden är en hel formulering och nämner sajten med slutet av dess namn, för sex slags värdnamn, med och utan bekräftad utgivare; andra raden hel från 640; raderna slutar före svaren vid varje bredd; det som inte kan vara en värd är ingen adress |
| `review_0070_the_address_field_shows_the_host_before_the_path` | fem adresser i ett trångt fält: värden hel och sökvägen kapad, annars värdens slut; det som visas får plats; med tangenterna visas adressen som den är |
| `review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so` | rutan öppnas från knappen och från frågan och av inget en sida gör; medan den är öppen står frågan i raden eller lyser knappen; rutan hänger på samma plats |
| `review_0070_the_other_questions_stand_where_they_stood` | en fråga om urklipp ligger över sidans övre del med svaren där de var; adressfältet går att nå; en fråga om identitet väntar på sin tur och ställs sedan i raden; rutan ligger över svaren |

**Rekommendation.** Merge efter fynd 1. Fynd 2 och 3 rättas innan någon annan än ägaren får
klienten. Fynd 9 och 10 avgörs innan bilaga G fryses. Fynd 4–8 kan rättas när som helst före
frysningen.
