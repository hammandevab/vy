# Arena 3 – byggagentens noteringar (grenen `arena-3`)

Grenen utgår från `arena-2` och gör det granskningens tredje omgång bad om "när det passar"
(`docs/reviews/0052-arena-2.md`, V1 och V2). Den rör bara sidan Arena, dess tester, ett
konformansfall och dokumenten. Reglerna, trådformatet och rummets modul är orörda, och ingen
klientkod.

## Vad som är gjort

- **V1, tjock luft hade en lucka vid fönstrets kant.** När röken inte ryms i sin del av bilden
  går scenens dimma in till där det närmaste molnet börjar. Dimman mäts längs blicken
  (SPEC-D.7.6), så dess vägg är ett plan, och vid fönstrets kant låg planet en och en halv gång
  längre bort än molnet: en figur en halv meter in i molnets kant syntes där. Väggen står nu så
  mycket närmare som fönstrets hörn kräver. Granskarens röda test är grönt.
- **V2, bollarnas delar var inte allt som kostar.** Fyra saker:
  1. *Det skott lämnar har en egen del.* Märken, blod och spårljus räknas efter var de syns
     (rutan kring en bit av en linje, rutan kring en kub) och ritas bara så länge de ryms. Ett
     spårljus ritas i bitar om högst 75 cm: klienten tar rutan kring varje triangel, och för en
     linje snett över bilden är det rutan kring hela linjen, åtta gånger. Bitarna gör det till
     en gång.
  2. *Ingenting ritas vid ögat.* Det skott lämnar, och en granat i luften, ritas inte närmare
     ögat än åtta decimeter. Där skärs de av scenens närmaste gräns, och bitarna tar fönstret
     flera gånger om (ett spårljus förbi ögat 4 % av en bild, blodet av en träff i det egna
     huvudet 3, en granat en decimeter framför ögat 6).
  3. *Delarna följer fönstret* (`three::Shares`). De är det som blir över av en bild när
     världen har fått sitt mesta i just det fönstret. I 1280 × 800 blir det som förut, fjorton
     fönsterytor; i 1920 × 1080 dubbelt så mycket, så att alla sex moln ritas som de är och
     luften aldrig blir tjock; i breda, låga fönster och små fönster med två pixlar per pixel
     hälften.
  4. *Sidan tar klientens varning.* Kostar en bild ändå för mycket varnar klienten
     (`KIND_BUDGET`) och stoppar sidan först vid nästa i rad. Sidan ritar då i tre sekunder utan
     det som går att vara utan: rökens bollar (luften är tjock i stället, så ingenting syns som
     rök skymmer), tussar, explosioner och spårljus.
- **Scenen kan inte nekas för dimmans skull.** När jag ändrade dimman fick jag en gång dess
  början efter dess slut, klienten nekar en sådan scen, och bilden försvinner. Granskarens test
  som spelar ett helt spel fångade det. Nu hålls början före slutet på ett ställe, vad
  räkningen före än kom till.

V3 (övergången till tjock luft är tvär) är inte ändrad. Jag provade att låta dimman komma in
jämnare, och då skymde den redan när molnens bollar fortfarande ritades: fallet med fyra moln
blev grått där det i dag visar golvet och väggen mellan molnen. Det är en avvägning för ägarens
öga, och i stora fönster händer övergången inte längre.

## Mätt

Allt genom klienten själv, med fall utanför sviten (omkring 1 800) och en kopia av `vy-cli` som
skriver rasteriseringens andel med två decimaler. Verktygen ligger inte i trädet.

**Världen i 22 fönster**, de fjorton dyraste utsikterna på varje bana, blicken rak, utan
kikarsikte. Andel av vad en bild får kosta, det dyraste av 42:

| Fönster | Världen | | Fönster | Världen |
| --- | --- | --- | --- | --- |
| 800 × 600 | 56,5 % | | 1920 × 540 | 74,0 % |
| 1024 × 768 | 61,3 % | | 2048 × 512 | 76,3 % |
| 1280 × 720 | 64,4 % | | 1600 × 600 | 68,8 % |
| 1280 × 800 | 65,5 % | | 2560 × 720 | 54,6 % |
| 1366 × 768 | 66,7 % | | 800 × 1000 | 63,2 % |
| 1600 × 900 | 55,0 % | | 960 × 1080 | 67,5 % |
| 1920 × 1080 | 45,8 % | | 640 × 400, två pixlar per pixel | 69,5 % |
| 2560 × 1440 | 36,6 % | | 960 × 540, två | 47,8 % |
| 3440 × 1440 | 36,4 % | | 1280 × 720, två | 37,8 % |
| 1024 × 640, 1,25 | 66,3 % | | 960 × 270, två | 78,0 % |
| 1280 × 720, 1,5 | 46,7 % | | 854 × 480, 1,5 | 66,1 % |

Mycket av kostnaden är densamma i varje fönster (skuggorna framför allt, omkring 28 miljoner
enheter av budgetens minst 67), och resten går efter fönstrets pixlar, 16 enheter per pixel och
mer i ett brett, lågt fönster. Sidan räknar med 30,5 miljoner och 16,3 per pixel
(`three::world`), vilket är över det uppmätta i de 22, med 0,4 till 4,6 miljoner. Testet
`the_world_costs_what_it_is_reckoned_to_at_most` har talen. Utsikterna är de dyraste i
1280 × 800; i ett annat fönster kan en annan utsikt vara dyrast. Granskaren sökte och fann
sådana, se nedan.

