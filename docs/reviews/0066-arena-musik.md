# PR #19 – Arena: musik i menyn, inför rundan och efter rundor och matcher

Granskad: `58f6f49` på grenen `arena-musik`, en commit ovanpå `8f184d3`. Jag skrev inte koden och har
inte ändrat i den. Mina tester ligger under `// ---- granskning 0066 ----` sist i
`crates/vy-sdk/src/qoa.rs`, `modules/arena/src/music.rs` och `modules/arena/src/tests.rs`, och i
`crates/vy-sdk/tests/review_0066_qoa.rs` (ett eget testprogram: det mäter minnet med en egen
allokator, som SDK:ts övriga tester inte ska köras under). **Jag kan inte höra musiken.** Jag har
mätt den; se "Musiken, mätt".

**Kort.** Grenen gör det noteringen säger. Avkodaren ger samma prover som en avkodare skriven rakt
efter formatets beskrivning, spelaren håller takten, budgeten hålls med god marginal och inget fryst
är rört. Två saker bör rättas före merge, båda på några rader:

- **`qoa::decode` kan stoppa en sida.** Den reserverar minne efter det antal prover filen själv
  uppger, innan den har läst något ljud. 32 byte som säger "hundra miljoner prover" begär 200 MB, och
  en sida som inte får sitt minne stannar. Arena drabbas inte: den avkodar en bit i taget, och sin
  egen fil. Men funktionen är SDK:ts, och guiden visar den som sättet att avkoda ett kort ljud (fynd 1).
- **Före första trycket ber menyn om en spelning i varje frame.** Klienten spelar ingenting förrän
  användaren har tryckt i sidan, och svarar nej. Sidan frågar ändå igen 60 gånger i sekunden, och
  varje nej blir en rad i sidans logg. Fönstret visar de 200 senaste raderna: efter tre sekunder är
  alla den raden. Efter knappt tre minuter är flikens logg full och tar inte emot mer (fynd 2).

Fyra mindre fynd gäller reglaget och spelaren (3–6). Fynd 3 är ägarens beslut.

**Vad ändrades.** Arena har sex musikstycken: menyns, som går runt, och fem som spelas en gång
(inför rundan, vunnen och förlorad runda, vunnen och förlorad match). De räknas fram av ett skript
och ligger i sidan som en fil om 1,1 MB. Sidan avkodar filen själv med en ny avkodare i SDK:t, lite
per frame, och lämnar ljudet till klienten i delar om högst 7,75 sekunder. Menyn har ett reglage
"Musik".

**Spec-id som berörs.** Inga ändras. Grenen rör inte `SPEC.md`, `docs/SPEC-fryst.txt`,
`docs/ABI-*.md`, `crates/vy-abi`, klienten, reglerna, `modules/hopp` eller facit. Jag har mätt mot
SPEC-F.2.2–F.2.6 (ljudens kvoter), SPEC-9.3.5 (vad ljud kostar), SPEC-5.3.3 och SPEC-12.2.4 (budgeten).
`tools/spec_trace.py`: 204 av 204.

**Risk.** Liten för spelet: går musiken sönder hörs spelets egna korta signaler som förut. Fynd 1
drabbar en framtida sida som avkodar ljud den har hämtat. Fynd 2 drabbar den som felsöker.

**Bevis.**

- SDK: 62 gröna (59 förut), och i det nya testprogrammet 1 grönt och 1 ignorerat (rött).
- Arena: 164 gröna (145 förut) och 7 ignorerade, som alla är mina och röda.
- fmt och clippy (`--all-targets -D warnings`, och för wasm32) för båda: rena.
- 41 av 41 konformansfall för Arena går igenom. Dyraste framen i något fall: 66 % (tabellen i
  800 × 600). Musikfallet: 50 %, och det är en banas modell, inte musiken.
- Den byggda modulen är byte för byte densamma med mina tester i trädet (samma SHA-256).
- De fem guldbilderna av menyerna visar reglaget under "Ljudstyrka"; jag har sett på dem.

**Nya beroenden.** Inga i bygget. Skripten (`make_music.py`, `tools/ljud/qoa.py`) behöver numpy och
scipy; de körs inte i CI, och ingenting håller packfilen mot skriptet (jag gjorde det för hand, se 9).

