# Arena 38: Fjället i egen dräkt

Den andra banan i den nya dräkten, efter Skärgården (`arena-36.md`): en klar eftermiddag i februari. Reglerna (`modules/arena/rules`) och rummet är
orörda, och de banor som inte har någon egen dräkt ritas som förut.

## Vad som byggdes

- **Banan kommer ur ett recept**, `recept/fjallet.toml` i smedjan, på reglernas klossar (`tools/banfacit`). Den har tre våningar, en tunnel och hus man
  går in i, så den görs av ett eget verktyg, `smide/fjall.py`: snön man går på, stupen med en snökant över, berget, husen, linbanan, röset och
  blocken att ta skydd bakom.
- **Skogens klossar är klippa.** En vägg på sex meter som ingen ser igenom finns i naturen som berg och inte som skog. Bara de klossar som är små eller
  står ensamma är skog kvar: 5 av 51. Berget (`fjall.bergvaggar`) är lager på lager av sten som lutar genom hela fjället. Vart och ett är delat i block
  som skjuter ut eller ligger djupare, och raviner går upp till 1,9 meter in. På avsatserna ligger snö, under överhängen hänger istappar,
  och uppe på krönet står hela granar.
- **Hur högt krönet får gå** räknas ut: tre miljoner blickar från höga ställen säger var något skulle dölja den som reglerna visar. Där ingen blick går
  reser det sig upp till 2,6 meter. Längs pisten är det nästan rakt, för där ser man ned över det från platån och toppen. Granar som skulle dölja någon är
  borttagna: 117 av 305 blev kvar. Nära ett hörn viker väggen inte in mer än att hörnet självt skymmer.
- **Stenen** har en egen bild, `berg-fjall.webp`, med laven i flockar. Den löper obruten längs hela väggen och följer lagrens lutning. Det som bryter
  formen är hyllor som löper långt och sneda sprickor, och det som ligger långt in är mörkare.
- **Att ta skydd bakom** finns tretton snötäckta stenblock med drivor kring foten. De skiljer högst en decimeter från reglernas klossar. Drivan når längre
  ut men är låg, så den döljer ingen.
- **Sidan** har två platser i `src/skar.rs`. De delar de bilder som är lika (`vy_place::Place::listed`), och bara den bana man är på byggs.
- **Snön man går på** har vågor på högst fyra centimeter, så att fötterna stämmer. Skidorna på marken är sidans egna, som förut.

## Att det skymmer rätt

Samma prov som på Skärgården, nu för båda banorna (`skar_tests`): 120 000 blickar för det fasta och lika många för det som växer, och ingen skiljer.
Linbanans vajer räknas inte: den är fyra centimeter tjock och döljer ingen. Proven hittade en vägg tvärs över tunnelns mynning, lyktor mitt i rummen,
snövallar som var för runda i hörnen, och två klossar som bara möts i ett hörn.

## Bara det som kan synas, och det som får plats

`syn.bin` säger för varje ruta om tre meter vilka av banans delar som syns därifrån. Snön ligger på ett nät om två meter där den är
platt, och grenarna ritas till 45 meter. Platsen säger själv vad den kostar (`Place::cost`), så att vapnen laddas i det som är över.

## Vad det kostar

Miljoner bränsle, mätt på åtta ställen på banan. Taket är 8.

| | En spelare | Tio figurer framför ögat, skott och hål |
| --- | --- | --- |
| Jämn gång | 2,7–4,7 | 3,0–4,5 |
| Dyraste bilden i spel | 6,3 | 6,7 |
| Dyraste bilden medan sidan laddar | 5,5 | 5,5 |

Banans egna filer är 6,7 MB. Resten delar den med Skärgården.

## Vattnet

Skärgårdens sund var ljusgrå på håll i den vanliga ritaren, för vattnet speglade bara himlens medelljus. `vy_place::Place` säger nu `MIRROR` i den höjd
vattnet har närmast ögat, när något vatten syns. Snåren, hällarna och himlen står i det. Samma sak gäller bäcken i Gläntan.

## Vad en bild kostar med tio figurer

Mätt med tio figurer framför spelaren, 420 bilder från fyra platser på Fjället och sex på Skärgården. Taket är 8 miljoner.

| | Högst | I jämn gång |
| --- | --- | --- |
| Fjället | 6,71 miljoner | 3,5–5,1 |
| Skärgården | 6,39 miljoner | 4,2–4,9 |

Det dyraste var den bild där laddningen blev klar: den gjorde den sista modellen och ritade banan för första gången, och kostade upp till 7,75. En bana i
egen dräkt ritas nu först i bilden efter (`begun` i `lib.rs`).
