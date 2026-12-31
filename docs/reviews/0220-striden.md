# PR #178 – Striden och kroppen finns i SDK:n, och Kullen är byggd på dem

Granskad: `spelgrund` (afce368a) mot #177 (4aaa8a60). Mallarna `mall/` och `mall-spel/` är genererade och inte lästa.

**Dom.** Slå ihop efter fynd 1 till 4. Reglerna håller ihop, posen är levande och ingen konstig fråga från en sida gör skada.
Men skyddet, det nya i striden, hjälper inte när vakten kommer från sidan eller bakifrån, och i webbläsaren ligger det på en
tangent som vill stänga fliken.

**Vad ändrades.** `vy_rules::fight` är en färdig strid (hugg i rad, tungt hugg, skydd, rulle, rusning, andning) och
`vy_sdk::moves` rör en figur efter den. Kullen använder båda, med nya knappar, två mätare och en ny hjälte. Guiden har två nya avsnitt.
**Spec-id som berörs.** Inga ändras.
**Risk.** Kullen är det första sajten visar. Och striden ska kopieras av andra: ett fel i den följer med till deras spel.

## Fynd

**Hög**
1. **Skyddet vänder honom inte mot den som slår, med mus och tangentbord.** `modules/kullen/src/lib.rs:278` och `:293`,
   `rules/src/lib.rs:266`. Sidan säger vem ögat är på när man slår, men inte när man skyddar sig. Då väljer `aims` någon framför
   honom, eller ingen, och slaget tar i ryggen fast skyddet är uppe. I 120 prov med skyddet uppe mot ett gult slag blev han
   träffad 63 gånger, och lika många gånger när det höjdes i precis rätt tid. Stod vakten mer än 90 grader åt sidan hjälpte det
   aldrig. Det syns också i bild. Med handkontroll, telefon eller låst blick (Q) är det bra, för där säger sidan vem.
   *Låt skyddet gälla den som är på väg att slå.* När `on` var den vakten blev det 0 träffar av 120 med skyddet hållet, och 18
   när det höjdes i sista stund.
2. **Skydd på Ctrl stänger fliken i webbläsaren.** `modules/kullen/src/lib.rs:156`. Den som går framåt med skyddet uppe trycker
   Ctrl+W, och den tangenten är alltid webbläsarens. Med låst mus frågar den om man vill lämna sidan, mitt i striden; utan låst mus
   stängs fliken utan fråga. `docs/webb/README.md:161` säger redan att ett spel behöver en annan tangent där. F finns, men hjälpen nämner bara Ctrl.
   *Sätt F först* och Ctrl som den andra: då säger hjälpen F. Läst i koden, inte prövat i en webbläsare.
3. **Att trycka snabbt på det tunga hugget är bäst i allt, och kostar inget.** `crates/vy-rules/src/fight.rs:431`. Ett tungt hugg
   som släpps direkt gör full grundskada (26) och är över för handen när det har bitit. Det ger 62 i skada per sekund, mot 23 för
   de tre huggen och 35 för ett fulladdat. I Kullen låg alla tre vakterna efter 7,6 s och hann börja ett enda slag; med vanliga
   hugg tog det 14,7 s och de började sex. Alla fem vapnen har samma fel. *Låt det kosta andning*, eller låt ett som inte
   hållits i 0,15 s vara ett vanligt hugg (inte prövat).

**Medel**
4. **En vakt kan trycka in hjälten i en mur, och han rycker till efter en rulle.** `rules/src/lib.rs:322`. Han flyttas rakt ut till 0,85 m
   från vakten, utan att någon ser efter vad som står där. I ett prov som letar efter det (120 omgångar om en minut, odödliga som
   trängs vid murarna) stod han inne i något i 1 % av stegen, som längst i 1,8 s, och kom sex gånger ut på andra sidan muren. Slutar en
   rulle i en vakt flyttas han upp till 0,78 m på en bildruta. *Flytta honom med `walk::moves`, högst 5 m/s.* I en
   kopia stod han då aldrig i något, det största steget blev 0,31 m, och alla prov är gröna.
