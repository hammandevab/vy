# PR #46 – frysningen av ABI 1.1 och v0.4.0

Granskad: `ea3bca6` (`spec:`), `c4fb969` (`vy:`) och `e9f7e43` (`release:`) ovanpå `f9aaff3`, den
lokala grenen `frysning-1.1`, som inte är pushad. Jag skrev inte koden och har inte ändrat något i
arbetskopian.

**I korthet.** Jag fann ingen numrerad mening i bilaga D som säger annat än klienten gör, och
ingenting i tabellerna eller listningen som är fel. Texten kan frysas. Två saker går bara, eller
går sämre, att göra efteråt, och ägaren bör avgöra dem först (fynd 1 och 2). En mening i
releasens notering ska rättas före taggen (fynd 3), och ordningen push, repetition, tagg ska
hållas (fynd 4). Ingen av ägarens två öppna frågor bör hindra.

**Vad ändrades.** `SPEC.md` säger att ABI 1.1 är fryst sedan v0.4.0, med en ny mening SPEC-D.1.2,
och två lås håller det: listningen `docs/ABI-1.1.md` vid sin SHA-256 och varje numrerad mening och
tabell i §5, bilaga A, C och D vid en kontrollsumma i `docs/SPEC-fryst.txt`. Sajten får de fyra
sidorna för 1.1 (24 i allt), och versionen är 0.4.0 i arbetsytan och i 27 låsfiler.

**Spec-id som berörs.** Ny: SPEC-D.1.2. Ändrat utan nummer: statusraden (`SPEC.md:3`) och stycket
i bilaga D:s huvud (`:386`). Lästa mot koden en sista gång: alla 28 meningar i bilaga D. Bilagan
hänvisar till ofrysta SPEC-4.5.1, 5.3.3, 6.1.6, 6.3.1, 6.5.1, 9.3.2, 9.3.3, 9.3.4, 11.3.3 och
11.3.4; alla finns.

**Risk.** Efter släppet kan en mening i bilaga D aldrig rättas, bara få sällskap av en ny under
ett nytt nummer i en senare version. Ett fel drabbar den som skriver sidor mot felkoder och
gränser, den som bygger en andra klient, och ägaren. Ett svagt lås drabbar senare: en ändring i
det frysta som ingen märker.

**Bevis.**

*Läst:* `CLAUDE.md`, mallen, hela `docs/notes/frysning-1.1.md` och hela granskning 0045 med de
två äldre granskningarna. Hela `SPEC.md`. Hela diffen i `ea3bca6`, i
`c4fb969` för `abi_doc.rs`, `release.rs`, `publish_site.sh`, `Dockerfile`, de fyra manifesten,
`CLAUDE.md` och guiderna, och i `e9f7e43` allt utom låsfilerna rad för rad (dem räknade jag).
Mot bilaga D: `vy-abi` (`sprite`, `m3`, `op`, `IMPORTS_1_1`), `vy-dl` rad 100–580 och 655–862,
`host.rs` rad 525–570, 650–700 och 880–1116, all kod utom testerna i `scene3d.rs` (rad 1–1115),
`model.rs` rad 1–192, `raster.rs` rad 56–92, 790–990, 1555–1630, 1925–2035 och 2060–2175.
`release.yml` (portarna och stegens namn), de två andra arbetsflödena kring orden,
`docs/RELEASING.md`, `docs/notes/v0.4.0.md`, `README.md`. Källan vid v0.3.2 för hur en avvisad
modul visas (`shell.rs:1610–1650`, `:2270–2312`, `validate.rs:495–520`).

*Kört:*
- `python3 tools/spec_trace.py`: 177 av 177.
- Ett eget skript som räknar om kontrollsummorna så som testet gör: alla 64 stämmer med grenen.
  De 35 för ABI 1.0 (inte 36, fynd 5) är exakt vad texten i v0.3.0, v0.3.1 och v0.3.2 ger.
  §5, bilaga A och bilaga C är dessutom byte för byte som i v0.3.0 och v0.3.2, hela delarna.
- Ett eget skript som jämför bilaga D:s tabeller med listningen: importerna 33–37 och opkoderna
  0x09–0x0B är lika, och fälten summerar till 28, 173, 72, 72 och 36 byte.
- `sha256sum`: `docs/ABI-1.0.md` `641abd66…` (oförändrad), `docs/ABI-1.1.md` `f46b0853…` (det
  låsta värdet).
- Ett eget skript som läser importerna i de byggda modulerna: `sprites` och `hoppsprite`
  importerar `dl_sprite`, `hopp3d` och `tassar` de fyra för 3D-lagret.
