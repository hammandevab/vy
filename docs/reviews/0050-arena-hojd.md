# PR #50 – Arena: hopp, duck, banor med höjd och mänskliga figurer

Granskad i tre omgångar på grenen `arena-hojd`: först `e85fa84..90c7469`, sedan författarens
rättningar i `095d343` (fynd 1–3) och `ba99b69` (fynd 3 och 6). Jag skrev inte koden. Mina tester ligger i
`modules/arena/rules/src/review.rs` och sist i `modules/arena/src/tests.rs`.

**Vad ändrades.** Arenas värld har fått höjd: figurer hoppar en meter, duckar, går uppför trappor
och faller, på tre nya banor, och sidan ritar figurer med leder, hus med fönster och bara de ytor
som syns. Reglerna är fortfarande ett steg per millisekund, och motorn hoppar över sträckor av
likadana steg.

**Spec-id som berörs.** Inga. `git diff` är tom för `SPEC.md`, `docs/SPEC-fryst.txt`, ABI-listorna,
`modules/hopp`, 3D-facit och hela `crates/` utom två rader i ett test (`vy-room/tests/arena.rs`).

**Risk.** Det gäller en exempelsida, inte klienten. Efter rättningarna återstår en sak: en egen
klient med prickskyttegeväret kan en gång per omladdning göra sig svår att träffa en knapp halv
sekund (fynd 3). Felet fanns i v0.5.0 i mycket större form.

Det jag försökte fälla och inte kunde: motorn ger samma läge som definitionen, ingen figur hamnar i
en låda, under golvet, utanför banan eller högre än ett hopp och ett trappsteg tar den, och ett hopp
i frysfasen, i luften eller av en utslagen ger ingenting.

**Bevis.** På `ba99b69` med mina tester: 11 + 31 gröna i `modules/arena`, ett ignorerat och rött
(fynd 3). Konformansen för Arena: 6 av 6, 0,000 % avvikelse, dyraste frame 49 % av bränslet,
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
  vilket jag inte har utrett. I andra och tredje omgången planterade jag ingenting.

**Nya beroenden.** Inga. `make_textures.py` och `tools/arena_cases.py` använder bara Pythons
standardbibliotek.

**Hotbild.** Oförändrad. Ingen ny import, inget i klienten.

**Rekommendation.** Merge när grindarna är gröna på den här commiten. Fynd 1, 2 och 6 är rättade
och håller. Fynd 3 är rättat så när som på en smal väg, som bör stängas men inte hindrar. Ingen
människa har spelat den här versionen.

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

**3. Rummet glömde var en figur var – rättat i `095d343` och `ba99b69` så när som på en väg. Bör
rättas.** Rummet tar inte en förflyttning, ett vapenbyte, ett sikte eller ett köp som skulle tränga
en bana yngre än 400 ms ur figurens minne (`State::remembers_after`). Det håller mot förflyttningar
av alla slag och mot vapenbyten i tät följd. En hederlig spelare märker det inte: med en ny riktning
var 30:e ms och en tangent var 32:a nekas ingen förflyttning. Kvar är omladdningen: med siktet uppe
fäller den ned siktet och sparar en bana utan spärr (`State::reload`). Har figuren fyllt minnet med
förflyttningar tills rummet nekar, tränger den banan ut den sista äldre, och rummets äldsta bana är
40 ms gammal. Det kräver prickskyttegeväret med ett skott avlossat och går en gång per omladdning.
Spärren bör sitta där banan sparas (`remember`), så att ingen väg blir över. Test:
`review_a_full_memory_…_after_a_reload_with_the_scope_up` (ignorerat).

**4. Sidans egen figur är inte alltid rummets – kan.** Utan tapp och upp till 90 ms åt varje håll är
den det till enheten vid minst 98 % av frågorna, och annars som mest 13 cm fel. Med 150 ms åt varje
håll skiljer de sig vid fyra frågor av tio, upp till 0,4 meter, och efter en tappad fråga upp till
två meter. Stillastående är de alltid lika.

**5. Smått – kan.** Musens känslighet sparas inte mellan besök. Ett hopp som trycks i frysfasens
sista ögonblick tar rummet när rundan börjar, men sidan visar det först med nästa svar.

**6. På Ruinen syntes den andra gården i ett hopp från ett block – rättat i `ba99b69`.** Muren
framför gården var 2,8–3,5 meter och är nu 4,0–4,5; ögat i toppen av ett hopp från ett block är på
3,8. Mitt prov av varje höjd och hopp är grönt på alla tre banorna.

## Vad jag inte prövade

Hur det känns och ser ut i rörelse, med mus och över ett nät. `rig.rs` och `three.rs` läste jag
inte. Sökningen efter platser man inte kommer loss från (ingen funnen i första omgången) och
budgetprovet med nio figurer är inte omgjorda efter den nya containerraden.

## Efter granskningen (författarens anteckning)

Granskaren har inte sett den sista commiten. Den gör det granskaren föreslog för resten av fynd 3:
spärren sitter nu också där banan sparas (`State::remember`). När minnet är fullt av färska banor
och rummet självt måste börja en ny, som när en omladdning fäller ned siktet, får den nyaste banan
ge plats och inte den äldsta. Var figuren var 400 ms bakåt är då fortfarande känt. Granskarens prov
`review_a_full_memory_…_after_a_reload_with_the_scope_up` är inte längre ignorerat och är grönt, så
`modules/arena` har 11 + 32 gröna tester och inget ignorerat. Grindarna är körda på den commiten.

