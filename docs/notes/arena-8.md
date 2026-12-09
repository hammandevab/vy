# Arena 8 – aldrig utslängd, eget lag och det man bär

Grenen `arena8`. Ägarens lista den 9 december 2026 (se `docs/notes/grafik-2.md` för det som kom
före). Det här är första delen: det som drabbade spelaren mest och de små sakerna. Figurernas
grafik, rörelsen, bottarna, knivarnas inspect, servern och rankingen kommer i egna grenar.
Inget i ABI:t, klienten eller servern är ändrat: allt är sidan och dess regler.

## Vad som är ändrat

- **Ingen utslängning i sist kvar.** Klienten stänger av en sida som går över sin budget två
  bilder i rad (SPEC-5.3.3). Sidan byggde en modell i varje bild tills alla banors modeller var
  klara, också medan spelaren spelade, och Byns modeller är många och tunga: en bild med spel och
  en modell kunde gå över, och nästa likaså. Nu bygger sidan:
  - medan rundan spelas bara det banan och alla banor behöver, aldrig de andra banornas modeller
    (de byggs mellan rundorna och i menyn);
  - ingenting alls i tre sekunder efter klientens varning, medan scenen ritas enklare som förut.
  Under de sekunderna står det högst upp: "Datorn hann inte med en bild – ritar enklare en stund".
  (`Three::build` har fått `others`, `Job::map`; `Page::frame`.)
- **Eget lag skadas** (friendly fire). Skott och hugg tar en tredjedel av skadan från det egna
  laget (`TEAM_HARM`), granater 85 % (`TEAM_HARM_NADE`); bländgranater bländade redan alla. Ett
  skott stannar inte längre förbi en lagkamrat utan träffar den, och går igenom som genom en
  motståndare. Den som slår ut en lagkamrat förlorar ett utslag och 300 $ (`TEAM_KILL_COST`). En bot
  som träffas av en lagkamrat vänder sig inte mot den, och en bot skjuter inte när en lagkamrat
  står närmare än 0,7 m från linjen till motståndaren (`FRIEND_ROOM`).
- **Fulla vapen vid ny runda.** Vapnen man har kvar är laddade och fulla när rundan börjar, och
  ingen omladdning pågår (`State::start_round`).
- **Upplockat vapen väljs inte.** Den som går över ett vapen i ett tomt fack tar upp det och har
  kvar det den har i handen, också i sist kvar (där kniven förut byttes mot vapnet).
  Automatisk upplockning fanns redan; byte med E tar fortfarande det nya i handen.
- **Delete går att använda.** I "Tangenter och knappar" är Delete en tangent som alla andra;
  Backsteg tömmer en ruta.
- **När nästa skott är klart.** Ett vapen som tar minst 0,4 sekunder mellan skotten
  (jaktgeväret, prickskyttegeväret, hagelgeväret, den tunga pistolen, revolvern) visar en stapel
  under siktet som fylls tills nästa skott går att avfyra (`Client::next_shot`, `SLOW_SHOT`).
- **Det man bär i HUD:en.** Nere till höger, över ammunitionen: en ruta för varje vapen man bär
  med dess bild (samma som i butiken) och tangent, och en rad med granaterna, var och en med en
  bild och sin tangent. Det man har i handen är upplyst (`icons::nade`).

## Inte ändrat

- **Byta vapen med kikarsiktet uppe.** Det går i mina prov (1, 2, Q och hjulet, också direkt efter
  ett skott), både i sidan och i reglerna. Jag har frågat ägaren hur det går till när det inte gör
  det.
- **Inställningarna sparas inte från servern.** En sida från en adress utan nyckel i DNS får bara
  `net` (SPEC-7.4.7), inte `storage`. Det kräver en egen domän eller en ändring i klienten, och
  det är ägarens beslut.

## Vad det kostar

- Bränsle: dyraste bilden i fallen 70 %, som förut. Att rita: högst 76 % (förut 75 %), av
  bilderna i HUD:en.
- Sidan: 453 077 byte (3 KB mer). Rummets regler: 508 458 byte.

## Tester

Sidan: `after_a_warning_the_page_builds_nothing_for_a_while`, `delete_can_be_set_to_do_something`,
`a_slow_weapon_shows_when_its_next_shot_is_ready`. Reglerna (`tests8.rs`):
`a_shot_harms_the_shooter_s_own_team_in_part`, `a_bot_holds_its_fire_with_a_mate_in_the_way`,
`a_new_round_begins_with_full_weapons`. Ändrade: granaten skadar nu lagkamraten
(`a_bursting_grenade_harms_those_near_it_in_plain_sight`, med en lagkamrat utslagen på köpet), och
i sist kvar stannar kniven i handen (`weapons_and_gear_are_taken_where_they_lie`). 31 av Arenas
36 guldbilder är ritade om (HUD:en); de fem utan spelarens HUD är oförändrade.

## Efter granskningen

Granskningen (`docs/reviews/0061-arena-8.md`) hade ett fynd som borde rättas och fem små. Alla är
rättade, och granskarens tester är gröna och inte längre ignorerade.

- **Fynd 1, bottar sköt lagkamrater som stod i dem.** Ett skott går nu förbi en lagkamrat vars mitt
  är närmare skyttens öga än två kroppars bredd (`MATE_ROOM`, 0,6 m). I granskarens prov slår
  bottarna ut 3 egna på 100 rundor i stället för 19. Testet för rundornas längd räknar nu korta
  rundor över tre matcher i stället för en: på Bangården gav en match 27 av 120 och andra 16–21,
  och gränsen är densamma, en femtedel.
- **Fynd 2, långa tangentnamn.** Bilden börjar efter tangentens namn, hur långt det än är, och en
  granats ruta blir bredare när namnet kräver det.
- **Fynd 3, en utslagen lagkamrat.** Mitt i bilden står "Du slog ut din lagkamrat … – 300 $".
- **Fynd 4, varningen och zonerna.** I zonspelet står varningen under zonernas ruta.
- **Fynd 5, butiken och ställningen.** Det man bär ritas inte när butiken eller ställningen är
  uppe. Guldbilden med ställningen i 800 × 600 är ritad om.
- **Fynd 6, testet.** Granskarens test `review_0061_in_play_the_page_builds_no_other_map` prövar det
  mitt test skulle; mitt står kvar för det andra det prövar.
- **Smått.** En utslagen lagkamrat drar också av ett av rundans utslag. Stapeln vid siktet visar
  också tiden det tar att ta fram vapnet. `docs/EXEMPEL.md` beskriver stapeln och varningen, och
  dess långa rader är ombrutna.