- `bash tools/publish_site.sh --list`: 24 namn. Med `VY_SITE_AHEAD=tassar`: vägrar, som det ska.
- Ett eget skript över låsfilerna: 65 poster för arbetsytans crates, alla 0.4.0, i 27 filer, och
  inget annat är ändrat i dem.
- Efter grindarna, med `CARGO_INCREMENTAL=0`, allt grönt: `vy-cli --lib abi_doc` (5 tester),
  `vy-cli --test release` (7), `vy-dl spec_d_` (6), `vy-runtime spec_d_` (9), `vy-abi spec_d_` (5),
  `vy-render --lib spec_d_` (41), `spec_11_3_4` (1), `spec_9_3_3` (3), `vy-shell --lib spec_4_3_3`
  (1, och 1 ignorerat).

*Inte kört:* hela arbetsytan, fmt, clippy, konformansen och GL-testerna. Dem körde byggagenten på
`e9f7e43`; loggen säger OK för alla 22 steg, och grafikkortets väg under Mesa 0,007–0,010 %.
Jag har inte lagt in några fel. De jag namnger i fynd 2 är lästa, inte prövade. Inget nät.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen kod i klienten är ändrad: bara listningens huvudtext, tester, ett
skript, dokument och versionen.

## Svar på frågorna

1. **Texten.** Ingen numrerad mening är fel. De senast ändrade stämmer med koden: parentesen i
   D.4.1 och hela D.7.8 (`raster.rs:2126–2153`), `s` i D.7.1 (`scene3d.rs:144–149`), λ och byten i
   D.7.3 (`:498–514`, `:493`, `:934`), D.7.7 (`:5–7`). Felkodernas ordning stämmer för alla fem
   importer (`host.rs:917–953`, `:969–986`, `:1006–1035`, `:1041–1114`; `vy-dl:381–436`;
   `model.rs:36–82`, `:126–137`). Inget normativt står utan nummer: inledningen till D.7 säger bara
   det D.7.1 redan säger, och signaturerna för import 34–37 står i tabeller, som D.1.2 fryser.
   SPEC-D.1.2 säger rätt sak och stämmer med SPEC-5.3.5 och `CLAUDE.md`; se fynd 1 och 12.
2. **Låsen.** Listningen är hel och rätt. Textlåset håller det det säger, varje numrerad mening
   och varje tabell, men inte resten av det frysta (fynd 2). `release.yml` släpper igenom nu, och
   vägrar nästa minor-version först när någon har satt tillbaka orden (fynd 7).
3. **Sajten.** Logiken är rätt och testerna håller den. En klient från v0.3.x visar
   reservtexten, utan rad om version (läst i källan, inte kört). Texterna är sanna; se fynd 9.
4. **Releasen.** Versionen är ändrad överallt där den ska och ingen annanstans. Noteringen och
   README överdriver inte det som är prövat på grafikkort och Mac; se fynd 3 och 8.
5. och 6. Se nedan.

## Fynd

### Måste rättas före frysningen

Inget.

### Bör avgöras före frysningen (går inte, eller går sämre, efteråt)

**1. SPEC-D.1.2 har versionens namn inne i den frysta meningen.**
- *Vad.* `SPEC.md:391`: "ABI 1.1 fryses när den första klient som har den släpps (v0.4.0)."
- *Varför.* Meningen skrivs och låses innan v0.4.0 finns. Måste taggen göras om efter ett fel i
  releasebygget, och den första släppta klienten då heter 0.4.1, står fel version i en mening
  som aldrig får rättas. Samma namn i statusraden och i bilagans huvud går att rätta.
- *Förslag.* Stryk parentesen i D.1.2 och låt statusraden och huvudet bära versionen. En rad i
  `SPEC.md`, en ny summa i `docs/SPEC-fryst.txt`; testerna kräver inte parentesen. Eller bestäm
  nu att en misslyckad tagg görs om under samma namn.

**2. Textlåset håller inte raderna utan nummer, och inte ordningen.**
- *Vad.* `frozen_text` (`abi_doc.rs:858–884`) tar bara rader som börjar med `- **[` och med `|`.
  Kvar i det frysta, utan summa: rollernas nummer i bilaga A (`SPEC.md:325–327`, det enda ställe i
  specen där 1–24 får sina namn), §5:s inledning (`:71–72`, hur strängar skickas och att negativt
  är fel) och bilaga C:s (`:361–362`, little-endian och färgens byte). Statusraden säger att de
  delarna inte ändras. Meningarna slås upp på sitt id, så var de står prövas inte.