**Hotbild.** Oförändrad: ingen ny import, och musiken ligger i sidan.

## Det du bad mig pröva

| Påstående | Svar |
| --- | --- |
| 1. Avkodaren tål vad som helst och avkodar det Python-kodaren skriver | En frame i taget: håller. Allt på en gång (`decode`): fynd 1. Jag skrev formatets referensavkodare på nytt, som jag kan den (jag hämtade inte dess text), och höll den mot SDK:ts: samma prover för det kodaren skriver, för 400 filer med vilka bitar som helst (hälften gjorda så att summan spiller över 32 bitar) och för tre fall räknade för hand. Tabellen och omskrivningen av vikternas steg är rätt. 3 000 filer med vilka byte som helst, kapade var som helst: aldrig stopp, aldrig fler prover än byten rymmer. Python mot Rust: packfilens 15 delar, och åtta ljud till så starka ett ljud kan bli: lika. |
| 2. Spelaren | Håller, utom fynd 5 och 6. Takten: 240 delar på 20 minuter med frames om 4–120 ms, varje del i första framen efter sin tid, ingen glidning. En frame som är upp till 120 ms sen flyttar inte takten (nästa del kommer då så mycket tätare); en senare flyttar den. Att sluta: bara den del som är i sin musik tystas, och den görs om. Styrkan alla vägar, också till och från noll. En trasig eller ljugande fil: 4 000 varianter, ingen stoppar sidan. |
| 3. Kvoter | Håller. Klienten har som mest 50 ljud (av 256) och 6,0 MB (av 16 MiB): 600 slumpade turer i spelaren, och 20 rum i rad i sidan. En del som tystas tar ett nytt id, tre per rumsbesök, av två miljarder. `snd_sample` kan inte nekas i dag; om den nekas: fynd 6. Fler än 64 spelningar i en frame: musiken är framens första, och spelet ber om högst 48. Före första trycket: fynd 2. De 32 rösterna: när bottarna spelar ljuder högst 20 spelningar på en gång i en runda och 10 utanför, och musiken får aldrig ge vika. |
| 4. Budget | Håller. 124 bränsle per prov. Menyn: 34 % av budgeten när den avkodar, 21 % när den lämnar över. I ett rum vid rundans slut (fallet mvp kört i 700 frames): 35 % och 37 %. Med butiken öppen: 37 % som mest. Musiken är det billigaste sidan bygger: ett av spelets ljud kostar upp till 61 % och en banas modell 76 % i samma lägen, och de byggdes där före grenen också. Ingenting görs under en runda, eller på tre sekunder efter klientens varning. Minnet: 42 sidor av 192. |
| 5. Rätt stycke | Håller. Alla tre spel, med svar 60 ms och 1,3 s isär, i rundor som vinns, förloras, blir oavgjorda och spelas ut: varje svar ber om det stycke dokumenten lovar och inget annat, och inget två gånger. Oavgjort mellan lag: varken stycke eller signal, som förut. Sist kvar: vinnaren hör vunnen runda och fem sekunder senare vunnen match; de andra hör förlorad runda. Stycke och spelets signal: aldrig båda och aldrig ingen, med musiken på, av och inte gjord. Inget gammalt hörs efter att rummet lämnats eller fliken dolts. |
| 6. Menyn | Reglaget har sin plats i båda menyerna i 1280 × 800, 800 × 600, 400 × 600 och 1600 × 1000. Layout 1–4 läses rätt, och 600 slumpade innehåll i lagret skadar inget. En ny styrka hörs 250 ms efter att reglaget senast rörde sig. Men: fynd 3 och 4. |
| 7. Determinism | Håller. Sidan ritar samma lista med musiken av och på, 1 500 frames i ett rum. Samma körning två gånger spelar samma ljud i samma frames, och musikfallet kostar samma bränsle i varje frame. |
| 8. Dokumenten | Stämmer med koden, siffrorna också. Två saker saknas: att `decode` litar på filens eget tal (fynd 1), och att reglaget sparas först i ett rum (fynd 4). |
| 9. `make_music.py` | Allt räknas fram: skriptet läser inga ljudfiler och använder bara numpy och scipy. Alla filter ligger under halva takten. Jag körde om det i en kopia (79 s, numpy 2.5.3, scipy 1.18.1): packfilen blev byte för byte den incheckade. |

