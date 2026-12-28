# Hotanalys: rum (`vy-room` och `/_vy/room/` i `vy-serve`)

Skriven av byggagenten. CLAUDE.md kräver en hotanalys för en ny ABI-import; rummen är ingen
import och ändrar ingenting i klienten eller ABI:t, men de är första gången `vy-serve` kör kod och
tar emot något annat än en begäran om en fil, så de får en ändå. Bakgrunden står i
`docs/multiplayer/README.md`. Testerna som nämns finns och är gröna.

Granskning 0047 fann fem ställen där den här sidan lovade mer än koden höll (en moduls tabell, det
dyraste anropet, en kropp som stängde ett rum, serverns HTTP-bibliotek och CI), och uppföljningen
tre till (en begäran med `Connection: upgrade`, ett livstecken som inte var något, och en tråd
som aldrig släpptes). De är rättade i koden och i texten nedan; vad som ändrades står i
granskningssidan under "Efter granskningen" och "Efter uppföljningen".

## Vad

En sida som har en rumsmodul bredvid sitt paket (`<namn>.room.wasm` bredvid `<namn>.vyp`) har rum
under `/_vy/room/<namn>/`: `join`, `sync`, `leave`, `count`, `list` och `who`, alla `POST` med en liten binär kropp, och
`GET /_vy/room/<namn>` som svarar i klartext hur många rum och spelare som finns.

Rumsmodulen är WebAssembly utan en enda import, med sex exporter. `vy-room` kör den med wasmtime,
en instans per rum, och anropar den bara när en begäran kommer. Tiden (millisekunder sedan rummet
öppnades) följer med varje anrop och ett frö med det första. Det som går in i modulen är byte från
en spelare; det som kommer ut är byte till samma spelare.

Det nya som kommer in i servern: kod som den kör (modulen, som operatören själv har lagt i
katalogen), och kroppar från vem som helst på nätet. Det nya som går ut: modulens svar.

## Vem kan missbruka

1. **En rumsmodul som gör fel eller vill illa.** Operatören väljer själv vad som ligger i
   katalogen, men modulen är någon annans kod (sidans utgivare), och ett fel i den ska inte kunna
   ta servern: en evig loop, minne utan slut, ett svar som pekar utanför modulens minne, ett svar
   på flera gigabyte, en fälla.
2. **En rumsmodul som vill nå något utanför sig själv**: klockan, slumpen, filer, nätet, andra
   sidors rum, serverns nycklar.
3. **Vem som helst på nätet som vill få servern att arbeta eller minnas för mycket.** Rummen är
   öppna utan klient: `curl` räcker. Många rum, många spelare, frågor utan uppehåll, stora
   kroppar, en spelare som kommer in och aldrig frågar igen.
4. **En spelare som vill tala för en annan**: gissa eller läsa en annans biljett, eller använda
   sin egen biljett mot en annan sidas rum.
5. **En spelare som vill fuska i spelet**: skicka en plats i stället för en tangent, skjuta
   oftare än reglerna medger, röra sig genom väggar.
6. **En spelare som vill ta sönder ett rum för de andra**: en kropp som får modulen att fälla.
7. **Den som läser serverns logg eller statusrad.**
9. **Den som vill hitta ett eget rum** genom att fråga `count` om varje kod: sidans egna koder är
   fyra bokstäver av 22, och `count` tar 32 koder åt gången (granskning 0064, fynd 1).
8. **Olika svar på olika servrar.** Sidan kan inte se det, men den som vill granska ett rum, eller
   flytta ett spel till en annan server, kan.

## Hur begränsas det

