# Arena 10: rum där folk spelar, och värden startar om

Steg 6 och 8 av ägarens lista, så långt det går utan ändrad klient: serverlistan,
serverägarens verktyg och en genomgång av menyerna. Statistiken för att balansera spelet och spelarnas egen statistik väntar (se "Inte
ändrat").

## Vad som ändrades

- **Servern svarar på hur många som spelar** i de rum man nämner: ett nytt anrop `count` under
  `/_vy/room/<namn>/` (`vy_room::Rooms::count`, högst 32 koder). Det visar bara rum man själv nämner,
  så ett eget rum bakom en kod som ingen fått syns aldrig. Rummens protokoll och regelmodulernas ABI
  är oförändrade; `docs/multiplayer/README.md` beskriver anropet.
- **Startmenyn listar rummen där folk spelar.** Sidan frågar var fjärde sekund medan startmenyn är
  uppe hur många som är i spelens öppna rum (UT1–UT9, ZON1–ZON9, SIST1–SIST9) och listar de fullaste
  under spelen, högst tre, med spel, nummer och antal. Ett klick går in i rummet. Ingen spelar: där
  står spelets beskrivning som förut.
- **"Spela nu" går till folket**: det fullaste av spelets öppna rum med plats, i stället för alltid
  det första.
- **Värden kan starta om matchen.** I ett eget rum har pausmenyn knappen "Starta om matchen" bredvid
  "Byt (ny match)". Reglerna har en ny fråga, `Input::Restart`, som bara värden får ställa, och som
  inte gör något i lobbyn; den ger händelsen `hap::RESTART`. Alla i rummet ser "Värden startade om
  matchen". Ett öppet rum har som förut ingen värd.
- **Att värden bytt spel sägs nu också.** Sidan spelade inte upp händelserna i ett svar som är början
  på en ny match, så texten "Värden har bytt spel: ny match" syntes aldrig. Nu letar sidan efter
  värdens byte eller omstart i ett sådant svar och säger det.

## Menyerna: en genomgång

Ägaren bad om en genomgång av menyerna. Jag gick igenom startmenyn, pausmenyn, tangentsidan,
butiken, ställningen, läget när man är ute och felrutorna, i 1280 × 800 och 800 × 600.

Det som fungerar: en väg in med ett tryck (Enter eller "Spela nu"), och musen låses vid samma
tryck. Pausmenyn har samma inställningar som startmenyn. Tangentsidan har två tangenter per sak och
Backsteg tömmer en ruta. Butiken går med siffror eller klick och visar vad varan gör. Felen säger vad
som är fel och vad man kan göra.

Rättat nu:

- **Ingen såg var folk spelade**, och "Spela nu" kunde ta ett tomt rum medan andra spelade i ett
  annat: rumslistan och det fullaste rummet (ovan).
- **I 800 × 600 bröts "Bangården" mitt i ordet** i listan över banor: kolumnen med banor är bredare
  och den med bottar smalare.
- **I 800 × 600 gick "Tangenter och knappar …" utanför sin knapp**: där det inte ryms står
  "Tangenter …".
- **En tangent som togs från en annan sak försvann tyst**: sätter man E på hoppa förlorar "Ta upp
  vapen" sin tangent. Nu säger tangentsidan det: "E gjorde förut "Ta upp vapen, ta över": den rutan
  är nu tom."
- **Värdens byte och omstart sades inte** (ovan).

Förslag, inte gjorda:

- **Inställningarna och tangenterna sparas inte** när sidan hämtas från servern: det kräver
  `storage`, alltså en egen domän eller en ändring i klienten.
- **Inga inställningar för siktet** (färg, storlek), synfältet eller hur mycket som ritas. Spelare
  av den här sortens spel väntar sig dem.
- **Raden med alla tangenter** under menyerna är lång och blir tre rader i 800 × 600. Den kunde
  bytas mot en kort rad och tangentsidan.
- **Butikens varor har inga siffror** förrän en grupp är vald; det står bara i raden längst ned hur
  siffrorna går.

## Tester

Servern: `a_count_tells_how_many_play_in_the_rooms_one_names` (`vy-room`), och
`a_page_with_a_room_module_beside_it_has_rooms` frågar `count` över HTTP (`vy-serve`). Reglerna:
`the_host_starts_the_match_afresh` (`tests10.rs`). Sidan: `the_start_menu_lists_where_people_play`,
`the_host_starts_the_match_afresh_from_the_pause_menu`, `a_key_taken_from_another_act_is_said`.
Granskning 0052:s test av menyernas vägar
räknar nu bara frågorna om att komma in, eftersom startmenyn också frågar hur många som spelar.
Fallet `arena-1280x800@1-rumslista` visar listan; guldbilden med pausmenyn har den nya knappen, och
menyernas bilder har den bredare kolumnen med banor.

## Efter granskningen

Granskningen (`docs/reviews/0064-arena-10.md`) hade två fynd som borde rättas och fyra små. Alla är
rättade. Granskarens tester är gröna och inte längre ignorerade.

- **Fynd 1, ett eget rum gick att hitta.** `count` räknar nu bara rum som får räknas: den första
  spelaren i ett rum säger det med biten `0x80` i rumskodens längd (`vy_room::LISTED`), och sidan
  sätter den bara för sina öppna rum. Ett eget rum svarar 0, också för den som nämner varje kod.
  `docs/multiplayer/README.md` och hotanalysen (`docs/reviews/hotanalys-rum.md`, punkt 9) beskriver
  det.
- **Fynd 2, omstarter kostade.** Bottarnas vägar räknas inte om när banan är densamma
  (`nav::Nav::build_for`). Värden får starta högst två matcher i rad och sedan en i sekunden
  (`NEW_MATCH_EVERY`): ett byte som kommer tätare väntar och tas när det får, en omstart tas inte.
- **Fynd 3, listan visade rum man inte kom in i.** Fulla rum listas inte, och egna rum räknas inte
  (fynd 1). "Spela nu" går från ett fullt rum till nästa och runt till det första, i stället för att
  säga att det är fullt när det finns plats.
- **Fynd 4, ny fråga i samma version.** Svarets version är 10, och CI väntar sig den.
- **Fynd 5, startmenyn.** En rad om vad spelet är står kvar ovanför listan. En rad som inte ryms i
  sin knapp skriver rummets kod i stället för spelets namn ("UT1 · 9 spelare").
- **Fynd 6, ägarens beslut.** En omstart i "Sist kvar" behåller vinsterna från spelen före, som när
  ett spel tar slut av sig självt. Jag valde så; säg till om du vill ha det tvärtom.
- **Smått.** "Starta om matchen" kräver två klick ("Klicka igen för att starta om"), och kommer före
  den högra kolumnen för den som läser med skärmläsare.

Tester som ändrats för att protokollet ändrats med avsikt: granskarens och mina prov av `count` går
in i rummen med biten för att få räknas. `review_0052_play_now_goes_past_rooms_that_are_not_open_rooms_of_its_game`
frågar inte längre efter UT1, eftersom ett eget rum där inte räknas. Provtabellen i sidans tester
räknar bara rum utan värd, som servern bara räknar öppna rum.

## Inte ändrat

- **Statistik för att balansera spelet.** Servern ser bara byte; vad som händer i ett rum vet bara
  regelmodulen. Att samla det kräver antingen att regelmodulerna får en ny funktion (en ändring av
  rummens ABI, med ny version och hotanalys) eller att sidorna rapporterar. Jag har frågat ägaren
  om en egen domän, som också behövs för spelarnas egen statistik och sparade inställningar.
- **Kasta ut någon ur ett rum.** Inte byggt: en värd är den som varit längst i ett eget rum, och
  utan konton finns inget som hindrar missbruk.