## Fynd

| Nr | Allvar | Vad | Test |
| --- | --- | --- | --- |
| 1 | bör | `qoa::decode` reserverar minne efter filens eget tal | `review_0066_qoa_decode_asks_for_no_more_than_the_bytes_can_hold` |
| 2 | bör | Före första trycket: en nekad spelning i varje frame | `review_0066_before_the_first_press_the_page_does_not_ask_to_play_in_every_frame` |
| 3 | kan, ägarens beslut | "Ljudstyrka" på noll tystar inte musiken | `review_0066_with_the_sound_turned_to_nothing_the_page_is_silent` |
| 4 | kan | Musik som stängs av i startmenyn är på igen nästa gång | `review_0066_the_music_turned_off_in_the_start_menu_stays_off` |
| 5 | kan | Reglaget under ett stycke som spelas en gång | `review_0066_music_that_is_turned_off_begins_no_new_part`, `review_0066_the_menu_s_tune_is_as_loud_as_the_slider_says` |
| 6 | kan | Två fällor i spelaren som sidan knappt når i dag | `review_0066_a_tune_asked_for_again_while_it_plays_is_still_heard`, `review_0066_a_part_the_client_had_no_room_for_is_offered_again` |

**1 (bör). `qoa::decode` reserverar minne efter filens eget tal.**

- Filens första åtta byte säger hur många prover den har. `decode` reserverar plats för så många
  innan den har läst en enda frame.
- Mitt test ger den 32 byte som säger hundra miljoner prover: den ber om 200 MB och finner sedan att
  det inte var något ljud. I en sida tar minnet slut vid manifestets tak, och då stannar sidan.
- Jag provade det på riktigt, i en lös sida utanför trädet: `vy-cli render` säger "frame 3: module
  trapped". Med ett sant tal i samma 32 byte går sidan vidare.
- En frame i taget (`Qoa::frame`) har inte felet (grönt test), och Arena tar ingen del över 190 000
  prover. Men `docs/SDK.md` visar `decode` som sättet för ett kort ljud.
- Rättning: reservera högst det byten kan rymma (20 prover per 8 byte), eller inget alls.

**2 (bör). Före första trycket ber menyn om en spelning i varje frame.**

- Från att menyns första del är gjord (knappt två sekunder in) till första trycket frågar sidan i
  varje frame. Mitt test räknar 514 nekade frågor på tio sekunder.
- Varje nej är en rad i flikens logg. Fönstret visar de 200 senaste: allt annat sidan har loggat är
  borta därifrån efter drygt tre sekunder. Flikens egen logg rymmer 10 000 rader och tar sedan inte
  emot fler, inte heller sidans egna. Det tar 2 min 47 s.
- Sidan får själv veta när användaren trycker. Rättning: fråga en gång, och sedan först efter ett tryck.
- Efter trycket börjar stycket i nästa frame, från början (grönt test).

**3 (kan, ägarens beslut). "Ljudstyrka" på noll tystar inte musiken.** Reglaget ovanför "Musik"
gäller bara spelets egna ljud. Den som drar ned ljudet till noll har en sida som fortfarande låter.
Antingen gäller "Ljudstyrka" allt, eller så heter det något annat ("Effekter").

**4 (kan). Musik som stängs av i startmenyn är på igen nästa gång.** Inställningarna sparas när
spelaren går in i ett rum eller tillbaka in i spelet från pausmenyn. Så var det förut också, men då
fanns inget i startmenyn som lät. Rättning: spara när ett reglage har vilat.

**5 (kan). Reglaget under ett stycke som spelas en gång.** Ett sådant stycke behåller sin styrka; det
är meningen. Men två saker följer som inte är det:

- Stängs musiken av under matchens stycke börjar den andra delen ändå, 4,75 s senare, lika starkt.
- Ändras styrkan under matchens stycke, och spelaren lämnar rummet före den andra delen, spelas menyns
  stycke på den gamla styrkan så länge menyn är uppe. Mitt test: reglaget står på 100, musiken på 20.

