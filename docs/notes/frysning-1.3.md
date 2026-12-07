# Frysningen av ABI 1.3

Skrivet av byggagenten den 7 december 2026.

## Vad ägaren bad om

Ägaren bad den 6 december om ljud i Arena. Ljud är en ny förmåga hos en sida, alltså en ny
ABI-version: 1.3 (SPEC bilaga F). Han fick ett provbygge för Windows att lyssna på, och skrev den
7 december: "Ser ok ut ... sen vill jag att vi kör så ljudet finns i riktiga vy och inte bara
test." Det är beslutet att frysa bilagan och släppa en klient med den. I samma meddelande bad han
om att ducka med Ctrl i Arena, och om de ändringar i Vy och ABI:t som behövs för det.

En frysning går inte att ta tillbaka. Efter den får bilagan bara tillägg under nya nummer i en ny
bilaga, aldrig rättelser. Därför granskades bilagan tre gånger innan den frystes.

## Granskningen

Granskning 0051 (`docs/reviews/0051-abi-1.3-ljud.md`), skriven av en agent som inte skrev koden,
gjordes i tre omgångar. Den första fann tolv saker, fyra av dem i bilagans text. Den andra fann
att en rättning hade gjort `snd_drop` dyr utan att det debiterades, och att en mening lovade mer
än märket i adressfältet gör. Den tredje, av bilagan som den skulle frysas, fann att meningen om
tangenterna sade fel sak på två ställen. Allt är rättat, och texterna i SPEC-F.3.1 och i slutet
av SPEC-F.2.8 är granskarens egna förslag. De viktigaste ändringarna i bilagan under vägen:

- **Trycket prövas i fönstrets process**, inte bara i flikens (SPEC-F.2.9). En flikprocess som
  tagits över låter inte före ett tryck.
- **Summan av det en sida spelar blir aldrig starkare än klientens egen ljudstyrka**
  (SPEC-F.2.1), och det går att fälla med ett test. Hur stark den är står utanför bilagan.
- **Ljudens id är 1, 2, 3 ...**, och `snd_sample` ger `E_QUOTA` när de är slut (SPEC-F.2.2).
- **En spelning tar slut efter klientens klocka också där ingenting hörs**, i ljudets takt
  (SPEC-F.2.8).
- **En tangent med Ctrl är sidans medan musen är låst**, om samma tangent utan Ctrl är det
  (SPEC-F.3.1). Det kom till för att Ctrl ska kunna ducka: Ctrl+W stänger annars fliken.

## Vad som fryses

Det en sida kan bygga på: importerna `snd_sample`, `snd_drop` och `snd_play` (nummer 39–41) med
sina svar och gränser (SPEC-F.2.1–F.2.9), och regeln om tangenter med Ctrl under muslåset
(SPEC-F.3.1).

Utanför bilagan, och fritt att ändra i en senare klient: vad ett ljud kostar i bränsle
(SPEC-9.3.5), hur ljudet blandas, hur starkt det är, utgången och märkets tider (SPEC-11.3.6), och
vad som gäller för en Ctrl som hålls när låset släpps och för Meta (SPEC-11.3.7). Bilagan hänvisar
till SPEC-11.3.6 och, i SPEC-F.3.1, till SPEC-8.2.4 (kopieringsgesten och inklistringen), så de
två meningarna ska finnas kvar och handla om samma sak.

Arena duckar ännu med C: sidan ändras på grenen `arena-2`, som granskas för sig.

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att ABI 1.3 är fryst sedan v0.6.0, och SPEC-F.1.2 gäller.
- `docs/ABI-1.3.md` är låst till sin SHA-256 (`spec_f_1_2_abi_1_3_listing_is_frozen`), som
  listningarna för 1.0, 1.1 och 1.2.
- `docs/SPEC-fryst.txt` har fjorton nya rader för bilaga F: varje mening, tabellen och hela
  delen. Inga gamla rader är ändrade.
- `an_abi_under_work_is_not_released` räknar 1.3 som fryst.
- Sajten publicerar sidor för 1.3 (`tools/publish_site.sh`), alltså Arena med ljud.
- Arbetsytans version är 0.6.0 (commiten `release: v0.6.0`, med `docs/notes/v0.6.0.md`).

## Det som inte är prövat

**Ljudet på andra datorer än ägarens.** Ägaren har lyssnat på ett provbygge på sin Windows-dator
och sagt att det ser ok ut. Vilket av dagens tre provbyggen det var vet jag inte, och utgången
ändrades mellan dem (`docs/notes/v0.6.0.md`). Ingen har hört det på Linux, och på Mac spelar
klienten ingenting än. Allt som kan gå fel där ligger i utgången (SPEC-11.3.6), utanför bilagan.

**Ctrl under låset med en riktig mus och ett riktigt tangentbord.** Regeln kom till samma dag som
frysningen och är prövad i huvudprocessen med en sida som loggar sina tangenter, inte av en
människa. Det som fönstret gör (vilka tangenter systemet alls lämnar till klienten) står utanför
bilagan.

