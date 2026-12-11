# Arena 12: ljuden

Gren `arena-ljud`. Ägaren: "Du gjorde bara musik med nya ljuden men vill ju ha steg och vapenljud,
skott osv. Allt ska vara snyggt kring ljud."

Förut räknade sidan fram sina 35 ljud när den började, ett per frame: ett skott var brus och en ton
i tre lager, ett steg en duns. Nu är de inspelade som musiken: gjorda av `res/make_sounds.py`,
kodade som QOA och avkodade av sidan själv. Inget är nedladdat, och inga av ägarens krediter är
använda; allt är räknat ur tal.

## Vad som hörs

- **Skott.** Lager för varje del: kulans överljudssmäll, mynningens tryckvåg och brus, dunsen som
  faller, vapnets mekanik strax efter (stål mot stål), hylsan som studsar på marken, och byn som
  svarar (tidiga reflexer från husen och en efterklang som dör långsammare i basen). Gevären har
  dessutom ett sent eko från husen längre bort. Varje vapen har sina egna mått (`GUNS`), och två
  eller tre tagningar.
- **Skott på håll.** Längre bort än 32 m spelas ett avlägset skott i stället, i tre slag (lätta
  vapen, gevär, tunga): diskanten borta, mer eko, smällen före resten.
- **Steg efter underlaget.** Gräs (Byn), sand (Ruinen, Borgen), sten och asfalt (de andra banorna,
  murar, tak), trä (golv, lårar, och bottenvåningen i ett hus under dess golv eller tak) och plåt
  (containrar). Fem tagningar var. Landningen efter ett hopp på samma sätt, och hoppet.
- **Det en kula slår i**, efter samma fem; en tagning mot sten och en mot plåt viner av. Ett skott
  som tar slut i luften vid räckviddens slut hörs inte slå i något (förut gjorde det det).
- **En kula som passerar** närmare än 2,5 m från örat viner förbi där den var närmast. Inte den
  som slutar innan den når örat, och inte den som träffar spelaren.
- **Händernas arbete.** En omladdning är en rad ljud över omladdningens tid, efter vapnet:
  magasin ut, in och manteln; pistolens magasin och slid; hagelgevärets fyra patroner och pump;
  prickskyttegevärets och jaktgevärets slutstycke; revolverns trumma och patroner; kulsprutans
  lock, låda och band. Hagelgeväret pumpas och de två med slutstycke dras om efter varje skott.
  Det som återstår tystnar när figuren tar ett annat vapen, slås ut, eller (för andra) när
  rummet säger att omladdningen är över eller avbruten. Andras hörs där de står.
- **Ett vapen i handen** och **ett tomt magasin** är nu två olika ljud (förut samma klick).
- Träff, huvudskott, att bli träffad, köp, rundans början och slut, utslagen, kast, granaterna,
  ringningen, zonerna, ta upp och släppa: nya, i samma anda. Det som säger spelaren något (träff,
  köp, rundan, zonerna, ringningen) spelas alltid i sin egen tonhöjd; resten lite högre eller
  lägre varje gång.

## Hur

- `res/make_sounds.py` gör 64 ljud i 125 tagningar, 75 sekunder vid 24 000 Hz, 0,74 MB som QOA
  (`res/ljud.vyl`). Sidan blir 2,33 MB (1,60 förut). Varje tagning börjar med en tyst QOA-skiva
  (20 prov), så att avkodaren inte börjar med ett klick.
- `sound.rs`: `Bank` läser filen och avkodar en lite i varje lugn frame (fyra frames QOA per frame i
  menyn, två i ett rum), efter den första banans modeller och före musiken, och lämnar varje
  tagning till klienten en gång. `Bank::pick` tar tagningarna i tur, aldrig samma två gånger i rad.
  Allt är avkodat omkring 330 frames efter att sidan öppnats, fem sekunder (förut fyra).
- Klienten låter 32 spelningar låta samtidigt och tystar den som låtit längst för en till
  (SPEC-F.2.6), vilket vore musikens. Sidan räknar sina egna spelningar och hur länge de låter, och
  lämnar plats för musikens: över tre fjärdedelar fullt ger de svaga (långt bort) vika, och vid
  fullt spelas inget nytt.
- Reglerna har tre nya frågor till marken, bara för sidan (rummet och trådformatet är som förut):
  `Ground::underfoot` (vad fötterna står på), `Ground::above` (vad som är över huvudet) och
  `Ground::struck` (vad ett skott slutade i).
- Allt hörs bara i ABI 1.3; ingenting ur 1.4.

## Ljudnivån

Granskning 0051 håller att en eldstrid inte går över vad klienten släpper igenom: spelarens egen
salva med ett vapen som skjuter fort, två andra med samma vapen tre och åtta meter framför, och
stegen. Testet gäller nu fyra vapen (förut två): k-pisten 85 %, karbinen 93 %, kulsprutan 93 %
och automatkarbinen 89 %. Vapnen som skjuter fort är därför något svagare än de andra, och deras
eko kortare.

## Granskarnas tester som ändrats

- 0051, `the_players_own_shot_and_reload_are_heard_once`: omladdningen är nu en rad ljud; testet
  kräver att var och en hörs en gång, i ordning, utan plats, och inte igen från rummet.
- 0051, `steps_come_with_the_feet_and_not_with_the_frames`: "vänster och höger i tur" (två ljud)
  är nu tagningarna i tur; testet kräver att varje steg är gårdens underlag. Det andra kravet (högst
  ett steg per frame, lika många vid 4, 16 och 33 ms) står kvar.
- 0051, `a_firefight_stays_under_the_clients_own_loudness`: varje skott en tagning i tur, och fyra
  vapen i stället för två.
- 0066: antalet ljud klienten håller (50 → tagningarna och musikens 15 delar, 140) och deras byte
  (6,0 → 9,0 MB av de 16 MiB en sida får ha); tiden tills allt är gjort (200–300 → 280–380
  frames, och EXEMPEL.md säger fem sekunder); hur många delar som är kvar att göra efter rundan
  (minst 10 → minst 6, det beror på hur många lugna frames rummet hann få före första varningen);
  och hur många spelningar som låter samtidigt (högst 24 och 12 → under 32, eftersom sidan nu själv
  lämnar plats åt musiken: 23 och 17 med de nya ljuden). `..._leave_fifty_sounds_...` heter nu
  `..._leave_no_more_sounds_...`.

## Tester

`sound.rs`: varje ljud finns i filen och avkodas som när det gjordes, börjar tyst och slutar nära
tyst; banken gör allt och spelar tagningarna i tur; en trasig fil ger inga ljud; underlaget;
omladdningarna i ordning. Reglerna (`tests12.rs`): vad en fot står på och vad ett skott slutade i.
Sidan: steg på gräs, trägolv och övervåning i Byn; ett skott i marken hörs som marken och ett i
himlen inte alls; en kula som viner förbi; omladdningen i tur och avbruten, pumpen efter
hagelgevärets skott; ett skott på håll; sidan lämnar plats för musiken.

Konformans: Arenas 42 fall ritar som förut (ljud ritas inte). Dyraste frame 61 % av budgeten
(`fonsterhopp`, 70 % i Arena 11).

## Inte prövat

- Hur det låter. Jag har inte kunnat lyssna: ljuden är bedömda ur spektrogram, nivåer och tester,
  och ägaren har fått ett prov (`Arena ljudprov 1.mp3`).
- En riktig eldstrid med många spelare: sidans räkning av spelningar är prövad med 40 skott per
  frame i tio frames.