**6 (kan). Två fällor i spelaren.**

- Ett stycke som begärs igen medan det spelar sin musik tystnar, och inget spelas. Sidan når det bara
  om rummet glömmer spelaren och tar in den igen under de första 0,8 sekunderna av en paus.
- En del som klienten nekar en gång görs aldrig om. Det kan inte hända med dagens 50 ljud, men det kan
  med mer musik.

## Musiken, mätt (inte hörd)

- Ingen del klipper, ingen har likström (under 4 av 32 768), och varje del slutar i tystnad.
- Delarna lagda över varandra på sina steg: topparna når −0,1 till −1,5 dBFS. Klienten spelar musik
  på högst 62 % av ett ljuds styrka, så musiken ensam kan inte klippa i klienten.
- Skarvarna: det största språnget mellan två prover där en del börjar är mindre än trumslagen mitt i
  delarna. Inget sticker ut där.
- Styrkan (musikens medelnivå): menyn −14,7 dBFS, inför rundan −11,3, vunnen runda −11,3, förlorad
  −10,8, vunnen match −14,1, förlorad match −13,6. En vunnen match är alltså 3 dB svagare än en vunnen
  runda. Topparna är nästan lika: skriptet ställer in efter toppen.
- Vad komprimeringen kostar, mot det skriptet räknade fram: bruset ligger 25 dB under ljudet i vunnen
  runda, 26 i vunnen match, 30 i menyn och inför rundan, 38 i de förlorade.
- **Slutet inför rundan.** Slaget som markerar rundans början kommer vid 6,0 s, och delen är 7,5 s
  lång. Den sista kvarts sekunden tonas allt ut. Där är ljudet lika starkt som styckets musik
  (−11,6 dBFS); i alla andra delar ligger det 19–66 dB under delens musik. Slaget klipps alltså medan
  det klingar.

## Smått

- Stycket inför rundan börjar när sidan får veta att pausen har börjat, om minst 5,2 s är kvar. Det
  är 6,0 s, så slutslaget kan komma upp till 0,8 s in i rundan. Med 1,3 s mellan svaren spelades det i
  2 av 9 pauser (sist kvar).
- Med musiken på noll avkodas och lämnas all musik över ändå.
- När en del tystas klipps ljudet tvärt; ABI 1.3 har ingen uttoning. När reglaget tas upp hoppar
  menyns stycke till nästa del, upp till två takter fram.
- Python-avkodaren räknar utan gräns för talens storlek och ger andra prover än Rust och referensen på
  filer gjorda för att spilla över 32 bitar. På det kodaren skriver är de lika.
- Utanför grenen, sett i förbigående: reglernas pengar för en förlorad runda går över 16 bitar efter
  129 rundor i rad utan vinst, alltså bara om varje runda blir oavgjord i över fyra timmar.

## Vad jag inte kunde pröva

- Hur musiken låter. Och hur skarvarna låter i en riktig klient: en del börjar 0–16 ms efter sin tid
  (framen), och klienten lägger till 0–10 ms. Två delar kan alltså ligga 26 ms fel mot varandra, en
  sjättedel av en sextondel i menyns takt.
- Ett fönster som tappar fokus, en riktig ljudenhet, Windows och macOS.
- Resten av grindarna i roten: hela `cargo test --workspace`, de andra sidornas fall och `bench`.

## Mina tester

