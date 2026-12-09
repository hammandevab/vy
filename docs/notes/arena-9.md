# Arena 9: kniven, att inte gå igenom varandra, boost och bottarna

Steg 3, 4 och 5 av ägarens lista: rörelse, kniv, bottar och knivarnas granskning. Allt är Arenas eget (sidan och dess
regler); inget fryst är rört.

## Vad som ändrades

- **Kniven.** Ett hugg är ett svep, inte en tråd: ett hugg som missar lite träffar ändå den närmaste
  figuren framför inom knivens räckvidd, om inget står emellan och den ligger inom drygt 30° från
  siktet (`KNIFE_CONE`). Det träffar den del av figuren som ligger närmast siktet, så ett snett hugg
  blir inte ett huvudhugg. Ett hugg bakifrån (offret vänt bort, inom 60° åt vardera hållet) gör
  dubbel skada (`State::stood_behind`).
- **Ingen går igenom någon annan.** Varje figurs kurs har de andra figurerna nära den som hinder
  (`Course::blocks`, högst tre, de närmaste inom två meter). Varje hinder är en låda som rymmer
  figuren under de kommande 100 ms, som den går (`sweep`). Kursen tas om var 100:e ms medan någon av
  dem rör sig (`BLOCK_EVERY`), och direkt när ett hinder byter kurs, högst var 50:e ms
  (`BLOCK_SOON`). En figur som går ensam tas om när någon annan tidigast kan hinna fram till den
  (`State::time_to_meet`). Två som redan står i varandra är inte hinder för varandra, så att de kan
  gå isär.
- **Boost.** En figur kan stå på en annans huvud. Den undre har inte den övre som hinder, så den kan
  resa sig; den övre lyfts då med upp, högst 0,6 m (`LIFT`), men bara om den står och inte är mitt i
  ett hopp. När den undre går iväg faller den övre ner.
- **Hukhopp.** En figur som hukar i luften drar upp fötterna 0,275 m (`geo::TUCK`, halva skillnaden
  mellan stående och hukande) och sänker dem igen om den reser sig i luften och det finns plats
  under. Ett hukhopp når alltså lite högre än ett vanligt hopp.
- **Sidan förutser sin egen figur med de andra som hinder**, efter samma regel som rummet
  (`blocks_among`, `Client::blocks_at`), så att figuren inte springer in i någon innan rummet svarat.
  De andras kurser går över nätet med sina hinder (`wire::VERSION` 9).
- **Bottarna i trappor.** I sist kvar-läget vände bottar om halvvägs upp i Byns trappor: platsen de
  var på väg till låg på en annan höjd än fötterna och räknades bort, så platsen vid trappans fot
  vann, och nere vid den pekade vägen upp igen. Nu håller en bot fast vid platsen den är på väg till
  så länge den är bland de bästa.
- **Bottarna mer mänskliga.**
  - De provar ibland ett skott innan de tagit sikte, som en spelare som snärtar mot någon som
    precis dök upp (`SNAP`), med siktet så långt fel som det fortfarande är.
  - När de just tappat en motståndare ur sikte skjuter de ibland några skott dit den var, om ett
    skott härifrån kommer så långt (genom tunna väggar också) (`bot::spray`).
  - De köper alla tre granaterna (förut bara spränggranaten och sällan) och kastar dem: bländgranat
    mot en motståndare de just tappat, spränggranat där den gömmer sig, och rök mellan sig och
    motståndaren när de är illa skadade (`bot::nade_for`).

- **Granska kniven, olika för varje kniv.** Varje kniv har sina egna sätt att granskas
  (`three::trick`): kastas upp och fångas, snurras, vänds för att visa sidorna, knycks över med
  handleden. Den böjda kniven snurras runt fingret i ringen, med handen vriden så att bladet går runt
  framför ögat. Fjärilskniven slås igen och upp: bladet vrids mellan skaften, som är en egen modell
  (`arms::butterfly`, vridpunkten `arms::PIVOT`), och handleden rullar med. Varje granskning är
  knivens nästa trick, och trycker spelaren F igen medan kniven granskas följer nästa trick direkt
  utan att kniven sänks (`INSPECT_CHAIN`). Fallet `arena-1280x800@1-fjarilsflipp` visar bladet mitt i
  sitt varv. Vapnen visar som förut sina sidor.

## Vad det blev

- Sist kvar mellan bottar på medel: ett spel tar i median 144 sekunder (52–219 i tjugo spel; förut
  180), och ringen slår ut var fyrtionde (förut var sextonde: bottar som fastnade i trapporna dog i
  ringen). `rules/examples/last.rs`.
- Zonspelet, 120 rundor per bana: anfallarna vinner 51 % på Lagret och 54 % på Borgen, och en runda
  tar i median 29 och 26 sekunder (förut 48 % och 55 %, 32 och 23 sekunder).
  `rules/examples/rounds.rs`.
- Fallen: den dyraste bilden kostar 74 % av budgeten (mvp, som förut). Det nya fallet
  `arena-1280x800@1-trangsel` med tre lagkamrater tätt runt spelaren kostar 60 %: sidan räknar om
  vilka som står i vägen bara när figuren går eller har någon nära, och sparar de senaste svaren.
- Fallen för sist kvar och zonspelet visar andra ögonblick, eftersom bottarna spelar annorlunda.
  `arena-1280x800@1-ringen` visar frö 1 i stället för 3: med frö 3 är spelet slut före 86 sekunder.
  Fallens svar från rummet är gjorda om (`tools/arena_cases.py`), eftersom svaret har nya fält.

## Tester

Reglerna, `tests8.rs`: `a_knife_lands_a_little_off_and_twice_stood_behind`. `tests9.rs`:
`nobody_walks_through_another`, `one_stands_on_another_s_head`,
`the_others_in_a_course_s_way_go_over_the_wire`, `a_jump_that_ducks_reaches_higher`,
`bots_throw_every_kind_of_grenade`, `bots_take_chance_shots`. Sidan:
`the_page_walks_the_player_into_nobody`, `each_knife_has_its_own_tricks`.

Ändrade tester från tidigare granskningar, för att reglerna ändrats med avsikt:

- `review_a_room_moves_every_figure_one_step_a_millisecond` tar varje steg med figurens kurs, som
  har de andra som hinder, och godtar ett lyft på en annan som reser sig under fötterna.
- `review_runs_are_steps_on_the_maps_as_played` och
  `review_a_jump_is_none_in_the_freeze_when_out_or_in_the_air` godtar hukhoppets 0,275 m, och det
  senare räknar ett hopp efter när det började: ett drag som når bakåt och hukar i luften landar
  figuren senare, så att den kunde ses lyfta från marken två gånger i samma hopp.
- Storleksprovet för svaret fyller varje kurs med tre hinder.

## Inte ändrat

- Det som återstår av ägarens lista: serverlistor och serverägarens verktyg, ranking och
  statistik, sparade inställningar och en genomgång av menyerna.
