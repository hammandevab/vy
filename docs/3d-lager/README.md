# 3D-lagret – förslag med facit

**Status:** byggt, i ABI 1.1, som är fryst sedan v0.4.0 (SPEC-D.1.2). Reglerna står som normativ text i `SPEC.md` bilaga D.4–D.7, med
hotanalysen `docs/reviews/hotanalys-3d-lager.md`. Lagret finns i vy-abi, vy-dl, vy-runtime,
vy-render (referensen i mjukvara och grafikkortets väg), vy-shell och vy-sdk, och sidorna Hopp 3D
och Tassar ritar genom det (`docs/notes/3d-lager.md`). Den här sidan är bakgrunden: förslaget
som det såg ut och facit. Den är inte normativ.
Ägaren har sett konceptbilderna (1 december 2026) och bett om två saker: att bilderna sparas som
facit, så att lagret ser ut så här när det byggs, och ett prov som visar hur snabbt ett riktigt
grafikkort ritar scenen och om det ritar samma bild. Han har sagt ja till båda, och till att
lagret byggs i 1.1 bredvid sprites. Frysningen av 1.1 beslutar han.

Där den här sidan och `SPEC.md` skiljer sig gäller `SPEC.md`. Sidan beskriver facit: talen nedan
är de facit ritades med.

## Facit

- `facit/hopp.png`: Hopps första bana med Hopps kamera, 1280 × 800. Världen är den Hopp har
  37 steg om 16 ms efter start, och kameran är densamma. Hopps rader (texten överst och nederst)
  finns inte med: de är display listen, som ritas ovanpå lagret.
- `facit/nara.png`: samma bana och samma modeller, med kameran nära figuren. Figuren har vänt
  sig mot ögat.

Båda är ritade av `tools/koncept3d/rendera.py` med Mesa llvmpipe (OpenGL 4.5 i mjukvara), ur
`tools/koncept3d/world.json`. Den filen är Hopps egen värld i en bild, utskriven ur en kopia av
`modules/hopp` (`tools/koncept3d/dump.sh`). Modellerna och bilderna räknas fram av
`tools/koncept3d/modeller.py`, så som en sida skulle göra. Inget är målat för hand eller hämtat
utifrån.

Facit är låst. Testet `the_3d_facit_is_pinned` (vy-cli) håller båda filerna vid sina SHA-256,
och CLAUDE.md säger att de inte ändras utan ägarens ja.

Facit ritades om två gånger efter att ägaren hade sett bilderna första gången, för att följa
reglerna exakt: hörnens färger i 8 bitar (regel 1) och bildernas mindre storlekar gjorda av
klienten (regel 2). Mot de bilder ägaren såg skiljer 41 % respektive 37 % av bildpunkterna, nästan
alla med 1–3 av 255. Högst 0,0002 % skiljer mer än 16. Ägaren har sett de nya bilderna och sagt
ja till dem den 1 december 2026 ("Det ser bra ut nu!").

När lagret byggs ritas Hopps första bana genom lagret i två konformansfall, `hopp3d-1280x800@1`
och `hopp3d-1280x800@1-nara`. I dem är sidans display list tom, så att fallen ritar lagret
ensamt, som facit. Testet `the_3d_layer_draws_the_facit` är ignorerat tills dess. Det kräver att
fallens guldbilder liknar facit: högst 0,5 % av bildpunkterna får skilja mer än 16 av 255 i någon
kanal. Konformansgrinden håller sedan klienten vid guldbilderna.

Gränsen 0,5 % sattes innan något riktigt grafikkort hade ritat scenen, och den är grov. Hela
figuren är mindre än 0,5 % av Hopps bild, så en bild utan figur skulle klara den. Den ska
skärpas när 3D-provet har rapporterat vad riktiga grafikkort når. I CI, där provet körs med
samma llvmpipe som ritade facit, är gränsen redan 0,01 %. Talet står sedan den 4 december 2026
i SPEC-11.3.3, utanför bilaga D, så att det kan skärpas också efter att ABI 1.1 har frysts.

## Det sidan får skicka

1. **Modell**, en gång: hörn med läge, normal, bildkoordinat och färg (8 bitar per kanal), och
   trianglar som tre hörnnummer. Högst 65 536 hörn per modell.
