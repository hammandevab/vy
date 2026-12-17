# Arena 33: Lavinen

Ägaren 17 december: "Gör en till race-karta! jobba lite mer med nivåer, hopp och höjd men nu i
snövärld och man kör skidor, den andra sitter på en släde där bak!:) annars samma koncept som
race innan".

## Vad som byggdes

- **Banan Lavinen** (`rules/src/lavinen.rs`, skriven av `tools/lavinen.py`), bana 9, tema 13:
  ett berg i snö i polarskymningen, 140 × 110 meter, filerna tio meter breda. Ett varv:
  - **Startrakan** i dalen österut, förbi två stenar som står ut från sidorna i tur och ordning
    (fyra meter höga, så att ingen ser längs hela rakan).
  - **Backen** norrut uppför östra sidan, åtta meter på 48: brant först (1:4) och flack sedan
    (1:12), så att backen själv skymmer varje linje från foten till krönet. Två boostplattor
    ligger på den som liftens band, målade längs lutningen.
  - **Krönet** västerut åtta meter upp längs berget. Till vänster en snövall över skogen i
    innerplanen, till höger berget. Två stenar i filen, i väggarnas höjd.
  - **Isbron**: krönet går på en bro av is åtta meter över den nedre filen, med väggar av is
    högre än ett öga. Här korsar den övre banan den nedre.
  - **Klyftan**: krönet slutar i luften. Hyllan ligger elva meter bort och fyra meter lägre.
    Den som hoppar vid kanten landar på hyllan efter 1,3 sekunder i luften. Den som kör över
    kanten utan att hoppa faller ner och är ute (`Track::pits`), och är tillbaka på krönet
    före klyftan efter tre sekunder. Ingen boostplatta ligger där dess boost räcker till
    kanten, så längs krönet kommer man dit i sin egen takt och måste hoppa; en boost med egen
    tangent (V) kan bära över utan hopp. På hyllan efter klyftan ligger en boostplatta som ger
    fart ner i serpentinerna. Tre mynt hänger i luften över klyftan. Kanten och landningen är
    målade i rött och vitt och bottnen mörk.
  - **Serpentinerna**: från hyllan ner i tre ben, norrut, söderut och norrut, med hårnålar
    emellan (4 → 2 → 0 meter).
  - **Norra dalen** österut, förbi två stenar, till **Toppen**.
  - **Tunneln** genom Toppen i ett S, med lampor på väggarna. Bredvid S:et går **gruvgången**
    rakt igenom: genvägen, med en tull under en bom. Från norra dalen till porten efter
    tunneln tar S:et 6,90 s, gruvgången betald 6,00 s och obetald 7,41 s och 30 i skada
    (Virveln: 8,70, 8,22 och 9,60).
  - **Nedre filen** söderut under Isbron, ett hack västerut runt en klippa, och tillbaka till
    startrakan.
  - Tio portar, fyra boostplattor, 35 mynt, 18 lådor och en startgrid för sex. Banan har 100
    solider (Virveln 599): stora block av berg, skog och snö, och rampernas steg.
- **Ramper med djupa steg** (`byn::Free::step`): ett steg är en kvarts meter högt och så djupt
  som lutningen kräver, och sidan och reglerna ritar och ser det som en slät lutning, som förut.
- **Racets spår är banans** (`race::Track`): portar, racinglinje, förgrening, genväg med tull,
  plattor, mynt, lådor, tull, grid, om cyklarna är skidor och vilka gropar som slår ut. Virveln
  har sitt i `virveln::TRACK` och går byte för byte som förut. En port kan ligga högt
  (`race::gate_up`), och en cykel som faller börjar om där.
- **Skidorna** (`Race::hill`): på skidor går en cykel nerför en ramp mot 1,25 gånger sin takt
  och uppför mot 0,8, ett steg om 0,075 vid varje slag (en tiondels sekund), så att farten
  byggs upp nerför och följer med en stund efter. I luften behåller den vad den hade. Det är
  ägarens förslag för Fjället ("snabbare nerför och långsammare uppför"), här i Racet. Rummet
  tar om förarens kurs när takten ändras, och svaret säger varje cykels takt så att sidan kan
  förutse sin egen.
- **Bottarna** kör som på Virveln, med två nya slags punkter på racinglinjen: punkter i
  hårnålar och bredvid stenar (`race::TURN`) räknas som nådda först på två meters håll och
  aldrig för att man är förbi dem (i en hårnål ligger benet före bredvid benet efter), och vid
  klyftan hoppar de när de når punkten över den (`race::LEAP`) och tänker då var 30:e ms.
  Linjen säger åt dem att boosta först efter klyftan, så de hoppar i sin egen takt.
- **Val av bana**: racet har två banor. Öppna rum kör Virveln och Lavinen i tur match för
  match; i Eget rum och pausmenyn väljer värden "Alla i tur och ordning", Virveln eller
  Lavinen, som för de andra spelen.
- **Tråden**: version 31. Ett svar har varje cykels takt efter backen (två byte per cykel), och
  mynt och lådor räknas efter banans antal. `ci.yml` och `windows-prov.yml` väntar på " 31 0".
