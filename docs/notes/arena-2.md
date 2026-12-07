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
ingen genomskinlighet, och bilaga D är fryst); den som står i molnet ser scenens dimma i stället.

**Startmeny.** Sidan går inte in i ett rum av sig själv längre. Menyn har namn, snabbspel, rum med
kod (gå med eller skapa), läge, bana och bottar för den som skapar, och inställningar: musens
känslighet, ljudstyrka, omvänd mus. Inställningarna sparas (capability `storage`).

## Läget

Byggt, i den ordning det står i `git log`:

- **Reglerna** (de två första commiten på grenen): `Setup`, värden, zonspelet, granaterna, bottarnas tre
  nivåer, öppna rum utan värd, trådformatet version 4. Balansen mellan anfall och försvar och
  rundornas längd är mätta mellan bottar (`arena_rules::sim`): anfallarna vinner 54–62 %, och en
  runda tar i median 21–25 sekunder. `rounds_of_bots_last_a_while_and_either_side_wins` håller
  det: median minst 18 sekunder, högst var femte runda under 15.
- **Sidan** (det tredje commitet): startmenyn och pausmenyn (`menu.rs`), Ctrl och Skift, granaterna i
  butiken, i handen och på skärmen, zonspelets del av skärmen, sju nya ljud, ljudstyrka och omvänd
  mus.
- **Bilden och banorna**: det som är målat på marken (linjer, övergångsställen, zonernas
  bokstäver), solen, sådant som bara syns på varje bana (tredje container, tak, lyktor,
  skorstenar, balkonger, överliggare, kolonner), blicken som kastas och skärmen som lyser till av
  en spränggranat nära, och banan bakom startmenyn.
- **Konformansfallen**: sexton mot sex (`tools/arena_cases.py`).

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
   Startmenyn kostar 47 % mot 83. (Hur rökens bollar hölls inom budgeten då hade två hål; se
   uppföljningen nedan.)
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

## Granskning 0052, uppföljningen

Granskaren prövade rättningarna och sa "nej, inte än, men det är nära": fynd 1–7 var stängda,
men rättningen av fynd 1 hade två hål, båda där rökens bollar valdes. Jag hade låtit sidan
uppskatta vad en boll kostar och rita bollar tills uppskattningen var slut. Uppskattningen var
varken en övre gräns eller rättvis: den räknade bollar som inte var i bild, och den räknade för
lite för bollar nära ögat. Vad jag gjorde:

- **U2, den som står vid ett moln ser igenom alla andra.** Varje moln ritas nu som en boll så
  stor som molnet är i reglerna, alltid, oavsett vad som finns i övrigt. Granskarens test är
  grönt.
- **U3, budgeten kan spräckas.** Sidan uppskattar inte längre. Den räknar vad klienten kommer
  att ta för varje boll, triangel för triangel som SPEC-9.3.3 säger (`three::Shape::charge`),
  innan den ritar den. Molnens bollar, tussarna och explosionerna har var sin del av bilden (9,
  1,5 och 2 fönsterytor av 64; tre tiondelar av det genom kikarsiktet). Ryms inte molnens bollar
  blir luften hitom dem tjock i stället, se `docs/EXEMPEL.md`. Ställningen och butiken är
  täckande och raka i kanten. Det granskaren fick över budgeten (sex moln, en explosion inom två
  meter, ställningen) kostar nu 64–68 %, och det dyraste jag har fått fram med rök och
  explosioner 82 %.
- **Räkningen är prövad mot klienten själv**, inte bara mot regeln som jag läser den: för ett
  moln på 105 platser kring ögat skiljer det som regeln ger från det klienten tog med högst
  0,007 fönsterytor, och sidans egen räkning ligger 1–2 % över, aldrig under.
- **Kikarsiktet hade ingen prövat.** Genom det kostar världen upp till 80 % av en bild mot 68
  utan (1 200 utsikter var), så bollarna får mindre där. Ett fall håller den dyraste utsikten.
- **U1, musen hölls låst där det inte finns något rum.** När sidan inte får nå sin server
  släpps musen, och Escape på väg in i ett rum leder tillbaka till menyn direkt. Båda testerna
  gröna.
- **U4** (kan): pengarna, "B: köp" och avståndet till zonerna står på plattor och går att läsa
  mot rök och bländning. Vapnets platta är bredare, så "Prickskyttegevär" får plats på en rad.
- **U5** (kan): ett test håller att ett svar från rummet sätter en granat i luften rätt direkt
  (`an_answer_puts_a_grenade_in_the_air_where_the_room_has_it`), och ett håller bollarnas delar.
  Jag planterade fel i båda och såg dem bli röda.