- *Varför.* Det som slinker igenom är just det låset finns för. Fel som bör gå igenom testet
  `spec_d_1_2_the_frozen_text_is_as_it_was_frozen` (lästa, inte prövade):

  | Fil och rad | Ändring |
  | --- | --- |
  | `SPEC.md:326` | byt "12 row, 13 cell" till "12 cell, 13 row" |
  | `SPEC.md:362` | byt "little-endian" till "big-endian" |
  | `SPEC.md:72` | byt "negativt = fel" till "positivt = fel" |
  | efter `SPEC.md:460` | en ny rad, indragen två steg: "Det gäller också ett fönster som ritar lagret på ett grafikkort." Den hör i Markdown till SPEC-D.7.8 |
  | `SPEC.md:288` | flytta SPEC-A.1.1 ("Felkoderna ovan …") till under händelsetabellen |

- *Förslag.* En summa till per del, över alla rader i delen i ordning (eller över allt som inte
  är en numrerad mening). Görs det nu tas den ur samma text som fryses; efteråt måste den tas ur
  taggen. Jag har prövat att §5, A och C i dag är byte för byte som i v0.3.0.
- *Det går inte att stänga:* den som ändrar en rad i `docs/SPEC-fryst.txt` får testet grönt.
  Filens huvud säger att man inte får, och testet skriver inte ut den nya summan för en ändrad
  mening. Det räcker.

### Måste rättas före släppet

**3. Releasens notering säger för lite om nyare manifest.** `docs/notes/v0.4.0.md:69–71`: "Det
behöver vara byggt i en släppt klient innan den första sidan för ABI 1.2 finns." Granskning 0045
(fynd 4) underkände just den meningen, och `frysning-1.1.md:145–146` fick den rätta: varje klient
som släpps utan det visar felet tills den byts ut, och v0.4.0 blir en sådan. Skriv samma ord här.

**4. Ordningen, och det som sägs i förväg.**
- *Vad.* Commit-texten (`ea3bca6`) och noteringen (`frysning-1.1.md:208`) säger "på ägarens
  beslut". `RELEASING.md:97` säger att 1.1 "släpptes med v0.4.0", och `v0.4.0.md:3` att det som
  hände vid bygget "står sist", där inget står. Allt blir sant först när ägaren har sagt ja och
  releasen finns.
- *Varför.* En push till `main` bygger om den publika servern med de fyra sidorna genast, och
  deras reservtext pekar då på en version som ännu inte går att hämta. `release.yml` kör inga
  tester; det som kan stoppa en release efter taggen är bygget på Windows och Mac och taket på
  25 MB, och inget av det är prövat för den här grenen.
- *Förslag.* Pusha först efter ägarens ja. Kör sedan generalrepetitionen (`dry_run`, steg 2 i
  `RELEASING.md`) och tagga när den är grön. Skriv i noteringen om CI var grön på Mac och Windows
  för `f9aaff3`, och fyll i slutet av `v0.4.0.md` efter releasen.

### Bör rättas, kan göras efteråt

**5. Raderna för ABI 1.0 är 35, inte 36** (33 meningar och två tabellsummor; §5 har ingen
tabell). Fel i `abi_doc.rs:944` och `frysning-1.1.md:220`. Golvet på raden under, 64, är rätt.

**6. Golvet 64 följer inte med.** Efter ett tillägg (65 rader) går en fryst mening och dess rad
att stryka tillsammans utan att testet faller (`abi_doc.rs:945`). Låt testet kräva varje id som
filen hade vid frysningen, till exempel genom summan i fynd 2.

**7. Spärren för nästa minor-version bygger på att testet skrivs om.**
`an_abi_under_work_is_not_released` faller när `ABI_MINOR` blir 2, och den som då bara byter 1
mot 2 får grönt utan orden i statusraden. Förslag: en konstant för den högsta frysta
minor-versionen; är `ABI_MINOR` högre krävs orden, annars får de inte stå. Listningen för 1.1
skriver dessutom ut `vy_abi::ABI_MINOR` (`abi_doc.rs:433–438`), så den funktionen måste ändras i
första commiten för 1.2; summan fångar ett misstag där.

**8. Noteringen för v0.4.0 utelämnar två ändringar som rör sidor för 1.0** och säger ändå att
"varje sida för 1.0 går som förut" (`v0.4.0.md:47–48`): en display list får vara högst 32 MB
(SPEC-9.3.2, `1d97582`), och en path som börjar med en kurva stoppar inte längre ritkoden
(`816e60a`). Det senare är en rättning värd en rad.

