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
- **Skugga vid foten av det som står på marken** (`models::skirts`): en remsa på marken längs
  varje sida av det som står på golvet, av golvets egen bild som golvet lägger den, mörk vid
  foten och golvets eget vitt vid sin yttre kant, så att den inte syns där den slutar. Bredden går
  efter höjden (0,3–0,75 m); hörnen är snedskurna så att två sidors remsor möts utan att den ena
  ligger över den andra. Varje bit frågar bara de lådor som står nära (reglernas register), och
  remsorna byggs i två modeller, så att ingen bild bygger för mycket.
- **Bilderna** är 512 × 512 i stället för 256 och ritade om (`make_textures.py`): de flesta har en
  höjd som lyser upp dem snett ovanifrån (`relief`), så att fogen ligger djupare än teglet, en
  plankas kant och en sten tar ljuset, betongens gjutfogar och hål är försänkta, containerns
  räfflor rundade. Mer variation i färg (tegel av flera slag, plattor och stenar olika),
  sprickor, fläckar, rost som runnit, lav på sten, blommor i gräset. Skriptet gör nu varje bilds
  brus en gång (`lattice`) och ritar med två processer: alla 21 bilder tar omkring en minut.
- **Ljuset** på varje bana är omstämt: mer ljus från himlen och marken i skuggan, så att det som
  står i skugga inte blir svart, och solen lite mildare där den var hårdast.
- **Byns horisont:** runda kullar och granar i två kjolar i stället för lådor, i två modeller.

## Vad det kostar

- Bränsle: den dyraste bilden i konformansfallen är 78 % av en bild (`arena-1280x800@1-mvp`,
  när modellerna byggs); förut 75 %. I spel är det som förut.
- Att rita: som förut, högst 74 % (`-rokfyra`). Remsorna kastar ingen skugga, och de är delade i
  bitar om högst tre meter, eftersom klienten tar rutan kring varje triangel (SPEC-9.3.3).
- Paketet: bilderna är 4,4 MB i stället för 1,0 MB (gränsen är 32 MiB, SPEC-4.1.5). Klientens
  minne för avkodade bilder räcker gott (21 bilder om 1 MiB).
- Sidan (modulen): 433 638 byte, 5 KB mer.

Alla Arenas guldbilder är ritade om. Testerna `each_sky_glows_towards_its_sun`,
`the_floor_is_shaded_at_the_foot_of_what_stands_on_it` och `the_horizon_in_parts_is_whole`
håller de nya delarna.
