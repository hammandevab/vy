# Arena: musik

Gren `arena-musik`. Ägaren bad om riktigt ljud i spelet, "inte bara någon form av webaudio
eltrummor": musik i menyn och efter och mellan rundor och matcher.

## Vad som är byggt

- **Sex stycken** (`modules/arena/res/make_music.py`): menyn (16 takter i d-moll, 96 slag i
  minuten, som går runt), sekunderna inför en runda (6 s som leder fram till rundans början), vunnen
  runda och förlorad runda (4,5 s), vunnen match och förlorad match (9,5 s). Stråkar, filtpiano,
  harpa, horn, trumskinn, cymbal och en sal (faltning med ett framräknat eko). En kanal, 24 000 Hz.
- **`vy_sdk::qoa`**: avkodare för QOA, en kanal, en frame (5 120 prover) i taget. `tools/ljud/qoa.py`
  kodar och avkodar; de två avkodarna är skrivna var för sig och hålls mot varandra: packfilen bär
  en summa av varje dels prover som Python avkodade dem, och sidans test kräver samma summa av
  Rust-avkodaren.
- **`modules/arena/src/music.rs`**: spelaren. Ett stycke är delar; varje del är ett eget ljud med
  sitt steg (så mycket musik) och sin svans (det som klingar ut). Nästa del börjar ett steg efter
  den förra, på den takt stycket håller och inte en frame senare för varje del.
- **Reglaget Musik** i menyn (0–100, 60 från början), sparat med de andra inställningarna (fjärde
  layouten; den tredje läses som förut).
- **Konformansfallet `arena-1280x800@1-musik`**: 300 frames i menyn, där all musik avkodas och
  lämnas över. Dyraste framen 4,0 M bränsle (50 %), och det är en modell, inte musiken.

## Varför så

- **ABI 1.3 räcker, så ingen ny klient behövs.** `snd_play` har ingen slinga och inget handtag, och
  `snd_sample` kostar 4 bränsle per byte. Ett helt stycke som ett ljud går därför inte: 60 s vid
  24 000 Hz är 2,9 MB och 11,5 M bränsle, mer än en frame får kosta. Delar om högst 7,75 s kostar
  som mest 1,5 M att lämna över.
- **Svansar i stället för skarvar.** Klienten börjar en spelning i nästa block om 10 ms, och sidan
  ber om den i en frame, så två delar kan inte mötas på provet. Med svansar behöver de inte det: en
  del som börjar en frame sent är en ton som slås an en hundradel sent. Varje ton hör till den del
  den börjar i, och hela tonen ligger där.
- **QOA.** Klienten har ingen avkodare (bilaga F), och avkodaren ska rymmas i sidan: QOA är en
  sida kod, 3,2 bitar per prov. Mätt: 125 bränsle per prov, 0,64 M per frame QOA. Fyra per frame i
  menyn (2,75 M med det menyn kostar) och två i ett rum.
- **24 000 Hz och inte 32 000.** Med 32 000 blev en del av menyns stycke 480 KB och 1,9 M att lämna
  över, och matchens stycken 3,2 M; packfilen 1,39 MB. Med 24 000 är den 1,09 MB och ingen del över
  1,5 M. Det som går förlorat ligger över 12 kHz, där den här musiken har lite.
- **Att sluta.** Det går inte att tysta en spelning utom genom att ta bort ljudet (`snd_drop`). När
  spelaren går in i ett rum tas därför de delar bort som ännu spelar sin musik, och görs om när
  det finns tid; de som bara klingar ut får klinga.
- **Styrkan** gäller från nästa del. Ett stycke som går runt börjar därför sin nästa del direkt
  när reglaget har stått still en kvarts sekund, så att den som drar hör vad den ställt in.
- **Rundans egna signaler** (`cue::WON`, `cue::LOST`) spelas inte när stycket spelas, annars hörs
  två melodier på en gång. Med musiken av, eller innan stycket är gjort, är det de som hörs.

## Inte prövat

- **Hur det låter.** Jag har mätt nivåer, toppar och hur ljudet fördelar sig över tonhöjderna, och
  sett på spektrogram, men inte hört något. Ägaren har fått styckena som en ljudfil.
- **Skarvarna i en riktig klient.** Testerna visar att delarna begärs på takten med 16 ms mellan
  framerna. Hur det låter när en frame dröjer har ingen hört.
- **Fönstret tappar fokus.** Klienten tystar då allt sidan spelar, och sidan får inte veta det
  (SPEC-F.2.6). Menyns stycke hörs igen först när nästa del börjar, högst fem sekunder senare. Göms
  fliken får sidan veta det och börjar om stycket när den visas.
- **Ljudets 32 röster.** I en eldstrid med fler än 32 spelningar tystas den äldsta, och det kan
  vara musiken. Musik spelas inte under en runda, men en runda som just är slut kan ha skott kvar.

## Vad som kan komma sedan

- **Riktig inspelad eller genererad musik** byts in genom att ge `make_music.py` andra källor:
  resten är detsamma. Det kostar ägarens krediter hos Higgsfield och väntar på hans ja.
- **En kanal.** Stereo kräver två ljud per del som börjar i samma block, vilket ABI 1.3 inte
  lovar.
- **ABI 1.4** kan ge ljud ur paketets resurser som klienten avkodar, slingor och ett handtag att
  tysta med. Då behövs varken delarna eller avkodaren i sidan. Det är en ny import och kräver
  hotanalys och ägarens beslut.

## Efter granskningen

Granskningen (`docs/reviews/0066-arena-musik.md`) hade två fynd som borde rättas före merge och fyra
som kunde vänta. Alla sex är rättade, och granskarens åtta röda tester är gröna och inte längre
ignorerade.

- **Fynd 1, `qoa::decode` trodde på filens längd.** Den reserverade minne efter talet i filens
  huvud innan den läst en frame: 32 byte som sa hundra miljoner prover bad om 200 MB. Nu reserverar
  den aldrig mer än byten kan rymma (20 prover per 8 byte).
- **Fynd 2, en begäran per frame före första trycket.** Klienten spelar ingenting före ett tryck
  och loggar varje nekad begäran. Spelaren frågar nu en gång, och sedan först när sidan har fått
  ett tryck (`Music::pressed`).
- **Fynd 3, ljudstyrkan gällde inte musiken.** Ägarens beslut enligt granskaren; jag har valt det
  dokumentationen redan sa: ljudstyrkan gäller allt sidan spelar. Musikens styrka är de två
  reglagen gånger varandra. Med reglagen där de står från början spelas musiken därför något
  svagare än förut (0,48 av sitt mesta i stället för 0,6).
- **Fynd 4, reglaget sparades bara på väg in i ett rum.** Det som ställs in i en meny sparas nu
  när knappen eller tangenten släpps.
- **Fynd 5.** Stängs musiken av medan ett stycke i två delar spelas tystnar det, och den andra
  delen börjar inte. Menyns stycke börjar alltid på den styrka reglagen visar.
- **Fynd 6.** Ett stycke som begärs igen medan det spelar sin musik får fortsätta. En del som
  klienten inte hade plats för sparas avkodad och erbjuds igen efter 120 anrop, omkring två
  sekunder.

Granskarens tester är ändrade på två ställen, båda följder av fynd 3: talet för musikens styrka med
reglagen där de står från början (372 blev 297), och jämförelsen i testet av reglaget, som nu räknar
med ljudstyrkan.

Utanför grenen såg granskaren att reglernas pengar vid förlust går över sitt tal efter 129
förluster i rad utan vinst. Det kräver att varje runda blir oavgjord i över fyra timmar. Det är
inte rättat här.
