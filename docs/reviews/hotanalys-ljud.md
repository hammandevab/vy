# Hotanalys – ljud (`snd_sample`, `snd_drop`, `snd_play`, ABI 1.3)

Skriven före koden, av den som föreslår importerna (CLAUDE.md). Ägaren bad den 6 december 2026 om
ljud i Arena efter att ha spelat v0.5.0. Bilagan (SPEC bilaga F) är under arbete tills ägaren har
lyssnat på ett provbygge och beslutar att frysa den.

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
   klienten håller summan inom det enheten tål och under sin egen ljudstyrka (SPEC-F.2.7,
   SPEC-11.3.6). Vy:s klient spelar på halv styrka av enhetens fulla utslag och klämmer summan, så
   32 spelningar på full styrka låter som ett starkt ljud och inte som 32.
3. Klienten visar i sin egen yta att fliken låter, och användaren tystar den där (SPEC-F.2.8). Sidan
   kan inte rita över den ytan (SPEC-9.6.1). Escape, fokusbyte och flikbyte tystar som i punkt 1.
4. Kvoter (SPEC-F.2.2, SPEC-F.2.4): högst 256 levande ljud, högst 4 MiB per ljud och 16 MiB
   tillsammans, högst 64 spelningar per `vy_frame`. `snd_sample` debiteras frame-budgeten per byte
   (SPEC-9.3.5). Blandningen kostar som mest 32 spelningar × 480 prover per 10 ms, oavsett vad sidan
   gör.
5. Svaren säger ingenting om användaren eller datorn (SPEC-F.2.4, SPEC-F.2.7, SPEC-F.2.8): en tystad
   flik, en flik utan fokus och en dator utan ljudenhet får samma svar som en som hörs. Det enda
   svaret beror på är sidans egna argument, dess egna kvoter och om användaren har tryckt i sidan,
   vilket sidan redan vet av händelsen.
6. Ljudenheten öppnas i fönstrets process (SPEC-F.2.9). Flikprocessen skickar ljudets prover och
   spelningarna i samma kanal som bilden, med längder som fönstrets process prövar mot samma tak som
   körmiljön; den litar inte på dem (som SPEC-D.6.3 för listan). Blandningen är heltal över prover:
   inget i dem tolkas.
7. Det finns inget att förväxla med: klienten har inga egna ljud, och märket i klientens yta står på
   den flik som låter.

Vad som inte begränsas, med flit: vad ljuden föreställer. En sida kan låta otrevligt på halv styrka
efter ett tryck, medan den visas; användaren tystar eller lämnar den.

## Test som bevisar begränsningen

- `spec_f_2_5_no_sound_before_a_press` (vy-runtime): `snd_play` ger `E_GESTURE` före ett tryck och 0
  efter; en upprepad tangent och ett släpp räknas inte.
- `spec_f_2_2_sounds_have_quotas`, `spec_f_2_4_plays_have_limits` (vy-runtime): längd, takt, antal,
  summa och spelningar per frame, i den ordning bilagan säger, utan kopia över taket.
- `spec_f_2_6_the_hidden_and_the_unfocused_are_silent` (vy-shell): flikbyte, fokusförlust,
  omladdning och navigering tystar; en dold flik spelar ingenting och får 0.
- `spec_f_2_6_the_oldest_gives_way`, `spec_11_3_6_the_mix_stays_in_range` (vy-shell, blandaren):
  den 33:e spelningen tystar den äldsta; 32 spelningar på full styrka ger prover inom 16 bitar och
  högst klientens styrka.
- `spec_f_2_8_the_user_silences_a_tab` (vy-shell): märket visas medan något ljuder, tystningen
  gäller fliken, och sidan får samma svar.
- `spec_f_2_7_headless_answers_the_same` (vy-cli/vy-runtime): utan ljudenhet samma svar; samma fall
  ger samma följd.
- `spec_f_2_9_the_window_does_not_trust_the_tab` (vy-shell, ipc): för långa ljud, för många
  spelningar och okända id från flikprocessen kastas.
