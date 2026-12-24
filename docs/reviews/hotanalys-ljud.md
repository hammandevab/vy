# Hotanalys – ljud (`snd_sample`, `snd_drop`, `snd_play`, ABI 1.3)

Skriven före koden, av den som föreslår importerna (CLAUDE.md). Ägaren bad den 6 december 2026 om
ljud i Arena efter att ha spelat v0.5.0. Bilagan (SPEC bilaga F) är under arbete tills ägaren har
lyssnat på ett provbygge och beslutar att frysa den.

Ändrad den 23 december 2026 med den nya blandaren och de nya utgångarna (SPEC-11.3.6): summan vrids
ned i stället för att klippas, det som bryts tonas ut på högst 15 ms, spelningar som hör ihop kommer i
ett meddelande, och utgångarna är WASAPI på Windows och AudioToolbox på macOS. Taket, kvoterna och
svaren är desamma. Bilagan är fryst och orörd. Sedan den 24 december är det de starkaste ljuden som ger
vika. Det kostar lite för varje ljud som hörs, och de är högst 32, och ingen sida får veta det.

Ändrad efter granskning 0051 (`docs/reviews/0051-abi-1.3-ljud.md`): punkt 2, 3 och 6 under *Hur
begränsas det* sade mer än koden gjorde, och testlistan hade namn som inte fanns. Koden och bilagan
är ändrade så att punkterna håller, utom det som punkt 6 nu säger rakt ut att ingen har visat.

## Vad

Tre importer, nummer 39–41. En sida laddar upp ett ljud en gång (`snd_sample`: en kanal, 16 bitars
prover, 8 000–48 000 prover i sekunden), spelar det hur många gånger som helst (`snd_play`: styrka
till vänster och höger och en hastighet, i tusendelar) och släpper det (`snd_drop`). Sidan gör sina
ljud själv, räknade eller avkodade i modulen: klienten har ingen avkodare för något ljudformat
(princip 6) och inget nytt beroende. Det finns inga handtag för det som spelas, ingen slinga, ingen
mikrofon och ingen händelse tillbaka: en spelning är ett ljud som börjar nu och tar slut av sig
självt. Klienten blandar spelningarna och skickar dem till datorns ljudutgång.

Ingen capability krävs. Det är ett undantag från SPEC-2.1.4 av samma slag som muslåsningen
(SPEC-E.2.1): det som når användaren är begränsat på fyra sätt som står nedan, och ett spel ska inte
behöva fråga om lov för att låta.

## Vem kan missbruka

1. **En sida som låter utan att användaren gjort något.** En annons, eller en flik i bakgrunden
   som börjar låta mitt i natten.
2. **En sida som skrämmer eller skadar:** högsta styrka i hörlurar, ett tjut, eller många ljud
   ovanpå varandra tills summan klipper.
3. **En sida som inte går att få tyst** utan att stänga klienten.
4. **En sida som äter minne eller tid:** laddar upp ljud tills minnet tar slut, eller ber om
   tusentals spelningar per bild så att blandningen tar all tid i fönstrets process.
5. **En sida som läser något ur svaren:** om användaren har tystat den, om datorn har en
   ljudenhet, om fönstret har fokus, vilken ljudenhet det är (ett fingeravtryck).
6. **En flikprocess som tagits över** (sandboxen har ett hål) och vill nå ljudenheten direkt, eller
   skicka fönstrets process byte som den misstolkar.
7. **En sida som stör en annan:** låter så att användaren tror att det är en annan flik, eller
   klientens egna ljud (klienten har inga).

## Hur begränsas det

1. Ett tryck först (SPEC-F.2.5): `snd_play` ger `E_GESTURE` tills användaren har tryckt en knapp
   eller tangent i sidan sedan den laddades. Och bara den flik som visas i ett fönster med fokus
   hörs (SPEC-F.2.6): allt tystnar när fliken döljs eller byts, när fönstret tappar fokus och när
   sidan lämnas, laddas om eller stannar, och det som tystnat fortsätter aldrig.
2. Styrkan har ett tak: 1 000 tusendelar per kanal och spelning, högst 32 spelningar samtidigt, och
   klienten håller summan av det en sida spelar inom sin egen ljudstyrka (SPEC-F.2.1, SPEC-F.2.7,
   SPEC-11.3.6). Vy:s klient har hälften av enhetens fulla utslag som sin ljudstyrka: det är vad en
   spelning på full styrka ger, och summan hålls dit: den vrids ned i samma ögonblick som den skulle gå
   över, och inget enda prov går över taket. 32 spelningar på full styrka blir alltså inte
   starkare än en, och ingen sida når enhetens fulla utslag. Hur starkt det är i hörlurarna bestämmer
   datorns volym, som för alla program; det första ljudet kommer aldrig före ett tryck (punkt 1).
3. Klienten visar i sin egen yta att fliken låter, och användaren tystar den där eller med Ctrl+M
   (SPEC-F.2.8). Så länge fliken är tystad står det kvar, också när ingenting spelas, så vägen
   tillbaka till ljud syns alltid. Sidan kan inte rita över den ytan (SPEC-9.6.1), och får inte veta
   att den är tystad (punkt 5). Fokusbyte och flikbyte tystar som i punkt 1.
4. Kvoter (SPEC-F.2.2, SPEC-F.2.4): högst 256 levande ljud, högst 4 MiB per ljud och 16 MiB
   tillsammans, högst 64 spelningar per `vy_frame`. `snd_sample` debiteras frame-budgeten per byte
   (SPEC-9.3.5). Blandningen kostar som mest 32 spelningar × 480 prover per 10 ms, oavsett vad sidan
   gör. Det som bryts tonas ut som en enda rest per kanal, hur många spelningar det än var, så en sida
   som bryter tusentals ljud kostar inget mer och håller inget minne kvar.
