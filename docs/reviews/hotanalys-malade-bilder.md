# Hotanalys: målade bilder (ABI 1.9, `dl_picture`)

Bilaga L.34 och L.35. En ny import, `dl_picture` (nr 80), och en ny opkod, `PICTURE` (0x25).

## Vad

En sida ritar en rektangel ur en av paketets bilder över en rektangel på sidan, filtrerad, med en
färg över. Det är `dl_sprite` med ett filter i stället för närmaste granne och en färg i stället för
spegling: samma argument, samma bild ur det signerade paketet, ingen capability, och det enda sidan får
tillbaka är en statuskod. Opkoden är 31 byte och pekar inte på något utanför sig själv.

Nytt är att klienten räknar om bilden till målets storlek på processorn och behåller resultatet, på
processorn och på grafikkortet, till nästa frame.

## Vem kan missbruka

1. **En sida, eller en övertagen flikprocess, som vill läsa utanför bilden** med en källrektangel
   över kanten, eller få filtret att nå utanför källrektangeln.
2. **En sida som vill göra klienten långsam.** Att filtrera kostar mer än att kopiera: en stor bild
   krympt till en liten, ett enormt mål, eller en ny storlek i varje frame så att inget behållet
   går att använda.
3. **En sida som vill fylla minnet** med tusentals storlekar av samma bild, som klienten behåller.
4. **Olika bild i olika klienter**, om filtret räknades i flyttal eller av grafikkortets egen
   sampling.

## Hur begränsas det

1. Källrektangeln prövas mot den avkodade bilden av `dl_picture` innan något läggs i listan
   (SPEC-L.34.2) och en gång till av den som ritar, mot den bild den har (SPEC-L.34.4), med samma
   kod som för `SPRITE`. Filtrets kolumner och rader kläms till källrektangeln: det som ligger
   bredvid i samma ark blandas aldrig in.
2. Filtret når högst fyra källpixlar från målpixelns mitt (SPEC-L.35.2), så en målpixel läser högst
   åtta gånger åtta källpixlar hur stor källan än är, och bara de rader och kolumner som behövs läses.
   Ett mål som är större än fönstret filtreras bara där det syns. Rasterbudgeten debiteras för varje
   pixel som filtreras som för en `IMAGE`, gånger hur mycket bilden krymps, högst fyra: uppmätt 4–13 ns
   per pixel i egen storlek eller förstorad, 20 vid hälften och 67 vid en fjärdedel. Priset är detsamma
   om resultatet redan fanns, så att samma lista alltid får samma bild (SPEC-L.35.5).
3. Det behållna är högst 64 MB och högst 4 096 bilder per paket, plus den som just ritades, som är
   högst så stor som fönstret; när en gräns passeras släpps den hälft som inte ritats på längst tid.
   Grafikkortet behåller lika mycket efter en frame, och en frames egna bilder ryms i rasterbudgeten.
   Varje ny bild är en egen yta och ett eget ritanrop på kortet, så en bild kostar minst 4 096 enheter
   hur liten den än är.
4. Allt från kanterna till den färdiga pixeln är heltal (SPEC-L.35.1–4). Filtret räknas på processorn i
   båda vägarna, och grafikkortet lägger en färdig pixel på varje pixel: ingen division i skuggaren
   väljer en källpixel. Färgen läggs på i samma heltal som en bokstavs.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden, och källrektanglar utanför bilden | `spec_l_34_2_*` i vy-runtime |
| Opkoden på tråden, 31 byte | `spec_l_34_3_*` i vy-dl |
| Den som ritar litar inte på listan | `spec_l_34_4_*` i vy-render |
| Filtret är regeln, pixel för pixel, mot en egen uträkning i 128 bitar | `spec_l_35_2_the_filter_is_the_rule` i vy-render |
| En bild i egen storlek är orörd, en färg förblir den färgen | `spec_l_35_2_what_the_filter_leaves_as_it_is` |
| Färgen över, och att pixeln förblir premultiplicerad | `spec_l_35_4_*` |
| Kostnaden, och att det behållna har ett tak | `spec_l_35_5_*` |
| Grafikkortet ritar som referensen | 100 slumpade listor i `spec_11_3_2_gl_path` i vy-shell |
