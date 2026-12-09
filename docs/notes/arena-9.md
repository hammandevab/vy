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
  (`State::time_to_meet`). Av en som figuren redan står i räknas bara det som ligger bortom den åt
  det håll den går, så att de kan gå isär men inte längre in.
- **Boost.** En figur kan stå på en annans huvud, utom i gårdarna där lagen börjar. Den undre har
  inte den övre som hinder, så den kan resa sig; den övre lyfts då med upp, högst 0,6 m (`LIFT`),
  men bara om den undre står på marken och den övre inte är mitt i ett hopp. När den undre går iväg
  faller den övre ner.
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

## Efter granskningen

Granskningen (`docs/reviews/0063-arena-9.md`) hade fem fynd som borde rättas och fyra små. Alla är
rättade. Granskarens tester är gröna och inte längre ignorerade.

- **Fynd 1, rummets arbete.** Rummet hämtar ikapp tio sekunder med nio bottar för 27 miljoner
  bränsle på Byn och 33 i ett öppet rum, mot taket 33,3. Före rättningen var det 42. Det dyraste var
  en bot som gled längs en vägg vid en trappa, en eller två millisekunder per sträcka, i flera
  sekunder. Rättningarna:
  - En bot som glider långsamt längs något går snett i stället, en åttondels varv åt det håll den
    glider (`bot::slide_past`). En bot som står still byter inte väg. En väg som skiljer sig lite
    från den förra behålls (`bot::turned`).
  - Lådan för en annans väg (`sweep`) tar figurens kända sträcka i stället för att gå den, och går
    högst tre sträckor; efter dem fortsätter den sista som den gick. Bara de som faktiskt blir
    hinder räknas ut.
  - En figur som står på marken tar inte om sin kurs när de omkring den går. En figur som går förbi
    någon som står still tar inte om kursen var 100:e ms. När någon annan byter kurs tas bara deras
    kurser om som har den som hinder; när andra kan komma nära är redan planerat (`plan_renew`).
  - En bots kontroll av skott på chans går bara så långt som foten.
- **Fynd 2, gick igenom varandra.** Av en låda som figuren redan står i räknas bara de delar som
  ligger bortom den åt det håll den vill gå, en längs x och en längs y (`beyond`). Den kan gå isär
  men inte längre in. Den gamla lösningen skar bort en sida, och genom hålet kunde man gå. En kurs
  som börjar i det förflutna (ett drag från en sida med fördröjning) har med var de andra har varit
  sedan dess och vart de går nu. Ett drag som når bakåt förbi den stund då någon annan kom dit
  figuren stod, börjar från den andras senaste kurs (`State::around`). Granskarens prov med 100 ms
  fördröjning håller sig nu under 5 cm.
- **Fynd 3, sidans budget.** Sidan frågar efter de andra bara de sista 300 ms före den stund den
  ritar (`walk_among`). Längre bak gäller det sidan senast fick veta.
- **Fynd 4, bottar sköt egna.** Skott på chans där en fiende senast syntes hålls också när en
  lagkamrat står i linjen (`bot::no_mate_near`).
- **Fynd 5, boost.** Den som står på ett huvud lyfts bara när den undre reser sig, inte när den
  hoppar. Ägarens beslut: ingen boost i gårdarna där lagen börjar. Där är en figur i vägen hela
  vägen upp, så ingen kan stå på den. Granskarens test för gårdarna prövar nu det: på varje bana med
  gårdar hamnar den som hoppar upp på ett huvud i gården på marken igen.
- **Fynd 6, svävade.** En figur som ska huka eller resa sig räknas som att den rör sig (`goes`).
  Den som står ovanpå tar om sin kurs efter hukningen och kommer ner på det hukande huvudet.
- **Fynd 7, kniven.** Ett förlåtande hugg tar en motståndare före en lagkamrat i hugget.
- **Fynd 8, kedjad granskning.** Kniven går tillbaka till mitten innan nästa trick börjar, och
  ringen börjar där kniven är.
- **Fynd 9, annan version.** Ett svar från ett rum med en annan version av svaret säger "Servern
  kör en annan version av Arena. Ladda om sidan." i stället för att servern inte svarar.

Tester som ändrats för att reglerna ändrats med avsikt: platsen i `tests9` och i granskarens test
väljs utanför gårdarna när banan har en sådan plats, och de som prövar huvuden spelas på Kvarteret.
I `review_a_room_moves_every_figure_one_step_a_millisecond` börjar ett drag där rummet låter det
börja (`State::around`). I granskarens prov för minnet räknas ett drag som börjar lite senare som
taget.

## Inte ändrat

- Det som återstår av ägarens lista: serverlistor och serverägarens verktyg, ranking och
  statistik, sparade inställningar och en genomgång av menyerna.