2. **Bild**, en gång: en PNG ur paketet, kvadratisk, med sidor som är 2-potenser upp till 1024.
   Klienten gör de mindre storlekarna själv, ned till 1 × 1. Varje punkt i en mindre storlek är
   medlet av 2 × 2 punkter i den större, avrundat uppåt vid en halv: `(a + b + c + d + 2) / 4`.
   Klienten läser bilden trilinjärt och upprepad.
3. **Per bild (frame)**:
   - kameran: ögats läge, lutning, vridning, brännvidd i pixlar och var synlinjen träffar
     fönstret;
   - solen: riktning och färg;
   - himmelsljus och markljus: två färger som blandas efter hur ytan lutar;
   - dimma: färg, avstånd där den börjar, avstånd till full, och hur mycket full är;
   - skuggområdet: mitt och radie för solens skuggkarta;
   - en lista av ritningar: modell, matris (3 × 4) och material.
4. **Material**: bild eller ingen, färgton (0–2 per kanal), glans 0–1, `olyst` (färgen som den
   är, inget ljus och ingen skugga, men dimma), `kastar skugga` och `tar emot skugga`, var för
   sig på eller av.

## Det klienten gör, och bara det

Grafikprogrammen ligger i `tools/koncept3d/shaders/`. Facit och provet använder samma filer.

5. **Djup**: en djupbuffert, så att det närmaste syns. Sidan sorterar ingenting.
   - Det som ligger från 0,3 till 900 längs synlinjen syns, inget annat. I `SPEC.md` väljer sidan
     de två talen själv (`near` och `far` i `SCENE`); facit använder 0,3 och 900.
   - Båda sidorna av varje triangel ritas. Inget sorteras bort för att det vänder sig från ögat.
6. **Kanter**: 4 × multisampling.
7. **Ljus per bildpunkt**, exakt:
   `färg = bas × (himmel·(0,5 + 0,5·n.y) + mark·(0,5 − 0,5·n.y) + sol·max(0, n·l)·skugga)
          + sol·glans·max(0, n·h)^(8 + 120·glans)·skugga`
   - bas är hörnets färg × bildens färg × färgtonen;
   - n är normalen och l riktningen mot solen;
   - h är halvvägen mellan l och riktningen mot ögat (Blinn-Phong).

   Solens två termer räknas bara där n·l > 0.
8. **Skugga**: en skuggkarta på 2048 × 2048 från solen över skuggområdet. Den läses i 3 × 3
   punkter som medlas, så att kanten blir mjuk.
   - Kartan står vinkelrätt mot solen, med sin uppåtriktning mot världens y, och når 80 längs
     solen åt båda hållen från områdets mitt. I `SPEC.md` väljer sidan räckvidden
     (`shadow_reach`); facit använder 80.
   - Punkten flyttas 0,035 längs normalen innan den slås upp. Talet är avrundat:
     SPEC-D.7.5 säger `2,8 · shadow_r / 2048`, vilket blir 0,0355 för facits radie 26, och det är
     det referensen och provet använder.
   - Djupet jämförs med en marginal på 0,0005, räknat i kartans djup från −80 till 80.
   - Utanför området blir det ingen skugga.
   - En olyst ritning kastar aldrig skugga, vad flaggan än säger.
9. **Dimma**: `t = clamp((djup − början) / (full − början)) × mest`, och färgen blandas mot
   dimmans färg med `t`. Djupet är avståndet längs synlinjen, som i Hopp.
10. **Ordning**: 3D-lagret ritas först och display listen (text, knappar, raden) ovanpå.
11. **Gränser i förslaget**: högst 1 000 000 trianglar och 4 096 ritningar per bild. I `SPEC.md`
    räknas lagret dessutom mot bildens budget i pixlar (SPEC-D.4.1); facit ryms med god marginal.

## Det som inte finns

- Egna grafikprogram (shaders): sidan kan inte ändra regel 7–9.
- Speglingar, ljusbrytning och genomskinlighet som blandas. Därför finns ingen glöd runt mynten.
- Ljus från annat än solen (inga lampor), ljus som studsar (global belysning) och skuggor från
  himlen (ambient occlusion). Sidan får räkna ut sådant själv i förväg och lägga det i hörnens
  färg. Unity kallar det förbakat ljus.
- Efterbehandling: glöd (bloom), skärpedjup, rörelseoskärpa och tonmappning.
- Normalkartor, skelett som böjer modeller i grafikkortet och partikelsystem.

