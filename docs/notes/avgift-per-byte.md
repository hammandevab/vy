# Avgiften per byte för ritkommandon

Skrivet av byggagenten. Ägaren sade ja den 30 november 2026 till väg 3 i `docs/notes/abi-1.1.md`:
ingen `MESH` i ABI 1.1, sänk i stället vad värden tar betalt för display listens byte.

## Vad som ändrades

`vy-runtime` har nu två avgifter i stället för en:

- **`FUEL_PER_DRAW_BYTE` = 8** för det ett `dl_*`-anrop läser ur sidan och skriver till display
  list: varje opkods byte, och för `dl_path` dessutom kommandona sidan lämnar.
- **`FUEL_PER_HOST_BYTE` = 32**, som förut, för allt annat: text som formas (`dl_text`,
  `text_measure`, `text_caret`) och det som kopieras eller tas fram åt sidan (`log`, `sem_node`,
  `link_register`, `navigate`, `random`, urklipp, lagring, hämtning).

Ett `dl_text` betalar alltså 32 per byte för formningen och 8 per byte för sin `TEXT`-opkod.

Specen är inte ändrad. SPEC-5.3.3 säger att värdens arbete i importer debiteras budgeten, inte
vad det kostar; talet har alltid varit en konvention i `vy-runtime`. ABI:t är inte heller ändrat.

Hopp och Dockor räknar själva ut vad en bild kostar, eftersom en sida inte kan se sitt bränsle.
Båda har fått 8 i sin räkning, och testerna i `vy-cli` som håller deras räkning mot runtimen är
gröna: Dockors rad ligger som mest 1,0 hundradel av budgeten under och 0,6 över vad runtimen
debiterade, i 2 910 bilder; Hopps inom testets gränser.

## Varför 8

Mätt på byggmaskinen, i releasebygge, för fyrhörningar som Dockor och Hopp skickar dem:

| Steg | Tid per byte |
| --- | --- |
| flikprocessen: läsa kommandona, pröva dem, koda opkoden | 0,53 ns |
| huvudprocessen: avkoda listan | 0,55 ns |

Bränslet räknar en miljon enheter per millisekund, alltså en per nanosekund. 32 per byte var
omkring 30 gånger vad arbetet tar; 8 är omkring 7 gånger. Att forma text är dyrare per byte och
ligger kvar på 32. Rasteriseringen betalas för sig, i ritade bildpunkter (SPEC-5.3.3), och berörs
inte. Talet är fortfarande en konvention med marginal, inte en mätning av en viss dator.

## Vad det gör

En fyrhörning är 45 byte kommandon in och 56 byte opkod ut. Avgiften för den var 3 232 bränsle
och är nu 808. Med sidans eget arbete, omkring 1 100 per ritad yta, kostar en ritad yta omkring
1 900 bränsle i stället för 4 500: drygt dubbelt så många ytor ryms i en bild, räknat i bränsle.

Dockor, bilden efter att nivån valts i 1280 × 800 (konformansfallen):

| Nivå | Ytor per docka | Förut | Nu |
| --- | --- | --- | --- |
| 1 | 180 | 0,87 M (11 %) | 0,45 M (6 %) |
| 2 | 360 | 1,63 M (20 %) | 0,81 M (10 %) |
| 3 | 720 | 3,16 M (40 %) | 1,53 M (19 %) |
| 4 | 960 | 4,26 M (53 %) | 2,05 M (26 %) |
| 5 | 1 200 | 5,31 M (66 %) | 2,54 M (32 %) |
| 6 | 1 500 | 6,55 M (82 %) | 3,12 M (39 %) |

Den dyraste bilden på nivå 6 genom alla rörelser och fönster är 3,20 M (40 %), mot 6,66 M.

Hopp, den dyraste bilden i ett helt spel på nivå 5 i 1280 × 800: 2,84 M (36 %) på bana 1, mot
5,28 M, och 3,21 M (40 %) på bana 19, mot 5,74 M.

## Vad det inte gör

- **Sidorna ritar inte mer av sig själva.** Dockors nivåer slutar fortfarande vid 1 500 ytor per
  docka, och Hopp når aldrig sin gräns. Nivåer med fler ytor är ett eget steg.
- **Undantaget är Hopps hav i breda fönster.** Glittret och molnen har en egen del av budgeten
  och ritas tills den är slut. Nu räcker den delen till mer. I 5120 × 1440 når glittret den inte
  längre alls: 2 451 ritsteg mot 1 791. I 1920 × 100, 3440 × 200, 7680 × 400 och 20 000 × 1 000
  håller den fortfarande emot, men längre fram: som mest 2 421 ritsteg i 1920 × 100 mot 1 500
  (granskaren tog bort delen och fick 2 460 där, och 7 834 ritsteg och 6,80 M i 20 000 × 1 000).
  Inget konformansfall har ett sådant fönster, så ingen guldbild ändrades av det.
- **Rasteriseringen blir inte billigare.** Dockor nivå 6 rasteriserades på 7,1 ms i
  mjukvaruvägen när det mättes (`docs/notes/dockor.md`); dubbelt så många ytor vore uträknat
  11–12 ms av bildens 16. Det är där gränsen går nu, inte i bränslet. GL-vägen är inte mätt för
  sidan.
- **Äldre klienter tar fortfarande 32.** En sida byggd för att rymmas med 8 kan gå över budgeten
  i v0.3.2 och tidigare. Hopp och Dockor skickar samma bilder som förut i de fönster
  konformansfallen har, så där kostar de i en gammal klient vad de alltid gjort; bara siffran på
  raden nederst skiljer, eftersom den räknas med 8.

