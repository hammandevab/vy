# Hotanalys – förseglad text (`msg_hold`, `msg_measure`, `dl_letter`, `sem_letter`, `msg_talk`, `dl_compose`, `dl_find`, `msg_forward`, `msg_copy`, `msg_drop`, förslag till ABI 1.8)

Skriven av den som föreslår importerna, före all kod, som CLAUDE.md kräver för en ny ABI-import.
Förslaget står i `docs/brev/bilaga-K-forslag.md`, bakgrunden i `docs/brev/README.md` (beslut 3,
leveranssteg 2) och hoten mot Brev i stort i `docs/reviews/hotanalys-brev.md`, där punkt 15 skisserar
det här. Steg 2 byggs nu: ägaren sade ja den 16 december 2026 (beslut 22). Ägarbesluten som nämns
(22–35) står sist i förslaget, och alla är tagna samma dag: 22 av ägaren, 23 och 24–35 av ägarens
ombud enligt rekommendationen. 23, nyttolastens art, är byggt i bilaga J.

Läget: steg 1 och 1b är byggda och slås ihop med main; den externa kryptogranskningen görs före en
publik lansering (beslut 4 och 19, ändrade av ägaren den 16 december 2026). Steg 2 ändrar ingenting
i kryptografin. Det flyttar texten ut ur sidan.

## Vad

Tio importer, nummer 52–61, tre händelser, 23–25, och tre opkoder, 0x12–0x14 (numren gäller om ABI
1.7 inte får fler innan den fryses). Ingen ny capability: de gäller en *förseglad* sida, en som har
`messaging` och i sitt manifest har bett om `sealed`.

- `msg_hold(ptr, len)`: sidan lämnar ett kuvert och får vem det är från och ett *handtag*, ett `i32`
  den inte kan läsa något ur, i stället för texten. Sidans egen data (art 1, beslut 23) får den som
  förut.
- `msg_measure(letter, w, look)`: höjden av brevets text vid en bredd, avrundad nedåt till 64
  logiska pixlar och minst 192, i en av klientens fyra fasta stilar (`look`); högst fyra sådana par
  per brev. Svaret kommer som `MSG_SIZE`.
- `dl_letter(letter, x, y, w, look, color, flags)` lägger opkoden `LETTER` i listan. Klienten ritar
  texten där, ur sitt eget förråd i fönstrets process, i den fasta stilen och sidans färg.
- `sem_letter(node_id, letter)`: en nod i sidans semantiska träd får brevets text, men bara i det träd
  klienten lämnar till systemet.
- `msg_talk(ptr, len)`: ett *samtal*, ett handtag för en mottagare som användaren har sagt ja till.
- `dl_compose(talk, node_id, x, y, w, h, look, color, max)` lägger klientens skrivruta i sidans yta
  (`COMPOSE`). Användarens tangenter går till klienten. Enter förseglar texten, och sidan får
  kuverten och ett handtag för det skickade (`MSG_SENT`).
- `dl_find(node_id, x, y, w, h, look, color)` lägger klientens sökruta i sidans yta (`FIND`). Sidan får
  bara `MSG_SHOW` för den träff användaren går till.
- `msg_forward(letter, talk)`, `msg_copy(letter)` och `msg_drop(handle)`: vidarebefordra efter ett ja
  i klientens rad, kopiera till urklippet efter ett tryck, släppa ett handtag.

För en förseglad origin nekar klienten klartextformerna i bilaga J, `msg_open` och `msg_seal` med
text, också för senare versioner av sidan, tills användaren själv ändrar det (SPEC-K.2.1, beslut 24).

## Vem kan missbruka

1. **Sidan själv i en elak version**, eller en annan sida på samma origin, som vill läsa breven, det
   användaren skriver eller det användaren söker efter, eller skicka text i användarens namn.
2. **Sidan genom mått och tid**: vill räkna ut texten ur höjder, ur hur lång tid ett svar tar, ur
   rasteriseringens budget, ur när bilder ritas och hur lång tid de tar, eller ur när användaren
   trycker en tangent, som syns i sidans `dt_ms` och `now_ms` om klientens omritning fördröjer sidans
   bilder (skrivtakt räcker för att gissa ord).
