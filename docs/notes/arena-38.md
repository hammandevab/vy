# Arena 38: Fjället i egen dräkt

Den andra banan i den nya dräkten, efter Skärgården (`arena-36.md`): en klar eftermiddag i februari. Reglerna (`modules/arena/rules`) och rummet är
orörda, och de banor som inte har någon egen dräkt ritas som förut.

## Vad som byggdes

- **Banan kommer ur ett recept**, `recept/fjallet.toml` i smedjan, på reglernas klossar (`tools/banfacit`). Den har tre våningar, en tunnel och hus man
  går in i, så den görs av ett eget verktyg, `smide/fjall.py`: snön man går på, stupen med en snökant över, granväggarna, husen, linbanan, röset och
  snövallarna.
- **Granskogen** är reglernas sex meter höga block. Väggen har en bild på sex meter med tre rader granar bakom varandra, korta grenar som sticker ut,
  och toppar som reser sig ur taket. En topp som skulle dölja någon som reglerna visar tas bort när banan görs: 237 av 530 blev kvar.
- **Sidan** har två platser i `src/skar.rs`. De delar de bilder som är lika (`vy_place::Place::listed`), och bara den bana man är på byggs.
- **Kylan** hörs och syns inte i reglerna: snön ligger tunt där man går, högst fyra centimeter vågor, så att fötterna stämmer.

## Att det skymmer rätt

Samma fyra prov som på Skärgården, nu för båda banorna (`skar_tests`): 120 000 blickar var för det fasta och lika många för det som växer. Linbanans vajer
räknas inte: den är fyra centimeter tjock och döljer ingen. Proven hittade en vägg tvärs över tunnelns mynning, lyktor mitt i rummen, snövallar som var
för runda i hörnen och grenar som nådde förbi ett hörn.

## Bara det som kan synas, och det som får plats

`syn.bin` säger för varje ruta om tre meter vilka av banans delar som syns därifrån. Snön ligger på ett nät om två meter där den är platt, väggarna har
höga rutor, och grenarna ritas till 45 meter. Platsen säger själv vad den kostar (`Place::cost`), så att vapnen laddas i det som är över.