## Prestandagrinden

Releasebyggen före (a037935, samma kod som `main` före ändringen) och efter (1d78066), körda
omväxlande i samma session på byggmaskinen: rasterisering, cacheträffar, flikens kallstart,
första bild, inmatning och rullning fem gånger var, kall kompilering två gånger var. Bästa
körningen mot bästa:

| rader | ändring |
| --- | --- |
| rasterisering, 28 rader | −3,5 % till +1,8 % |
| kall kompilering, 22 rader | −3,4 % till +4,3 % |
| flikens kallstart, första bild, inmatning, rullning | −1,8 % till +0,3 % |
| cacheträffar, 22 rader | −19 % till +8,7 % |

Ingen rad är över grindens gräns (5 % plus 0,5 ms). Raderna för cacheträffar ligger på
0,1–0,3 ms, där tio mikrosekunder är fem procent; vägen dit är inte ändrad. Bänken mäter inte
vad en bild kostar i bränsle, så den säger inget om själva avgiften; det gör konformansfallen
ovan.

## Prövat

- `spec_5_3_3_drawing_costs_a_quarter` i `vy-runtime`: vad `END`, `RECT`, `PATH`, `TEXT` och alla
  tre i samma bild kostar, byte för byte, och att formningen fortfarande kostar 32.
- Testerna som räknade med 32 för display listens byte räknar med `FUEL_PER_DRAW_BYTE`; de för
  formning och kopior är orörda.
- Hopps och Dockors egna tester läser avgiften ur sidans konstant i stället för att skriva 32.
  Två av Hopps tester hade gränser som bara stämde när byten var dyr; de är omskrivna så att de
  prövar samma sak oavsett avgift (rummen i `a_frame_with_too_little_room_is_finished_plainly`
  räknas ur vad hela bilden kostar).
- 26 guldbilder och 25 semantiska träd för Hopp och Dockor är gjorda om. Det enda som skiljer är
  budgetandelen på raden nederst och därmed radens bredd; varje ritsteg i övrigt är detsamma.

## Granskning 0031 och vad den ändrade

En oberoende agent granskade avgiften, bildkanten och provbygget för Windows
(`docs/reviews/0031-avgift-bildkant-windows.md`). Inget måste rättas före sammanslagning; det som
borde rättas är rättat:

1. **Bildkanten gällde inte en bild i rutans egen form.** En bild 300 × 200 i en ruta 100 bred
   och 100 · 200 / 300 hög tappade fortfarande sin första kolumn med kanten på en pixelmitt,
   eftersom de två kvoterna skiljer sig i sista siffran. Nu täcker en axel rutan exakt när det den
   ritar ligger inom avrundning av den (åtta enheter i sista siffran, minst en tusendels pixel).
   Testet sveper bilder i sju former, och ett nytt test håller M3-rastreraren till samma vittnen.
   Ingen guldbild ändrades.
2. **Avgiften begränsar ett anrop, inte en bild.** En lista som öppnas i `vy_event` står öppen över
   flera anrop med var sin budget, och med 8 per byte kunde en bild nå skalets tak på 64 MB med
   åtta anrop, eller sexton med banor, vars byte debiteras både in och ut. SPEC-9.3.2 säger nu att en bilds display list är högst 32 MB; ett ritsteg som
   skulle gå förbi det är `E_DL_FULL`, och skalets tak är detsamma. Ingen sida som håller sin
   budget kommer i närheten: en bild inom 8 ms skriver omkring en megabyte.
3. **Startfilen i provbygget** kunde säga att grafikkortet ritade fast klienten sedan gick över
   till processorn; nu läser den det först. Klienten länkar C-körtiden statiskt, så att den startar
   på en dator utan Microsofts Visual C++-paket. Varje `findstr` söker en sträng, och ett test i
   `vy-shell` håller strängarna till de rader klienten skriver. Arbetsflödet prövar nu på Windows
   att ett fönsterprogram skriver till en omdirigerad stderr och att en `.cmd` väntar på det, och
   vad filen säger för fem sorters loggar.
4. **Provbygget byggs inte vid varje push**, bara för hand eller när det självt ändras, och sparas
   i 14 dagar.
5. **Klipp** prövas nu också i testet av vad ritande kostar.
6. **Gamla tal** i `conformance/README.md`, Hopps moduldokumentation och en testkommentar är
   rättade, och den dyraste bilden på Dockors nivå 6 är 3,20 M.

Granskaren läste sedan rättningarna (uppföljningen på granskningssidan). Det som återstod är
också gjort: `dl_sprite` frågar om listan har plats före resursen, i den ordning SPEC-D.2.2 ger;
testerna för bildkanten fälls nu också om toleransen görs för stor eller om bara den senare delen
av rättningen i M3-rastreraren tas bort; testet vid 32 MB har en `quadTo`; och meningen om
glittret säger var dess del håller emot.

**Öppet:** den släppta klienten för Windows länkar fortfarande C-körtiden dynamiskt
(`release.yml`, `tools/build_release.sh`), så den startar inte på en dator utan Microsofts
Visual C++-paket. Provbygget gör det inte längre. Att ändra releasebygget rör de reproducerbara
byggena och görs i ett eget steg.

Det granskaren inte kunde pröva, och inte heller byggagenten, var startfilen och GL-vägen på
ägarens dator. Ägaren har sedan kört provbygget: startfilen sade att grafikkortet ritade sprites,
och klientens rad bekräftar det (NVIDIA GeForce RTX 2080 Ti, `docs/notes/abi-1.1.md`).