## Vad facit använder

- 106 ritningar, varav 98 kastar skugga. Sammanlagt 755 415 trianglar och 507 153 hörn. Den
  största modellen har 65 386 hörn.
- Fem bilder (gräs, sten, bark, löv och plattformens pilar), 256 × 256 eller 128 × 128, som
  avkodade tar 1,5 MB.
- Figuren är 14 delar. De laddas upp en gång och ställs med en matris var. I närbilden har
  figuren vänt sig: samma delar, en annan matris.
- Sidan har förbakat mörkare gräs under träden, mörkare klippa längre ned och kronornas toning.
- Himlen är en olyst kupol. Dess färg är uträknad så att den blir Hopps toning efter dimman,
  nästan: den följer höjden över horisonten och inte raderna i fönstret, och blått blir 251 i
  stället för 255. Hopps sol finns inte med. I Hopps vy syns himlen bara i de översta raderna.
- Havet är ett nät kring ögat. I ett spel flyttas det med ögat genom sin matris.

## 3D-provet

`tools/koncept3d/prov` är ett litet program, inte en del av Vy. Det läser scenen som
`tools/koncept3d/scen.py` skriver, alltså samma modeller, bilder och kameror som facit.

1. Det ritar scenen med samma grafikprogram i OpenGL 3.3 på datorns grafikkort.
2. Det jämför de två bilderna med facit.
3. Det mäter tiden per bild på grafikkortet (`GL_TIME_ELAPSED`), i 1280 × 800 och 2560 × 1600.
4. Det skriver `rapport.txt` och visar sedan scenen medan kameran glider mellan de två vyerna.

`.github/workflows/koncept3d.yml` bygger provet för Windows som en zip-fil med en `.cmd`. I CI
körs provet under Xvfb med llvmpipe och måste rita samma bilder som facit.

## Mätt på ett riktigt grafikkort

Ägaren körde 3D-provet den 1 december 2026 på sin dator: NVIDIA GeForce RTX 2080 Ti, drivrutin
560.94, OpenGL 3.3.

**Samma bild.** Kortet ritar facit så att det inte syns någon skillnad.

| Bild | skiljer alls | mer än 8 | mer än 16 | medel |
| --- | --- | --- | --- | --- |
| `hopp.png` | 23,68 % | 0,006 % | 0,001 % | 0,11 av 255 |
| `nara.png` | 28,03 % | 0,006 % | 0,001 % | 0,13 av 255 |

En fjärdedel av punkterna skiljer, nästan alla med 1 av 255. Det beror på att kortet räknar
flyttal lite annorlunda än llvmpipe. Gränsen för ett riktigt kort är 0,5 %, och kortet ligger på
0,001 %.

**Tid per bild på kortet** (`GL_TIME_ELAPSED`, 300 bilder efter 30):

| | median | 95 % under | långsammast |
| --- | --- | --- | --- |
| Hopps kamera, 1280 × 800 | 0,58 ms | 0,63 ms | 1,70 ms |
| Närbilden, 1280 × 800 | 0,48 ms | 0,62 ms | 14,96 ms |
| Hopps kamera, 2560 × 1600 | 0,78 ms | 0,87 ms | 1,49 ms |
| Närbilden, 2560 × 1600 | 0,87 ms | 1,40 ms | 13,32 ms |

I båda närbildsmätningarna tog en enstaka bild 13–15 ms. Varför är inte känt. Det kan vara
drivrutinen eller Windows som tog kortet en stund, men det är inte prövat. Det går inte heller
att säga om det händer igen.

## Det som är osäkert

- Hur snabbt det går på Vys referensdator, en bärbar dator från 2020 med inbyggd grafik
  (SPEC §13). Ett RTX 2080 Ti är många gånger snabbare. Hur många gånger är inte mätt.
- Hur lagrets tid ska räknas mot sidans budget på 8 ms (SPEC-5.3.3). Hur klienten räknar i dag
  står i SPEC-9.3.3 (bildens budget) och i `vy-runtime` (avgifterna). Båda är klientens egna
  mått och inte en del av ABI:t, så att de kan följa en mätning på referensdatorn.
- Om kort från AMD och Intel ritar samma bild. Bara NVIDIA och llvmpipe är prövade.
- Hur det ser ut med figurer som en människa har gjort i ett 3D-program. Facit är vad en
  agent räknar fram.
