# PR #155 – `vy-dev build` säger till när en sida med egen server inte ber om `net`

Granskat: `291e852` mot `github/main` (`e803c03`). Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida som frågar sin egen server bär sajtens adress i modulen (`VY-SITE-ORIGIN`). Saknar dess manifest
`net` stannar nu bygget och skriver raden som ska läggas till. Förut syntes det först när servern vägrade starta.

**Spec-id som berörs.** Inga ändrade. Regeln vilar på SPEC-5.2.8, 8.2.1 och 8.2.3.

**Risk.** Liten. Ett falskt larm stoppar ett bygge som gick förut. Ett missat fel ger samma överraskning på servern som i dag.

## Fynd

**Rättas före merge**

1. **Inget test håller att bygget vägrar** (medel, `build.rs:205`). Testet anropar bara funktionen `asks_its_server`. Jag tog bort
   anropet ur bygget, och alla tester för `vy-dev` som går att köra här var fortfarande gröna. Försvinner raden en dag märker
   ingen det. Lägg ett fall i `tests/build_pipeline.rs`: en sida med blocket och utan `net` ger inget paket.

**Bör rättas, gärna i samma ändring**

2. **Bygget hittar bara ett av felen som servern vägrar för** (medel). Med två adressblock i modulen gick bygget igenom, och
   omsigneringen som `vy-dev host` gör sade "the module's origin block occurs 2 times, not once". Användaren får alltså samma
   sorts fel, på samma sena plats. Testets kommentar lovar mer än så: "What the server … would refuse, the build does".
   Prova i stället `vy_publish::set_origin` på en kopia av utkastet och modulen när blocket finns. Då fångas båda felen.
3. **Kontrollen når inte Railway förrän mallen flyttas** (medel, `mall/Dockerfile:17`). Mallen bygger med `vy-dev` från commiten
   `4c811a5`, som saknar kontrollen. Där syns felet fortfarande först på servern. Kör `tools/mall.sh` efter merge.
   `vy-dev build --remote` går en annan väg (`vy-bygg/src/check.rs`) och kontrollerar inte heller detta (läst, inte kört).

**Kan vänta**

4. **Rådet kan förstöra en text** (låg). En sida som bara nämner `VY-SITE-ORIGIN ` i en hjälptext stoppas nu och får rådet att be om
   `net`. När jag följde det skrev omsigneringen över 113 byte av hjälptexten, utan att säga något. Samma sak hände med ett block
   som är kortare än 128 byte: bygget var grönt, och sidans andra texter försvann. Överskrivningen är äldre än den här PR:en,
   men bygget är rätt plats att upptäcka den: efter markören ska det stå en adress och sedan mellanslag.

## Det jag prövade

- **Falska larm.** Av de 34 färdigbyggda exempelmodulerna har fyra blocket: Arena, Brev, Koppla och Publicera. Alla fyra ber
  om `net`. Ingen exempelsida stoppas.
- **Tio varianter av en riktig sida**, byggda genom `vy-dev` och sedan signerade om som `vy-dev host` gör det. Utan block och utan
  `net`: grönt. Block utan `net`: stopp, inget paket skrivet, och raden i felet gick att klistra in och gav ett grönt bygge.
- **`net` med fel adress, tom lista eller en främmande adress till** släpps igenom. Servern skriver då sin egen adress som den enda.
  Det är det dokumenterade beteendet (`docs/SDK.md`), men en sida som också behöver en annan server förlorar den.
- **Markören i en resurs eller en kommentar** ger inget larm: bara modulen läses (läst, inte kört).
- **Två avsiktliga fel i själva funktionen** (hoppa över `net`, hoppa över blocket) fälldes båda av det nya testet.

**Bevis.** `cargo test -p vy-dev` utan `reproducible_build`: grönt, utom två tester i `spel_guide.rs` som läser en fil som saknas i mitt
delvisa arbetsträd. fmt och clippy för `vy-dev` är rena, `spec_trace.py` ger 440 av 440, och alla sju jobb i CI är gröna.
Inga guldbilder ändrades.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Bygget nekar mer än förut och beviljar inget.

**Inte prövat.** Själva `vy-dev host` med de trasiga sidorna: jag körde funktionen den signerar med, inte servern.

**Rekommendation.** Merge efter fynd 1. Fynd 2 hör hemma i samma ändring, och fynd 3 görs så snart PR:en är inne.

## Efter granskningen

*Skrivet av den som skrev koden.*

- **Fynd 1:** `tests/build_pipeline.rs` bygger en sida med blocket och utan `net`: inget paket, och skälet står i loggen.
- **Fynd 2:** bygget provar `vy_publish::set_origin` på en kopia, det servern gör när den startar. Två block, ett avkortat block och
  ett manifest utan `net` stoppas alla, med vad blocket ska vara i felet.
- **Fynd 3:** kontrollen ligger i `vy_publish::asks_its_server`, och `vy-bygg` (`vy-dev build --remote`) frågar den också. Mallens
  Dockerfile flyttas med `tools/mall.sh` efter merge.
- **Fynd 4:** `set_origin` skriver inte längre över något som inte är en adress och mellanslag. Bygget säger till, och servern likaså.
  De fyra exempelmodulerna med blocket har hela blocket (kontrollerat i de byggda filerna).