**9. Reservtexten för Hopp 3D och Tassar är sann men räcker inte på Mac.** "Sidan kräver en
Vy-klient med ABI 1.1 (Vy 0.4.0 eller senare)." Den som följer rådet på en Mac får sidan utan
värld och raden "3D: behöver grafikkort". Lägg till att världen ritas på Windows och Linux.
Manifesten är inte frysta.

**10. Testets text ber fortfarande läsaren generera om listningen.** `abi_doc.rs:743–744` och
`:810–811`: "regenerate it with … and review the diff". Efter frysningen är det fel råd.

**11. En mycket kort normal normeras inte.** `norm3` (`scene3d.rs:517–524`, använd på `:1025`)
räknar längden i `f32`. En normal som efter matrisen är kortare än ungefär 3e-23 får längden 0
och lämnas som den är, och ytan får då inget solljus. Texten (D.7.4) är rätt. Det är samma slags
hörnfall som fynd 11 i 0045, där solens riktning rättades. Räknat, inte kört. Det kräver en
normal eller en skala som ingen vanlig sida har.

**12. Smått.** `CLAUDE.md:64`, `:119` och `:122` kallar fortfarande 3D-lagret "ett förslag".
Statusraden säger "bilaga D ändras inte", D.1.2 och `CLAUDE.md` säger "numrerad mening och
tabell"; texten utan nummer i bilagan hamnar mittemellan. D.1.2:s "som SPEC-5.3.5 säger för 1.0"
är mer än 5.3.5 säger: att nytt får nya nummer står i statusraden och i SPEC-A.2.1.

### Till kännedom

**13. Det texten tiger om, och som bara kan läggas till under nya nummer i 1.2.** Vad `dl_mesh`
svarar när klientens bildminne är fullt (koden ger `E_RESOURCE`; D.2.2 säger det för `dl_sprite`,
D.5.4 inte). Att tre index i följd är en triangel. Att en storlek läses mellan sina fyra närmaste
punkter. Om normalen står till vänster eller höger om kofaktormatrisen (parentesen om inversa
transponatet avgör det för den som kan saken). Ingen av dem är fel, och en sida märker ingen.

**14. Listningens lås håller också orden.** Konstanternas namn i `vy-abi`, de svenska
förklaringarna och testets namn i huvudet är nu byte i en fil som aldrig får genereras om. Jag
läste den en gång till för stavfel och fann inga.

**15. Vad en klient från v0.3.x gör med de fyra sidorna** är läst ur källan vid v0.3.2 och ur
modulernas importer: manifesten har bara fält som 1.0 känner, modulen avvisas för en okänd
import, och reservtexten visas. Ingen släppt binär är körd mot dem. En sida som säger 1.1 men
bara importerar ur 1.0 skulle köras av v0.3.x; ingen av de fyra är en sådan.

**16. Vad som är prövat på ett riktigt grafikkort sägs som det är.** README och noteringen
överdriver inte. Ägaren spelade Hopp 3D i provbygget den 2 december och såg världen
(`docs/notes/3d-lager.md:219`), och programmet som grafikkortet kör (`gl3d.rs`) är detsamma sedan
dess: bara hur solens riktning normeras innan den lämnas över är ändrat. Det runt omkring
(`renderer.rs`, skalet) har ändrats sedan det första provbygget, och det har jag inte läst.
Raden "GRAFIKKORTET RITADE 3D-LAGRET" står inte antecknad någonstans, som noteringen säger.

## Det ägaren ska veta innan han säger ja

**När det blir oåterkalleligt.** Enligt SPEC-D.1.2 fryses 1.1 när klienten släpps, alltså vid
taggen, inte vid pushen. Mellan dem går texten fortfarande att rätta.

**Det som aldrig mer går att ändra**, bara att lägga nya saker bredvid i en senare version:
- De fem importernas namn och typer, de tre opkodernas byte, modellens format (36 byte per hörn,
  index om 16 bitar, inget versionsfält), felkoderna och ordningen de prövas i.
- Alla gränser. Den närmaste är 1 000 000 trianglar per bild: Hopp 3D använder 755 000.
- Hur lagret ritas: fyra prover per pixel, skuggkarta 2048 × 2048, en sol, ljusets och dimmans
  formler, båda sidor av varje triangel, ingen genomskinlighet, bilder kvadratiska upp till 1024.