**Om en flikprocess som tagits över kan nå ljudenheten genom operativsystemet.** Bilagan lovar
det inte (SPEC-F.2.9 säger bara att en sida inte har någon import som når den). Frågan hör till
den externa sandbox-granskningen (M4, öppen).

## Prestandagrinden

**Grinden är oavgjord, inte passerad.** Byggmaskinen kan varken visa eller utesluta en regression
på 5 %. Ingenting i mätningarna pekar på att klientens kod har blivit långsammare, men en sak har
jag inte kunnat förklara, och den står sist.

**Vad som mättes.** Den 7 december, på byggmaskinen i samma session: klienten från `main` (före)
och klienten från frysningen (efter), var och en med sina egna sidor, i tur och ordning två gånger
med 30 körningar per rad. `vy-cli bench --compare` slutade med fel i båda varven: 17 och 18 rader
låg över gränsen för klienten efter, nio av dem i båda varven.

**Bruset.** Samma klient skiljer sig från sig själv med mellan 0,61 och 1,62 gånger per rad
mellan de två varven. Över alla rader lutar ingenting: medianen för efter delat med före är 1,03 i
första varvet och 0,99 i andra, och klienten efter är långsammare i ungefär hälften av
jämförelserna, både för kompilering och för rasterisering.

**Fyra rader som inte är brus.** Rasteriseringen av fyra sidor var långsammare efter i båda
varven, och där var varje klient överens med sig själv:

| Rad | före, två varv (ms) | efter, två varv (ms) |
| --- | --- | --- |
| `raster.page.hopp` | 7,66 · 6,54 | 9,14 · 8,77 |
| `raster.page.hoppsprite` | 6,23 · 7,47 | 9,11 · 8,66 |
| `raster.page.dockor` | 5,85 · 6,04 | 9,02 · 8,93 |
| `raster.page.sprites` | 1,59 · 1,60 | 2,15 · 2,20 |

Granskaren pekade på det (granskning 0051, tredje uppföljningen, T2), och jag mätte om. Tre saker
kom fram:

1. *Arbetet är detsamma.* De fyra sidorna är byte för byte desamma i båda byggena, deras
   konformansfall är desamma (bara Arenas fall skiljer `main` från frysningen), och ingen rad i
   rasteriseraren (`vy-render`) eller i display-listan (`vy-dl`) är ändrad.
2. *Var för sig går klienterna inte att skilja åt.* Varje rad ensam, fem gånger i tur och ordning
   för varje klient (P50 av 60 körningar):

   | Rad | före (ms) | efter (ms) |
   | --- | --- | --- |
   | `raster.page.hopp` | 12,3 · 10,1 · 5,9 · 5,8 · 8,3 | 10,4 · 10,0 · 7,1 · 9,3 · 7,5 |
   | `raster.page.hoppsprite` | 10,9 · 9,7 · 10,4 · 5,7 · 9,0 | 7,3 · 8,2 · 6,0 · 9,3 · 6,0 |
   | `raster.page.dockor` | 8,1 · 10,5 · 6,5 · 5,7 · 7,0 | 6,4 · 9,4 · 6,1 · 8,6 · 6,0 |
   | `raster.page.sprites` | 1,76 · 2,38 · 1,84 · 1,55 · 2,27 | 1,71 · 2,34 · 1,51 · 1,62 · 1,58 |

   Samma klient ger alltså både 6 och 10 ms för samma arbete, och efter är snabbare än före i
   medianen för tre av de fyra.
3. *De långsamma talen följer sidorna i körningen, inte klienten.* Klienten efter, körd genom
   hela mätningen på sidorna från `main`, gav 6,38, 5,96, 5,87 och 1,55 ms på de fyra raderna:
   samma som klienten före. Det som skiljer körningarna åt är då vad processen har gjort innan
   den kommer till de raderna, och på frysningens gren är det Arena med ljud, som är större och
   kompileras och körs tidigare i samma process.

**Det jag inte har kunnat förklara** är varför det gör senare rader långsammare. Jag prövade att
låsa minnesallokeraren (ingen återlämning till systemet, stora block ur högen): då blev Dockor och
`sprites` lika för båda klienterna, men Hopp och Hopp med sprites blev det inte, så sidfel för
bildens minne är på sin höjd en del av svaret. I klienten körs varje sida i sin egen flikprocess,
så en sidas arbete kommer inte före en annans som i mätningen; men det är ett resonemang, inte en
mätning.

`compile.widgets` var långsammare efter i de två första varven (18 % och 31 %), i en ommätning
(10 %) och med låst allokerare (8 %), men klienten efter på sidorna från `main` var snabbare än
före (94,5 ms mot 104–109). En rad av 26 som lutar åt samma håll några gånger är vad slumpen kan
ge, men jag kan inte utesluta att just den raden har blivit några procent långsammare.

Ommätningarna i punkt 2 och 3 gjordes medan en annan agent arbetade på samma maskin, så de brusar
mer än de två första varven. Rapporterna från mätningarna är inte incheckade; talen här är ur dem.
CI:s jobb `bench` rapporterar mot sin egen baslinje när grenen når `main`.