1. **Bränsle, minnestak och kontroll av varje svar.** Varje anrop in i modulen får 100 miljoner
   bränsle (ungefär en instruktion per enhet); tar det slut avbryts anropet. Rummets minne får
   bli högst 16 MiB och dess tabell högst 65 536 poster (tabellen ligger i serverns minne och
   räknas inte av minnestaket); växer modulen över något av dem fälls den. Ett svar får vara
   högst 64 KiB och ska ligga inom modulens minne. En startfunktion körs på samma budget.
   Modulen själv får vara högst 4 MiB. Händer något av detta stängs **det rummet**: dess spelare
   får `410` vid nästa fråga och kan öppna ett nytt, andra rum märker ingenting, och servern
   står kvar.

   Ett rum är aldrig mer än tio sekunder efter när det anropas (och en kvarts sekund till,
   eftersom servern sopar högst fyra gånger i sekunden): en spelare som har varit tyst så länge
   räknas som borta, och ett rum där alla har tystnat släpps utan att modulen anropas. Ett
   livstecken är en fråga som modulen har tagit emot, med klockan; en fråga som modulen inte
   hade plats för räknas inte, så ingen håller sig kvar i ett rum vars klocka står still. Det
   dyraste riktiga anropet är därför tio sekunder i ett rum med tio figurer. Genom tio minuters
   matcher, ikappräknade tio sekunder i taget, kostade det som mest 24 miljoner bränsle, en
   fjärdedel av taket.
2. **Inga importer.** En modul med en import avvisas när servern startar, vilken importen än är
   (en funktion, ett minne, en global), och en modul får bara exportera de sex funktionerna och
   sitt minne. Wasmtime ger en modul utan importer ingenting att anropa: den har sitt minne och
   sina argument. Motorn är inställd som en fliks (ingen relaxed SIMD, kanoniska NaN), så att
   inget i modulen kan bero på maskinen.
3. **Tak på allt som räknas.** Högst 64 rum på servern och 16 spelare i ett rum (en modul får ta
   färre). En kropp får vara högst 537 byte: en biljett, en rumskod och 512 byte till modulen.
   En spelare får ställa 120 frågor i sekunden och har högst en sekunds frågor sparade; fler ger
   `429`. En spelare som inte har frågat på tio sekunder räknas som borta, och modulen får veta
   det om någon annan i rummet fortfarande frågar; ett rum där alla har tystnat släpps utan
   anrop, och ett rum släpps efter sex timmar. Servern har ingen tråd och ingen timer för rum:
   ett rum som ingen frågar om räknas inte, och det sopas bort vid någon annans begäran.

   **En kropp läses bara om den redan är läst.** HTTP-biblioteket (`tiny_http`) läser en kropp på
   högst 1 024 byte med uppgiven längd på anslutningens egen tråd, innan en av serverns fyra
   arbetare ser begäran. En rumsbegäran med en sådan kropp tas emot (och är den längre än 537
   byte får den `413`). Varje annan avvisas oläst: uppgiven längd över 1 024 byte (`413`), ingen
   uppgiven längd (`411`), sänd först efter klartecken (`417`) eller med `Connection: upgrade`,
   där kroppen vore hela anslutningen (`400`). Anslutningen stängs efter svaret, så att det
   olästa inte tas för en ny begäran. En arbetare väntar därför aldrig på en kropp, och ingenting
   läses ur en anslutning utan tak. Biblioteket läste förut ut resten av en kropp i en buffert
   lika stor som den uppgivna längden, så att en enda begäran som uppgav en petabyte avbröt
   processen; det är rättat i en kopia av biblioteket (`vendor/tiny_http/VY.md`).

   **Det som inte begränsas, i HTTP-lagret:** biblioteket har inga tidsgränser. En anslutning som
   tiger kostar en tråd tills andra sidan stänger den, och en klient som begär ett paket och inte
   läser svaret håller en av de fyra arbetarna så länge den vill. (En anslutning vars första rad
   sade `HTTP/2.0` kostade förut en tråd för alltid, också efter att den stängts; det är rättat
   i kopian av biblioteket.) Det gällde servern också före
   rummen. På den publika servern står Railways mellanserver framför och äger anslutningarna mot
   nätet; den som kör `vy-serve` direkt mot nätet har inte det skyddet. Ett eget HTTP-lager med
   tidsgränser hör till arbetet med kanalen i ABI 1.2.

   **Det som inte begränsas:** taken gäller servern, inte den som frågar. Den som vill kan hålla
   alla 64 rum upptagna med 64 låtsasspelare som frågar var tionde sekund, och då får ingen annan
   ett nytt rum (`503`). Servern arbetar inte hårdare för det, men tjänsten är nekad. En gräns
   per avsändare kräver att servern litar på en adress som en mellanserver sätter
   (`X-Forwarded-For` hos Railway) och är inte byggd.
