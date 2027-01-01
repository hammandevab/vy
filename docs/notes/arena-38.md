# Arena 38: Fjället i egen dräkt

Den andra banan i den nya dräkten, efter Skärgården (`arena-36.md`): en klar eftermiddag i februari. Reglerna (`modules/arena/rules`) och rummet är
orörda, och de banor som inte har någon egen dräkt ritas som förut.

## Vad som byggdes

- **Banan kommer ur ett recept**, `recept/fjallet.toml` i smedjan, på reglernas klossar (`tools/banfacit`). Den har tre våningar, en tunnel och hus man
  går in i, så den görs av ett eget verktyg, `smide/fjall.py`: snön man går på, stupen med en snökant över, granväggarna, husen, linbanan, röset och
  snövallarna.
- **Granskogen** är reglernas sex meter höga block, klädda som rader av granar. De främsta står 1,2 meter isär, i bilden och i formen: varje gran är en
  rundning, och emellan dem viker väggen in upp till en halv meter och är mörk. Snön ligger överst på varje våning med gröna spetsar under. Grenar
  hänger ut högst två decimeter, och toppar reser sig ur kanten. En topp som skulle dölja någon som reglerna visar tas bort när banan görs: omkring en
  tredjedel av kantens toppar blev kvar. Vid ett hörn viker väggen inte in, för där ser man förbi den.
- **Sidan** har två platser i `src/skar.rs`. De delar de bilder som är lika (`vy_place::Place::listed`), och bara den bana man är på byggs.
- **Snön man går på** har vågor på högst fyra centimeter, så att fötterna stämmer. Skidorna på marken är sidans egna, som förut.

## Att det skymmer rätt

Samma fyra prov som på Skärgården, nu för båda banorna (`skar_tests`): 120 000 blickar var för det fasta och lika många för det som växer. Linbanans vajer
räknas inte: den är fyra centimeter tjock och döljer ingen. Proven hittade en vägg tvärs över tunnelns mynning, lyktor mitt i rummen, snövallar som var
för runda i hörnen och grenar som nådde förbi ett hörn.

## Bara det som kan synas, och det som får plats

`syn.bin` säger för varje ruta om tre meter vilka av banans delar som syns därifrån. Snön ligger på ett nät om två meter där den är platt, väggarna har
höga rutor, och grenarna ritas till 45 meter. Platsen säger själv vad den kostar (`Place::cost`), så att vapnen laddas i det som är över.

## Vad det kostar

Miljoner bränsle, mätt på åtta ställen på banan. Taket är 8.

| | En spelare | Tio figurer framför ögat, skott och hål |
| --- | --- | --- |
| Jämn gång | 2,7–4,5 | 2,9–4,4 |
| Dyraste bilden i spel | 5,1 | 6,1 |
| Dyraste bilden medan sidan laddar | 5,5 | 5,5 |

Banans egna filer är 5,9 MB. Resten delar den med Skärgården.

## Vattnet

Skärgårdens sund var ljusgrå på håll i den vanliga ritaren, för vattnet speglade bara himlens medelljus. `vy_place::Place` säger nu `MIRROR` i den höjd
vattnet har närmast ögat, när något vatten syns. Snåren, hällarna och himlen står i det. Samma sak gäller bäcken i Gläntan.
