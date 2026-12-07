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
(`three::world`), vilket är över det uppmätta i alla 22, med 0,4 till 4,6 miljoner. Testet
`the_world_costs_what_it_is_reckoned_to_at_most` har talen. Utsikterna är de dyraste i
1280 × 800; i ett annat fönster kan en annan utsikt vara dyrast, och det är en av sakerna
varningen finns för.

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

Granskningens staplar hade butiken i stället för ställningen i ett par rader. Butiken går inte
att öppna efter köptiden, när det skjuts, och den har jag inte fått upp i samma bild som en
explosion.

## Kvar

- **Ingen människa har spelat det**, som förut.
- **V3**, se ovan.
- **Varningen är prövad i sidans tester, inte i ett fönster.** Testet ger sidan händelsen och
  ser att nästa bild är sparsam. Att klienten hinner säga till före nästa bild har jag läst i
  koden (`Runtime::raster_report`, och fönstrets process som skickar rapporten före nästa
  begäran om en bild), inte sett hända.
- **Röken ser ut som grå bollar.** 3D-lagret har ingen genomskinlighet.