- **Dokumenten** är rättade på de fyra ställen granskaren pekade på.

Vad räkningen kostar sidan: omkring 64 000 bränsle per moln i bild, under en procent av en
frame; sex moln 5 %. Den dyraste framen i något fall är fortfarande 57 % av bränslet.

Mätningarna är gjorda med fall som inte ligger i sviten (omkring 3 500), genom en kopia av
`vy-cli` som skriver rasteriseringens andel med två decimaler. Verktygen ligger inte i trädet.

Granskaren prövade det här en tredje gång och sa ja. Den mätte också det jag inte hade mätt:
andra fönster än 1280 × 800, och det som kostar utan att vara bollar. Talen "80 %" och "82 %"
ovan gäller rök och explosioner i 1280 × 800; med allt annat staplat på kom granskaren till
98 % där, och över budgeten i andra fönster. Det står under "Kvar" (V2).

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
- **Mycket rök skymmer mer än reglerna.** När molnens bollar inte ryms i sin del av bilden blir
  luften tjock ända in till det närmaste molnet, och då syns inte heller det som står vid sidan
  av molnen. Det händer ungefär när tre moln fyller bilden, och oftare genom kikarsiktet. Det
  är nästan alltid till spelarens nackdel; undantaget är V1 här under.
- **Tre saker från granskningens tredje omgång**, som sa ja men bad om dem när det passar:
  - *V1.* I tjock luft syns en figur upp till en halv meter in i det närmaste molnets kant, om
    den står vid fönstrets kant: dimman mäts längs blicken, så dess vägg är ett plan och ligger
    längre bort vid kanterna. Granskarens röda test är ignorerat med fyndets nummer.
  - *V2.* Bollarnas delar är inte allt som kostar (spårljus förbi ögat, blod vid huvudträff,
    lagkamrater tätt intill, en granat framför näsan), och 1280 × 800 är inte det trängsta
    fönstret. I 1280 × 800 kom granskaren som högst till 98 %; i breda, låga fönster om en
    miljon pixlar och i små fönster med två pixlar per pixel gick det över med åtta saker på en
    gång, och då stoppar klienten sidan. Min plan: sidan lyssnar på klientens varning
    (`KIND_BUDGET`, som kommer vid den första bilden över) och ritar de närmaste sekunderna utan
    det som går att vara utan, så att det aldrig blir två i rad; och spårljus och blod får en del.
  - *V3.* Övergången till tjock luft är tvär: från två bollar med världen emellan till helt
    grått på tre decimeter. Ägarens öga får säga om det stör.
- **Röken ser ut som grå bollar.** 3D-lagret har ingen genomskinlighet.
- **Zonspelet mellan bottar är mest utslagning.** Se fynd 8. Om det ska ändras (kortare tid i
  zonen, bottar som går mer på zonen och mindre på varandra) är ägarens sak efter att ha spelat.

## Efter att grenen gick till main

Två saker som mina grindar och pull-requestens CI inte såg, och som kom fram först efteråt:

- **Arena gick över 200 KB**, och CI-jobbet `bench` kräver att en sådan sida står namngiven i
  `spec_13_1_4_compile_time`. Det fälldes på pull-requesten och rättades där
  (`docs/notes/cache-traff.md`). Budgettesterna i release kör jag nu också lokalt.
- **Provbygget för Windows (`windows-prov.yml`) blev rött på main.** Det körs bara på main, när
  provbyggets filer ändras. Dess två kontroller av Arena väntade på att sidan skulle gå in i ett
  rum av sig själv när den öppnas, och det gör den inte längre: den stannar i startmenyn tills
  spelaren väljer. Klientens läge för skärmbilder kan inte trycka på en tangent. Arbetsflödet
  prövar nu det som går att pröva utan det: klienten hämtar sidan från servern och ritar menyn,
  `Spela Arena.cmd` startar en server och ger varje fönster sin logg, och serverns rum tar emot
  en spelare som skickas in för hand (in med ett namn, en fråga med biljetten, svar i
  trådformatets version 4), som CI-jobbet `server` gör på Linux.

  **Det som inte längre prövas någonstans** är att sidan, körd av den riktiga klienten över ett
  riktigt nät, kommer in i ett rum. Sidans egna tester gör det mot en låtsasklient. För att få
  tillbaka provet behöver skärmbildsläget kunna trycka Enter, vilket är en ändring i klienten
  och ska ha sin egen granskning.