5. Svaren säger ingenting om användaren eller datorn (SPEC-F.2.4, SPEC-F.2.7, SPEC-F.2.8): en tystad
   flik, en flik utan fokus och en dator utan ljudenhet får samma svar som en som hörs. Det enda
   svaret beror på är sidans egna argument, dess egna kvoter och om användaren har tryckt i sidan,
   vilket sidan redan vet av händelsen.
6. Ljudenheten öppnas i fönstrets process (SPEC-F.2.9). Flikprocessen skickar ljudets prover och
   spelningarna i samma kanal som bilden, och fönstrets process litar inte på dem (som SPEC-D.6.3
   för listan). Den prövar igen: längd, takt, antal, summa och id för ett ljud; id, styrkor och
   takt för en spelning; att fliken är den som hörs; och att den själv har lämnat ett tryck till
   den sida som är laddad nu. En flikprocess som tagits över kan alltså inte låta före ett tryck,
   inte från bakgrunden och inte starkare än punkt 2 säger, genom den här kanalen. Spelningar som
   hör ihop kommer i ett meddelande om högst 64, och var och en prövas som en ensam. Blandningen är
   heltal över prover, och varje steg ryms i 32 bitar vad proverna än är: inget i dem tolkas.

   **Inte visat:** att en flikprocess som tagits över inte kan öppna en ljudenhet själv, genom
   operativsystemet och förbi klienten. Sandboxen (SPEC-9.1.3) gäller filer och nät, och ingen har
   prövat om den hindrar ljud på Windows. Bilagan lovar det därför inte: SPEC-F.2.9 säger att en
   sida inte har någon import som når en ljudenhet, inte att en process inte kan nå den. Frågan hör
   till den externa sandbox-granskningen (M4, öppen).
7. Det finns inget att förväxla med: klienten har inga egna ljud, och märket i klientens yta står på
   den flik som låter.

Vad som inte begränsas, med flit: vad ljuden föreställer. En sida kan låta otrevligt på halv styrka
efter ett tryck, medan den visas; användaren tystar eller lämnar den.

## Test som bevisar begränsningen

- `spec_f_2_5_no_sound_before_a_press`, `review_0051_what_counts_as_a_press_for_sound`
  (vy-runtime): `snd_play` ger `E_GESTURE` före ett tryck och 0 efter; en upprepad tangent, ett
  släpp, ett hjul och en storleksändring räknas inte.
- `spec_f_2_2_sounds_have_quotas`, `spec_f_2_4_plays_have_limits`,
  `review_0051_the_arguments_are_tried_before_the_quotas`,
  `review_0051_the_ids_end_with_an_error_and_not_below_zero` (vy-runtime): längd, takt, antal,
  summa, id och spelningar per frame, i den ordning bilagan säger, utan kopia över taket.
  `spec_9_3_5_a_sound_is_paid_for_by_the_byte`: ett ljud betalas per byte, och ett nekat ljud inte.
- `spec_f_2_6_only_the_shown_tab_in_a_focused_window_is_heard`,
  `review_0051_sound_ends_with_its_page_however_the_page_ends` (vy-shell; i `vy-cli`, `shell_lock_tests.rs`): flikbyte, fokusförlust,
  omladdning, navigering, en stoppad sida och en död flikprocess tystar; en flik i bakgrunden
  spelar ingenting.
- `spec_f_2_6_the_oldest_gives_way`, `spec_f_2_6_the_hidden_and_the_unfocused_are_silent`,
  `spec_11_3_6_the_mix_stays_in_range`, `review_0051_the_sum_is_held_to_the_clients_own_loudness`
  (vy-audio, blandaren): den 33:e spelningen tystar den äldsta, och en, två eller 32 spelningar på
  full styrka ger aldrig mer än klientens egen ljudstyrka.
  `spec_11_3_6_what_is_too_loud_is_turned_down_and_not_cut`: tre höga toner blir en ton under taket.
  `spec_11_3_6_the_filters_keep_a_level`: inget filter kan gå över 32 bitar.
- `spec_f_2_8_a_silenced_tab_plays_unheard`,
  `spec_f_2_8_the_marker_is_steady_and_a_silenced_tab_shows`,
  `review_0051_ctrl_m_silences_under_a_lock`, `review_0051_a_held_ctrl_m_toggles_once`,
  `review_0051_a_play_ends_and_its_marker_goes_where_nothing_is_heard` (vy-shell; i `vy-cli`, `shell_lock_tests.rs`): märket visas
  medan något ljuder och så länge fliken är tystad, tystningen gäller fliken och fungerar medan
  musen är låst, en nedhållen tangent växlar en gång, och en spelning tar slut också där inget hörs.
- `spec_f_2_7_the_answers_are_the_same_with_and_without_a_device` (vy-runtime),
  `spec_f_2_7_no_device_answers_the_same` (vy-shell): utan ljudenhet samma svar; samma fall ger
  samma följd.
- `spec_f_2_9_the_window_does_not_trust_the_tab`, `spec_f_2_9_a_sound_too_long_is_not_read`,
  `review_0051_a_play_the_tab_forges_without_a_press_is_not_heard`,
  `review_0051_a_call_that_churns_sounds_loses_none_that_lives` (vy-shell, vy-runtime): för långa
  ljud, okända id och tal utanför intervallen från flikprocessen kastas, en spelning i en sida som
  ingen har tryckt i hörs inte vad flikprocessen än säger, och fönstret får varje ljud som lever.
