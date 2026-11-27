# Hopp: ett plattformsspel i 3D som exempelsida

2026-11-27, efter v0.3.0. `modules/hopp`, commits `d326e9b` (sidan) och `dce0983` (guldbilderna).
Ägaren bad om ett enkelt 3D-plattformsspel för att pröva flytet i klienten. Figuren (en liten
robot) och världen (öar i himlen) är sidans egna.

## Varför det ser ut som det gör

- **Fasta steg.** Världen går i steg om 4 ms och en frame spenderar sin tid i hela steg; resten
  sparas till nästa. Samma tangenter vid samma tider ger då samma spel på varje maskin
  (SPEC-2.1.5), en långsam frame kan inte trycka figuren genom ett golv, och vid 60 Hz blir det
  fyra eller fem steg per frame, så rörelsen hackar inte av att stegen och bilderna går i otakt.
- **Ingen djupbuffert.** Värden ritar rektanglar, text och banor. Sidan ordnar hela lådor så att
  de skymda ritas först: av två lådor som ett plan längs en axel skiljer åt kan bara den på
  ögats sida skymma den andra. Av en lådas egna sidor ritas bara de ögat står utanför, och de
  täcker aldrig varandra.
- **Ingen trigonometri.** Kameran lutar med triangeln 8, 15, 17 och vrids aldrig; figuren vänder
  sig med en enhetsvektor. Sidan har en kvadratrot och inget annat.
- **Hoppet.** Hur länge tangenten hålls avgör höjden. Ett tryck upp till 132 ms före landningen
  räknas, och ett upp till 100 ms efter att figuren gått över en kant. Det är vad som får ett
  plattformsspel att kännas rättvist, och det är prövat i `a_jump_forgives_a_little`.
- **Vila.** Före start, i paus och vid fyren begär sidan ingen frame. Dold pausar den.

## Mätt

| | |
| --- | --- |
| Modulen | 34 060 byte |
| En frame i konformansfallen | 0,97–1,26 M bränsle av 8 M (12–16 %) |
| Rasteriseringen i konformansfallen | 2–16 % av sin budget |
| 2 400 frames i 800 × 600, 1600 × 1000 och 2560 × 1440 | dyraste 0,99 M bränsle |
| Ritoperationer per frame genom hela banan | högst 163 |
| Botens spel på världen | 23,0 s till fyren, 12 mynt, 0 fall |
| Botens spel genom sidan, 60 Hz | 1 378 frames |

## Tester

24 i modulen (`modules/hopp/src/tests.rs`), nativt mot SDK:ts mock:

- ögat: kvadratroten, kamerans siktlinje, klippningen, ordningen på lådor;
- världen: stå, springa, hoppets höjd efter hur tangenten hålls, förlåtelsen före och efter,
  en vägg, fall och ny start från flaggan, en plattform som bär, fjädern, ett mynt, och att
  världen går efter steg och inte efter frames;
- banan: varje hopp i rutten är högst tre fjärdedelar av vad figuren når
  (`every_hop_is_within_reach`), inga plattformar överlappar, och en spelare i kod tar sig till
  fyren med alla tolv mynt utan fall, med ordningen kontrollerad var 40:e steg;
- sidan: vila, start, paus, dold, tangenterna före knapparna, BUDGET, smalt fönster, hela spelet
  genom sidans tangenthändelser, och samma spel två gånger med samma display list varje frame.

I `vy-cli`: `spec_5_3_3_hopp_keeps_the_budget_through_a_run`, och fem konformansfall med
guldbilder.

Boten är den enda som har spelat spelet. Den visar att banan går att klara och att mynten sitter
där vägen går. Den säger inget om hur spelet känns.

## På den publika sajten

Sidan begär inga capabilities, så den går fullt ut också i begränsat läge:
`vy://vy-production-d83b.up.railway.app/hopp`. Kontrollerat utifrån efter deployen av `dce0983`:
paketet har giltig signatur och modulen är den som byggs ur `main`.

Sajtens nyckel byttes vid den deployen (`d5ffedc9…` blev `a38d97f2…`): Railway har ingen
`VY_KEY`, så varje bygge signerar med en ny tillfällig nyckel. Det spelar ingen roll på
Railway-adressen, där ingen nyckel kan pinnas, men den måste sättas innan sajten får en egen
domän med DNS-post.

## Inte gjort

- Styrning med pekare eller pekskärm: spelet kräver ett tangentbord.
- Ljud: formatet har inget ljud-API.
- En kamera som går att vrida, fler banor, fiender, sparad bästa tid.
- En plattform som rör sig i höjdled finns inte i banan; reglerna för det (att bäras uppåt, att
  bli knuffad) är därför inte prövade av något test.