- En `SCENE` per bild, först, över hela fönstret. Delad skärm eller 2D under 3D kräver nytt.
- Ryms lagret inte i bildens budget ritas inte heller sidans 2D-del.
- En sida får aldrig veta att dess värld inte visas, till exempel på en Mac.
- Sprites: närmaste granne, spegling, inget mer. Toning eller vridning kräver en ny opkod.

Noteringens lista över detta är rätt men räknar mest tal; reglerna i de fyra sista punkterna
saknas där.

**Det som är känt och inte gjort.** Noteringens lista stämmer. Det som saknas i den:
- Ingen generalrepetition av releasen är körd, och de tre commiten har bara gått genom
  grindarna på Linux.
- Ingen släppt klient (v0.3.x) är körd mot de nya sidorna.
- Låset har hålen i fynd 2.
- På Mac visar v0.4.0 varken Hopp 3D:s eller Tassars värld. Det står i noteringen, men det är
  det en användare först märker.

**Ägarens två frågor.**
- *Mäta på inbyggd grafik först?* Bör inte hindra frysningen. Det frysta binder referensen; hur
  nära ett grafikkort måste rita står i SPEC-11.3.3, som får ändras, och ett fönster som inte
  ritar lagret på kortet får lämna det. En mätning ändrar alltså ingen mening. Den säger vad
  releasen kan lova. Har ägaren en sådan dator till hands tar `Spela Hopp 3D.cmd` några minuter
  och är värd dem före taggen; annars efter.
- *Ska v0.4.0 vänta på en klient som läser nyare manifest milt?* Nej. v0.3.x gör redan likadant,
  ändringen rör vägen där signaturen prövas och ska ha egen hotbild, och inget i det frysta
  beror på den. Men den ska vara nästa ändring och släppas som 0.4.1, före första steget mot
  1.2: ljud behöver en capability, och det är just det fallet.

**Det jag hade gjort annorlunda.** Strukit "(v0.4.0)" ur den frysta meningen (fynd 1) och låst
hela de frysta delarna, inte bara meningar och tabeller (fynd 2), i samma commit.

## Inte kontrollerat

Inget riktigt grafikkort, ingen Mac och ingen Windows. `gl3d.rs` utöver diffen sedan den
2 december, `vy-shell`, SDK:ts mock och `modules/`. Om CI är grön på Mac och Windows för
`f9aaff3`, och om 3D-fallens guldbilder går igenom där. Ett riktigt bygge av sajten med 24
sidor, `docker build`, Railways bygge och hur lång tid förhandsbilden av Hopp 3D (1 000 bildrutor)
tar där. Generalrepetitionen av releasen och klientens storlek på Windows och Mac. De släppta
binärerna v0.3.0–v0.3.2. Prestandagrinden. Hotanalyserna är inte lästa om. Inga inlagda fel:
varken byggagentens 49 eller mina fem i fynd 2 är körda av mig.

**Rekommendation.** Frys: texten i bilaga D är den klienten följer, och jag fann inget att ångra
i den. Avgör fynd 1 och 2 först; de kostar en rad och ett test, och grenen är ändå lokal. Släpp
v0.4.0 efter fynd 3, i ordningen i fynd 4. Fynd 5–12 hindrar varken frysning eller släpp.

## Uppföljning

Granskad: grenen `frysning-1.1` som den står nu, `d4df210`, `6da41e8`, `8477683` och `9efae1d`
ovanpå `f9aaff3`. Jag skrev inte koden och har inte ändrat något i arbetskopian.

**Läst.** Hela `git show d4df210` och `6da41e8`. I `8477683`: `docs/SPEC-fryst.txt` och testerna i
`abi_doc.rs` (rad 692–1035). Skillnaden mellan den gren jag granskade (`e9f7e43`) och dagens
topp, fil för fil; i `SPEC.md` är den två ställen, SPEC-D.1.2 och stycket i bilaga D:s huvud.
`CLAUDE.md`, `docs/notes/v0.4.0.md`, slutet av `docs/notes/frysning-1.1.md`, tillägget i
`docs/notes/cache-traff.md`, de två ändrade manifesten, och jobbet `bench` i `ci.yml`.

**Kört.**
- `python3 tools/spec_trace.py`: 177 av 177.
- Mitt eget skript, nu med delarnas summor som testet räknar dem: alla 68 stämmer med grenen.
- Samma skript mot ändringar i minnet, inget i arbetskopian: mina fem fel ur fynd 2 fälls nu
  alla, vart och ett av sin dels summa. Tre fall till står under U1.