3. **En äldre eller elak version av sidan som ber om klartext**, eller en sida som slutar be om
   `sealed`, för att få texten den vägen (nedgradering).
4. **Sidan genom urklippet**: kopierar ett brev med klientens hjälp och läser tillbaka det.
5. **Sidan genom vidarebefordran**: skickar breven till ett konto den har, som användaren kanske har
   ett samtal med.
6. **Sidan genom sökningen**: frågar efter ord och ser vilka brev som träffas.
7. **Sidan genom det semantiska trädet**: läser texten där skärmläsaren får den.
8. **En flikprocess som tagits över** (sandlådan har ett hål): vill läsa texterna i processen, mäta fler
   bredder, få tangenterna eller rita med andra värden än sidan fick.
9. **En elak motpart**: skickar en text som får klientens del att arbeta länge, vilseledande
   Unicode, eller text som ser ut som klientens egen yta.
10. **Sidans eget typsnitt**, en resurs i paketet (SPEC-4.1.5): ett typsnitt bestämmer hur text blir
    glyfer, och glyfernas bredd bestämmer höjden sidan får av `msg_measure`.
11. **Andra program på datorn** genom systemets tillgänglighets-API.
12. **Den som spelar in eller felsöker** med devtools.
13. **Användaren själv**, som kopierar ett brev och klistrar in det i sidans eget fält.
14. **Sidan som visar falska brev**: ritar text som ser ut som ett förseglat brev.
15. **Den som kör sviten**: ett fall har texter och nycklar i klartext.

## Hur begränsas det

1. **Texten kommer aldrig in i sidan** (SPEC-K.2.13). Ett brevs text, utkastet i skrivrutan och
   frågan i sökrutan finns bara i fönstrets process, där plånbokens nycklar finns. Sidan får handtag,
   höjder och kuvert. `LETTER` bär handtaget, och fönstrets process ritar texten ur sitt eget förråd;
   modulen ritar inga pixlar och ser inga (SPEC-6.1.1). Text av art 0 görs bara i klientens skrivruta
   och genom vidarebefordran, så sidan kan inte skicka text i användarens namn; den kan skicka sin egen
   data, art 1, som mottagarens klient aldrig ritar som ett brev och alltid lämnar till sidan (beslut
   23). Det som är kvar: sidan vet vem som skriver, när, hur långt i block om 160 byte och hur högt,
   eftersom den håller samtalen och skickar kuverten.
2. **Mått och tid läcker lite, och mätbart** (SPEC-K.2.4, SPEC-K.3.4, SPEC-K.2.14).
   - *Höjd*: högst fyra par av bredd och fast stil per brev, bredden i steg om 64 logiska pixlar och
     minst 192. Stilen är en av klientens fyra (rollen `ui`, 14 till 24 pixlar, beslut 35), aldrig
     sidans typsnitt, storlek eller vikt (punkt 10). Det sidan lär sig är antalet rader vid fyra
     bredder: längden i steg om en rad, minst omkring 16 tecken i den största stilen, och något om var
     långa ord bryter raderna. Det kan sidan inte rikta mot ett visst ord. Ett brev ritas bara vid ett
     mätt par, och fönstrets process räknar paren själv.
   - *Rasterisering*: en `LETTER`, `COMPOSE` eller `FIND` kostar som en rektangel av sin ruta,
     vad texten än är, så `BUDGET` säger ingenting om glyferna. Två brev med samma höjd ger samma
     lista och samma kostnad.
   - *Ritningens tid*: glyferna rastreras i fönstrets process, och en dyr glyf skulle synas i sidans
     bildtakt. Klienten lägger ut och rastrerar en text när paret mäts, utanför sidans frame, och
     ritar sedan en `LETTER` ur det, så att den tar tiden för sin ruta i varje bild (SPEC-K.3.4).
     Typsnittet är klientens (punkt 10), så sidan kan inte välja glyfer som är dyra just för ett ord.
   - *Svarstid*: `MSG_SIZE` och svaret på `msg_hold` lämnas tidigast före nästa `vy_frame`, så att
     tiden en utläggning tar syns i hela bilder, inte i millisekunder. En text är högst 32 KiB, och
     den längsta tar under en bild att lägga ut.
   - *Skrivande*: klienten ritar om skrivrutan utan att anropa sidan (SPEC-K.3.2), så ingen
     `vy_frame` och ingen händelse följer av en tangent. Omritningen görs bara i de bilder fönstret
     ändå visar, aldrig i en egen, så sidans `vy_frame` kommer vid samma tider och med samma `dt_ms`
     och `now_ms` som om ingen skrev (`typing_does_not_change_the_pages_frame_times`). En tangent som
     gör en bild långsammare kan ändå flytta nästa bild; det är vad testet ska fånga.
   Det som är kvar: höjden vid fyra bredder; att ett mycket långt brev kan ta mer än en bild att lägga
   ut; och när användaren skickar, eftersom sidan får kuvertet.
