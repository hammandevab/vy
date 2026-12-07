# PR #50 – Arena: hopp, duck, banor med höjd och mänskliga figurer

Granskad: `e85fa84..90c7469` på grenen `arena-hojd` (två commits). Jag skrev inte koden. Mina tester
ligger i `modules/arena/rules/src/review.rs` och sist i `modules/arena/src/tests.rs`.

**Vad ändrades.** Arenas värld har fått höjd: figurer hoppar en meter, duckar, går uppför trappor
och faller, på tre nya banor, och sidan ritar figurer med leder, hus med fönster och bara de ytor
som syns. Reglerna är fortfarande ett steg per millisekund, och motorn hoppar över sträckor av
likadana steg.

**Spec-id som berörs.** Inga. `git diff` är tom för `SPEC.md`, `docs/SPEC-fryst.txt`, ABI-listorna,
`modules/hopp`, 3D-facit och hela `crates/` utom två rader i ett test (`vy-room/tests/arena.rs`).

**Risk.** Det gäller en exempelsida, inte klienten. Tre saker kan gå fel för den som spelar:
1. *På Hamnen ser man in i motståndarens gård* genom att hoppa eller ställa sig på en av gårdens
   lådor (fynd 1). Ägaren bad om banor där man inte blir beskjuten från start, och texten lovar det.
2. *En bot kan gå fram och tillbaka vid en trappa* i stället för att komma fram (fynd 2).
3. *En egen klient kan få andras skott att missa* genom att skicka många förflyttningar (fynd 3).
   Det felet fanns redan i v0.5.0.

Det jag försökte fälla och inte kunde: motorn ger samma läge som definitionen, ingen figur hamnar i
en låda, under golvet, utanför banan eller högre än ett hopp och ett trappsteg tar den, och ett hopp
i frysfasen, i luften eller av en utslagen ger ingenting.

**Bevis.** Författarens tester och mina är gröna i `modules/arena` (9 + 23; tre av mina är
ignorerade och röda, de är fynden). Konformansen för Arena: 6 av 6, 0,000 % avvikelse, dyraste frame
52 % av bränslet, rasterisering 28–57 %. Sex guldbilder är nya eller ändrade, eftersom banorna och
figurerna är nya. `cargo test -p vy-room --test arena`: 6 av 6, tio sekunder kostar 24,1 av 100
miljoner bränsle.
- *Motorn mot definitionen.* 1,9 miljoner steg på de tre banorna, omkring 2 500 uppställningar där
  höjderna ligger precis på gränsen, och hela rum i 48 sekunder per bana där varje figur varje
  millisekund hålls mot en skugga som bara tar steg. Allt lika.
- *Planterade fel.* 21 i reglerna. Författarens tester fångade 14. Tre gick igenom dem och fångas av
  mina: hopp i frysfasen, hopp av en utslagen, och en förflyttning som når förbi det rummet redan
  avgjort. Fyra gick igenom båda: två ändrar inget svar, och två är gränser en enhet fel som inget
  av proven träffar. Sex i `models::solids`: inget enhetstest fanns, mitt fångar alla (guldbilderna
  prövade jag inte mot dem).
- *Dolda ytor.* Varje ruta på varje sida av varje låda på de tre banorna: ritad om och bara om
  punkten strax utanför är fri. Ingen synlig yta saknas.
- *Budget.* Nio figurer 1,5 meter framför ögat från 480 utsiktspunkter: som mest 66, 69 och 76 % på
  Hamnen, Kvarteret och Ruinen. I den vy jag jämförde lägger figurerna till omkring tio
  procentenheter. Risken att bilden kapas är liten i 1280 × 800; 1600 × 1000 och 800 × 600 prövade
  jag i ett fall var (49 %).
- *Grindarna* kördes på `90c7469` av grindskriptet. Två steg föll. `test-vy-cli-conformance` föll
  för att mina planterade fel låg i samma arbetskopia just då; ensamt på ren kopia är testet grönt.
  `modtests` föll för alla moduler efter `hopp3d` (Arena gick igenom); det har jag inte utrett.
  **Kör om grindarna på den nya commiten.**

