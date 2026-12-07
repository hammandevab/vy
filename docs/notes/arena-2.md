# Arena 2 – byggagentens noteringar (grenen `arena-2`)

Ägaren bad den 7 december 2026, efter att ha lyssnat på provbygget med ljud:

> Ser ok ut, nu måste vi ha någon form av startmeny där man gör sina inställningar och ansluter med
> andra spelare. Du måste också försvaga bot:arna lite. Man ska ducka med Control och smyga med
> shift. Sen behöver du lägga till he-granater, flash och smoke. Gör något mode där ena laget ska ta
> över en av 2 zooner i och hålla den i 25 sekunder för att vinna rundan eller liknande, måste vara
> balanserat och att varje runda kanske inte tar slut på 15 sekunder.. Går det att förbättra
> grafiken ytterligare och hotta upp banorna, sen vill jag att vi kör så ljudet finns i riktiga vy
> och inte bara test :) Go go go! (Gör att uppdateringar du behöver med vy och ABI för att kunna
> genomföra)

Det sista är hans beslut att frysa ABI 1.3 och släppa v0.6.0. Det görs på grenen `abi-1.3`
(SPEC-F.3.1, tangenter med Ctrl under muslåset, kom till för att Ctrl ska kunna ducka). Den här
grenen utgår från `abi-1.3` och rör bara Arena (sidan, reglerna, rummets modul), dess
konformansfall och dokumenten om den. Ingen ABI-ändring behövs för något nedan.

## Beslut

**Tangenter.** Ctrl duckar (båda Ctrl), Skift smyger, C duckar också (kvar för den som inte har
musen låst: utan lås är Ctrl+W klientens). 4, 5 och 6 tar spräng-, bländ- och rökgranaten i handen;
vänster musknapp kastar; sedan tas vapnet tillbaka.

**Bottar.** Tre nivåer som rummet väljer: lätta, normala (förval), svåra. Svåra är ungefär dagens;
normala reagerar långsammare, siktar sämre i början, blir aldrig lika säkra och siktar mer sällan
på huvudet. En bländad bot ser ingenting, och rök skymmer för den.

**Rummets inställningar** (`Setup`): läge (utslagning eller zoner), bana (i tur och ordning, eller
en bestämd), bottarnas nivå, bottar av eller på. Den människa som har varit längst i rummet är
värd och får ändra dem; en ändring startar en ny match.

**Zoner.** Ett lag anfaller och ett försvarar; lagen turas om varje runda. Varje bana har två
zoner (A och B), runda, fyra meter i radie, närmare försvararnas start. Anfallarna startar där lag
0 startar i utslagning och försvararna där lag 1 startar, så zonerna ligger rätt vem som än
anfaller. En zon räknar upp medan minst en anfallare och ingen försvarare står i den, står still
medan båda gör det, och räknar ner i halv fart när ingen anfallare är där (fyra gånger så fort
som det när en försvarare står där ensam). 25 sekunder ger
anfallarna rundan. Anfallarna vinner också när alla försvarare är ute; försvararna när alla
anfallare är ute eller tiden (2:00) är slut. Tiden tar inte slut medan en zon räknar upp.

**Granater.** Spräng (300), bländ (200), rök (300); högst en av varje. Kastas från ögat åt det håll
man ser, studsar mot väggar och golv, och verkar 1,6 s efter kastet. Spräng: skada inom 7 m,
mindre längre bort och genom skydd, ingenting bakom en vägg; skadar inte det egna laget men
kastaren själv. Bländ: alla som ser den, mer ju närmare och ju rakare man tittar på den, upp till
3,5 s. Rök: ett moln med 3,5 m radie i 14 s. Rök ritas som ogenomskinliga bollar (3D-lagret har
ingen genomskinlighet, och bilaga D är fryst); den som står i molnet får en grå slöja över bilden.

**Startmeny.** Sidan går inte in i ett rum av sig själv längre. Menyn har namn, snabbspel, rum med
kod (gå med eller skapa), läge, bana och bottar för den som skapar, och inställningar: musens
känslighet, ljudstyrka, omvänd mus. Inställningarna sparas (capability `storage`).

## Läget

Byggt, i den ordning det står i `git log`:

- **Reglerna** (de två första commiten på grenen): `Setup`, värden, zonspelet, granaterna, bottarnas tre
  nivåer, öppna rum utan värd, trådformatet version 4. Balansen mellan anfall och försvar och
  rundornas längd är mätta mellan bottar (`arena_rules::sim`): anfallarna vinner 54–58 %, och en
  runda tar i median 22–25 sekunder. `rounds_of_bots_last_a_while_and_either_side_wins` håller
  det: median minst 18 sekunder, högst var femte runda under 15.
- **Sidan** (det tredje commitet): startmenyn och pausmenyn (`menu.rs`), Ctrl och Skift, granaterna i
  butiken, i handen och på skärmen, zonspelets del av skärmen, sju nya ljud, ljudstyrka och omvänd
  mus.