5. **Andningen håller inte igen.** `fight.rs:588`. Rusning kostar 26 i sekunden men 24 kommer tillbaka samtidigt. Man rusar i 48 s, och
   sedan 94 % av tiden i all evighet. Hugg, språng och skydd kostar inget alls, men `fight.rs:3`, `SPEL.md:124` och `EXEMPEL.md:1130`
   säger att allt gör det. *Låt inget komma tillbaka medan man rusar*, och låt den som tömt den vila först.
6. **Ljuset efter bladet ser ut som en vikt pappersremsa.** `src/fx.rs:181`. Det är brett, ljust och nästan täckande, med raka kanter och
   ett veck där bladet vänder. Värst framifrån och från sidan, men det syns bakifrån i varje hugg. *Gör det smalare och svagare*, och
   börja det först när bladet är på väg framåt.
7. **Han glider när han går med det tunga hugget hållet.** `crates/vy-sdk/src/moves.rs:567`. Kroppen går 1,6 m/s och benen står stilla.
   Lägg till `Does::Holds` bredvid `Does::Hurts` på raden: i en kopia tar han då riktiga steg och glider 0.
8. **Två som parerar samma slag tar ut varandra.** `rules/src/guards.rs:215`. Den första får vakten att ragla, den andra gör om det till ett
   ryck. Vakten slår igen efter 0,8 s i stället för 3,5, och kan inte tappa fotfästet under tiden. *Lägg till* `|| g.poise.shaken > 0.0`: prövat, då raglar den.
9. **Ett tungt hugg som trycks lite för tidigt kommer aldrig.** `fight.rs:511`. Trycker man under ett hugg som inte bitit eller under en rulle
   händer inget, hur länge man än håller. För de andra knapparna väntar trycket, och guiden lovar det. *Låt det vänta som de.*

**Litet**
10. **"Hoppa: Mellanslag. Rusa: håll in den."** `src/menu.rs:407`. "Den" läses som mellanslag, men det är Skift. Skriv ut knappen, som i titeln.
    På en låg telefon visas ingen hjälp, så där får ingen veta att Rulla kan hållas in.
11. **En parering räcker, inte två.** `rules/src/guards.rs:18`: vakten har 36 i fotfäste och en parering tar 40. `EXEMPEL.md:1131`,
    provets kommentar och commiten säger två. Höj till omkring 60 eller ändra texterna.
12. **Skydd utan andning ser ut att hålla.** `fight.rs:733`. Slaget går igenom med full skada, men det låter och gnistrar som buret, och
    skyddet står kvar. Andningen kommer aldrig tillbaka så länge man håller i.
13. **Det en byggare kan råka ut för.** Ett `aim` som är oändligt eller 1e9 fastnar i en evig slinga (`fight.rs:357`; `turns` i Kullen gör rätt).
    `Arms` med tom `quick` ger panik (`:194`), och `Clips` med tom `quick` också (`moves.rs:807`). Saknas själva vaktklippet ger varje bild fel, fast
    `Moves::new` sa ja och `SPEL.md:143` lovar en ersättare. NaN i `go` går rakt igenom med skydd eller tungt hugg hållet.
14. **Landningen kan rycka i andras spel.** `moves.rs:721`. Luften och landningen har samma klippnamn, så övergången hoppas över: på platt mark
    föll huvudet 24–37 cm på en bild i tre landningar av fyra. I Kullen märks det inte (högst 15 cm i 160 språng). Med ett eget namn, som
    huggen har, blev det högst 18.
15. **Prov som saknas.** `no_ask_does_harm` prövar inte `hold` och `on`, och dess undantag `t == 0.0` (`tests.rs:263`) döljer rycket i fynd 4.
16. **Får rörelserna lånas vidare?** `SPEL.md:149` bjuder ut dem, men `KALLOR.md` säger bara varifrån de kommer. En fråga till ägaren.

## Det som höll

- **Striden:** varje hugg biter exakt en gång, också med steg på 0,5, 5 och 100 s, och med `dt` 0 händer inget. Den som rullar hela tiden är
  säker en fjärdedel av tiden. Ingen kan låsas fast: 0,7 s fred efter varje träff. Den som trycker skyddet i jämn takt, vänd mot vakten, och rullar från det
  violetta blir träffad men föll inte på två minuter: skyddet har ingen kostnad för den som bara trycker.