**Rök i åtta fönster**, från de fyra dyraste platserna på varje bana, ett till sex moln framför
spelaren, ställningen uppe, var tredje med blicken höjd: 512 uppställningar, den dyraste 83 %
(1920 × 540), ingen över.

| Fönster | Dyraste | Granskningens sex moln |
| --- | --- | --- |
| 800 × 600 | 64 % | 61 %, alla ritade |
| 1280 × 800 | 79 % | 65 %, tjock luft |
| 1366 × 768 | 80 % | 66 %, tjock luft |
| 1920 × 1080 | 63 % | 62 %, alla ritade |
| 2560 × 1440 | 56 % | 53 %, alla ritade |
| 1920 × 540 | 83 % | 72 %, tjock luft |
| 2048 × 512 | 83 % | 73 %, tjock luft |
| 640 × 400, två pixlar per pixel | 78 % | 71 %, tjock luft |

**Allt på en gång**, som granskningen staplade det: fyra moln, en explosion 1,4 m bort, fem
spårljus, en träff i det egna huvudet, fyra lagkamrater 1,3–1,5 m framför ögat och ställningen.
I en kopia av sidan som tar det första svarets händelser som nya, eftersom ett fall bara har ett
svar.

| Fönster | Förut (granskningen) | Nu |
| --- | --- | --- |
| 1280 × 800 | 94 % | 84 % |
| 1920 × 540 | över | 76 % |
| 2048 × 512 | över, två bilder i rad | 76 % |
| 640 × 400, två pixlar per pixel | över (med zonspel och butik) | 74 % |
| 960 × 270, två | över, tre i rad | 79 % |
| 1920 × 1080 | – | 67 % |

Granskningens staplar hade butiken i stället för ställningen i ett par rader, och jag fick inte
upp den i samma bild som en explosion: jag trodde att den inte går att öppna efter köptiden. Det
går den (B öppnar den när som helst; rutan säger då att köptiden är slut), och granskaren har
mätt de raderna: se nedan.

## Granskning 0053

Granskaren sa ja (`docs/reviews/0053-arena-3.md`) och bad om tre saker när det passar. Två av
dem är gjorda här, efter granskningen:

1. **Det sidan räknar med att världen kostar höll inte i höga och i mycket breda fönster.**
   Granskaren sökte kring två platser på Ruinen och fann utsikter som kostade upp till 0,9 % av
   budgeten mer än sidan räknade med, i 724 × 1448, 600 × 1748, 362 × 724 med två pixlar per
   pixel, 2048 × 512 och 2400 × 440. `three::world` räknar nu mer för breda fönster (0,175 mot
   0,16 per steg i bredd mot höjd över 1,8) och lite mer för höga (0,06 per steg under 1,3).
   Granskarens röda test med de fem mätningarna är grönt. I 1280 × 800 är delarna som förut.
2. **Butikens rader var rundade och genomskinliga**, och sådana kostar klienten sexton gånger så
   mycket per pixel: 3,7 % av en bild i 1280 × 800 och 14 % i 640 × 400 med två pixlar per
   pixel. De är nu täckande och raka, som rutan de står i. Butiken kostar 2,9 % mindre av en
   bild i 1280 × 800 (fallet `-kop`: 54,7 % mot 57,5).
3. **Varningen kommer bara i tid när bilderna går i takt.** Inte gjort: det är klientens
   ordning. Se "Kvar".

Granskarens staplar, mätta på grenen som den var före de två rättningarna: med ställningen
77–87 % i de sex fönstren, med butiken 72–90 %, och med allt och nio figurer 1,2 m från ögat
85–98,5 %. Över budgeten kom granskaren bara i 2400 × 440 och 960 × 270 med två pixlar per
pixel, från banans dyraste plats med butiken uppe och lagkamrater tätt framför ögat.

## Kvar

- **Ingen människa har spelat det**, som förut.
- **V3**, se ovan.
- **Varningen kommer inte alltid i tid** (granskning 0053, fynd 3; läst i klientens kod av
  granskaren, inte sett). Fönstret ber om nästa bild så fort sidans bild har kommit in och 16 ms
  har gått, och skickar rapporten om vad bilden kostade först när det ritar om. Tar en bild
  längre tid än så gör sidan en bild till innan den får varningen, och är den också för dyr
  räknar klienten den sena rapporten som den andra i rad och stoppar sidan, fast sidan redan
  sparar. Det bör rättas i klienten (rapporten före nästa begäran, eller ingen andra räkning för
  en bild som gjordes innan varningen kom fram), med egen granskning.
- **Nära ögat syns mindre** (samma granskning, fråga 5): en träff på någon närmare än åtta
  decimeter visar varken blod, märke eller spårljus (träffmarkören och ljudet finns kvar), och
  en granat inom åtta decimeter från ögat syns inte. Går ett spårljus nära förbi ögat så att
  det inte ryms i sin del ritas inga spårljus alls den bilden.
- **Röken ser ut som grå bollar.** 3D-lagret har ingen genomskinlighet.
