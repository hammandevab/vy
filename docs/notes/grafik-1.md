# Grafik 1 – världen och ljuset

Grenen `grafik`. Ägarens beställning: "hotta upp grafiken 2 snäpp till på alla plan", och sedan
"nu kör vi på med riktigt snygg grafik". Arbetet tas i två steg; det här är det första, världen
och ljuset. Figurer, vapen och effekter kommer i nästa. Inget i ABI:t eller klienten är ändrat:
allt är sidan (`modules/arena`) och dess bilder.

## Vad som är ändrat

- **Himlen.** Varje bana har en egen himmel (`models::dome`, en modell per bana i stället för en
  delad). Dess hörn är ljusare och varmare mot banans sol och lite ljusare mot horisonten, och
  sidans färgton för himlen är höjd så att skenet syns. Himlens bild (`sky.png`) är ny: blått som
  ljusnar mot diset, molnhögar lågt på himlen, ljusa ovanpå och grå under, och tunna strimmor
  högre upp.
- **Dimman** var full redan vid 95–150 meter, och himlen, som ligger 150 meter bort, var därför
  nästan bara dimma (dimman gäller också det som är olyst, SPEC-D.7.6). Nu är den full vid
  200–260 meter, bortom det som syns: himlen och molnen syns, och det som står långt bort är
  klarare. Den grå dagen (Bangården) behåller sitt dis, och därmed sin grå himmel.
- **Skugga vid foten av det som står på marken** (`models::skirts`): på marken runt det som står
  på golvet ligger golvets egen bild som golvet lägger den, mörk vid foten och golvets eget vitt
  ut mot kanten, så att det inte syns var skuggan slutar. Bredden går efter höjden (0,3–0,75 m).
  Skuggan går runt hörnen, och där två sakers skuggor når samma ställe läggs den mörkare av dem:
  i ett inre hörn möts de på diagonalen, mellan två som står mitt emot varandra på mitten, och
  där två står i rad där de möts. Inget lägger sig över något annat, och skuggan har ingen söm.
  Den finns inte på Byns stenlagda vägar och torg (stenläggningen är 5 cm hög och ligger över),
  inte på golv ovan mark (tornet, övervåningarna) och inte vid foten av det som är lägre än en
  tredjedels meter. Hur den byggs står under "Efter granskningen".
- **Bilderna** är 512 × 512 i stället för 256 och ritade om (`make_textures.py`): de flesta har en
  höjd som lyser upp dem snett ovanifrån (`relief`), så att fogen ligger djupare än teglet, en
  plankas kant och en sten tar ljuset, betongens gjutfogar och hål är försänkta, containerns
  räfflor rundade. Mer variation i färg (tegel av flera slag, plattor och stenar olika),
  sprickor, fläckar, rost som runnit, lav på sten, blommor i gräset. Skriptet gör nu varje bilds
  brus en gång (`lattice`) och ritar med lika många processer som maskinen har kärnor; med två
  tar alla 21 bilder omkring en minut.
- **Ljuset** på varje bana är omstämt: mer ljus från himlen och marken i skuggan, så att det som
  står i skugga inte blir svart, och solen lite mildare där den var hårdast.
- **Byns horisont:** runda kullar och granar i två kjolar i stället för lådor, i två modeller.

## Vad det kostar

Siffrorna gäller efter rättningarna (se nedan).

- Bränsle: den dyraste bilden i konformansfallen är 68 % av en bild (`arena-1280x800@1-mvp`).
  Varje del av remsorna kostar omkring 2 miljoner av 8, också på Byn, så att den ryms i en bild
  där man spelar.
- Att rita: högst 75 % (`-rokfyra`). Remsorna kastar ingen skugga, och de är delade i bitar om
  högst tre meter, eftersom klienten tar rutan kring varje triangel (SPEC-9.3.3).
- Paketet: bilderna är 4,4 MB i stället för 1,0 MB (gränsen är 32 MiB, SPEC-4.1.5). Klientens
  minne för avkodade bilder räcker gott (21 bilder om 1 MiB).
- Sidan (modulen): 436 935 byte, 8 KB mer än förut.

Alla Arenas guldbilder är ritade om. Testerna `each_sky_glows_towards_its_sun`,
`the_floor_is_shaded_at_the_foot_of_what_stands_on_it` och `the_horizon_in_parts_is_whole`
håller de nya delarna.

## Efter granskningen

Granskningen (`docs/reviews/0059-grafik-1.md`) fann fel i remsornas hörn: två remsor på varandra i
inre hörn (fynd 1), och kilar av oskuggat golv vid yttre hörn och V där två saker står i rad
(fynd 2). Den fann också att byggandet under spel blivit tyngre (fynd 3) och att två bilder inte
går ihop i kanten (fynd 4). Allt är rättat, och granskarens tre röda tester är gröna.

- **Fynd 1 och 2.** Remsorna är byggda på ett nytt sätt. Varje sida får först sin egen skugga:
  ut till sin bredd och runt hörnen på snedden. Sedan tas bort det där en annan sak ger mörkare
  skugga: där punkten ligger närmare den andra, räknat i den andras bredd, än den ligger ut från
  sidan, räknat i sidans. Avståndet till en låda är det största av hur långt ut och hur långt vid
  sidan punkten ligger, så att gränserna blir raka linjer och bitarna går att skära med linjer
  (`Poly::clip`). Två lika höga i rad med sidorna i samma plan har lika mörk skugga där de möts;
  där lägger den som kommer först i banans lista skuggan. Granskarens rättning, att skära varje
  ände efter vad som står där, provade jag först: den lämnade 10–31 ställen per bana där remsor
  låg på varandra och några kilar på Byn, för att remsor kortare än sin bredd inte kan få hela
  sin diagonal.
- **Bränslet (fynd 3).** Det nya sättet ger fler hörn, och klienten tar 32 bränsle för varje
  byte som laddas upp. Hörn som en sakens sidor delar läggs därför en gång, och ett hörn läggs
  inte två gånger där en linje går genom det. Remsorna delas i en del för var 48:e sak i banans
  lista (`skirt_parts`): tre eller fyra delar på de små banorna, sexton på Byn, var och en
  omkring 2 miljoner. En banas remsor kommer nu efter det alla banor behöver: banan kan spelas
  utan dem, och rummet frågas så fort resten är uppe. Hamnen är klar efter 46 bilder av 50.
- **Fynd 4.** Bruset i `make_textures.py` kan nu sträckas med hela rutor (`fbm2`, med en period
  för varje led). Metallen, containern, betongen, tyget, träet och höet sträckte bruset så att
  det inte gick ihop i kanten; alla går ihop nu.
- **Smått.** Tabellen i `docs/EXEMPEL.md` har rätt storlek och antal bilder, och stycket om
  3D-lagret säger var skuggan inte finns. Noteringen säger hur många processer skriptet använder.
- **Granskarens tester** läser remsorna som trianglar, eftersom de inte längre är fyrhörningar.
  Vad de prövar är detsamma.