**Nya beroenden.** Inga. `make_textures.py` och `tools/arena_cases.py` använder bara Pythons
standardbibliotek.

**Hotbild.** Oförändrad. Ingen ny import, inget i klienten.

**Rekommendation.** Merge efter fynd 1 (höj raden eller ändra meningen i texten) och en omkörning av
grindarna. Fynd 2 och 3 bör följa med men hindrar inte. Ingen människa har spelat den här versionen.

## Fynd

**1. På Hamnen syns den andra gården från ett hopp eller en låda – bör rättas före merge.**
`docs/EXEMPEL.md` säger "ingen ser från den ena gården in i den andra: det första skottet faller
tidigast några sekunder in i rundan". Det håller för den som står på marken, på alla tre banorna och
på ett tätare nät än författarens (en halv meter). Men containerraden framför gården är 2,5 meter,
ögat i toppen av ett hopp är på 2,6 och på gårdens lådor på 2,8. På Hamnen ser den som hoppar
huvudet på en stående i 19 % av den andra gårdens platser, och den som står på en låda i 12 %. Ingen
startplats syns. Kvarteret och Ruinen håller. Test: `review_no_one_in_a_yard_sees_…` (ignorerat).

**2. En bot kan gå fram och tillbaka vid en trappa – bör rättas.** Vägen ges tre rutor framåt "över
öppen mark", och en ruta på en trappa räknas som öppen eftersom man alltid kan gå nedför. Den raka
linjen skär trappans hörn, och rutan bredvid leder tillbaka runt. På Ruinen (templets västra trappa)
kom 9 av 2 400 vandringar aldrig fram på 90 sekunder och 25 tog över 30. På Hamnen och Kvarteret kom
alla fram, men den som tänker i jämn takt fastnar också vid torgets trappa på Kvarteret. Test:
`review_no_bot_walks_to_and_fro_at_a_stair` (ignorerat).

**3. Många förflyttningar får rummet att glömma var figuren var – bör rättas, fanns i v0.5.0.**
Varje förflyttning sparas som en bana, och figuren minns 24. Trettio förflyttningar på 30 ms räcker:
frågat om 300 ms bakåt svarar rummet 1,3 meter fel, och ett skott som siktade rätt missar. Test:
`review_a_figure_s_past_is_not_forgotten_…` (ignorerat).

**4. Sidans egen figur är inte alltid rummets – kan.** Över ett nät utan tapp och upp till 90 ms åt
varje håll är den det till enheten vid minst 98 % av frågorna, och annars som mest 13 cm fel: i
luften börjar sidan en förflyttning eller ett hopp några tiotal ms senare än rummet. Med 150 ms åt
varje håll skiljer de sig vid fyra frågor av tio, upp till 0,4 meter, och efter en tappad fråga upp
till två meter. Stillastående är de alltid lika. Författarens test jämför bara en gång, i slutet.

**5. Smått – kan.** Musens känslighet sparas inte mellan besök, eftersom sidan inte har `storage`.
Ett hopp som trycks under frysfasens sista ögonblick tar rummet när rundan börjar, men sidan visar
det först med nästa svar. En duckande figurs huvud når 3 cm över dess höjd mot lådor (1,28 mot
1,25).

**6. Rättat direkt.** Farten är 4–5 m/s, inte 4,3–5 (prickskyttegeväret ger 4,0). Tio sekunder
kostar omkring 24 miljoner bränsle, inte 23. Ett stycke om mina tester i
`docs/multiplayer/README.md`.

## Vad jag inte prövade

Hur det känns och ser ut i rörelse, med mus och över ett nät. `rig.rs` (figurens leder) och
`three.rs` läste jag inte, och knapparna för känsligheten och "Huvudskott!" bara som kod. Av
guldbilderna såg jag en. Sökningen efter platser man inte kommer loss från (ingen funnen bland 32
000–39 000 platser per bana) tar 35 sekunder och är inte incheckad.