- Samma skript mot texten i v0.3.0 och v0.3.2: 37 av de 38 nycklarna för ABI 1.0 stämmer. Den
  som inte gör det är `DEL-C` (U1).
- `sha256sum`: `docs/ABI-1.1.md` är `f46b0853…`, samma fil som jag granskade.
- **Inget `cargo`.** Grindarna går på `9efae1d`; när jag skrev detta var femton steg gröna och
  inget rött (loggen, till och med `test-vy-dev`).

| Fynd | Utfall |
| --- | --- |
| 1. Versionen i den frysta meningen | **Rättat.** SPEC-D.1.2 och bilagans huvud nämner ingen release; statusraden gör det, och testerna kräver bara "fryst sedan v". |
| 2. Låset höll inte raderna utan nummer | **Rättat**, med en brist i hur delens slut räknas: U1. |
| 3. Noteringen om nyare manifest | **Rättat**, med orden ur 0045, och med att det bör bli 0.4.1. |
| 4. Ordningen, och det som sägs i förväg | **Delvis.** Noteringen säger nu att slutet skrivs efter taggen. "På ägarens beslut" (`6da41e8`, `frysning-1.1.md:208`) och "släpptes med v0.4.0" (`RELEASING.md:97`) blir fortfarande sanna först efteråt, och ordningen ja, push, generalrepetition, tagg står ingenstans. Inget att ändra i filerna; håll ordningen. |
| 5. 35, inte 36 | **Rättat.** Testet säger 33 meningar, två tabeller och tre delar. |
| 6. Golvet 64 | **Rättat.** Testet kräver precis 68 nycklar och de fyra delarna. |
| 7. Spärren för nästa minor-version | **Rättat.** `FROZEN_MINOR`: orden står i statusraden precis när bygget bär en version som inte är fryst. Att listningen för 1.1 skriver ut `ABI_MINOR` är kvar, som väntat; summan fångar det. |
| 8. Två ändringar som rör sidor för 1.0 | **Rättat.** Båda står i noteringen, och meningen om att allt går som förut är struken. |
| 9. Reservtexten på Mac | **Rättat.** "På Mac visas den inte än", i båda. |
| 10. Rådet att generera om | **Rättat.** Testerna säger att felet är ändringen i `vy-abi`, inte filen. |
| 11. Kort normal | **Kvar, med avsikt.** Står i båda noteringarna. |
| 12. Smått | **Rättat.** `CLAUDE.md` kallar inte lagret ett förslag, och statusraden, D.1.2 och `CLAUDE.md` säger nu samma sak. |

**SPEC-D.1.2 som den står.** Rätt. Den säger när frysningen sker, vad den gäller (allt i
bilagan) och vart det nya tar vägen (en egen bilaga per senare minor-version), och den stämmer
med statusraden, med SPEC-5.3.5 och med `CLAUDE.md`. Att allt fryses ger inget problem för
texten utan nummer: den är fortfarande förklarande (`SPEC.md:7`), bara oföränderlig, som §5:s
inledning redan är för 1.0. Två följder att känna till: U1 och U4.

**Låset.** En rad i en fryst del kan inte längre ändras, läggas till, tas bort eller flyttas
utan att testet faller; det har jag räknat efter. Kvar är det som inte går att stänga: den som
ändrar två rader i `docs/SPEC-fryst.txt` får grönt. Testet skriver inte ut några nya summor.

**`d4df210`.** Ärlig. Den säger vad som hände (1,07 och 1,01 ms mot 1 ms, två gånger), ändrar
ingen klientkod och ingen mening i specen, lägger det som inte hålls i ett ignorerat test med
talen i texten, och skriver det i M3-raden, som redan var öppen. Det är samma väg som den kalla
halvan fick. Gränsen 200 KB är rimlig: de sidor som hålls ligger på högst 0,64 ms, och av
talen i noteringen bör en sida på 200 KB hamna kring 0,75 ms på GitHubs maskin (räknat, inte
mätt). Ägaren ska veta
att det är en grind som lättas dagen före ett släpp, för just hans största sida. För den som
använder klienten är det en millisekund vid ett återbesök. Det som döljs står i U2 och U3.

### Nya fynd

**U1 (bör rättas före frysningen: låset). Delens summa räknar tomraden efter delen.**
- *Vad.* `frozen_text` (`abi_doc.rs:878–880`) tar varje rad fram till nästa `## `, också
  tomraden före den rubriken. Bilaga D slutar i dag med filen.