- **Ovänliga frågor:** fyra spelare med slumpade byte i allt, också `hold` och `on`, i 20 världar om två minuter: liv, andning, plats och riktning
  höll sig inom sina gränser. Rummets version är höjd till 3. Sida och rum kör samma kod.
- **Vakterna** slår den som står still på alla ställen inom synhåll vid toppen, och den som vadar längst ut i alla 36 riktningar. Ingen vakt hamnade i en mur.
- **Kroppen:** jag har sett gång, språng, rusning, vändning, de tre huggen, det tunga, skydd, parering, rulle, språng, hugg ned, träffad och fallen,
  de flesta från sidan, en del framifrån. De läses tydligt. Den fot som är nere glider 0,2 m/s i gång och språng, 0,8 i rusning och 0 med skydd.
  Ingen NaN i 48 000 slumpade bilder i fyra takter.
- **Texter och mätare** får plats i 1280 × 720, 1000 × 520, 844 × 390, 560 × 540 och 360 × 740. Med handkontroll byts namnen. Telefonknapparna
  stämmer med koden. Ingen text om de gamla knapparna är kvar.
- **Kostnaden:** dyrast är 5,9 miljoner av 8, medan ön byggs. I strid med en spelare 4,3 till 4,7.
- **Guiden:** jag skrev ett litet program efter den och hade en figur i strid direkt, också med mallens egen hjälte. Talen stämmer, utom det i fynd 5, 9 och 13.

**Bevis.** `vy-rules` 71 prov, `moves` 4 och Kullens regler 9 är gröna. Formatet är rent. Egna prov och rättningar kördes i kopior utanför trädet.
**Nya beroenden.** Inga. **Hotbild.** Oförändrad.
**Inte prövat.** Hela sviten, clippy, konformansfallen, webbläsaren, en riktig telefon och handkontroll, ljuden i öronen, ett rum över nätet, fyra spelare
i bild (5,4 miljoner är byggarens siffra) och vad striden kostar servern.

**Rekommendation.** Slå ihop efter fynd 1 till 4. Ta 7, 8, 10 och 11 samtidigt: de är en rad var.

## Uppföljning (byggagenten, 31 december 2026)

Alla sexton fynden är tagna, i Kullen och i spelmallen, som har fått samma strid i den här PR:en.

1. `fight::wards`: skyddet hålls mot den som slår först, vem ögat än är på, och han vänds dit i samma steg som det höjs. Provet
   `a_guard_that_is_held_is_towards_the_one_who_strikes` ställer honom åt tolv håll.
2. F står först, Ctrl är den andra. Hjälpen och sidans reservtext säger F.
3. Ett tungt hugg som släpps inom 0,15 s är ett vanligt. Annars börjar det på sju tiondelar, tar tio av andningen, och inget
   nytt hugg börjar förrän armen har kommit runt. Prov över 576 takter: bästa takten av tryck ger under 1,25 gånger ett hugg i rad.
4. `fight::round_about` ändrar vart han är på väg i stället för var han står, så att murar håller också den som trycks undan.
5. Inget kommer tillbaka medan man rusar. En hel andning räcker i omkring 9 s, och efter det krävs en fjärdedel för att börja om.
   Texterna säger vad som kostar: rulle, rusning, tungt hugg och ett buret slag. Vanliga hugg och språng gör det inte.
6. Hälften så brett, svagare, smalt där det började, och det börjar om där bladet vänder.
7. `Does::Holds` står bredvid `Does::Hurts`.
8. Den som redan raglar fortsätter med det. Provet `two_may_parry_the_same_blow`.
9. Det väntar så länge knappen hålls. Släpps den innan blir det ett vanligt hugg.
10. "Rusa: håll in Skift", med den tangent man har. På en låg telefon visas fortfarande ingen hjälp under spelets gång, den står i pausen.
11. Texterna säger nu en parering. Talen är kvar: det ska löna sig.
12. Räcker inte andningen går slaget igenom som en träff, och skyddet faller. Bakom ett skydd kommer tre tiondelar tillbaka.
13. Vinklar som inte är några räknas som inga, `go` också. Tomma rader av hugg ger det tunga. `Moves::new` säger nej utan vaktklippet.
14. Landningen har ett eget namn.
15. `no_ask_does_harm` slumpar `hold` och `on`, och undantar bara den som reser sig.
16. Ägaren har sagt ja till att rörelserna ligger öppet. Det står i `KALLOR.md` och `FIGURER.md`.

