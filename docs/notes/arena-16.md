# Arena 16: Arena i den nya grafikmotorn (ABI 1.5)

Gren `arena-16`, efter `arena-15` och ABI 1.5 (bilaga H, `abi-15`). Ägaren den 11 december: äkta
genomskinlighet, eld som lyser upp omgivningen, och en motor som är dubbelt så snygg.

Arena kräver nu ABI 1.5 (`conformance/manifests/arena.json`, `abi` 1.5): en klient med 1.4 eller
äldre, som v0.7.0, kan inte öppna den. Den släpps med nästa klient, när bilaga H är fryst.

## Linjärt ljus

Varje frame ritas i linjärt ljus med en filmisk tonkurva och glöd (`three::look_of`, `dl_look`):
exponering 0,95 (1,0 på den grå dagen och 1,6 i kvällsvädret på Lagret), glöd 0,3 över 1,0, och dis mot solen efter kartans väder
(mest på Lagret, i kvällsvädret).

Sidans egna färger, vädrets ljus, dimman och nyanserna på allt som ritas, är gjorda som ögat ser
dem. I linjärt ljus läses de som ljus, med varje kanal upphöjd till 2,2 (`three::lin`), som
klienten läser bildernas och hörnens färger (SPEC-H.3.3). Utan det blev allt blekt: en nyans
som 0,42 av rött multiplicerad i linjärt ljus ger mycket mindre färg än samma nyans i sRGB.
Bilden har samma ljushet som förut i genomsnitt, mer kontrast och djupare skuggor, och det som är
ljusare än vitt rullar av i stället för att klippas.

## Ljus

Punktljus (`three::shine`, `dl_light`), de fyra som syns mest i en frame (`MOST_LIGHTS`): varje
ljus gör det det lyser på dyrare att rita (SPEC-9.3.3).

- napalm som brinner: orange, flimrar, räcker fyra meter utanför elden;
- mynningsflammor, spelarens egen och andras, en kort stund efter skottet;
- spränggranatens eldklot, napalmens första flamma och bländgranatens blixt, som falnar.

## Glas

Det som är genomskinligt eller lyser ritas efter alla andra modeller, från det som är längst bort
till det som är närmast (`three::lay`, `dl_glass`):

- adderande, så att det lyser över det bakom: eldtungorna, mynningsflammorna, spårljusen,
  gnistorna och explosionernas eld, ljusare än vitt så att de glöder;
- genomskinligt: rökens tussar i molnens kanter, dammet ur kulhål, blodet, röken efter en
  spränggranat och ringens vägg när alla är på egen hand.

Rökmolnets eget klot är kvar som en hel modell: det döljer för spelaren det reglerna säger att det
döljer (`State::smoked`), och genom glas skulle man se.

## Det som ändrades i motorn under arbetet

Himlens spegling i det som glänser (SPEC-H.3.3) tog först `0,04 + 0,96·(1 − n·v)^5`, och då speglade
containrarna, med glans 0,35, himlen i flacka vinklar som om de vore blanka. Nu följer speglingen
glansen: `F = 0,04 + max(0, gloss − 0,04)·(1 − n·v)^5`. Ändringen görs i bilaga H i PR:en för ABI 1.5.

## Kniven och granaten i handen

Ägaren den 12 december: kniven och knivarnas granskning (F) såg "helt efterblivna" ut, annars
började handen se bra ut. Handen höll inte kniven: den låg öppen längs underarmen bredvid skaftet,
och vid granskningen vreds hela armen med kniven, också när kniven snurrade eller kastades.

- **Handen sluter sig om skaftet** (`three::grips`, `Hold::Blade`), som om en kulsprutas pipa: alla
  fyra fingrar runt och tummen längs skaftet mot bladet (`part::HAND_ON_FORE`, ingen ny modell).
  Kniven ligger i näven med bladet uppåt och framåt, lutad in mot mitten och vriden så att bladets
  sida syns (`blade_in_hand`, `BLADE_AT`).
- **Granskningen rör kniven i handen** (`Looked`): handen lyfts och vrids, och kniven snurrar,
  kastas, vänds med bladet nedåt eller går runt fingret i ringen i näven, som sluter sig där den
  var. Den böjda kniven glider ner i näven till ringen innan den snurras.
- **En granat hålls i näven** på samma sätt (`round_nade`), i stället för att ligga under en öppen
  hand.
- Testet `the_hand_closes_round_the_knife_s_handle`; granskning 0075:s test av armarna gäller nu
  kniven också, och granskning 0063:s test av granskningar som följer på varandra jämför både
  handen och kniven i den.
- Tolv av Arenas bilder ändrades: de där kniven eller en granat är i handen.

## Arena på den publika servern

Arena kräver nu ABI 1.5, som ingen släppt klient har, och `tools/publish_site.sh` hoppar över en
sådan sida. Utan något mer hade Arena försvunnit från den publika servern tills 1.5 släpps. Ägaren
spelar Arena där med provbygget ("Spela Arena via servern"), så avbilden som Railway bygger
publicerar den före sin release: `VY_SITE_AHEAD="arena"` i `Dockerfile`, som för Tassar före
v0.4.0. Mitt beslut, efter ägarens besked att bygga vidare på den senaste versionen; han kan ändra
det. Den som har den släppta klienten v0.7.0 får sidans reservtext, som säger att sidan kräver ABI
1.5 och att ingen sådan klient är släppt än. Vad som ändras tillbaka med releasen står i
`docs/RELEASING.md`.