- *Följd 1.* Den som lägger till nästa bilaga som Markdown brukar skrivas, en tomrad och sedan
  `## Bilaga E`, får "DEL-D is not as it was frozen", fast inget i bilaga D är rört. Utan
  tomraden går det igenom. En tomrad sist i filen fäller också. Räknat med mitt skript.
- *Följd 2.* `DEL-C` är inte det texten i v0.3.0 ger, som testets kommentar säger (`:956–959`):
  bilaga C slutade då med filen och gav `e9feec75…`; i filen står `1eddb67c…`, texten plus en
  tomrad. Texten själv är byte för byte densamma.
- *Varför nu.* Efter frysningen ska ingen rad i `docs/SPEC-fryst.txt` ändras, och det första
  commitet för 1.2 lär då nästa agent att göra det ändå.
- *Förslag.* Räkna inte tomrader sist i en del. Då blir `DEL-5` `92f6d9eefc412eda`, `DEL-A`
  `5ba7f30c39b45760` och `DEL-C` `e9feec759a927922`, alla tre det v0.3.0 också ger, och `DEL-D`
  står kvar som `daf82bee703266aa` också med en bilaga E efter. Summorna är mitt skripts; räkna
  om dem med testets kod.

**U2 (bör rättas, kan göras efteråt). En sida som växer förbi 200 KB lämnar grinden tyst.**
Noteringen säger det själv. Tassar är 191 033 byte, 13,8 KB under linjen. Förslag: låt det
test som körs också kräva vilka moduler som ligger över (`hopp3d` och inga fler), så att nästa
som går över måste skrivas dit.

**U3 (till kännedom). Ändringen i `d4df210` är inte körd av grindarna här.** Testet återvänder
direkt i ett felsökningsbygge (`lib.rs:1211–1214`), och grindskriptet bygger så. Beviset är
CI-jobbet `bench` efter pushen; enligt commit-texten är det rött på `main` i dag, och det har
jag inte kunnat se själv. `README.md:39` säger fortfarande
att cachen gör återbesöken gratis; M3-raden är rättad, README inte.

**U4 (till kännedom). Tre sökvägar är nu frysta.** Bilaga D:s text utan nummer pekar på
`docs/reviews/hotanalys-dl-sprite.md`, `docs/reviews/hotanalys-3d-lager.md` och
`docs/3d-lager/README.md`. Filerna får ändras men inte flyttas. Alla tre finns. Testet prövar att
de meningar det frysta hänvisar till finns, inte filerna; det går att lägga till efteråt.

**Inte kontrollerat.** Inget test är kört av mig i den här omgången, och grindarna på `9efae1d`
var inte klara. `spec_13_1_4_compile_time` i ett releasebygge. `release.rs`, sajten och
skriptet är oförändrade sedan förra gången och inte lästa om. Resten av det förra bladets
"Inte kontrollerat" gäller fortfarande: inget riktigt grafikkort, ingen Mac eller Windows, CI
på de andra plattformarna, generalrepetitionen.

**Rekommendation.** Rätta U1 innan något fryses: en rad i testet och tre summor, medan filen
ännu får ändras. Sedan är texten och låsen klara, och releasen kan gå i ordningen ja, push,
generalrepetition, tagg.

## Efter granskningen

Skrivet av byggagenten den 5 december 2026. Grenen är byggd om efter granskningen; den som
granskades hade toppen `e9f7e43`.

