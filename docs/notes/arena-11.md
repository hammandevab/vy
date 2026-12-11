# Arena 11: fönstret, sekunderna efter rundan och hälsan

Gren `arena7`. Ägaren provade Sist kvar och skrev: om man duckar och hoppar genom ett fönster
dör spelet; man kan inte ta upp vapen, skjuta eller kniva efter att rundan är vunnen; det måste
synas tydligare när man blir träffad, kanske med en hälsomätare längs nederkanten. Det här är
de tre. Ljuden, husen och banan, och helskärmen kommer i egna ändringar.

## Spelet som dog vid fönstret

**Vad som hände.** Sidan stoppades av klienten. En spelare som springer mot ett fönster, duckar
och hoppar trycks mot väggen i luften. Varje frame går sidan sin spelare på nytt från rummets
senaste besked (`walk_among`), och reglerna räknar en sådan sträcka i "runs": många
millisekunder i taget där inget kan hända. Mot fönstret blev varje run en millisekund lång:
fönsterbänken räknades som ett trappsteg som öppnade vägen, men under överstycket fick en duckad
figur inte plats på den, så vägen öppnades aldrig och nästa run räknade samma sak igen. Med en
dröjande server tog en frame 9,8 M bränsle (123 % av budgeten) två frames efter hoppet, och den
andra framen i rad över budgeten stoppar sidan (SPEC-5.3.3).

**Rättat i reglerna** (`geo.rs`, `Ground::run_with`):

- En figur som står still i luften mot en vägg stiger eller faller bara. Gångregeln kan välja
  annorlunda bara där fötterna kommer till en höjd där något över vägen figuren vill gå ändrar
  vad det är för den (`Ground::turns`): under fötterna inom ett steg, långt över dem, över
  huvudet, eller där fötterna går över något. Där slutar runnen, och inte varje millisekund.
- En duckad figur i luften som vill resa sig gick också en millisekund i taget. Nu slutar runnen
  först där den kan resa sig: där den har plats, eller där fötterna kan sänkas utan att något
  under dem är ett trappsteg och utan att hamna under golvet.
- Runs är en genväg som ska ge exakt det stegen ger. Egenskapstestet
  `a_run_is_what_the_steps_say_among_any_solids` håller det, och jag körde det med 30 000 rundor
  i stället för 1 500 en gång. Rummet och sidan räknar därför likadant som förut, bara fortare;
  inget i trådformatet ändras.

Mätt genom klienten, samma ögonblick (ingen ny serversvar efter hoppet, alltså det svåraste
fallet): framen två frames efter hoppet 9,8 M → 3,5 M bränsle. Ett nytt konformansfall,
`arena-1280x800@1-fonsterhopp`, springer mot fönstret, duckar och hoppar igenom: dyraste framen
5,6 M (70 %).

**Fönstren går att hoppa igenom.** Ägaren försökte hoppa igenom, så jag gjorde det möjligt:
Byns fönster var 1,2 m höga och en duckad figur är 1,25 m. Nu är de 1,3 m (från 0,9 till 2,2 m,
samma överkant som dörrarna). En figur som hoppar och duckar landar på fönsterbänken, går över
den och släpper ner på andra sidan. Den som inte duckar kommer inte igenom. Bottarnas vägar är
desamma (de går inte genom fönster); testet som räknar om dem är grönt.

## Efter rundan

När en runda är vunnen går det nu att skjuta, slå med kniven, kasta granater, ta upp och släppa
vapen de fem sekunder rundan har kvar innan nästa börjar (`State::may_fight`, och samma fråga
på sidans bild av rummet). Vem som vann rundan är avgjort när den slutar och ändras inte. Den
som slås ut efter rundan räknas som utslagen. I frysningen före en runda skjuter fortfarande
ingen, och bottarna skjuter inte efter rundan. Sidan frågar rummet lika ofta efter rundan som i
den, så att skotten tas.

Två äldre tester höll den gamla regeln: granskning 0055:s test av upplockning ("inget tas upp
och inget släpps när rundan är avgjord") och 0052:s test av granatkast ("bara i en runda").
De säger nu den nya regeln, med en kommentar om att ägaren bad om den.

## Hälsan och träffarna

- **En mätare längs skärmens nederkant**, nästan hela bredden: grön, gul under 60, röd under 30.
  Det en träff tog syns ljust bredvid en kort stund (0,4 s) och krymper sedan, så att man ser hur
  mycket som försvann. Rustningen är en tunn blå linje ovanför.
- **Röda kanter** när man träffas: starkare ju mer träffen tog, och de bleknar på 0,65 s. Under
  25 i hälsa glöder kanterna långsamt tills man är läkt eller ute.
- **En båge runt siktet** pekar åt det håll skottet kom ifrån (förut en liten rund fläck). Ringens
  skada har inget håll och ger ingen båge.
- Siffran nere till vänster är kvar.

Kanterna kostar lite att rita: fyra smala band per sida. Med glöden uppe ritas ungefär 7 procent
mer av budgeten i 1280 × 800.

## Tester

Reglerna (`tests11.rs`): `a_jump_that_ducks_goes_through_a_window_of_byn`,
`a_figure_held_in_the_air_by_a_wall_is_reckoned_in_few_runs` (61 runs på 1,2 s förut vid ett
fönster så lågt som de gamla, 28 nu; gränsen är 40),
`a_round_won_leaves_its_seconds_to_fire_strike_take_up_and_drop`,
`nobody_fires_in_the_freeze_after_a_round`. Sidan: `the_health_bar_shows_what_a_hit_took_and_lets_it_go`,
`the_player_fires_after_the_round_is_won`. Konformans: `arena-1280x800@1-fonsterhopp` är ny;
alla Arenas bilder i spel har fått mätaren (0,6 % av bilden), och bilderna från Byn de högre
fönstren.

`tools/arena_cases.py` skrev förut över allt efter Arenas block i `conformance/cases.toml`, alltså
intygets fall. Det stannar nu där nästa sidas block börjar. Ögonblicken har ett nytt val,
`hp:<n>`.

## Inte prövat

- Hur det ser och känns i ett riktigt fönster. Bilderna är ritade av klienten utan fönster.
- En spelare som träffas av en annan spelare i en riktig match: testerna träffar med ringen och
  ritar bågen bara i koden.
- Hopp ut genom fönster på övervåningen: det går (ett fall på 3,9 m), och reglerna har ingen
  fallskada.