| Test | |
| --- | --- |
| `review_0066_the_decoder_is_the_reference_decoder` (vy-sdk) | grön |
| `review_0066_what_the_python_tool_wrote_is_decoded_as_the_tool_decodes_it` (vy-sdk) | grön |
| `review_0066_any_bytes_are_decoded_or_not_and_never_more_than_they_hold` (vy-sdk) | grön |
| `review_0066_qoa_a_frame_at_a_time_asks_for_what_it_decodes` (vy-sdk) | grön |
| `review_0066_the_beat_is_kept_for_twenty_minutes_whatever_the_frames` | grön |
| `review_0066_a_late_frame_is_not_hurried_after` | grön |
| `review_0066_ending_silences_the_part_in_its_music_and_no_other` | grön |
| `review_0066_a_long_evening_leaves_nothing_behind_with_the_client` | grön |
| `review_0066_a_frame_that_has_played_its_fill_does_not_lose_the_menu_s_tune` | grön |
| `review_0066_a_file_of_music_that_lies_is_less_music_and_never_a_stop` | grön |
| `review_0066_the_strength_goes_every_way_and_through_nothing` | grön |
| `review_0066_each_game_asks_for_the_tune_the_player_is_due_and_no_other` | grön |
| `review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice` | grön |
| `review_0066_with_the_music_off_or_not_made_a_round_ends_with_the_game_s_own_sound` | grön |
| `review_0066_the_menu_s_tune_begins_at_the_first_press` | grön |
| `review_0066_the_music_is_made_in_calm_frames_only_and_never_in_a_round` | grön |
| `review_0066_the_music_s_slider_has_a_place_of_its_own_in_both_menus` | grön |
| `review_0066_the_music_s_strength_is_kept_and_rubbish_in_the_store_is_not_taken` | grön |
| `review_0066_the_slider_is_heard_a_quarter_of_a_second_after_it_rests` | grön |
| `review_0066_nothing_of_a_room_is_heard_in_the_menu_or_after_a_hidden_tab` | grön |
| `review_0066_the_music_never_gives_way_to_the_game_s_sounds` | grön |
| `review_0066_twenty_rooms_in_a_row_leave_fifty_sounds_with_the_client` | grön |
| `review_0066_the_music_changes_nothing_that_is_drawn` | grön |
| `review_0066_qoa_decode_asks_for_no_more_than_the_bytes_can_hold` (vy-sdk) | röd, ignorerad, fynd 1 |
| `review_0066_before_the_first_press_the_page_does_not_ask_to_play_in_every_frame` | röd, ignorerad, fynd 2 |
| `review_0066_with_the_sound_turned_to_nothing_the_page_is_silent` | röd, ignorerad, fynd 3 |
| `review_0066_the_music_turned_off_in_the_start_menu_stays_off` | röd, ignorerad, fynd 4 |
| `review_0066_music_that_is_turned_off_begins_no_new_part` | röd, ignorerad, fynd 5 |
| `review_0066_the_menu_s_tune_is_as_loud_as_the_slider_says` | röd, ignorerad, fynd 5 |
| `review_0066_a_tune_asked_for_again_while_it_plays_is_still_heard` | röd, ignorerad, fynd 6 |
| `review_0066_a_part_the_client_had_no_room_for_is_offered_again` | röd, ignorerad, fynd 6 |

## Kommandon

| Kommando | Resultat |
| --- | --- |
| `cargo test -p vy-sdk` | 62 gröna; `review_0066_qoa`: 1 grönt, 1 ignorerat; 6 doc-tester gröna |
| `cargo clippy -p vy-sdk --all-targets -- -D warnings`, `cargo fmt -p vy-sdk --check` | rena |
| `cargo test -p arena` (i `modules/arena`) | 164 gröna, 7 ignorerade |
| samma med `-- --ignored`, och SDK:ts ignorerade | 8 av 8 röda, var och en av det skäl fyndet säger |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --release --target wasm32-unknown-unknown -- -D warnings` | rena |
| `tools/build_modules.sh arena` | 1 592 777 byte, samma SHA-256 som före mina tester |
| `vy-cli conformance --stats arena` | 41 av 41; dyraste framen 66 % |
| `python3 tools/spec_trace.py` | 204 av 204 |
| `make_music.py` i en kopia utanför trädet | samma packfil, byte för byte |

Bränslet per frame i de långa körningarna mätte jag med ett litet program mot `vy-cli`:s egna
funktioner. Det är inte kvar i trädet.

**Rekommendation.** Merge efter fynd 1 och 2. Båda är några rader, och testerna finns: ta bort
`#[ignore]` när de är gröna. Fynd 3 är ägarens beslut, och fynd 4 hör ihop med det: båda gäller vad
reglagen lovar. Fynd 5 och 6 kan vänta. Lyssna särskilt på slutet av stycket inför rundan, och på om
matchens stycken är för svaga mot rundans.