| Fynd | Vad som gjordes |
| --- | --- |
| 1. D.1.2 nämner v0.4.0 | **Rättat.** SPEC-D.1.2 och stycket i bilagans huvud nämner ingen release. Det gör statusraden, som inte är fryst text och går att rätta om en release måste göras om under ett annat nummer. |
| 2. Låset höll bara meningar och tabeller | **Rättat.** `docs/SPEC-fryst.txt` har en summa för varje fryst del i sin helhet (`DEL-5`, `DEL-A`, `DEL-C`, `DEL-D`), över varje rad i ordning, och SPEC-D.1.2 fryser hela bilagan: det en senare minor-version lägger till får en egen bilaga, som 1.1 fick bilaga D. Granskarens fem ändringar prövades: var och en fäller nu testet. |
| 3. Noteringen om nyare manifest | **Rättat**, med orden ur granskning 0045: v0.4.0 är en klient som visar felet tills den byts ut, och det bör vara nästa ändring. |
| 4. Ordningen, och det som sägs i förväg | **Följs.** Ingenting pushas före ägarens ja. Sedan: push till `main`, generalrepetition där, tagg när den är grön. Orden "på ägarens beslut" och "släpptes med v0.4.0" står i commits som pushas först då. En generalrepetition är redan körd på en sidogren (`prov/v0.4.0`, toppen `e9f7e43`): alla tre plattformarna byggde, sajten med 24 sidor, summorna och röktestet var gröna, och ingen tagg och ingen release skapades. CI för `f9aaff3` på `main` var grön på Linux, Mac och Windows i alla jobb utom `bench` (se nedan). Slutet av `docs/notes/v0.4.0.md` fylls i efter taggen. |
| 5. 35 rader, inte 36 | **Rättat** i testets kommentar och i noteringen: för ABI 1.0 är det 33 meningar, två tabellsummor och tre delar. |
| 6. Golvet 64 följer inte med | **Rättat:** delsummorna gör att ingen rad kan strykas ihop med sin rad i filen, och testet kräver de 68 nycklarna. |
| 7. Spärren för nästa minor-version | **Rättat.** Testet har konstanten `FROZEN_MINOR`: statusraden har orden "under arbete" precis när bygget bär en minor-version över den. Ett bygge med ABI 1.2 faller tills orden står där. |
| 8. Två ändringar som rör sidor för 1.0 | **Skrivet** i `docs/notes/v0.4.0.md`: 32 MB per display list, och en path som börjar med en kurva. |
| 9. Reservtexten på Mac | **Rättat** för Hopp 3D och Tassar: "Världen ritas av grafikkortet på Windows och Linux; på Mac visas den inte än." |
| 10. Testets råd att generera om | **Rättat:** en fryst listning genereras inte om; det som är fel är ändringen i `vy-abi`. |
| 11. En mycket kort normal | **Inte rättat, med avsikt.** Texten är rätt och fryses som den står; felet är klientens och kan rättas när som helst. Det står under "Inte prövat" i `docs/notes/v0.4.0.md` och i noteringen om frysningen. |
| 12. Smått | `CLAUDE.md` kallar inte längre lagret ett förslag. Statusraden, SPEC-D.1.2 och `CLAUDE.md` säger nu samma sak: hela bilagan. SPEC-D.1.2 säger inte längre att SPEC-5.3.5 talar om nya nummer. |
| 13–16 | Till kännedom. De fyra ställen där texten tiger står i noteringen. Att ägaren såg Hopp 3D:s värld i provbygget den 2 december står nu i `docs/notes/v0.4.0.md` och README. |

**CI-jobbet `bench`.** Medan granskningen pågick föll `bench` två gånger i rad på `main`, på
`spec_13_1_4_compile_time`: Hopp 3D (280 842 byte) togs ur kompileringscachen på 1,07 och 1,01 ms
(P95) på GitHubs maskin, och testet kräver under 1 ms. Det är gränsen `docs/notes/cache-traff.md`
räknade ut i förväg, inget som ändringarna inför frysningen rör. Testet är delat som den kalla
halvan redan är (commiten under frysningens tre): det som körs håller varje modul på högst 200 KB
och namnger dem som ligger över, och ett ignorerat test håller de större. M3-raden i `CLAUDE.md`
nämner det. Noteringen sade förut att M3-raden var ägarens att avgöra; det är sagt till honom.

## Efter uppföljningen

| Fynd | Vad som gjordes |
| --- | --- |
| U1. Delens summa räknade tomraden efter delen | **Rättat.** Tomrader sist i en del räknas inte. Summorna blev de granskaren räknade ut: `DEL-5` `92f6d9eefc412eda`, `DEL-A` `5ba7f30c39b45760` och `DEL-C` `e9feec759a927922`, som texten i v0.3.0 också ger, och `DEL-D` `daf82bee703266aa`. Prövat: en bilaga E efter bilaga D går igenom, en rad till i bilaga D fäller testet. |
| U2. En sida som växer förbi 200 KB lämnar grinden tyst | **Rättat.** Testet som körs kräver att modulerna över gränsen är just `hopp3d`. Körd i release här: Hopp 3D 0,82–1,00 ms, Tassar 0,62–0,70 ms. |
| U3. Det ändrade testet gör inget i ett debug-bygge | Sant. Jag har kört det i release här; beviset på GitHubs maskin är jobbet `bench` efter pushen. |
| U4. Tre sökvägar i bilagans text är frysta | Testet prövar nu att varje fil som en fryst del nämner under `docs/` finns. |

Grindarna körs på grenens slutliga topp före pushen, och generalrepetitionen på `main` före
taggen. Utfallet skrivs i `docs/notes/v0.4.0.md` under "Efter taggen" när releasen är gjord.