3. **En förseglad origin förblir förseglad** (SPEC-K.2.1, beslut 24). När en sida med `sealed` har
   körts minns klienten det för origin, och `msg_open` och `msg_seal` med text svarar `E_DENIED` till
   varje sida därifrån, också en senare version som inte ber om `sealed`. Bara användaren tar bort det,
   i klientens inställningar. En äldre klient utan bilaga K vet inget om det, och användaren av en
   sådan har inget skydd mot sidan; det är steg 1:s läge.
4. **Urklippet**: en förseglad sida kan inte få `clipboard` (SPEC-8.2.7), så den kan inte läsa
   tillbaka det `msg_copy` eller användarens Ctrl+C lade där. `msg_copy` kräver ett tryck, en tangent
   eller en text inom 1 s (SPEC-K.2.11), och fönstrets process prövar det själv mot det användaren
   gav sidan, inte mot det flikprocessen säger (SPEC-K.2.13, granskning 0116, fynd 1). Inte heller
   genom en inklistring: en text som fönstret har lagt i urklippet ur ett brev ges aldrig till en
   sida från en förseglad origin, varken som `TEXT_INPUT` när användaren trycker Ctrl+V utanför
   klientens ruta eller som urklippet till en sida där som har `clipboard` (fynd 2). Den skulle annars
   föra texten bakom ett handtag in i sidan, som SPEC-K.2.13 säger aldrig sker. Fönstret minns
   kontrollsumman (SHA-256) av de senaste 64 texterna det kopierat, bara i minnet. Det som är kvar:
   texten ligger i systemets urklipp och dess historik, där andra program kan läsa den, efter
   vilket tryck som helst i sidan; att bara kopiera efter klientens egen fråga eller bara genom
   användarens markering (SPEC-K.4.3) är en ändring av SPEC-K.2.11 och väntar på ägarens beslut.
5. **Vidarebefordran frågar varje gång** i klientens rad, med namnet på den brevet är från och på
   mottagaren (SPEC-K.2.10, beslut 28). Ett nytt samtal kräver redan ett ja för ett nytt konto
   (SPEC-K.2.7). Sidan kan alltså inte skicka ett brev någonstans utan att användaren läser vart.
6. **Sökningen är användarens**: frågan skrivs i klientens sökruta, och sidan får bara `MSG_SHOW` för
   den träff användaren stegar till, med träffens höjd i brevet (SPEC-K.2.9). Sidan väljer inte vad som
   söks och kan inte fråga "finns ordet X". Det som läcker: att användaren gick till ett visst brev, och
   ungefär på vilken rad, utan att sidan vet vad som söktes.
7. **Det semantiska trädet**: klienten lägger texten i det träd den lämnar till systemet, efter att
   sidans träd har kommit över till fönstrets process (SPEC-K.5.1). Sidans eget träd har ingen text för
   de noderna, och ingen import ger sidan något ur klientens träd.
8. **En övertagen flikprocess kan be, aldrig göra** (SPEC-K.2.13, som SPEC-J.2.7). Den har aldrig
   texten. Fönstrets process räknar måtten, tar tangenterna innan de skickas vidare, frågar i sin rad
   och ritar `LETTER` bara med sin egen höjd (SPEC-K.3.1). En övertagen flikprocess kan som mest göra
   det dess sida fick göra.
9. **En elak motpart** når inte längre än förut: texten är högst 32 KiB och läggs ut med tak för tid
   och rader i klientens del. Unicode ritas med samma textformning som all text, och styrtecken för
   riktning kan inte flytta texten ut ur sin ruta, eftersom den klipps (SPEC-K.3.1). Länkar är inte
   klickbara i steg 2 (beslut 29), och klientens rad kan ingen text rita i (SPEC-9.6.1).