4. **Biljetter.** En spelare får 16 byte från operativsystemets slump när den kommer in, och
   visar dem i kroppen till varje fråga. Biljetten står aldrig i adressen, så den hamnar inte i
   serverns logg. En biljett gäller en spelare på en sida: mot en annan sidas rum är den ingen
   biljett. Kan operativsystemet inte ge slump när servern startar går den upp utan rum och
   säger varför på statusraden; tar slumpen slut senare avbryts servern hellre än att dela ut en
   biljett som går att gissa.

   **Det som inte skyddas:** `http://` till `localhost` är okrypterat, som allt mot loopback
   (SPEC-7.1.3). På en riktig adress är det TLS (SPEC-7.1.3), som för sidan själv.
5. **Servern bestämmer allt.** Det en spelare kan skicka är vilken väg den vill gå, vart den
   siktar och om den håller i avtryckaren. Var figuren är, om ett skott träffar och hur ofta den
   får skjuta räknar reglerna, på servern. En spelare kan skicka sina tangenter med en maskin i
   stället för med händerna; det hindrar ingenting här.
6. **Kroppen är indata.** Reglerna läser en fråga byte för byte och slutar vid det första de inte
   förstår; ingen kropp får dem att fälla (`no_answer_is_longer_than_its_buffer_and_no_bytes_break_the_reader`
   i `modules/arena/rules`). En kropp som är längre än modulen tar emot (Arenas tar 256 byte,
   servern släpper fram 512) är ett nej till den som skickade den, `400`, och inget fel i
   rummet: modulen svarar att den inte har plats, och rummet står kvar för de andra. Skulle en
   modul ändå fälla är det punkt 1: rummet stängs, inget annat.
7. **Loggen och statusraden säger lite.** Loggen har metod, adress, status och längd, som för
   allt annat; en fråga som får svar skrivs inte alls (en spelare frågar många gånger i
   sekunden), utan räknas på statusraden. Statusraden har antal, och vilka adresser sidan är
   signerad att nå (det står redan i sidans manifest). Varför ett rum stängdes (en fälla med
   adresser i modulen) skrivs i serverns logg och inte till den som frågade, som får "the room
   failed". Det gäller var rummet än föll: i den begäran som fick felet, på vägen till ett annat
   rum eller när de tysta sopades. Varför en rumsmodul avvisades när servern startade visas
   däremot på statusraden: det är ett fel i operatörens egen katalog, och texten säger vilken
   regel modulen bröt.
8. **Samma anrop, samma svar.** Utan importer har modulen bara sina argument. Arenas rumsmodul,
   körd av värden, ger byte för byte samma svar som reglerna körda direkt, genom fyra minuters
   spel med bottar.
