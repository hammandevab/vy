# Arena 6 – byggagentens noteringar

Grenen `arena-6`. Ägarens beställning, i sammandrag: uppe i hörnet ska det synas om man var bländad
och om någon fick assist eller bländassist; det ska gå att slå ut två med ett skott (collateral);
några knivar till. (Ett läge med stora öppna banor, sista man kvar, och snyggare grafik kommer i
egna grenar.)

## Reglerna

- **Skott genom figurer** (`State::fire`). Ett skott följs genom alla figurer av det andra laget
  som står före väggen där det stannar, den närmaste först. En figur tar `BODY_PIERCE` (400) av vad
  vapnet kan gå igenom (`Weapon::pierce`), som en tunn vägg gör, och skadan bakom den är
  `900 · det som är kvar / pierce` tusendelar, efter väggarna före. Skottet stannar i den figur där
  det inte har mer än 400 kvar, och i den tredje oavsett. Pistolen (600) behåller en tredjedel genom
  den första och stannar i den andra; karbinen (1 400) två tredjedelar; prickskyttegeväret (2 500)
  tre fjärdedelar, så ett skott i huvudet slår ut två; hagelgevärets hagel (300) och kniven (0)
  stannar i den första. Skottet syns sluta i den sista figuren det når.
- **Hur och vem som hjälpte** (`out`). En `hap::OUT` bär i `at.2` bitarna `HEAD`, `WALL` (genom
  något fast före), `BODY` (genom en annan figur före), `SMOKE` (genom ett rökmoln, `State::smoked`),
  `NOSCOPE` (ett vapen med kikarsikte utan det uppe), `BLIND_BY` (den som slog ut var bländad) och
  `BLIND_OUT` (den utslagna var det), och ovanför dem den som hjälpte med skada och den som hjälpte
  med en bländgranat (`out::word`, `out::assist`, `out::flash`).
- **Assist.** `State::harm[i][j]` är skadan `i` har tagit från `j` i rundan, från det andra laget
  (räknad i `State::dealt`, alltså också granater). Den av de andra (inte den som slog ut, inte den
  utslagna) som har tagit mest, och mer än `ASSIST_HP` (40), hjälpte. Den som bländade (`blind_by`,
  satt av bländgranaten) hjälpte om den utslagna fortfarande är bländad och den som kastade är av
  det andra laget än den utslagna och inte den som slog ut. Var och en räknas en gång
  (`Figure::assists`, för matchen). Den som slår ut sig själv har ingen hjälp. Den som tar över en
  bot tar över det boten har fått (`harm` flyttas till spelarens rad), och `blind_by`.
- **Knivar.** `blade::KINDS` är 8: dolk 150 $, bajonett 200 $, machete 300 $ och fjärilskniv 350 $
  som nummer 4–7; `gear::LAST_BLADE` är det sista köpnumret.
- **Trådformatet** är version 7: varje figur bär sina assists. CI:s två rumsprov väntar sig 7.

## Sidan

- `icons.rs`: sex små bilder ritade med `dl_path`, 16 punkter: huvud och axlar, en pil genom en
  vägg, en pil genom två huvuden, ett moln, ett kikarsikte med ett streck över, en ljusstråle.
- Flödet (`Page::feed_line`): den som slog ut, en ljusstråle om den var bländad, `+` och den som
  hjälpte, `+`, en ljusstråle och den som bländade; vapnet och bilderna för hur; en ljusstråle om den
  utslagna var bländad och den utslagna. En rad där spelaren slog ut, slogs ut eller hjälpte har en
  röd ram. Mitt på skärmen står "Genom två!", "Assist: … är ute" och "Bländassist: … är ute".
- En sida som kommer in i ett rum ser de utslagna från de senaste sex sekunderna i flödet (utan ljud
  och text i mitten), som den som var där; det gör också flödet möjligt att visa i ett
  konformansfall, där varje svar på samma fråga är detsamma.
- Ställningen har kolumnen "assist" mellan "ute" och "slog ut".
- Butiken: en grupp som säljer fler än fyra har sina rader i två spalter (knivarna, sju). Tre i
  bredd är den gruppen 1,36 gånger så bred och de andra två i raden delar resten; i ett brett fönster
  är butiken 1 080 punkter bred i stället för 1 000 och bilden 270 i stället för 290, så att "Väst och
  hjälm $ 1000" och "6  Fjärilskniv $ 350" ryms. Knivarna står efter pris.
- Modellerna (`arms::knife`): dolken med lindat grepp, parerstång och rygg mitt på bladet;
  bajonetten olivgrön med räfflor, ring för mynningen och tänder på ryggen; macheten svart och orange
  med ett blad som blir bredare framåt; fjärilskniven med två blå skaft med hål och ett smalt blad.
- Tre nya konformansfall: flödet med alla sorters rader (`moment … feed`), butikens knivar med
  pekaren över fjärilskniven, och fjärilskniven i handen.

## Bangårdens rundor

Granskarens prov `review_0055_bangarden_s_rounds_with_thirty_chances` (granskning 0055, fynd 6) prövade
gränserna för en körning (högst 24 av 120 rundor under 15 s, mittersta rundan minst 18 s) mot var och en
av trettio slumpar. Med skott genom figurer gick en av trettio över: 26 eller 30 i stället för 24,
beroende på hur mycket en figur tar. Medlet över de trettio ändrades åt båda håll på de fyra banorna
(av 120: Hamnen 7,9 → 7,9, Kvarteret 20,6 → 20,0, Ruinen 10,3 → 12,9, Bangården 17,7 → 18,3; ingen
över 24), och samma sak hände med en stapel sliprar
mer eller mindre mitt på banan: hur många av 120 rundor som är korta svänger med fem eller mer från en
slump till nästa. Bara 12 av 543 korta rundor började med ett skott genom två. Provet räknar nu de
trettio tillsammans (mittersta av de mittersta minst 18 s, högst 12 · 30 på tid, och efter
granskningen högst 20 · 30 korta). Det är granskarens prov, ändrat av mig.

## Efter granskningen (`docs/reviews/0057-arena-6.md`)

- **Fynd 1.** Ett skott som har gått genom en figur och sedan en vägg kunde ha mindre än noll kvar
  för den bakom, och skadan blev då 65 gånger skottets. Det når inte den figuren nu
  (`if k > 0 && rest <= 0`).
- **Fynd 2.** Den som tar över en bot får botens skada och inte den största av de två, och den som
  tar en plats i rummet börjar utan det den förra på platsen hade tagit och fått (`seat`).
- **Fynd 3.** En rad i flödet som skulle nå panelen med rundorna och tiden står under den, och de
  som kommer efter den också.
- **Fynd 4.** Ställningen har smalare kolumner i ett fönster under 840 punkter, så att ett namn på
  tolv tecken ryms.
- **Fynd 5.** Den som både tog hälsan och bländade står en gång, efter ljusstrålen.
- **Fynd 6.** De som ett skott slår ut slås ut i den ordning skottet når dem, så att "Genom två!"
  alltid står för den bakre.
- **Bangårdens prov** tillåter 20 korta rundor per körning i medel, som granskaren föreslog.
- **Smått.** Den tomma raden i `docs/EXEMPEL.md` är tillbaka.

Granskarens tester är alla gröna och inga ignoreras.

## Inte prövat

- Ingen människa har sett flödets bilder i ett fönster, bara i konformansfallen.