10. **Sidans typsnitt rör aldrig en förseglad text** (SPEC-K.2.4, beslut 35). Ett typsnitt har en väg
    ut, och det är måttet: det bestämmer hur text blir glyfer och hur breda de är. Ett typsnitt där
    alla glyfer saknar bredd utom en ligatur för "lösenord" gör höjden till ett ja eller nej om ordet
    finns, fyra frågor per brev, och det är just det sökrutan ska hindra (granskning 0111, fynd 3;
    förslaget sade förut att ett typsnitt "har ingen väg ut", och det var fel). Därför läggs förseglad
    text ut och ritas bara i klientens fasta stilar: rollen `ui` med `emoji` som reserv, vikten 400 och
    storleken 14, 16, 20 eller 24 logiska pixlar. `mono` är inte en av dem, eftersom lika breda tecken
    vid smala bredder gör höjden till ett räkneverk för tecken. Sidan väljer storleken och färgen;
    färgen ändrar inga mått. Skrivrutan och sökrutan ritas i samma fasta stilar.
11. **Andra program på datorn** som har rätt att läsa tillgänglighetsträdet kan läsa förseglad text,
    som all annan text i alla program. Signal är likadant. Klienten säger det i sina inställningar
    (beslut 32).
12. **Devtools** spelar in handtag och höjder och aldrig text, och uppspelningen ritar förseglad text som
    tomma rutor (SPEC-9.5.7, beslut 33). Ingen text hamnar i en fil.
13. **Användaren själv** kan kopiera ett brev och klistra in det i ett fält som sidan har ritat. Ett
    brev som klienten kopierade klistras inte in i en sida från en förseglad origin (punkt 4); en text
    användaren har ändrat, eller kopierat på annat sätt, ges sidan som `TEXT_INPUT` (SPEC-8.2.4). Det
    är användarens val, och skrivrutan, där inklistring är klientens (SPEC-K.4.1), ligger där
    användaren skriver brev.
14. **Falska brev**: sidan ritar var den vill i sin yta och kan rita text som ser ut som ett brev. Det
    skyddar bilaga K inte mot, och kan inte: ett märke klienten ritade i sidans yta kunde sidan härma.
    Skärmläsaren får klientens märkning, som sidan inte kan göra (SPEC-K.5.1). Beslut 34.
15. **Ett fall är sin egen värld**, som i bilaga J (SPEC-J.2.10, SPEC-K.2.15): texterna och nycklarna i
    ett fall är testdata ur fallets frö och skyddar ingenting.

Det som bilaga K inte ändrar: reläet ser det steg 1b säger, en motpart kan kopiera det den får (och en
motpart med en klient för 1.7 lämnar texten till sin sida), och ingen budbärare skyddar mot den som
sitter vid en upplåst dator.

## Test som bevisar begränsningen

Förslaget sade var de ska stå. Sedan steg 2 började byggas finns en del av dem, under de här
namnen eller som `spec_k_*`-tester; resten är kvar att skriva (`docs/brev/README.md`, Steg 2).
Varje mening i bilagan får dessutom sina `spec_k_*`-tester.

