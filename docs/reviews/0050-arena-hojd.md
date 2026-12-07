# PR #50 – Arena: hopp, duck, banor med höjd och mänskliga figurer

Granskad i två omgångar på grenen `arena-hojd`: först `e85fa84..90c7469`, sedan författarens
rättningar av fynd 1–3 i `095d343`. Jag skrev inte koden. Mina tester ligger i
`modules/arena/rules/src/review.rs` och sist i `modules/arena/src/tests.rs`.

**Vad ändrades.** Arenas värld har fått höjd: figurer hoppar en meter, duckar, går uppför trappor
och faller, på tre nya banor, och sidan ritar figurer med leder, hus med fönster och bara de ytor
som syns. Reglerna är fortfarande ett steg per millisekund, och motorn hoppar över sträckor av
likadana steg.

**Spec-id som berörs.** Inga. `git diff` är tom för `SPEC.md`, `docs/SPEC-fryst.txt`, ABI-listorna,
`modules/hopp`, 3D-facit och hela `crates/` utom två rader i ett test (`vy-room/tests/arena.rs`).

**Risk.** Det gäller en exempelsida, inte klienten. Efter rättningarna återstår två saker:
1. *En egen klient kan fortfarande göra sig svår att träffa*, nu genom att byta vapen i tät följd
   (fynd 3). Felet fanns i v0.5.0 och är mindre nu, inte större.
2. *På Ruinen syns den andra gården i toppen av ett hopp från ett block på gården* (fynd 6).

Det jag försökte fälla och inte kunde: motorn ger samma läge som definitionen, ingen figur hamnar i
en låda, under golvet, utanför banan eller högre än ett hopp och ett trappsteg tar den, och ett hopp
i frysfasen, i luften eller av en utslagen ger ingenting.

**Bevis.** På `095d343` med mina tester: 11 + 29 gröna i `modules/arena`, två ignorerade och röda
(fynd 3 och 6). Konformansen för Arena: 6 av 6, 0,000 % avvikelse, dyraste frame 50 % av bränslet,
rasterisering 28–57 %. Sex guldbilder är nya eller ändrade, eftersom banorna och figurerna är nya.
`cargo test -p vy-room --test arena`: 6 av 6, tio sekunder kostar 21,8 av 100 miljoner bränsle.
- *Motorn mot definitionen.* 1,9 miljoner steg på de tre banorna, omkring 2 500 uppställningar där
  höjderna ligger precis på gränsen, och hela rum i 48 sekunder per bana där varje figur varje
  millisekund hålls mot en skugga som bara tar steg. Allt lika.
- *Planterade fel* (första omgången). 21 i reglerna. Författarens tester fångade 14. Tre gick igenom
  dem och fångas av mina: hopp i frysfasen, hopp av en utslagen, och en förflyttning som når förbi
  det rummet redan avgjort. Fyra gick igenom båda: två ändrar inget svar, och två är gränser en
  enhet fel som inget av proven träffar. Sex i `models::solids`: mitt test fångar alla.
- *Dolda ytor.* Varje ruta på varje sida av varje låda på de tre banorna: ritad om och bara om
  punkten strax utanför är fri. Ingen synlig yta saknas.
- *Budget* (första omgången). Nio figurer 1,5 meter framför ögat från 480 utsiktspunkter: som mest
  66, 69 och 76 % på Hamnen, Kvarteret och Ruinen i 1280 × 800.
- *Grindarna.* Körningen på `90c7469` stördes av mina planterade fel i samma arbetskopia: ett steg
  föll av det, och är grönt ensamt på ren kopia. `modtests` föll då för modulerna efter `hopp3d`,
  vilket jag inte har utrett. I andra omgången planterade jag ingenting.

**Nya beroenden.** Inga. `make_textures.py` och `tools/arena_cases.py` använder bara Pythons
standardbibliotek.

**Hotbild.** Oförändrad. Ingen ny import, inget i klienten.

**Rekommendation.** Merge när grindarna är gröna på den här commiten. Fynd 1 och 2 är rättade och
håller. Fynd 3 är rättat för förflyttningar men inte för vapenbyten, och fynd 6 är nytt; båda bör
rättas men hindrar inte. Ingen människa har spelat den här versionen.

## Fynd

**1. På Hamnen syntes den andra gården från ett hopp eller en låda – rättat i `095d343`.**
Containerraden har en andra våning hela vägen, också över utgångarna. Prövat: ögat hos en figur som
står eller är i toppen av ett hopp på varje höjd den kan stå på i gården (från en låda är ögat 3,8
meter upp) ser inget huvud i den andra gården, på Hamnen och Kvarteret. De tre utgångarna går att gå
igenom stående och hoppande, och bottarna hittar ut.

**2. En bot gick fram och tillbaka vid en trappa – rättat i `095d343`.** Vägen tar sikte längre fram
bara över plan mark, och boten bestämmer sig på nytt när den är framme. Författaren ändrade min
vandrare så att den gör likadant. Det är hederligt: den räknar som `bot.rs` gör, med samma golv på
80 ms och samma fart. Alla vandringar kommer nu fram på alla tre banorna, också i jämn takt, och de
i bottarnas egen takt inom 25 sekunder. Undantaget som Ruinen hade i mitt test är borta.

**3. Rummet glömde var en figur var – rättat för förflyttningar, inte för vapenbyten. Bör rättas.**
En förflyttning som skulle tränga en bana yngre än 400 ms ur minnet tas inte. Det håller mot
förflyttningar av alla slag, med stämplar bakåt och framåt, hopp och duck. En hederlig spelare
märker det inte: med en ny riktning var 30:e ms och en tangent var 32:a nekas ingen förflyttning,
och det krävs omkring 65 i sekunden. Men ett vapenbyte sparar också en bana, utan samma spärr. Kniv
och pistol omväxlande 24 gånger med några ms emellan, och rummets äldsta bana är 47 ms gammal: ett
skott stämplat 400 ms bakåt prövas upp till 1,8 meter fel. Figuren kan inte skjuta under tiden, men
den kan korsa öppen mark. Test: `review_a_full_memory_…_when_weapons_are_taken_in_turn` (ignorerat).

**4. Sidans egen figur är inte alltid rummets – kan.** Utan tapp och upp till 90 ms åt varje håll är
den det till enheten vid minst 98 % av frågorna, och annars som mest 13 cm fel. Med 150 ms åt varje
håll skiljer de sig vid fyra frågor av tio, upp till 0,4 meter, och efter en tappad fråga upp till
två meter. Stillastående är de alltid lika.

**5. Smått – kan.** Musens känslighet sparas inte mellan besök. Ett hopp som trycks i frysfasens
sista ögonblick tar rummet när rundan börjar, men sidan visar det först med nästa svar.

**6. På Ruinen syns den andra gården i ett hopp från ett block – nytt, bör rättas.** Muren framför
gården är 2,8–3,5 meter och blocken på gården 1,2. I toppen av ett hopp från ett block är ögat på
3,8 meter och ser huvudet på en stående i 7 % av den andra gårdens platser, ingen av dem en
startplats. Det varar en kvarts sekund, och skott i luften sprider mycket. Det var så också före
rättningen; mitt första prov hoppade inte från blocken. Test: `review_ruinen_s_yards_…` (ignorerat).

## Vad jag inte prövade

Hur det känns och ser ut i rörelse, med mus och över ett nät. `rig.rs` och `three.rs` läste jag
inte. Sökningen efter platser man inte kommer loss från (ingen funnen i första omgången) och
budgetprovet med nio figurer är inte omgjorda efter den nya containerraden.