9. **`count` räknar bara rum som får räknas.** Den första spelaren i ett rum säger om rummet får
   räknas (biten `0x80` i rumskodens längd). Sidan sätter den för de rum den öppnar för vem som
   helst, och för ett eget rum bara när den som skapar det har bett om det (Arena 14: "Visa rummet
   i listan"); ett annat eget rum har den aldrig, och den som sätter den senare ändrar ingenting. För
   varje annan kod svarar `count` 0, så den som nämner varje kod får inte veta något. Ett anrop
   har högst 32 koder.

   Värden i ett eget rum kan starta en ny match med en fråga, och en ny match kostar: reglerna
   räknar ut bottarnas vägar. Bottarnas vägar räknas inte om för samma bana, och värden får starta
   högst två matcher i rad och sedan en i sekunden; ett byte som kommer tätare väntar, en omstart
   tas inte (granskning 0064, fynd 2).

   Listan av rum (`list`, Arena 14) tar bara upp de rum `count` räknar: de en sida öppnar för vem
   som helst och de egna rum vars skapare bad om det. Ett annat eget rum bakom en kod syns aldrig
   där. Den säger högst 64 rum, och om varje vad
   modulens `room_info` säger, högst 32 byte. `room_info` körs med samma bränsle och minne som
   varje annat anrop, och en modul som svarar längre, pekar utanför sitt minne eller faller får
   sitt rum stängt som annars. En lista kostar som mest 64 sådana anrop, och Arenas modul räknar
   inte rummet vidare för den. En lista kostar servern omkring nio gånger vad en `count` gör
   (granskning 0075 mätte 0,16 ms mot 0,019 ms), men båda är små, och en sida ber om listan var
   fjärde sekund medan startmenyn är uppe.

### 10. Vem en spelare är (`who`)

*Vad.* Ett rum får veta vilket konto en spelare är, om regelmodulen har exporten `room_who`. *Vem.* En spelare
som vill vara någon annan i spelet, någon som har hört ett annat spels intyg, och någon som vill låta servern
arbeta.

- Det är sajtens ID-tjänst som svarar, med samma kontroll som när någon publicerar (`check`): intyget ska vara
  gjort för den här sajtens adress, över en nonce som tjänsten gav, och noncen gäller en gång. Ett intyg från en
  annan sajt, eller ett som redan är använt, ger `403`.
- Servern pekar ut spelaren med biljetten, som bara den spelaren har. Sidan kan alltså bara säga vem den själv är.
- En plats får ett namn en gång. Ingen byter konto mitt i ett spel för att komma undan något.
- Biljetten prövas före underskrifterna, så ett anrop utan plats i ett rum kostar servern ett uppslag. En biljett
  som redan har ett namn kostar lika lite. Noncerna är begränsade per adress av ID-tjänsten.
- Rummets lås hålls inte medan underskrifterna räknas. Andras spel väntar inte.
- Sidan får inget svar om kontot, bara att det gick. Den som ska veta det är regelmodulen, som är sajtens.

*Kvar.* Regelmodulen får veta numret och namnet och kan visa dem för de andra i rummet. Det är spelets sak, och
användaren har sagt ja till att sidan får veta vem hen är (SPEC-11.3.8).

## Test som bevisar begränsningen

| Hot | Test |
| --- | --- |
| 1 evig loop, minne eller tabell utan slut, för långt svar, svar utanför minnet, fälla | `a_module_that_misbehaves_loses_its_room_and_nothing_else` (vy-room) |
| 1 startfunktion | `a_start_function_runs_on_a_budget_too` |
| 1 för stor modul, för mycket minne från början | `a_module_larger_than_allowed_or_wanting_more_memory_is_refused` |
| 1 en modul som ger samma plats två gånger, eller en omöjlig | `a_module_that_gives_a_place_twice_or_none_that_fits_loses_its_room` |
| 1 det dyraste riktiga anropet | `the_longest_a_page_can_stay_away_is_caught_up_well_within_a_call_s_budget` (vy-room, `tests/arena.rs`) |
| 1 ett övergivet rum räknas inte ikapp | `a_room_nobody_asks_about_is_let_go_without_a_call_into_its_module`, `an_arena_room_left_for_minutes_is_let_go_and_not_counted_as_failed` |
| 1 en fråga som modulen inte tog är inget livstecken | `a_question_too_long_for_the_module_is_no_sign_of_life` (`tests/arena.rs`) |
| 1 ett rum som faller hindrar inte nästa spelare, och operatören får veta varför det föll | `whoever_asks_for_any_room_is_not_stopped_by_one_that_fails` |
| 1 servern står kvar, och säger inte hur rummet föll | `a_room_that_fails_says_so_without_saying_how`, `a_room_module_that_is_refused_leaves_the_page_and_the_server_standing` (vy-serve) |
| 2 importer och andra exporter | `a_module_with_an_import_is_not_a_room_module`, `a_room_module_has_exactly_the_six_functions_and_its_memory` |
| 3 rum och spelare | `a_server_has_only_so_many_rooms_and_a_room_only_so_many_players` |
| 3 frågor | `a_player_may_ask_only_so_often` |
| 3 tystnad och ålder | `a_player_that_stops_asking_has_left_and_an_empty_room_is_closed`, `a_room_is_closed_when_it_is_too_old` |
| 3 kroppens längd | `what_is_not_a_room_request_is_refused_as_what_it_is`, `arena_is_played_over_a_socket`, `a_room_body_is_one_that_was_read_ahead` (vy-serve) |
| 3 en uppgiven längd som ingen kan läsa, och en som inte är ett tal | `a_request_that_declares_a_petabyte_does_not_stop_the_server` (vy-serve) |
| 3 en kropp som aldrig kommer, och en anslutning som lämnas över hel | `a_body_that_never_comes_holds_no_worker` (vy-serve) |
| 3 en första rad i en version servern inte talar | `a_first_line_in_a_version_the_server_does_not_speak_is_answered_and_let_go` (vy-serve) |
| 4 biljetter | `a_ticket_speaks_for_one_player_on_one_page` |
| 5 servern bestämmer | reglernas egna tester (`modules/arena/rules`): `a_wall_stops_a_shot`, `four_hits_put_a_figure_out_and_the_other_wins_the_round`, `a_full_room_gives_a_bot_s_place_to_a_player_and_then_is_full` |
| 6 kroppen | `no_answer_is_longer_than_its_buffer_and_no_bytes_break_the_reader`, `a_question_is_read_as_it_was_written` |
| 6 en kropp längre än modulen tar emot | `a_question_longer_than_the_module_takes_is_refused_and_the_room_stands` (vy-room), `nothing_a_player_sends_closes_an_arena_room` (`tests/arena.rs`) |
| 8 samma svar | `the_same_requests_give_the_same_answers`, `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes` |
| 9 egna rum syns inte | `review_0064_a_count_does_not_find_a_room_of_one_s_own`, `a_count_tells_how_many_play_in_the_rooms_one_names`, `a_list_tells_of_the_rooms_for_anyone_and_what_their_modules_say` (vy-room) |
| 9 listan: för mycket sagt, fel typ, och vad den kostar | `a_room_whose_module_says_too_much_in_a_list_is_closed` (vy-room), `the_list_tells_what_each_arena_room_plays` (`tests/arena.rs`) |
| 9 nya matcher | `review_0064_a_question_full_of_restarts_does_not_close_the_room`, `review_0064_a_second_of_a_host_s_restarts_holds_the_server_a_tenth_of_it_at_most`, `review_0064_a_question_full_of_setups_in_turn_does_not_close_the_room` (`tests/arena.rs`) |
| 10 vem en spelare är | `a_room_is_told_who_a_player_is_once` (vy-room), `a_room_learns_who_a_player_is_from_the_site` (vy-serve) |

## Vad som inte är prövat

- Rummen har inte prövats av människor på den publika servern. De finns där igen sedan den 6
  december, när en klient med SPEC-7.4.7 kan nå dem efter användarens ja (och Vy 0.4.0 efter ett
  klick på `net`, genom en brist som `hotanalys-obekraftad-nyckel.md` beskriver). Jobbet `server` i
  `ci.yml` bygger bilden, låter ett rum ta en spelare och skickar de två begäranden som servern
  ska avvisa olästa.
- På den publika servern kan nu vem som helst med en sådan klient, eller med `curl`, öppna rum.
  Taken i punkt 1–3 är det som håller dem, och de är prövade i tester, inte mot en angripare.
- Ingen har försökt överbelasta dem utifrån. Tidsgränserna som saknas (punkt 3) är inte prövade
  mot en riktig angripare, bara beskrivna.
- Wasmtime är samma motor som flikarna kör sidor i, men här i serverns process och inte i en
  instängd flikprocess. Ett fel i wasmtime som tar en modul ur sin sandlåda når serverns process.
  Servern har ingen signeringsnyckel (bara den publika följer med i bilden), så det som finns att
  nå är paketen, som är offentliga, och andra rum.