| Punkt | Test | Var | Vad det ska visa |
| --- | --- | --- | --- |
| 1 | `sealed_text_never_enters_module_memory` | `vy-cli` | efter varje frame i ett fall med tre brev och en skrivruta finns ingen byte av någon text eller av utkastet i modulens minne |
| 1, 8 | `sealed_text_stays_in_the_window_process` | `vy-shell` | inget meddelande till flikprocessen bär en byte av en text, ett utkast eller en fråga |
| 1 | `page_data_never_draws_as_a_letter_and_text_never_reaches_the_page` | `vy-id`, `vy-sealed` | art 1 ritas aldrig som ett brev, och art 0 lämnas aldrig till en förseglad sida; för steg 1 finns redan `page_data_never_draws_as_a_letter` (`modules/brev`) och `brev_wallet_the_art_of_a_letter_holds_both_ways` (`vy-id`) |
| 1 | `sealed_send_goes_only_to_the_conversations_members` | `vy-sealed` | Enter förseglar till samtalets mottagare och ingen annan |
| 2, 8 | `sealed_text_measures_at_most_four_widths_per_letter` | `vy-sealed`, `vy-shell` | det femte paret får `E_QUOTA`, också när flikprocessen frågar fönstret direkt |
| 2 | `a_letter_is_drawn_only_at_a_measured_width`, `a_letter_costs_the_page_by_its_box` | `vy-runtime`, `vy-render` | inget ritas vid ett omätt par; kostnaden är rutans och lika för två texter med samma höjd |
| 2 | `two_letters_of_the_same_height_give_the_same_display_list` | `vy-cli` | sidans lista och budget beror inte på texten |
| 1, 2 | `sealed_compose_sends_no_key_or_text_to_the_page`, `the_compose_box_redraws_without_calling_the_page` | `vy-shell`, `vy-cli` | inga tangenter utom Escape, ingen text och ingen `vy_frame` medan användaren skriver |
| 2 | `a_measured_height_comes_no_sooner_than_the_next_frame` | `vy-shell` | svarstiden syns bara i hela bilder |
| 2 | `typing_does_not_change_the_pages_frame_times` | `vy-shell`, `vy-cli` | samma fall med och utan `text_input` i skrivrutan ger sidan samma `dt_ms` och `now_ms` i varje frame, och fönstret visar lika många bilder |
| 2 | `a_letter_is_laid_out_once_when_it_is_measured` | `vy-sealed` | att rita en `LETTER` lägger inte ut och rastrerar inte texten på nytt |
| 2, 10 | `a_sealed_letter_is_measured_with_the_clients_font` | `vy-sealed`, `vy-runtime` | en sida vars typsnitt har en ligatur för ett ord får samma höjder för en text med och utan ordet; ett `look` utanför 0–3 och en bredd under 192 är `E_ARG` |
| 3 | `plain_open_is_refused_for_a_sealed_origin`, `a_sealed_origin_stays_sealed_after_an_update_without_sealed` | `vy-shell` | nedgraderingen nekas, och bara användaren tar bort pinnen |
| 4 | `a_sealed_page_cannot_have_clipboard`, `copy_needs_a_press_and_never_reaches_the_page` | `vy-manifest`, `vy-runtime` | manifestet avvisas; utan tryck `E_GESTURE` |
| 4, 8 | `a_copy_without_a_gesture_leaves_the_clipboard_as_it_was`, `a_key_the_window_system_made_up_is_no_gesture_for_a_copy` | `vy-cli` (`review_0116.rs`) | fönstret prövar trycket själv: en begäran från flikprocessen utan användarens tryck, tangent eller text inom 1 s, eller efter en tangent fönstersystemet hittade på, lämnar urklippet orört (granskning 0116, fynd 1) |
| 4, 13 | `a_copied_letter_does_not_reach_the_page_by_a_paste`, `other_text_is_pasted_into_the_page_as_ever` | `vy-cli` (`review_0116.rs`) | Ctrl+V med ett brev klienten kopierat ger inte sidan texten, också med `\r\n`; en annan text klistras in som förut (fynd 2) |
| 5 | `forward_asks_in_the_clients_row_every_time` | `vy-cli` (`brev_shell_tests.rs`) | varje vidarebefordran frågar, också till ett samtal användaren redan har |
| 6 | `search_results_are_drawn_never_returned` | `vy-sealed`, `vy-cli` | bara `MSG_SHOW` för den träff användaren går till |
| 7 | `the_exposed_tree_has_the_text_and_the_pages_tree_does_not` | `vy-shell`, `vy-cli` | SPEC-K.5.1 |
| 9 | `a_long_letter_is_laid_out_within_its_cap`, `direction_marks_stay_in_the_box` | `vy-sealed` | 32 KiB text läggs ut inom taket; riktningstecken ritar inte utanför rutan |
| 12 | `devtools_record_no_sealed_text` | `vy-shell` | en inspelning har handtag och höjder, ingen text |
| 1, 15 | `handles_are_numbered_in_order_and_die_with_the_instance` | `vy-runtime` | handtagen är deterministiska och gäller bara sin instans |
| 1, 7, 15 | `brev2-800x600@1-samtal`, `brev2-800x600@1-skriv` | `conformance/` | guldbilder med förseglad text och skrivruta, och det träd klienten lämnar |
