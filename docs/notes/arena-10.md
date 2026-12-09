# Arena 10: rum där folk spelar, och värden startar om

Steg 6 av ägarens lista, så långt det går utan ändrad klient: serverlistan och serverägarens
verktyg. Statistiken för att balansera spelet och spelarnas egen statistik väntar (se "Inte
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

## Tester

Servern: `a_count_tells_how_many_play_in_the_rooms_one_names` (`vy-room`), och
`a_page_with_a_room_module_beside_it_has_rooms` frågar `count` över HTTP (`vy-serve`). Reglerna:
`the_host_starts_the_match_afresh` (`tests10.rs`). Sidan: `the_start_menu_lists_where_people_play`,
`the_host_starts_the_match_afresh_from_the_pause_menu`. Granskning 0052:s test av menyernas vägar
räknar nu bara frågorna om att komma in, eftersom startmenyn också frågar hur många som spelar.
Fallet `arena-1280x800@1-rumslista` visar listan; guldbilden med pausmenyn har den nya knappen.

## Inte ändrat

- **Statistik för att balansera spelet.** Servern ser bara byte; vad som händer i ett rum vet bara
  regelmodulen. Att samla det kräver antingen att regelmodulerna får en ny funktion (en ändring av
  rummens ABI, med ny version och hotanalys) eller att sidorna rapporterar. Jag har frågat ägaren
  om en egen domän, som också behövs för spelarnas egen statistik och sparade inställningar.
- **Kasta ut någon ur ett rum.** Inte byggt: en värd är den som varit längst i ett eget rum, och
  utan konton finns inget som hindrar missbruk.