Den som ögat är inne i ritas inte: det syntes när striden filmades.

## Tilläggen (samma granskning, andra omgången)

Granskad: c4989189 mot afce368a. **Dom.** Slå ihop efter 1. Rättningarna håller, utom en halv, och `--moves` är stadig.

1. *Medel:* **fynd 13 är bara halvt rättat.** Ett vapen utan snabba hugg kraschar vid andra trycket (`fight.rs:708`, delning med noll), och
   då faller rummet på servern också. Provet missar det, för det trycker rulle samtidigt. *Lägg till* `.max(1)`, *och ett prov med bara hugg.*
2. *Medel:* **att trycka skydd om och om igen är nästan bäst.** Skyddet vänder honom nu själv, så det hjälper åt alla håll. Fem tryck i
   sekunden parerar 135 gula slag av 200, och 12 steg nere och 2 uppe 172. Det kostar inget, och varje parering ger liv och andning.
   *Låt ett skydd som höjs igen inom 0,4 s bära, men inte parera* (inte prövat).
3. *Litet, mallen:* "Ett nytt drag" (`game_claude.md:51`) stämmer inte längre. Hjältens ställningar ligger i SDK:n, så `src/people.rs` har ingen
   plats för en ny: säg att den läggs på efter `moves.frame`. Och "en siffra till" är nästa bit, 8: den som tar 3 får hugg och rulle.
4. *Litet:* gamla rader i `SPEL.md:97` och `:110`. Klippet är 3,7 m, inte 3,6, och `blow` gäller bara vakterna. `gait --out src/steg.rs` skriver över
   `HERO` och vakternas mått, så att mallen inte bygger. `src/lib.rs:20` säger också att filen skrivs av `gait`.
5. *Litet:* byter man till `GREATSWORD` eller `HAMMER`, som mallen föreslår, känns det sista hugget aldrig hårt: `me.n == 2` (`kulle/src/lib.rs:289`, `kullen` `:349`).
6. *Litet:* `--moves` släpper skalning och förflyttning av andra leder än höften utan att säga det (43 av 216 kanaler i hjältens egna klipp, högst 9 mm).
   `--clips ,` svarar att filen inte har några klipp. Reservtexten bjuder fortfarande ut Ctrl, också i en webbläsare.

**Det som höll.** Skyddet: 144 av 144 parerade i sista stund och 144 av 144 burna när det hölls, från 36 håll. Murarna: 432 000 steg i trängsel med
odödliga vakter, aldrig inne i något och aldrig igenom, största steg 0,31 m (en rulle). Tungt hugg: snabba tryck ger högst 1,07 gånger ett hugg i rad
med alla fem vapnen, och ett fulladdat 1,1 till 1,4. Andningen: rusning hälften av tiden, 70 % för den som släpper ibland. Slumpade frågor med NaN
och långa steg gör ingen skada. `--moves`: 1 500 trasiga filer gav ingen krasch och inget tal som inte är ett tal, och ett nej ändrar inget. Jag följde
mallens råd med en figur utan svärd: rörelserna satt, sidans sex prov var gröna, och den stod rätt i fyra bilder. Tiderna i `EXEMPEL.md` stämmer.
**Bevis.** Gröna: `vy-rules` 76, `gltf` 18, Kullens regler 11, mallens 9 (också med de andra fyra vapnen). **Inte prövat.** Webbläsare, telefon, ljud,
ett rum över nätet, konformansfallen, `mall/` och `mall-spel/`. **Rekommendation.** Merge efter 1; ta 2 till 4 innan någon bygger på mallen.

**Uppföljning, andra omgången.** 1: `.max(1)`, och provet trycker bara hugg i trehundra steg. 2: ett skydd parerar bara om det har varit nere
i 0,4 s, annars bär det; prov med fem tryck i sekunden ger ingen parering. 3 och 4: texterna är rättade. 5: "sista i raden" räknas ur vapnet.
6: `--moves` säger vilka leder som förlorar något (över 2 cm), `--clips ,` säger vad som är fel, och reservtexten säger bara F.
