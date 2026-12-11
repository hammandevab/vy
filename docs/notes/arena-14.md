# Arena 14: ljudet, händerna, kartan, napalm, menyn och en lista över rummen

Gren `arena-14`. Ägarens lista den 10 december:

1. Minikarta i alla spellägen, med lagkamraterna och de motståndare laget ser.
2. Napalm: blå och orange eld som sprider sig, skada medan man står i den och en första skada nära
   smällen, för ungefär 800.
3. Hjulet på musen går inte att ställa in.
4. Gubbarna, händerna, vapnen och bilderna i köpmenyn ska ta ett större kliv; händerna höll
   vapnet åt fel håll. Vad sätter gränserna för grafiken?
5. Det går bra att låsa ABI 1.4 (görs i en egen gren).
6. Ljudet i spelet låter mycket sämre än provljudet, "som att man spelar upp ljudet i en skål".
7. Menyn är knapp och hackig; han vill ha en riktig serverlista, tydligt vad man gör och ett annat
   utseende än det blå och rundade.

## Ljudet (6)

Skålen var två saker som lade sig på varandra: varje skott hade sitt eget inbakade eko med tidiga
reflexer, och en salva lade tio sådana ekon tätt efter varandra, som en kam. Nu är ett skott bara
smällen och luften närmast (under 0,6 s), och byns eko (`tail/light|rifle|heavy`, 1,5–2,6 s) spelas
en gång, 90 ms efter salvans sista skott (`client::Tail`). Alla ljud är i 48 kHz, klientens egen
takt, så att ingen omräkning sker. Ägaren har fått "före" och "efter" som mp3 för att höra om
skålen kommer från ljuden eller från uppspelningen i Windows; svaret är inte kommet.

## Händerna och hjulet (3, 4)

- Den högra handen var den vänstra modellen utan spegling. Nu speglas den (`rig`, `three`), och ett
  test håller att högerhanden är vänsterhanden speglad.
- Fingrarna och tummen är rör längs en böjd bana (`models::tube`), och näven har ett hål lika djupt
  som ett grepp (`models::FIST`). I förstapersonen räknas handleden ut så att hålet är vapnets eget
  grepp (`arms::grip`, med greppets lutning) och den andra handens hål under handskyddet eller pumpen
  (`arms::fore`). Förut låg fingrarna runt luften bredvid greppet. Testet
  `the_hands_close_round_the_grip_and_the_fore_end` går igenom varje vapen.
- Hjulet upp och ner är två egna "knappar" (`keys::WHEEL_UP`, `WHEEL_DOWN`) som kan läggas på vilken
  sak som helst; utan inställning byter hjulet vapen som förut.

## Kartan i hörnet (1)

Kartan finns i alla spel. I lagens spel står laget på den, och en motståndare som någon i laget ser
(fri sikt inom 80 meter och inom synfältet) syns i en och en halv sekund (`client::spot`). Klienten
räknar det själv ur det servern redan skickar; servern vet inget om det.

## Napalm (2)

En fjärde granat (`nade::FIRE`) för $ 800, tangent 7. Den slår ut som de andra; den som står inom
3,5 meter tar upp till 35 i skada, och elden växer till tre meters radie och brinner i sju sekunder,
6 i skada var fjärdedels sekund för den som står i den. Elden är blå vid foten och orange och gul
upp mot spetsen, och marken blir svart. Trådformatet har version 12. Bottarna köper den inte.

## Menyn och serverlistan (7)

- Servern har en ny fråga, `list` (`vy-room`, `vy-serve`): varje rum som får listas, med kod, antal
  spelare och vad rummets modul säger om sig (`room_info`, högst 32 byte). Arenas modul säger spel,
  bana, fas, runda, ställning, figurer, bottar och hur många som står. Hotanalysen för rum har ett
  stycke om listan.
- Menyn är en list till vänster med flikar och en panel bredvid: Spela (spel, "Spela nu" och listan),
  Eget rum (kod, spel, bana, bottar, och "Visa rummet i listan"), Inställningar och Tangenter. I
  pausen: Fortsätt och Lämna rummet, och flikarna Rummet, Inställningar och Tangenter.
- Utseendet: nästan svart, bärnstensgult där något är valt och raka hörn. SDK:ns tema har fått
  `radius` för det.
- Ett fullt rum syns i listan men går inte att gå in i (granskning 0064, fynd 3 gäller fortfarande).

## Köpets bild (4)

Bilden av vapnet under pekaren är vapnets egen 3D-modell (`three::Showcase`), en handsbredd framför
ögat på ett kort, och panelen ritas runt den. Innan banan är byggd ritas den platta bilden som förut.

## Vad som sätter gränserna för grafiken (4, svaret till ägaren)

Ingen hård teknisk gräns för hur mycket som ritas: en frame får ha en miljon trianglar, och Arenas
tyngsta frame tar ungefär två tredjedelar av budgeten. Det som håller tillbaka är att modellerna är
byggda i kod av lådor och rör, och att 3D-lagret i ABI 1.1 har en sol, ingen genomskinlighet, inga
normalkartor, inga punktljus och ingen efterbehandling. Mer av det kräver en ny minor-version av
ABI:t.

## Inte prövat

- Ljudet på ägarens dator efter omgörningen, och om skålen var Windows uppspelning.
- Menyn och listan mot den riktiga servern med flera rum.