- **Sidan**:
  - Föraren åker skidor i cykelns färg med stavar, i tredje och första person, och panelen säger
    "åker" och "Skidor".
  - Passageraren sitter i en släde bakom (`rig::sledded`, `Three::sled`): ett tråg i samma färg
    med sidor och ryggstöd, två medar uppvikta framtill och två skaklar till åkarens midja. På
    håll ritas tråget och ryggstödet.
  - Passagerarens öga är rummets, som på cykeln: över åkarens huvud. Släden ritas för de andra.
  - Snöljud: skidorna glider i snön varje stavtag i stället för cykelns rullning.
  - Oljan är is: ljusblå och blank på banan, "is" i butiken och på skärmen.
  - Texterna säger åker, släde och släden där Virveln säger kör, cykel och cykeln, och tullen
    i gruvan är en gruvtull. Butiken har gruppen Släden (`shop::RACE_SKIS`).
  - Tema 13: solen strax över horisonten i söder, rosa ljus, blå skuggor och en kall dis. I
    fjärran står Fjällets vita berg och granar.

## Vad det kostade

- `arena.wasm` är 7 351 649 byte (7 326 817 före; taket 7 400 000, 48 351 kvar). Inga nya
  bilder eller ljud: banan använder berg, snö, is, granskog, trä och lampor som finns, så
  RES-listan och manifestet är oförändrade.
- Regelmodulen är 1 237 316 byte (1 202 612 före).
- Rummet (`vy-room`, 24 Arena-tester gröna): det dyraste anropet i ett race på Lavinen kostar
  7,50 miljoner bränsle (Virveln 7,65), och att komma ikapp tio sekunder 27,7–31,1 miljoner
  av 100 (Virveln 27,9–32,0).
- Ett lopp med bara bottar tar 5,4–5,6 minuter (ungefär 41 sekunder per varv), mot Virvelns
  3,6–3,8. I sex lopp (frö 7–12) kom cyklarna över klyftan 271 gånger och bottarna föll ner
  5 gånger, 1,8 % av försöken; ingen fastnade.
- Siktlinjer, mätta som Virvelns (granskning 0117, fynd 2): av paren av platser 30 meter eller
  mer isär ser 1,04 % varandra (Virveln 14,42, Staden 5,4, Fjället 1,15). Den längsta linjen är
  66 meter, snett längs startrakan mellan dess stenar, och fyra linjer är över 60 meter.
- Mot fem cyklar med medelsvåra bottar vinner en människa som kör som bottarnas bästa och
  skjuter utan att missa när den sitter bak 23 av 40 lopp (frö 20–59). Granskningen mätte
  samma spelare på Virveln till 23 av 40.
- Tolv nya konformansfall: `lavinen`, `lavinenbacken`, `lavinenkronet`, `lavinenisbron`,
  `lavinenklyftan`, `lavinenserpentinerna`, `lavinentunneln`, `lavinengruvan`,
  `lavinensaker`, `lavinenslador`, `lavinenpassagerare` och `lavinenbutik`. De kostar 59–85 %
  av en bilds budget; dyrast är `lavinenslador` i bild 92, när banan just kan ritas. Alla
  Arenas andra fall är som förut.
- Nya tester: fjorton i `rules/src/tests33.rs`, tre i `src/tests.rs` och två i
  `crates/vy-room/tests/arena.rs`. Ändrade tester:
  - `tests32::virveln_is_the_race_s_map_and_only_its` räknar nu också Lavinen som racets bana.
  - Listorna av banor och teman (`review_0090`) har Lavinen och tema 13, och versionen är 31
    (`tests2`, `review_0103`).
  - Två tester av indexet (`tests7`, `review`) kräver färre kroppar som rör sig på Lavinen:
    banan är mest berg, högre än kropparna ställs.
  - Testerna som anropar `race::line_after` ger den banans spår.

## Det som behöver ägarens beslut

- **Varvet är längre**: 41 sekunder mot Virvelns 27, så ett lopp tar fem och en halv minut.
  Banan kan kortas, eller Lavinen köras färre varv.
- **Passagerarens öga** sitter som på cykeln, över åkarens huvud, fast släden ritas en meter
  bakom. Att flytta ögat ner i släden flyttar också var skotten börjar, och då skymmer åkaren
  sikten framåt.
- **Klyftan slår ut** den som faller ner. Med en boost av egen tangent kommer man över utan
  att hoppa.
- **Fjällets skidor** låter fortfarande som cykeldäck: snöljudet gäller bara racet, eftersom
  andra lägen inte skulle röras.
- **Genvägen** sparar 0,9 sekunder betald (Virvelns 0,5) och kostar 0,5 obetald och 30 i skada.
- **Ingen förgrening** som Virvelns bro och tunnel; valet är genvägen.
- Fynd 1 och 2 i granskning 0121 (två på var sin cykel paras inte ihop) gäller också Lavinen.

## Efter granskning 0123

- **Fynd 1 (rättat).** Krönets sista boostplatta låg 4–7 m före kanten och bar alla över
  klyftan utan hopp. Den ligger nu på hyllan efter klyftan (x −60 till −57), där den som har
  landat tar sin boost ner i serpentinerna, och racinglinjens boostpunkt före klyftan har
  flyttat till första benets topp. Två nya tester i `tests33` kör längs hela krönet från dess
  början i fem spår tvärs över filen: utan hopp kommer cykeln till kanten i sin egen takt och
  faller ner, med hopp vid kanten landar den på hyllan
  (`only_a_jump_takes_a_bike_over_the_gorge`), och plattan på hyllan ger boost
  (`the_pad_past_the_gorge_boosts_who_has_landed`). Bottarna föll i klyftan 5 gånger av 276
  i sex lopp. Bilden `lavinenklyftan` är omritad; de andra är oförändrade.
- **Fynd 7 (rättat).** Testet av en spelares vinster kör 40 lopp och kräver 15 vinster; den
  vinner 23. Det tar under två sekunder.
- **Fynd 2–6** står som de var, till ägaren har spelat banan.
