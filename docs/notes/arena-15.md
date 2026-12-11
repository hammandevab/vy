# Arena 15: napalm i butiken och händer som är händer

Gren `arena-15`. Ägaren den 11 december, med testklienten för Arena 14:

1. Napalm går inte att köpa.
2. Händerna ser fulare ut än någonsin, "extremt malplacerat"; de ska inte se ut som att ett
   dagisbarn har målat dem.
3. Äkta genomskinlighet och eld som lyser upp omgivningen: ja, en ny ABI-version (1.5) och en
   motor som är dubbelt så snygg. Den görs i en egen gren.

## Napalm (1)

Butiken sålde granaterna `gear::NADE..=112`, ett tal som stod kvar från när det fanns tre granater;
napalm är 113. Nu säljs `gear::NADE..=gear::LAST_NADE`, och ett test köper varje granat. I
konformansfallen med granater köper spelaren nu också napalm, så att den syns i listan över
granater nere till höger, med sin egen tangent (7): listan visade napalmens tangent som Q, föregående
vapen, eftersom den räknade granaternas tangenter i ordning från spränggranaten och napalmens
kommer efter Q (`keys::act::nade`, granskning 0077). Butiken beskriver napalm som eld och inte som
rök.

## Händerna (2)

Händerna i Arena 14 var rör längs en böjd bana runt ett hål, och från spelarens plats syntes mest
en svart klump och en tumme som gick i en ögla framför greppet. Nu byggs handen som en hand
(`models::hand`):

- handflatan och handryggen från handleden till knogarna, bredare vid knogarna, med handens kant
  vid lillfingret och vecket mellan tummen och pekfingret;
- fyra fingrar med tre ben var, med en verklig hands längder och tjocklekar (`models::FINGERS`),
  böjda i sina tre leder (grader per led, i tabellen) och med en rundad topp (`models::tube`
  avslutar nu ett rör med en halv kula);
- tummen tjock vid roten, där tummens boll sitter, och smalare ut mot toppen, med två leder.

Greppet ligger snett över handflatan, som i en hand: från handens kant vid lillfingret till
pekfingrets rot (`models::GRIP_SLANT`, 0,3). Händerna vrids så att den sneda linjen är greppets
linje, med tummens ände mot greppets topp och framstyckets främre ände (`three::grips`, testet
`a_grip_runs_across_the_palm_as_in_a_hand`). Fingrarnas böjar är anpassade så att de ligger runt
ett grepp lika djupt som en pistols (testet `the_fingers_lie_round_the_grip`).

Två hållningar av samma hand:

- på greppet (`part::HAND`): pekfingret mot avtryckaren, de andra tre runt greppet, och tummen
  runt greppets baksida och fram längs dess andra sida, högt upp mot ramen;
- under framstycket på ett långt vapen (`part::HAND_ON_FORE`, ny del 10): tummen fram längs den
  sida som spelaren ser, och pekfingret runt med de andra.

Kulsprutans hand sitter nu runt kylmantelns mitt och inte under den, så att fingrarna ligger runt
den runda manteln i stället för att sticka upp genom den (granskning 0077), och jaktgevärets på
framstocken.
Karbinen, automatkarbinen och kulsprutan hålls 4 cm längre bak, så att armen når handleden
(granskning 0075:s test `review_0075_the_hands_are_on_their_arms`). Det blå lagets handskar är
ljusare grå (64, 66, 70 i stället för 40, 42, 44), så att handens form syns mot ett mörkt vapen.

Arbetet gjordes med en förhandsvisning av handen och vapnen utanför spelet, från sex håll, och
sedan i spelets egna bilder: `pistoler`, `kulspruta`, `runda`, `granska` och de andra fallen.

## Det som är kvar

- En andra hand på pistolen, som i de flesta spel: vänsterhanden runt högerhandens fingrar, med
  tummarna framåt. Det kräver en tredje hållning och en vänsterarm som når pistolen.
- ABI 1.5: genomskinlighet, ljus från eld, mynningsflammor och smällar, glöd och en ljusmodell
  med filmisk tonkurva (egen gren).