- **Bilden och banorna**: det som är målat på marken (linjer, övergångsställen, zonernas
  bokstäver), solen, sådant som bara syns på varje bana (tredje container, tak, lyktor,
  skorstenar, balkonger, överliggare, kolonner), blicken som kastas och skärmen som lyser till av
  en spränggranat nära, och banan bakom startmenyn.
- **Konformansfallen**: tolv mot sex (`tools/arena_cases.py`).

Tre saker gick fel på vägen och är rättade:

- **En spränggranat som gick av tog bort hela bilden i en dryg kvarts sekund.** Eldens färg var
  räknad ljusare än 3D-lagret tar emot (en kanal i `tint` får vara högst 2, SPEC-D.5.4), klienten
  nekade den meshen, och sidan ger upp en frame när något nekas. Samma sak gällde bländgranatens
  ljus. Inget test såg det: sidans tester ritar inte, och inget konformansfall har en granat som
  går av (se `docs/EXEMPEL.md`). Jag såg det när jag la till solen på samma sätt och bilden blev
  blå. Nu går allt sidan ritar i världen genom ett ställe som håller färgerna inom gränsen
  (`three::put`, `a_mesh_is_brought_within_what_the_client_takes`).
- **Ringningen i öronen kostade 131 % av en frames budget att räkna fram.** En ton kostar över
  hundra bränsle per sampel, och ljudet var 1,6 sekunder. Konformansfallen fällde det
  (SPEC-12.2.4). Ringningen görs nu av en stadig ton som är billig per sampel, inget ljud är längre
  än en sekund (sidans eget test höll redan den gränsen), och den dyraste framen i något fall är
  57 % av budgeten.
- **Butikens tionde rad hette "10"** men köps med tangenten 0.

## Granskning 0052

En annan agent granskade grenen (`docs/reviews/0052-arena-2.md`) och sa nej tills tre saker var
rättade. Den byggde också något jag saknade: ett test som kör hela sidan mot en låtsasklient och
ett rum (`Table` i `modules/arena/src/tests.rs`), genom menyer, tangenter och ett helt spel. Det
hade fångat färgen som tog bort bilden. Vad jag gjorde med fynden:

1. **Rök, sken och bländning spräckte bildens budget, och klienten stoppar då sidan.** De låg
   som rutor över hela fönstret, och en sådan ruta kostar en fjärdedel av vad en bild får kosta.
   Nu är de scenens egen dimma och eget ljus (`three::Air`), som inte kostar något. Menyernas
   ytor är täckande och raka i kanten, och det mörka bakom startmenyn är skymning i scenen.
   Rökens bollar ritas närmast först, så många som ryms i tio fönsterytor av bildens sextiofyra.
   Startmenyn kostar 47 % mot 83, och fallet i molnets kant, som är nytt, 66 %.
2. **En explosion växte tills servern svarade.** Den glöms nu när dess tid är ute
   (`Client::age`).
3. **En granat kastad med näsan mot en vägg gick igenom den.** Den började så nära väggen att
   studsen inte såg den. Nu börjar den vid ögat när handen är inom granatens egen storlek från
   något (`nade::free`).
4. **Granater i luften kostade en hel frame när svaren dröjde.** Sidan följer dem nu steg för
   steg från där den hade dem (`Client::fly`), högst fyra steg per granat och frame.
5. **De öppna rummen gick att ta över.** Den som ber om ett öppet rum släpps bara in i ett rum
   som är öppet och spelar samma spel, och ett öppet rum spelar alltid alla banor med bottar på
   medel. Det är gjort i regelmodulen ensam.
6. **Båda lagens sista ute av samma granat** är nu ingens runda, i båda spelen.
7. **Musen låses när man kommer in**, vid trycket som valde rummet.
8. **Siffrorna om bottarna och zonspelet** står i `docs/EXEMPEL.md` som granskaren mätte dem, och
   ägaren har fått dem. Det viktigaste: mellan bottar avgörs bara någon runda av hundra av en zon.
9. Av det lilla: en granat som går av när rundan är avgjord skadar ingen, lätta bottar bär inga
   granater, och en zonrunda går högst en halv minut över sin tid. Dokumenten är rättade.

Kvar som jag vet om:

- **Ingen människa har spelat det.** Menyerna, granaterna och zonspelet är prövade i regler,
  tester och stillbilder. Hur det känns, och om bottarnas nivåer är lagom, vet ägaren när han har
  provat.
- **Rök hindrar bara den som har en ärlig sida.** Rummet skickar var alla är, också bakom rök och
  väggar; så har det varit sedan v0.5.0 och det står i `docs/multiplayer/README.md`.
- **De öppna rummens koder är sidans** (`UT1`, `ZON1` ...), nio för varje spel. Den som gör
  egna rum under alla nio koderna stänger "Spela nu" för det spelet på den servern tills rummen
  töms: sidan säger då att det är fullt. Servern har ändå bara plats för 64 rum, så det är samma
  sorts hinder som att fylla den.
- **Zonspelet mellan bottar är mest utslagning.** Se fynd 8. Om det ska ändras (kortare tid i
  zonen, bottar som går mer på zonen och mindre på varandra) är ägarens sak efter att ha spelat.
