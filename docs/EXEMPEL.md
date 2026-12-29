# Exempelsidor

Sexton större sidor under `modules/`, skrivna mot `vy-sdk` som vilken sida som helst. De visar vad
formatet klarar utöver referenssidorna och prövar att `vy_sdk::ui` räcker för riktiga appar. Varje
sida är en egen crate med `vy-sdk` som beroende (Hopp 3D, Tassar, Arena och Däcket har också `libm`,
och Arena sina regler i en egen crate), har sitt manifestutkast i
`conformance/manifests/<namn>.json` och sina fall i `conformance/cases.toml`.

| Sida | Modul | Capabilities | Storlek |
| --- | --- | --- | --- |
| Tavlan | `kanban` | `ime`, `storage` 16 KB | 54 KB |
| Kalkylark | `kalkyl` | `ime`, `storage` 256 KB | 64 KB |
| Ritbord | `rita` | `storage` 64 KB | 37 KB |
| Anteckningar | `skriv` | `ime`, `storage` 16 KB | 61 KB |
| Block | `block` | `storage` 512 KB | 22 KB |
| Rymd | `rymd` | inga | 39 KB |
| Hopp | `hopp` | `storage` 512 KB | 154 KB |
| Dockor | `dockor` | inga | 46 KB |
| Hopp med sprites | `hoppsprite` | `storage` 512 KB | 141 KB och tre ark om 50 KB |
| Hopp 3D | `hopp3d` | `storage` 512 KB | 274 KB och fem bilder om 88 KB |
| Tassar | `tassar` | inga | 186 KB |
| Arena | `arena` | `net` mot sin egen server, `storage` 512 KB, `ime` | 7,4 MB och 37 bilder om 10,1 MB, och en regelmodul om 1,2 MB på servern |
| Däcket | `dacket` | inga | 207 KB, varav figurerna 146 KB, och fyra bilder om 125 KB |
| Djupet | `djupet` | inga | 4,3 MB, varav figurerna och sakerna 4,2 MB, och 20 bilder, 14 av dem Däckets |
| Hamnen | `hamnen` | inga | 3,7 MB, varav figurerna och sakerna 3,6 MB, och 20 bilder, 17 av dem Däckets |
| Ängen | `angen` | inga | 237 KB, fem filer om 2,1 MB med figurerna och träden, och tio bilder, fyra av dem Däckets och en Hamnens |
| Ljud i rymden | `ljud` | inga | 39 KB och sju ljudfiler om 620 KB |
| Kullen | `kulle` | `net` mot sin egen server, `storage` 64 KB, `ime`, `identity` | 217 KB, två figurer om 1,2 MB (Djupets och Hamnens), tre bilder, och en regelmodul om 84 KB på servern |

Gemensamt: Tab och Skift+Tab går mellan kontrollerna (fokus är värdens, SPEC-10.3.1) och sidan
ritar ringen. Fönster från 400 × 600 till 1600 × 1000 och skalorna 1, 1,5 och 2. Utan `storage`
(nekad, eller begränsat läge enligt SPEC-7.4.3) fungerar sidan som vanligt med tillståndet i minnet
och skriver "sparas inte" i sin statusrad. Utan `ime` nekas `ime_begin` (SPEC-5.2.6): fälten tar
fortfarande den text tangentbordet ger (`TEXT_INPUT`), men ingen komposition öppnas vid fältet.

Sparad data läses som indata. Ett värde som sidan inte själv kan ha sparat (okänt format, avklippt,
fler kort, punkter eller mer bläck än sidan tar emot, en cell två gånger) ersätts av exemplet eller
en tom sida, och det sidan visar håller budgeten vad värdet än är. `budget_tests` i `vy-cli` startar
varje sida på 300 slumpade värden, på avklippta värden och på hela sin kvot (granskning 0013).

## Köra dem lokalt

```sh
tools/publish_site.sh /tmp/vy-sajt     # bygger modulerna och signerar varje utkast till <namn>.vyp
cargo run -p vy-serve -- --dir /tmp/vy-sajt --port 8090 --public-key /tmp/vy-sajt/dev.key.pub
cargo run -p vy-shell -- vy://localhost:8090/kanban
```

Byt `kanban` mot `kalkyl`, `rita`, `skriv`, `block`, `rymd`, `hopp` eller `dockor`. Utan `--public-key` kör servern
varje sida i begränsat läge, vilket är ett enkelt sätt att se sidorna utan capabilities. En enskild
bild utan klient: `cargo run -p vy-cli -- render target/wasm/rymd.wasm --out rymd.png --size 1280x800`.

Arena räknas på servern och öppnas därför alltid från en adress, aldrig som en fil.
`tools/publish_site.sh` lägger dess regelmodul bredvid paketet och skriver sajtens origin i sidan:
`http://localhost:8080` om inget annat sägs, så kör servern på port 8080, eller sätt
`VY_SITE_ORIGIN=http://localhost:8090` när sajten byggs. Servern säger `rooms for: arena` när den
startar och vilken adress sidan är signerad att nå, och `http://localhost:8080/_vy/room/arena`
visar i en webbläsare hur många rum och spelare den har.

Sidor som kräver ABI 1.1 (`hoppsprite`, `hopp3d`, `tassar` och referenssidan `sprites`) är med på
sajten sedan v0.4.0, den första klient som har 1.1, och `arena` sedan v0.5.0; sedan v0.6.0 kräver
`arena` ABI 1.3, för ljudet, och från Arena 16 ABI 1.5, för ljuset och glaset, som v0.8.0
har. Med motor 2 kräver den ABI 1.6, för skugga i vrår, relief och bildens färg, som ingen släppt
klient har än: den ligger på den publika servern före sin release (`docs/RELEASING.md`).
En äldre klient visar deras reservtext. Ett
paket går också att bygga själv och öppna som en fil:

```sh
cargo run -p vy-publish -- keygen --out /tmp/prov.key
cargo run -p vy-publish -- build --manifest conformance/manifests/hoppsprite.json \
  --module target/wasm/hoppsprite.wasm --key /tmp/prov.key --out /tmp/hoppsprite.vyp
cargo run -p vy-shell -- /tmp/hoppsprite.vyp
```

## Tavlan (`kanban`)

**Visar:** dra och släpp på råa pekarhändelser, med en lucka som visar var kortet hamnar och en kort
glidning på plats (`request_frame` och `dt_ms`); fokus som följer ett kort när det flyttas; ett
textfält som tar över kortets nod för redigering på plats; tre oberoende rullytor.

**Används:** tre kolumner (Att göra, Pågår, Klart). Dra ett kort till en annan plats eller kolumn;
Escape avbryter draget. Skriv i fältet längst ned i en kolumn och tryck Enter eller "+" för ett
nytt kort. Med fokus på ett kort flyttar piltangenterna det, Enter, F2 eller dubbelklick redigerar
titeln (Enter sparar, Escape ångrar) och Delete tar bort det; "×" på kortet gör detsamma. Under
640 px visas en kolumn i taget bakom flikar, och ett kort som släpps på en flik flyttas dit.

**Capabilities:** `ime` för textfälten, `storage` för tavlan (sparas efter varje ändring).

## Kalkylark (`kalkyl`)

**Visar:** ett virtualiserat rutnät på 26 × 100 celler med fasta rubriker och rullning i två led;
formler med `+ - * /`, parenteser, cellreferenser, områden och SUMMA, MEDEL, MIN, MAX, ANTAL,
omräknade i beroendeordning med `#CIRKEL` för cykler; fastkommatal som modulen formaterar själv, så
resultatet aldrig beror på plattformens flyttal (SPEC-2.1.5).

**Används:** klicka på en cell och skriv; texten hamnar i formelfältet. Enter bekräftar och går ned,
Tab bekräftar och går höger, Escape ångrar. Piltangenterna, Page Up, Page Down och Home flyttar
markeringen, med Skift utökas den; dra med pekaren för ett område. Dubbelklick eller F2 redigerar,
Delete tömmer. Ctrl+C kopierar markeringens visade värden som tabbavgränsad text (kopieringsgesten,
SPEC-8.2.4, kräver ingen capability). Hjulet rullar raderna, Skift+hjul kolumnerna.

**Capabilities:** `ime` för formelfältet, `storage` för cellernas källtext.

**Gränser:** en omräkning görs i steg om lika mycket arbete, ett per frame, så ett stort blad räknas
över flera frames medan statusraden visar "räknar…" och cellerna behåller sina förra värden (en ny
formel visar `…`). En formel läser högst två hela blad genom sina områden; fler ger `#FEL`.
En frame kostar vad cellerna visar, inte vad de rymmer: av en text som kapas vid sin cell skickas
början, högst 28 tecken (det smalaste tecknet är 3,6 px och cellen 96), och i ett fönster med fler
än 580 sådana celler i bild delar de på 16 KB. Trädet har varje cell; långa texter står hela så
länge de tillsammans ryms i 12 KB, därefter cellens namn, textens början och `…` (hela texten står
i formelfältet när cellen är markerad). Texter som kan rymmas i tomma celler till höger mäts en
gång, högst 8 KB per frame. Ur samma 8 KB mäts tal som är för breda för sin cell, upp till sju
gånger var medan de tappar decimaler; tal som inte hinner med ritas av nästa frame. En cells
etikett får sin plats innan den skrivs och en formels rymmer vilket värde som helst, så en
omräkning flyttar inget på högen (granskning 0018: 2 599 formler som fick långa värden stoppade
sidan för gott). I ett fönster med fler än 580 celler i bild är omräkningens steg så mycket
mindre som det finns mer att rita; i 2560 × 1440 kostar den dyraste uppmätta framen 7,1 M av 8
(värden som byter längd fram och tillbaka). Över det, i 3840 × 2160 i skala 1, finns ingen
marginal kvar: enstaka frames har mätts till 8,04 M.

## Ritbord (`rita`)

**Visar:** frihandsstreck som förenklas (Ramer–Douglas–Peucker) och ritas som en `PATH` per streck,
med kurvor i böjarna och raka linjer till hörnen; en ritning som hålls inom budgetarna (högst 2 500
punkter och 2 000 000 i bläck, längd gånger bredd i papperets enheter, sedan säger sidan ifrån,
och en sparad ritning med mer läses inte); ångra och gör om; en dialog som håller Tab inom sig.

**Används:** dra på papperet för att rita. Verktygsraden har åtta färger, tre pennbredder, sudd (tar
bort de streck det rör vid), Ångra, Gör om och Rensa, som frågar en gång. Ctrl+Z ångrar, Ctrl+Y gör
om; Escape stänger dialogen. Papperet har fast storlek och skalas till fönstret.

**Capabilities:** `storage` för strecken, några byte per punkt.

## Anteckningar (`skriv`)

**Visar:** en Markdown-redigerare med förhandsvisning där modulen själv bryter och ritar rik text:
rubriker, stycken, fet stil, kod, citat, listor i två nivåer, linjer och länkar. Länkarna registreras
med `link_register` och finns i trädet, så Tab når dem och Enter följer dem.

**Används:** skriv i fältet till vänster; förhandsvisningen till höger uppdateras för varje tecken
och följer markören. Statusraden räknar ord och tecken. Under 720 px ersätts delningen av flikarna
"Skriv" och "Läs". Betoning (`*text*`) sätts i seriftypsnitt, eftersom `text_style` saknar lutning.

**Capabilities:** `ime` för textfältet, `storage` för texten.

## Block (`block`)

**Visar:** en spelslinga i fasta steg om 16 ms ur `dt_ms`, så samma händelser ger samma spel vid
varje bildfrekvens; slump ur värdens `random`; paus när fliken göms; spelet i det semantiska trädet.

**Används:** Enter eller "Starta" börjar. Pil vänster och höger flyttar biten, pil upp eller X
roterar medurs, Z moturs, pil ned släpper mjukt, mellanslag släpper hårt, C eller H lägger biten i
håll, P eller Escape pausar. Knapparna på sidan gör detsamma med pekaren och upprepar medan de
hålls. Fulla rader blinkar och försvinner; var tionde rad höjer nivån och farten.

**Capabilities:** `storage` för bästa poäng.

## Rymd (`rymd`)

**Visar:** 3D utan 3D-API. Sidan vrider en kropp, projicerar den, väljer bort ytor som är vända från
ögat, belyser varje yta från ett håll och ritar dem bakifrån som fyllda `PATH`-ytor, över ett
stjärnfält med parallax. Sinus och cosinus är sidans egna med heltalsvinklar, så samma indata ger
samma display list byte för byte (SPEC-2.1.5).

**Används:** dra i scenen för att vrida, rulla för att zooma. Piltangenterna vrider, Page Up och
Page Down zoomar, Home återställer vyn. Knapparna väljer ikosaeder, torus eller kub; "Trådmodell"
ritar kanterna i stället för ytorna, "Rotera" slår av och på den egna rotationen (av vilar sidan
och begär inga frames), och reglaget väljer 0–800 partiklar. Avläsningen visar bildens
ritoperationer och tiden sedan förra bilden.

**Capabilities:** inga.

## Hopp (`hopp`)

**Visar:** ett helt spel som går i bildtakt, innehåll som sidan bygger själv, och hur mycket en
sida kan rita i en bild. Ett plattformsspel i 3D: en robot springer och hoppar över öar i himlen,
högt över ett hav, åker på plattformar som rör sig, kastas upp av fjädrar, tar mynt och hjärtan,
hoppar på dem som går där eller håller sig undan, och når en fyr. 24 banor, tre liv, poäng och en
topplista. Medan spelet går begär varje frame nästa; världen går i fasta steg om 4 ms hur långa
bilderna än är, så samma tangenter i samma frames ger samma spel och samma display list
(SPEC-2.1.5), och en långsam bild kan inte trycka figuren genom ett golv.

**Banorna.** Den första är gjord för hand. Bana 2 till 24 byggs ur sitt nummer (`course.rs`): öar
ett hopp isär, plattformar som åker bortåt, i sidled eller uppåt, fjädrar, och var fjärde bit en
större ö med flagga där ett fall börjar om. Banorna blir längre och svårare: från 12 plattformar
och 46 enheter till 28 plattformar och 123 enheter, gapen från en tredjedel av hoppets räckvidd
till sju tiondelar, öarna mindre och plattformarna snabbare. Talen dras ur numret med heltal och
allt räknas med addition och multiplikation i fast ordning, så bana 17 är samma bana på varje
dator. Sex banor i taget delar utseende: Ängarna, Kvällen, Natten och Frosten.

Vad som gör en byggd bana möjlig är inte resonerat utan prövat: en spelare i kod går varje bana
till fyren i modulens tester (`every_course_can_be_finished_with_every_coin`), med varje mynt och
hjärta, utan fall och utan träff, och hinner före banans tid. Innan den lämnar en plattform
prövar den vägen till nästa på en kopia av världen och står kvar medan den vägen slutar illa; så
väntar den ut en fiende eller en plattform som går upp och ned. Beviset gäller de bildtider det är
kört i: världens egna steg om 4 ms, och genom sidan bilder om 16 ms och en skärms 16, 17, 17 ms
(granskaren körde också jämna bilder om 8 till 33 ms). Vid 40 ms och längre blir spelaren i kod
stående före en fjäder på bana 23; om en människa klarar det hoppet i 25 bilder per sekund är
inte prövat.

Konformansfallen `-max`, `-course3-cleared`, `-course14-foes` och `-course19-max` är samma
spelares tangenter, och testet `the_conformance_cases_are_the_bots_games` läser raden i fallens
träd och kräver samma mynt, liv, poäng och tid som spelet gav i testet. Där hålls det nativa
testbygget och den wasm klienten kör ihop; granskaren körde alla 24 banor så och fann dem lika.

**Fiender:** tre, från bana 2. *Den som går* vandrar en ö från sida till sida; ett hopp på den
tar bort den och ger 200 poäng. *Den taggiga* (från bana 5) vandrar likadant men går inte att
hoppa på. *Den som svävar* (från bana 9) far fram och tillbaka över ett gap och går att hoppa
på, vilket också är ett steg upp. Att springa in i en fiende, eller landa på en taggig, kostar ett
liv och kastar figuren bakåt; i 1,4 sekunder efteråt blinkar den och inget skadar den. Ett fall
kostar också ett liv, utom för den som en träff just kastade av ön: den har redan betalat. Var
en fiende är beror bara på spelets klocka, som för plattformarna.

**Liv och poäng:** tre liv; var tredje bana har ett hjärta som ger ett till, upp till fem. Liven
följer med från bana till bana. Ett mynt ger 100, en fiende 200, en klarad bana 500, alla banans
mynt 500 till, och varje hel sekund under banans tid 10. Loppet står bland de fem bästa från sin
första fyr, så långt det har kommit, och tar sin egen plats igen när det tjänar mer; det skrivs
också in när sidan läggs undan mitt i ett lopp. Det är slut när sista livet är borta, när
spelaren avslutar i en paus eller när sista banan är klarad. "Hela vägen" sägs om ett lopp som
började på första banan.

**Grafiknivåer:** fem, valda med tangenterna 1–5 eller knappen "Grafik" i raden överst. Sidan
börjar på 3. Från nivå 1 till 3 dubblas ungefär vad sidan skickar för varje steg; nivå 4 lägger
till hälften och nivå 5 en dryg fjärdedel. Mätt på första banan före start i 1280 × 800:

| Nivå | Vad som kommer till | Ritsteg | Display list | Bränsle av 8 M |
| --- | --- | --- | --- | --- |
| 1 | öarna med sin klippa, mynten, fienderna som block, figuren, fyren, havet i grova band | 114 | 7 kB | 0,74 M (9 %) |
| 2 | moln, öar vid sidan av banan, träd som block, gräskant, enstaka blommor, fiendernas ögon och fötter, pilar på plattformarna | 340 | 16 kB | 1,54 M (19 %) |
| 3 | rutor i gräset, fler blommor, gräs som vajar, öar långt nedanför, glitter på vattnet, skuggor, damm och gnistor | 655 | 31 kB | 2,80 M (35 %) |
| 4 | gräs som hänger över kanterna, träd i tre delar, sken kring mynt, hjärtan och fyr, mer av allt | 1 080 | 48 kB | 4,04 M (50 %) |
| 5 | tätast: dubbelt så mycket gräs som nivå 4, finare rutor, flest moln | 1 615 | 64 kB | 5,12 M (64 %) |

Av ritstegen är 101, 222, 424, 636 och 765 `PATH`-ytor; resten är rektanglar (havet, glittret,
blommorna, dammet) och molnens rundade rektanglar. Ett kB är här 1 000 byte. Konformansfallen
`hopp-1280x800@1-level1` till `-level5` (nivå 3 är fallet utan tillägg) håller bilderna och, genom
trädet, ritsteg och kB i tabellen.

Det som växer på en ö tunnas ut med avståndet: allt gräs finns där en enhet är 40 pixlar bred i
ett fönster 800 högt, inget där den är 16, och mynt långt bort ritas som en skiva. Så beror en
bilds kostnad på vad som är nära, inte på hur många öar en bana har i sikte.

Raden nederst visar vad som händer, till exempel `Grafik 5 av 5 · 63 bilder/s · 16,0 ms ·
1615 ritsteg · 64 kB · budget ≈ 35 %`. Bildtakten är medel över de 32 senaste bilderna av den tid
värden ger (`dt_ms`). Ritsteg och kB är vad världen skickade i just den bilden. Budgetandelen
räknar sidan ut själv, eftersom en sida inte kan se sitt bränsle: 8 per byte av display listen
som värden debiterar (32 före den 30 november 2026, `docs/notes/avgift-per-byte.md`), och för
sitt eget arbete en del per bild, per låda den ser efter om den syns, per ting
i kvadrat för ritordningen, per rektangel och per yta. Talen är anpassade mot vad runtimen
debiterade för 13 000 bilder. Testet `spec_5_3_3_hopp_keeps_the_budget_through_a_run` håller
varje bilds tal mot vad runtimen debiterade för den bilden, på åtta banor, fem nivåer och elva
fönster, från 320 × 196, den minsta sida klientens fönster ger, till 7680 × 400 och 3440 × 1440;
tre av banorna har anpassningen inte sett. Gränsen är 4 hundradelar av budgeten under, som är det
håll taket lutar sig mot, och 5 över. Granskaren höll raden mot bränslet i 1,7 miljoner bilder
och sedan i 3 661 remsor: som mest 2,9 under. Över ligger den som mest 4,5 i fönster som klienten
kan visa (sidan minst 196 hög), så där håller gränsen. I remsor som bara går att ge sidan utan
fönster håller den inte: 4,9 över i 5120 × 100 och 5,8 i 12000 × 120, på nivå 2, där nästan allt
som ritas är moln och räkningen tar för mycket för dem. Felet går åt det ofarliga hållet, sidan
tror att bilden kostar mer än den gör, och talen är inte ompassade efter det.

**Vad raden inte visar.** Ritsteg, kB och budgetandel är desamma på varje dator: de säger vad
sidan kostar i sandlådan, inte hur hårt datorn arbetar. Det enda tal som beror på datorn är
bildtakten, och klienten ritar som mest en bild var sextonde millisekund, alltså 62,5 i sekunden
(`FRAME_MS` i `vy-shell`). En dator som hinner visar därför 60–63 på alla fem nivåerna; raden
avrundar 62,5 till 63. Det nivåerna visar är var den slutar hinna: då sjunker talet. Den som vill
se arbetet innan dess får titta på processorlasten utanför klienten medan nivån byts.

**Används:** före ett lopp väljer pil vänster och höger, eller knapparna "Förra" och "Nästa",
bana; alla 24 går att välja från början. Mellanslag, Enter eller ett klick startar, också efter
ett klick på en knapp: bara en knapp som tangentbordet har satt fokus på tar tangenterna för
sig själv. Piltangenterna
eller WASD springer, mellanslag hoppar (håll in för ett högre hopp; ett tryck strax före
landningen eller strax efter kanten räknas ändå). I luften behåller figuren farten från
plattformen den lämnade, så ett hopp rakt upp från en plattform som åker landar på den. Escape
pausar; i pausen räknar "Avsluta" poängen och går till start. 1–5 byter grafiknivå när som
helst. Vid fyren går Enter vidare till nästa bana.

**Capabilities:** `storage` (512 KB) för topplistan: de fem bästa loppen, med banan vart och ett
slutade på, och vilka banor som har klarats, 30 byte i allt (`board.rs`). Nekad lagring, som i
begränsat läge från en adress utan DNS-post, spelas sidan likadant: listan finns så länge sidan
är öppen, kortet säger "Listan sparas inte här", och värden tillfrågas inte igen. Ett sparat
värde som inte är en lista sidan har skrivit (fel längd, annan version, lopp i fel ordning, en
bana som inte finns) läses som en tom lista (`spec_5_3_3_hopp_starts_on_any_stored_value`). Två
flikar med sidan läser listan var för sig och skriver hela: den som sparar sist skriver över.

**Gränser:** på första banan kostar den dyraste bilden i ett helt spel på nivå 5 i 1280 × 800
2,84 M bränsle (36 % av budgeten; konformansfallet `hopp-1280x800@1-max`), och på bana 19
3,21 M (40 %; `-course19-max`). Före den 30 november 2026, när värden tog 32 i stället för 8 per
byte av display listen, var talen 5,28 M (66 %) och 5,74 M (72 %), och de dyraste bilderna som
mättes då var ett hopp snett av startön, när ögat som följer med ser banan från sidan: 6,03 M på
bana 19 i 1280 × 800, och 6,32 M (79 %) för samma hopp i 7680 × 1600 i granskarens 9 480 egna
fall (granskning 0022). De är inte mätta om med den nya avgiften. En större skärm kostar inte mer än en mindre med samma
form: hur mycket av ett ting som ritas avgörs av hur stort det vore i ett fönster 800 högt. Havets
glitter och molnen har en egen del av budgeten (1,6 M), eftersom ögat i ett lågt brett fönster ser
hur mycket hav som helst.

Sidans egen räkning är det som håller en bild inom budgeten. Når den 6,55 M ritas resten av
bilden som nivå 1 ritar, utan öarna och träden som bara syns. Det som ritas på nivå 1 kostar som
mest 0,44 M (bana 23; `the_lowest_level_is_the_plain_rest` kräver högst 1,05 M, gränsen från när
en byte kostade 32), och räkningens fel får vara 0,4 M: 6,55 + 1,05 + 0,4 = 8,0. Ingen bana når
taket på nivå 5: `the_highest_level_fits_a_frame` spelar varje bana i 3440 × 1440 (som mest
3,45 M räknat, bana 19) och låter figuren falla från startön åt fyra håll på varje bana i
7680 × 1200, där ögat som följer fallet ser världen från sidan (som mest 3,78 M). Vid `BUDGET`
går sidan ned en nivå.

Träden och öarna vid sidan av banan finns bara i bilden. Figuren springer genom träden. Ingen
landar på öarna: `what_is_only_seen_is_out_of_reach` räknar på varje bana det längsta hopp som
finns från varje plattform vid varje tid, och från huvudet på varje fiende som går att hoppa på,
och kräver en kvarts enhet till godo (minst är 0,33). En figur som faller förbi en ö kan däremot
snudda vid dess sida på vägen ned. Dold (`VISIBILITY`, `vy_suspend`) pausar spelet, och i vila
(före start, i paus, mellan banor, efter loppet) står bilden stilla och sidan begär ingenting.
Figuren styrs bara med tangentbord; korten och raden överst tar också klick. Kortet är så högt
som dess rader blir när värden bryter dem. I ett fönster som är för lågt för alla raderna visas
de sista (poängen står därför sist vid fyren och efter loppet), i det lägsta klienten ger, 196
pixlar, också utan rubrik, och raden överst visar så mycket av ställningen som ryms före
knappen. Det som inte ritas finns i det semantiska trädet ändå: kortets rubrik och alla rader,
raden nederst och sidans namn (SPEC-10.1.1). Tangenterna läses en gång per frame, så samma tryck över
bilder av annan längd ger ett annat spel på några hundradels enheter när; samma tangenter i samma
frames ger samma spel.

Det spelaren i kod inte säger: att en bana är rolig, eller lagom svår för en människa. Den
väntar hellre än den chansar, och den tar aldrig strid med en fiende den kan gå förbi. Ingen
människa har spelat banorna. Modulen är byggd för fart och inte för storlek (`opt-level = 3`):
157 222 byte.

**Vad klienten gör av bilderna** är det sidan är till för att visa, och det beror på datorn. Mätt
på byggmaskinen (två kärnor), mitt i ett hopp på första banan, nivå 1 till 5:

| | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- |
| Mjukvaruvägen, 1280 × 800 (`vy-cli bench`, P50 av 100) | 1,4 ms | 2,8 ms | 4,3 ms | 5,8 ms | 6,6 ms |
| GL-vägens arbete på processorn, 1280 × 800 | 0,4 ms | 0,5 ms | 0,6 ms | 0,8 ms | 1,0 ms |
| GL-vägens arbete på processorn, 1920 × 1080 | 0,4 ms | 0,5 ms | 1,0 ms | 1,4 ms | 1,3 ms |

Mjukvaruvägen är den Mac-klienten ritar med. I fönstret på Windows och Linux ritar grafikkortet
rektanglarna, och sedan `docs/notes/gpu-fyllning.md` också de fyllda polygonerna: klienten
räknar ut varje polygons kanter (några heltal per kant) och shadern fyller den. De två nedre
raderna är det arbete som blir kvar på processorn (`tests/gl.rs` i release; resten av GL-vägens
tid här är en grafikdrivrutin i mjukvara och säger inget om ett grafikkort), och 0,3–0,5 MB går
till kortet per bild. Före ändringen rasteriserades varje `PATH`-yta på processorn och skickades
som en textur: 1,2–5,4 ms och 1,0–3,5 MB i 1280 × 800, 1,7–7,9 ms och 1,7–5,4 MB i
1920 × 1080 (mätt på samma sätt i samma session, med shaderns fyllning avstängd). I
mjukvaruvägen växer arbetet med varje nivå.
Hur det går i ett riktigt fönster är inte mätt här.

## Dockor (`dockor`)

**Visar:** hur många ytor en bild rymmer. Sidan är en testsida och inget spel: två ledade dockor
i gard, femton delar var, som gungar, stegar, slår och sparkar medan ögat svajar runt dem. Varje
del är en tunna av plana ytor, sluten i båda ändar. Sidan vrider hörnen, väljer bort ytor som är
vända från ögat, belyser resten från ett håll, lägger dem i en ordningstabell efter avstånd (640
fack om 5 mm, de bortersta först) och skickar varje yta som en fylld `PATH`. En yta ritas en halv
pixel större än den är, så att ytor som möts överlappar i stället för att visa golvet i sömmen.
Varje leds vinkel är en funktion av en enda klocka som går med `dt_ms`, så samma tider ger samma
display list (SPEC-2.1.5).

**Nivåer:** sex, valda med tangenterna 1–6 eller knappen "Nivå". Sidan börjar på 4. Mätt i
1280 × 800 i bilden efter att nivån valts (konformansfallen `dockor-1280x800@1-level1` till
`-level6`; nivå 4 är fallet utan tillägg):

| Nivå | Ytor per docka | Ritade, båda | Ritsteg | Display list | Bränsle av 8 M |
| --- | --- | --- | --- | --- | --- |
| 1 | 180 | 178 | 197 | 10 kB | 0,45 M (6 %) |
| 2 | 360 | 357 | 376 | 19 kB | 0,81 M (10 %) |
| 3 | 720 | 702 | 721 | 38 kB | 1,53 M (19 %) |
| 4 | 960 | 937 | 956 | 51 kB | 2,05 M (26 %) |
| 5 | 1 200 | 1 171 | 1 190 | 65 kB | 2,54 M (32 %) |
| 6 | 1 500 | 1 450 | 1 469 | 80 kB | 3,12 M (39 %) |

Ungefär hälften av ytorna är vända mot ögat och ritas. Den dyraste bilden på nivå 6 genom alla
rörelser, i sex fönster och med ögat vridet så långt det går, kostar 3,20 M (40 %;
`spec_5_3_3_dockor_reckons_its_frames` kräver 35–45 %). Rasteriseringen tar 1–8 % av sin
budget: ytorna är små. Nivåerna slutar vid 1 500 för att två dockor om 1 980 ytor inte rymdes
när sidan byggdes: 8,71 M (109 %), medan värden tog 32 bränsle per byte av display listen. Sedan
den 30 november 2026 tar den 8, och samma bilder kostar ungefär hälften
(`docs/notes/avgift-per-byte.md`). Nivåer med fler ytor är inte byggda; rasteriseringen är nästa
gräns (`docs/notes/dockor.md`).

**Vad en yta kostar.** En ritad fyrhörning kostar omkring 1 900 bränsle. Av dem är 808 värdens
avgift: 8 bränsle för varje byte den läser ur sidan och varje byte den skriver till display
listen, och en fyrhörning är 45 byte kommandon in och 56 byte ut. På nivå 6 är avgiften omkring
38 % av bilden (71 % när avgiften var 32 och en yta kostade 4 500). Resten är sidans eget arbete: att se på en yta kostar omkring 90 (hörnen vrids, ytan
hålls mot ögat), och en ritad yta omkring 1 100 till (ljus och ordning 360, växa 300, bygga
`PATH` 380).

**Raden nederst** visar till exempel `Nivå 6 av 6 · 2 × 1 500 ytor · 1 450 ritade · 63 bilder/s
· 16,0 ms · 1 469 ritsteg · 80 kB · budget ≈ 39 %`. Bildtakten är det enda tal som beror på
datorn; klienten ritar som mest 62,5 bilder i sekunden, så det nivåerna visar är var datorn
slutar hinna. Budgetandelen räknar sidan ut själv ur vad den skickade, eftersom en sida inte kan
se sitt bränsle; testet håller varje bilds tal inom en och en halv hundradel av vad runtimen
debiterade (som mest 1,0 under och 0,6 över i 2 910 bilder). Ett smalt fönster får en kortare
form av raden, och trädet har alltid hela.

**Används:** 1–6 eller "Nivå" väljer nivå. Mellanslag eller "Paus" stannar dockorna, och då
begär sidan inga frames (SPEC-6.2.2). Pil vänster och höger vrider ögat fem grader i taget, som
mest sextio, och Home vrider tillbaka. Får sidan en `BUDGET`-varning (SPEC-5.3.3) går den ned en
nivå och raden säger vilken nivå som gick över, i ett smalt fönster som "nivå 6 över".

**Capabilities:** inga.

**Gränser:** dockorna är inte figurer i ett spel. De går inte att styra, träffar inte varandra
och har ingen kollision; armar och ben går genom varandra när ytorna sorteras fel, vilket syns
där två delar korsas. Ordningen är per yta efter mittens avstånd, utan z-buffert, så en yta som
skär en annan ritas helt framför eller helt bakom. Golvet är en matta med kanter, mindre än
cirkeln ögat går runt på, så att inget hörn hamnar bakom ögat; med ögat vridet syns dess hörn.

## Hopp med sprites (`hoppsprite`)

**Visar:** sprites (ABI 1.1, `dl_sprite`, SPEC bilaga D) i ett riktigt spel. Sidan är en kopia
av Hopp där roboten, fienderna, mynten och hjärtana ritas som sprites i stället för som fyllda
`PATH`-ytor. Allt annat är Hopps: banorna, fysiken, kameran, öarna, havet, träden, flaggorna,
fyren, nivåerna, raden nederst och topplistan, som sparas under en egen nyckel. Hopp själv är
orörd.

**Bilderna** är Hopps egna kroppar. Skriptet `modules/hoppsprite/res/generate.py` bygger dem av
samma lådor i samma färger och ljus och ritar dem en gång till tre ark som utkastet listar som
resurs 1–3:

- `figur.png`: roboten från åtta håll, ett åttondels varv i taget, i sex lägen (stilla, fyra steg
  i ett språng, i luften). Varje håll är ritat för sig, så att ljuset faller på den som i Hopp,
  och sett så brant som kameran ser figuren.
- `fiender.png`: den som går i fyra steg, den med taggar, den som flyger i fyra vingslag, alla
  tittande åt höger och skuggade per sida som Hopp skuggar sina lådor. Åt vänster är speglat;
  de syns bara framifrån, så ljuset blir detsamma.
- `ting.png`: myntet i åtta steg av ett halvt varv, och hjärtat.

En enhet av världen är 72 pixlar i arken. Sidan väljer ruta efter hur saken vänder sig och vilket
steg den är i (`sprites.rs`), och lägger den där saken står, så stor som en enhet är där
(`actors.rs`). Landar roboten blir den lika mycket lägre som i Hopp, där bara kroppen krymper;
här trycks hela bilden ihop till den höjden. Träffad blinkar den.

**Vad det kostar:** en sprite är 28 byte i listan, och sidan räknar den till 624 bränsle med sitt
eget arbete, där Hopps robot var ett tjugotal ytor. Sidan räknar själv ut vad en bild kostar, som Hopp, och
`spec_5_3_3_hoppsprite_keeps_the_budget_through_a_run` håller räkningen mot runtimen i samma
körningar och med samma gränser som för Hopp: som mest 1,6 hundradelar av budgeten under och 4,2
över. Den dyraste bilden i de körningarna är 3,1 M bränsle (39 %).

**Skillnader mot Hopp:** sprites har ingen dimma, så ett mynt långt bort lyser lika klart som ett
nära. Nivåerna ändrar inte figurerna: de är samma bild på varje nivå, där Hopp ritade dem enklare
på låga nivåer och långt bort. Glöden kring mynt och hjärtan på nivå 4 och 5, antennens puls och
ögon som blinkar finns inte, och ryggens lampa lyser men slår inte; det skulle vara fler bilder.
Sett snett från sidan av kameran är en sprite platt, där Hopps lådor vrider sig med perspektivet.
Arken är ritade för ungefär skala 1: i ett fönster med skala 2 förstoras de omkring två och en
halv gång, och kanterna blir trappsteg.

**Används:** som Hopp. Sidan kräver en klient med ABI 1.1 (v0.4.0 eller senare) och finns på den
publika sajten; lokalt går den att köra som de andra, och provbygget för Windows
(`windows-prov.yml`) har den med en egen `.cmd`.

**Capabilities:** `storage` (512 KB) för topplistan, under nyckeln `hoppsprite`.

**Fall:** Hopps sexton med samma händelser, och de som spelar en bana är samma bots spel.

## Hopp 3D (`hopp3d`)

**Visar:** 3D-lagret (ABI 1.1, `m3_model`, `dl_scene` och `dl_mesh`, SPEC bilaga D) i ett riktigt
spel. Sidan är en kopia av Hopp där världen är modeller som klienten ritar med ljus, skuggor,
texturer och dis: öar med gräs och sten, träd, flaggor som vajar, moln, ett hav, fiender, mynt,
hjärtan och fyren. Banorna, fysiken, kameran, nivåerna, raden nederst och topplistan är Hopps;
topplistan sparas under en egen nyckel. Hopp själv är orörd.

**Modellerna** räknar sidan fram själv. De är `tools/koncept3d/modeller.py`, skriptet som ritade
facit, översatt till Rust: samma slump, samma brus och samma ordning, så att första banan blir
samma 755 415 trianglar som i facit, på 1,2 · 10⁻⁷ när. De fem bilderna i `modules/hopp3d/res/`
skriver `tools/koncept3d/bilder.py` ur samma skript.

**Bygget:** en bana byggs i bitar, rader av en ö, en bit gräs, ett träd eller en fiendes del i
taget, det som ligger närmast figuren längs banan först: först figurens egen ö, sedan havet, så
att diset är blått hav inom en sekund, sedan det runt omkring och molnen, och sist det längst
bort. Varje bit har en uppskattad kostnad, mätt mot vad den tog, och världen ritas medan den
byggs, så långt den har kommit. Spelet kan börja när det som ligger närmast är byggt, efter
92–137 frames (omkring två sekunder), och resten byggs medan man spelar, inom det varje frame har
kvar. Då ritas världen inom en mindre andel än när den är hel: det längst bort lämnas bort först,
havet, himlen och molnen sist, och raden säger "bygger NN %". En bana är hel efter omkring
480–700 frames, och då växer världen in till sin hela andel under 45 frames. Rader och gräs
laddas upp som en modell per sida eller ö. Mellan spelet och ett foto av första banan byggs bara
det om som har en annan detaljnivå: havet, och berget och träden långt ut.

**Ritandet:** varje frame lägger en `SCENE` och en `MESH` per del som syns. Sidan sållar bort det
som är utanför bilden och inte kastar skugga in i den. Det som ritas får kosta högst 4,9 miljoner
bränsle, 8 per triangel och 820 per `MESH`. Är det mer lämnas det minst viktiga bort, och av det
det längst bort först: gräset, sedan molnen, sedan öar och träd vid sidan av vägen. Det som spelet
bara ser på avstånd byggs enklare än i facit: träden och berget under öarna långt ut, havet, och
molnen mer än 60 enheter framför ögat, som byggs om finare när de kommer närmare. Då ryms hela
facits vy på första banan, gräset och molnhavet med. På 11 av de 24 banorna lämnas fortfarande
upp till 143 000 trianglar bort vid start i 1280 × 800: mest gräs långt bort, och på bana 16 och
19 även träd vid sidan av vägen och några moln. En flagga nära figuren får ny duk 15 gånger i
sekunden, en i taget, och en frame som gör en duk bygger inget nytt moln.

**Vad det kostar:** `spec_5_3_3_hopp3d_keeps_the_budget_through_a_run` kör bana 24 i 3440 × 1440,
bana 16 med fiender, bana 22 i 1920 × 1080 och första banan i en remsa 100 hög, och
`spec_5_3_3_hopp3d_builds_as_it_runs_within_the_budget` startar banorna 24, 16 och 1 direkt och
börjar om när figuren har fallit för många gånger, så att det som byggs byggs medan man spelar.
Den dyraste framen kostar 6,9 miljoner bränsle (86 %), en frame när banan är byggd; en frame som
bygger kostar som mest omkring 84 %. Sidans egen räkning i raden ligger som mest 3 hundradelar av
budgeten under och 5 över det runtimen tog, när banan är byggd.

**Fotolägen:** F visar facits bild från Hopps vy och N den nära bilden, båda av första banan 37
steg efter start. Esc går tillbaka; andra tangenter och klick gör ingenting i ett fotoläge. I ett fotoläge ritas allt, utan sållning och utan tak, och
sidans display list har bara 3D-lagret, som facit. `the_3d_layer_draws_the_facit` håller de två
fallen inom 0,5 % av bilderna i `docs/3d-lager/facit/`.

**Skillnader mot Hopp:** banan tar ett par sekunder att bygga innan den kan spelas, och att byta
bana bygger om den; långt bort fylls den på medan man spelar de första sekunderna. Nivåerna 1–5
styr vad som ritas: gräset finns på nivå 5, molnen från nivå 4 och skuggorna från nivå 3.

**Används:** som Hopp. Sidan kräver en klient med ABI 1.1 (v0.4.0 eller senare) och finns på den
publika sajten. Fönstret ritar världen på grafikkortet. Ett fönster utan grafikkort,
som Vy på macOS i dag, ritar bara en värld som är lätt (SPEC-11.3.4). Hopp 3D:s värld är tyngre än
så: där syns himlen, raden och korten utan världen, och adressfältet säger "3D: behöver
grafikkort". `vy-cli render` och konformansen ritar alltid världen, med bilderna som resurser i
utkastets ordning:

```sh
r=modules/hopp3d/res
cargo run -p vy-cli -- render target/wasm/hopp3d.wasm --out hopp3d.png --size 800x600 \
  --frames 1000 --grant storage --resource $r/grass.png --resource $r/rock.png \
  --resource $r/bark.png --resource $r/leaves.png --resource $r/arrows.png
```

**Capabilities:** `storage` (512 KB) för topplistan, under nyckeln `hopp3d`.

**Fall:** fyra. De två fotolägena, kortet före start när banan är byggd, och Hopps två hopp över
till första plattformen med myntet.

## Tassar (`tassar`)

Ett samarbetsspel för två vid samma tangentbord, ritat genom 3D-lagret (ABI 1.1, SPEC bilaga D).
Två hundar går på bakbenen genom femton hinderbanor som ingen av dem klarar ensam. Från bana 6
bor det någon i banorna, och den sista har en boss. Sidan begär ingenting och sparar ingenting:
bästa tiderna lever så länge sidan är öppen.

| | Springa | Hoppa |
| --- | --- | --- |
| **Kex**, ljus med orange halsduk | W, A, S, D | mellanslag |
| **Lakrits**, mörk med blå halsduk | piltangenterna | höger Ctrl |

Esc är paus, R tar båda till senaste mötesplatsen, och före start väljer vänster och höger pil
(eller A och D) bana. Hoppet blir högre ju längre tangenten hålls.

**På servern.** Tassar ligger på den publika servern, `vy://www.vyber.se/tassar`,
och öppnas med v0.4.0 eller senare. Ägaren lade den där den 4 december 2026, före frysningen av
ABI 1.1, för att prova den som en sida hämtas på riktigt (`docs/notes/tassar-pa-servern.md`);
sedan v0.4.0 ligger alla sidor för 1.1 där. En äldre klient (v0.3.x) kör ingenting av sidan: den
avvisar modulen för importerna den inte har (SPEC-5.2) och visar sidans reservtext, som säger att
sidan kräver ABI 1.1.

**Det två gör för varandra:**

- **Knappar i marken.** En knapp är på medan en hund står på den. Knappen och det den styr har
  samma färg, och knappen lyser i den färgen i alla ljus. En bro åker ut, en hiss går upp, en
  flotte går över eller dammsugarna stannar.
- **Dubbelknappar** (rosa) vill ha en hund var samtidigt, och det de öppnar står sedan kvar.
- **Tidsknappen** i hamnen håller vindbryggan nere 1,6 sekunder efter att den släppts, och
  blinkar medan tiden går.
- **Kompisens huvud** går att stå på, och den som står där följer med dit den andra går. Ett
  hopp når 1,7 och en hund tar sig ensam upp på en kant som är 2,0. Kanterna för två är 2,6.
- **Golv i en hunds färg** bär bara den hunden. Den andra faller igenom, men kan åka på huvudet.
- **Språngbrädan och gejsern** skjuter upp den som står på dem när den andra trampar på knappen.
- **Dammsugarna** i huset skickar den som rör dem till mötesplatsen. En knapp stannar dem, och
  då går de att hoppa upp på.
- **Rullbanden** i fabriken går fortare än en hund springer, och den som lämnar ett band som
  går, med ett hopp eller över kanten, tar bandets fart med sig. Det första står still medan någon står på dess knapp. De sista två
  har en rosa knapp var: den hålls bara av den som springer på stället.

**De som bor i banorna** (från bana 6). En regel för alla: den som nuddar en från sidan är
tillbaka på mötesplatsen, och den som kommer ner på en uppifrån har tagit den och studsar upp
igen. Den som är tagen är borta resten av banan.

- **De små** går fram och tillbaka (igelkottar, krabbor, hönor, mullvadar, sälungar), eller
  sover, ofta på en knapp som behövs. Den som sover på en knapp täcker hela knappen: ingen
  står på den bredvid.
- **Jagarna** (måsen, gässen, rävarna, stationskatten, sorteraren) springer mot den som kommer
  in på deras gård, men aldrig utanför den. Den som står på en knapp i gården kan inte fly.
- **De höga** (fågelskrämman, stentrollet, snögubben) är 2,3 höga. Ett hopp når 1,7, och en
  studs från en liten når 1,8: de höga tar man från kompisens huvud. Var och en står i en port
  som inte lämnar plats för en hund bredvid, mellan höbalar, berg eller isblock.
- **Hatt i en hunds färg** betyder att bara den hunden kan ta den. Den andra studsar bara. Det
  avgör ofta vem som måste gå först.

**Bossen**, Storsugaren i bana 15, är dammsugarnas storebror och tål tre träffar. Den kör rakt
på den hund som står på dess golv; på balkongen och längs väggarna når den ingen. En träff är
att komma ner på knappen på dess tak, 2,6 upp, alltså från kompisens huvud, medan den är yr.

1. En hund håller en knapp vid väggen så att en spärr åker upp ur golvet, den andra ställer sig
   bakom spärren. Storsugaren kör in i den och är yr i nio sekunder. Spärren ska vara uppe
   innan den börjar köra, och den som står på en spärr som är uppe är tillbaka på mötesplatsen.
2. Samma sak med spärren på andra sidan (den första är trasig). Knappen på taket är nu blå:
   Lakrits ska vara överst. Två små släpps ut på golvet.
3. Båda spärrarna är trasiga. En hund på var rosa knapp bryter strömmen, som är borta i tolv
   sekunder efter att knapparna släppts. Knappen på taket är orange: Kex överst.

Efter den tredje träffen släpper den bron till kojan.

Ingen åker ut. Den som ramlar kommer ner på senaste mötesplatsen, mattan där båda har varit
samtidigt; den som åker på den andras huvud räknas som där. Banan är klar när båda är på mattan
framför kojan. Ett koppel håller hundarna inom 18 enheter från varandra, så att det enda ögat
rymmer båda; ögat backar när de går isär. En hiss som kommer ner på en hund stannar på dess
huvud och väntar.

**De femton platserna** ligger på marken, var och en med sitt ljus och sina färger
(`modules/tassar/src/course.rs`, `course/more.rs`, `scenery.rs`):

| | Plats | Det nya där |
| --- | --- | --- |
| 1 | Trädgården, dag | bäck att hoppa, damm med bro som en knapp håller ut, terrass via kompisens huvud och hiss, dubbelknappar |
| 2 | Hamnen, kväll | flotte som den ena skickar över åt den andra, språngbräda upp på kajen, vindbrygga på tid |
| 3 | Huset, lampljus | gång där tre dammsugare städar tills en knapp stannar dem, vägen över möblerna, en låda som trappsteg, diskho, och en spis som är på |
| 4 | Taken, natt | ljusbroar som bara bär den ena, sedan en väg var till var sitt tak där var och en håller ut den andras bro |
| 5 | Fjället, snö | allt en gång till: issteg, en bro i var färg med byte på klippan emellan, linbana, gejser |
| 6 | Parken, dag | igelkottar; två som sover på brons knappar, en i var hatt; gungbräda upp till trädkojan |
| 7 | Stranden, dag | luftmadrass som bara bär Kex, och en krabba där den landar för den som åker att hoppa ner på; klippa med krabba på; mås vid flottens knapp |
| 8 | Bondgården, kväll | gäss vid brons knappar, den bortre i blå hatt så att Lakrits går först; fågelskrämma mellan höbalarna; vagn; en knapp uppe på höet |
| 9 | Tivolit, natt | radiobilar som inte stannar; en ljusbro var med en ö emellan där någon i den andras hatt går; kanon upp på scenen |
| 10 | Skogen, skymning | en stock var till en glänta var, där någon i den andras hatt sover på knappen; gläntorna ligger längre isär än ett hopp; två rävar vid de sista knapparna |
| 11 | Gruvan, lampor | hiss med en knapp nere och en uppe; vagn över det som glöder, och ett stentroll där den stannar |
| 12 | Vinterviken, snö | isflak som går av sig självt; snögubbe i en port av isblock på den smala isen; sälungar i hatt på de rosa knapparna |
| 13 | Stationen, natt | trallor att passera bakom; godsvagnar tvärs över spåret som rullar isär medan en gul knapp hålls, en knapp på var perrong; stationskatten vid den turkosa knappen, vars vagnar står isär 2,6 sekunder efter att den släppts |
| 14 | Fabriken, lampljus | band åt fel håll tills en knapp stannar det, och en sorterare i orange hatt så att Kex går först; band i sidled; två band att springa på stället på |
| 15 | Verkstaden, lampljus | bossen |

Det här kräver inte två: vindbryggan, linbanan, de två vägarna på taken, radiobilarna,
trallorna och de sista godsvagnarna på stationen (den som höll knappen hinner igenom själv), och
banden i sidled. De små och jagarna utan hatt kan en hund ta ensam. Varje bana har minst ett
hinder som är byggt för två; vilka av dem testerna håller står under Testerna.

**Spelet** går i steg om 4 ms oavsett vad bildrutorna tar, så samma tangenter ger samma spel
(`world.rs`). Världen är lådor längs axlarna: block, det som rör sig, och den andra hundens huvud.

**Modellerna** räknar sidan fram själv, utan bilder: lådor i band och rutor, rundade lådor,
skivor och koner med färg i hörnen. En bildruta som bygger tar nästa modell tills den har byggt
2 000 hörn, och ingen modell har fler än 2 500, så en bildruta bygger under 4 500. Trädgården med
hundarna är byggd på 17 bildrutor, de andra banorna på 4–10. En bildruta ritar 44–78 `MESH` med
17 000–43 000 trianglar.

**Modulen är byggd för storlek** (`opt-level = "s"`). Med femton banor var den 276 189 byte
byggd för fart, och vad en träff i kompileringscachen kostar växer med modulen (SPEC-13.1.4):
byggd för storlek är den 191 033 byte (186 KB), mot 188 316 med fem banor. Det kostar bränsle,
se tabellen, och ingenting i bilderna eller i spelet: samma tangenter ger samma spel.

**Budgeten.** `spec_5_3_3_tassar_is_played_through_within_the_budget` spelar varje bana från
start till kortet vid kojan i den byggda modulen, i 1280 × 800, med tangenterna i
`modules/tassar/ways/`. `spec_5_3_3_tassar_keeps_the_budget_on_every_course` kör alla banor i
1280 × 800, och var tredje och den sista också i 640 × 400 och 3440 × 1440.

| | Av budgeten |
| --- | --- |
| Dyraste bildruta som bygger | 70 % (5,6 M bränsle, gruvan) |
| En bildruta i spel | 4–7 % (0,33–0,59 M) |
| Dyraste bild för rasteriseringen (SPEC-D.4.1) | 72 % (stationen) |

Lagret debiteras efter rutan kring varje triangel, i fönstret och i skuggkartan. En lång smal
triangel som ligger snett har en ruta många gånger sin egen yta. Därför är långa väggar delade i
längder om tre enheter, och häckar, rummets väggar och det som går djupt ner kastar ingen skugga.
På en dator utan grafikkort är världen för tung för processorn, och fönstret visar sidan utan den
(SPEC-11.3.4), som för Hopp 3D.

**Höger Ctrl är sidans tangent.** I `vy-shell` stänger höger Ctrl ensam av skalets egna
kommandon medan sidan har tangentbordet: flikar, adressfält, sök, zoom och markera allt. Annars
hade Ctrl+W stängt fliken när den ena hoppar och den andra springer framåt. Kopiera, klipp ut och
klistra in fungerar med vilken Ctrl som helst (SPEC-8.2.4). Vänster Ctrl, båda tillsammans och
höger Ctrl i adressfältet, sökfältet eller ett textfält på sidan fungerar som förut
(`the_right_ctrl_key_alone_is_the_pages`).

**Testerna** (`modules/tassar/src/tests.rs`) spelar varje bana med två styrda spelare som kan
vägen (`bot.rs`), i världen och genom sidan med tangenterna, fram till kortet "Framme!".
Tangenterna de trycker ligger i `ways/`, och `vy-cli` spelar upp dem mot den byggda modulen: den
kommer fram med samma tid och samma ben, i wasm som på maskinen som skrev ner dem.

- **En ensam hund** hoppar ett gap på 4,6 och tar en kant på 2,0, mätt i spelet. Varje bro som
  en knapp håller ut, varje golv för en och varje hiss är till för mer än så.
- **Ingenting ligger ute** innan dess knapp hålls, och flotten hinner hem före den som skickade
  den.
- **Kojan och mötesplatserna** vill ha båda.
- **Varje knapp syns** från ögat när den behövs, och ingenstans där en hund kan stå är en grop
  som gömmer den.
- **De som bor i banorna:** från sidan börjar hunden om, uppifrån är den tagen och hunden
  studsar; en i hatt tas bara av sin hund; en ensam hund tar aldrig en hög, från något hopp, och
  en studs når inte upp; en jagare lämnar inte sin gård.
- **Hattarna** sitter på dem som raderna nederst säger, i varje bana. Knappen någon i hatt
  sover på trycks inte av den andra hunden, var på knappen den än ställs och från vilket håll
  den än går in (sju knappar, 1 089 platser var).
- **Banden:** en ensam hund kommer inte upp för bandet som går: inte springande, inte
  hoppande, inte genom att kliva av bandets kant och hoppa innan fallet, och inte längs kanten,
  av och på igen med tangentbyten varje bildruta (120 inställningar av det receptet). Testerna
  är uppräknade försök, inte bevis.
- **De höga kommer ingen förbi ensam:** från varje plats framför fågelskrämman, stentrollet och
  snögubben går en hund rakt fram, hoppar, och hoppar ut runt portens utsida och in igen, och
  kommer aldrig förbi.
- **En vägg vid markens kant går inte att hänga på.** Den som hoppar ut förbi höbalarnas ände
  och trycker sig in mot deras utsida faller. Före rättelsen hängde hunden kvar där och gick
  längs väggen: ett steg upp på 0,3 togs också när väggen genast knuffade av hunden igen.
  Regeln är densamma åt alla fyra håll, och ett steg på 0,3 med plats att stå på tas som förut.
- **Där en granskning kom igenom ensam** (0043): skogens gläntor ligger längre isär än något
  hopp från kanten, längs hela gläntan; stationens godsvagnar går inte att hoppa över, gå runt
  längs perrongkanten, hoppa runt (de når 2 utanför kanten) eller hinna igenom för den som höll
  knappen, och de stänger om den som står kvar emellan.
- **Raderna säger vem som går först** innan någon har gått: vid flotten, bron och bandet
  nämner raden den hund vars hatt väntar på andra sidan.
- **Bossen:** utan spärr kör den in i väggen och hem igen; en ensam hund kommer aldrig upp på
  den, från golvet eller från kanten vid väggen; yr vaknar den igen och inget är trasigt; den
  andra knappen är Lakrits; de små sover till första träffen; bron till kojan ligger inne till
  den tredje.
- **Bossens spärrar:** en spärr stoppar den bara om den var helt uppe innan den började köra,
  den här gången; den som står på en spärrs plats när den kommer upp börjar om utan att lyftas;
  yr är den i nio sekunder; en spärr som gett en träff är trasig och
  kommer inte upp igen; knappen på taket räknas bara medan den är yr; den andra är Lakrits och
  den tredje Kex, också när den andra hunden står bredvid; på väg hem är den farlig; den som
  står på kanten lämnar den; strömmen bryts först efter två träffar och är borta i tolv
  sekunder.
- **Övrigt:** ledningarna gör det de säger, ett färgat golv bär bara sin hund, en dammsugare är
  farlig tills den är stannad, kopplet håller, varje tangent styr sin hund och ingen annan, och
  varje bana byggs och ritas utan att något nekas.

## Arena (`arena`)

Ett spel i förstaperson för två lag om fem i ett rum på servern, med köp av vapen och granater i
början av varje runda, som i den sortens spel. Fem spel finns; det femte, **Racet**, är ett
lopp på cykel eller skidor och står för sig själv nedan. I **Utslagning** vinner det lag
som slår ut det andra rundan. I **Zoner** anfaller lagen varannan runda: anfallarna vinner om de
tar en av banans två zoner och håller den i 25 sekunder, försvararna om tiden går ut, och ett lag
som slås ut har förlorat. Först till tio rundor vinner matchen, bäst av nitton (fem före Arena 26). Varje spel har sin bana,
Utslagning och Zoner två var som turas om match för match. Utslagning spelas på Kanalen (80 × 60 meter: en torrlagd kanal mellan lagen och staden två och en
halv meter över dess botten, två broar och en gång på en slussport över den, en trappa och en
slipramp ner i den från varje kaj, och en kulvert under staden till en gård och vidare ut i
kanalen) och på **Fabriken** (Arena 28, se nedan). Zoner spelas på Varvet (96 × 80 meter; zon A i en båthall med ett galleri längs ena
väggen, zon B nere i en docka med kajer på tre sidor, en ramp upp och en tunnel ut, och mitt på ett
fartyg på sina pallar: däcket fem meter upp nås av en trappa och en ramp, och under skrovet går man
igenom) och på **Djungeln** (Arena 29, se nedan). Sist kvar spelas på Staden och **Fjället** (Arena 30, se nedan), och Flaggan på Gården och **Skärgården** (Arena 31, se nedan). Till och med Arena 18 hade spelen fler banor som
turades om: Hamnen, Kvarteret, Ruinen och Bangården i Utslagning, Lagret och Borgen i Zoner, Byn
och Bruket i Sist kvar. De togs bort i Arena 19, för ägaren ville bara ha kvar banorna med höjd,
trappor och ramper; nya banor av det slaget kommer i deras ställe. En ramp går man på som i en trappa, men sidan ritar den som en slät lutning och figurerna
på lutningen; bottarna går under broarna och fartyget, inte över dem. Med ett Vy-ID följer
inställningarna och tangenterna kontot: klienten frågar en gång, i sin egen rad, om sidan får veta
vem spelaren är (efter ett tryck i Arenas meny), och sidan sparar dem sedan på sin server
(`docs/identitet/README.md`, "Det en sida sparar"). I **Sist kvar** är var och en för sig: alla vaknar med bara en kniv på olika ställen i en
stad, letar upp vapen och den som står kvar sist vinner (se nedan). Bottar fyller lagen, så en ensam
spelare kan spela direkt. Bakgrunden, protokollet och
vad som är ägarens beslut står i `docs/multiplayer/README.md`.

**Startmenyn och rummen.** Sidan börjar i en meny över en långsam vy av banan och går inte in i
något rum av sig själv. Menyn är en list nedför vänsterkanten med spelets namn, spelarens namn och
fyra flikar, och bredvid den en panel med det fliken har: **Spela**, **Eget rum**,
**Inställningar** (musens känslighet, ljudstyrkan, musikens styrka och omvänd mus) och
**Tangenter**. Under Spela väljer man spel, och "Spela nu" (eller Enter) går in i ett öppet rum för
det valda spelet, där vem som helst hamnar: det fullaste av spelets öppna rum som har plats, eller
det första när ingen spelar; är det fullt tar sidan nästa, runt till det första. Under det står
listan över rummen på servern (`list`, `docs/multiplayer/README.md`): varje rum med spel, bana, hur
långt det kommit (runda och ställning, eller hur många som står kvar) och hur många som spelar och
hur många bottar, de fullaste först. Ett klick väljer ett rum, och "Gå med" eller ett klick till går
in; ett fullt rum syns men går inte att gå in i. Servern listar bara öppna rum och de egna rum vars
skapare kryssat i "Visa rummet i listan", så ett annat eget rum syns aldrig där. Ett öppet rum
spelar spelets bana med bottar på medel. "Eget rum" tar en rumskod på upp till åtta
bokstäver och siffror: den som skriver en kod som inte finns skapar rummet och väljer spel, bana och
bottar (inga, lätta, medel eller svåra), och den som skriver en kod som finns kommer in i det
rummet. Banan är det valda spelets. En tom kod ger en ny med fyra bokstäver, som
står i pausmenyn att ge till den man vill spela med. Den som har varit längst i ett eget rum är dess
värd och kan byta spel, bana, bottar och om den som är ute får ta över en bot från pausmenyn; det
börjar en ny match. Värden kan också starta om matchen med det rummet spelar (två klick, så att
ingen gör det av misstag), och alla i rummet får veta det. Värden kan starta högst två matcher i
rad och sedan en i sekunden; ett byte som kommer tätare väntar sin tur. Ett öppet rum har ingen värd och spelar det det började med, och den som väljer "Spela nu"
släpps bara in i ett rum som är öppet och spelar det valda spelet: ett rum som någon har gjort för
hand under ett öppet rums kod går sidan förbi. Namnet och inställningarna sparas mellan besöken
(capability `storage`, 512 KB).

**Banorna har höjd och skydd.** Varje lag börjar på en gård bakom en mur med tre utgångar, och
ingen ser från den ena gården in i den andra, inte heller från ett hopp eller från en låda på
gården: det första skottet faller tidigast några sekunder in i rundan. Mellan gårdarna finns trappor att gå uppför (en kvarts meter per steg), lådor att hoppa
upp på, avsatser och tak att stå på och låga murar att ducka bakom. Inget hänger i luften (en balk,
en överliggare eller ett rör har något under sig eller bredvid sig inom en meter från båda
ändarna), och ingen väg mellan två saker i vägen är smalare än en och en halv meter: det som står nära en vägg står intill den. Två tester
(`nothing_on_a_map_hangs_in_the_air`, `no_way_is_too_narrow_to_go_through`) håller det.

**Styrning.** Musen låses när spelaren kommer in i ett rum (ABI 1.2, SPEC bilaga E) och förblir låst
tills spelaren trycker Escape, som visar pausmenyn (fortsätt, lämna rummet, rummets kod,
inställningarna). Också butiken sköts med låst mus: sidan ritar en egen pekare som musen flyttar, så
ingen runda börjar med ett klick för att komma tillbaka in. Vad varje tangent och knapp gör ställer
spelaren in under fliken "Tangenter" i menyn, två tangenter eller musknappar per sak (vilken
tangent som helst utom Escape; Backsteg tömmer en ruta, och en tangent som en annan sak hade tas
från den, vilket sidan säger); inställningen sparas. Från början går W, A, S och D, Skift smyger,
mellanslag hoppar och Ctrl (och C) duckar; vänster knapp skjuter och höger knapp fäller upp
kikarsiktet på de två gevär som har ett. R laddar om, 1, 2 och 3 tar fram det långa vapnet, pistolen
och kniven, 4, 5, 6 och 7 spränggranaten, bländgranaten, rökgranaten och napalmen, Q det förra
vapnet och hjulet bläddrar genom det spelaren bär (hjulet upp och ner kan också läggas på en sak,
som "Hjul upp" och "Hjul ner") (det står i bild nere till höger, med en tangent för varje sak). B
öppnar butiken, F granskar vapnet i handen (vrider det så att båda sidorna syns, eller leker med
kniven, varje kniv på sina sätt), G släpper det, E tar upp ett vapen på marken i utbyte mot det man
har eller tar över en bot, Tab visar ställningen och V spurtar. Tangenter som sparats före F och G fanns läses
som de var satta; F, som då var en andra knapp för att skjuta, granskar nu. Plus och minus ändrar
musens känslighet som reglaget i menyn gör; med siktet uppe vrider samma handrörelse knappt en
tredjedel så mycket. Piltangenterna vrider blicken, de som inte är inställda till något annat: från
början går upp- och nedpilen framåt och bakåt, och vänster- och högerpilen vrider. Att Ctrl kan
ducka kom med ABI 1.3: medan musen är låst är en tangent med Ctrl sidans och inte klientens
(SPEC-F.3.1), så Ctrl+W går framåt hukande och stänger inte fliken.

**Spurt, glidning och klättring** (Arena 20). V, eller två snabba tryck på framåt, är en spurt: 35 %
fortare än att springa med det man har i handen, så länge andningen räcker. Spurten går bara åt det
håll man ser, med högst 67,5 grader åt sidan. Andningen räcker fem sekunder och syns som ett tunt
streck under hälsan medan den inte är hel; den kommer tillbaka 1,2 sekunder efter spurten, hel på
tio sekunder, och en ny spurt börjar först när det finns en halv sekund. Spurten slutar när framåt
släpps, när man smyger, fäller upp siktet, skjuter, vänder sig bort eller sätter sig på en cykel,
och när andningen tar slut (då hörs spelaren andas tungt); sedan trycker man V igen. Trycker man
ducka två gånger snabbt (inom 0,3 sekunder) när man springer eller spurtar glider man; sidan räknar
trycken och säger det med draget (Arena 21, trådens version 18). Man glider lågt och fort åt det
håll man sprang,
långsammare och långsammare, i 0,8 sekunder och omkring fem meter med kniven, vad tangenterna än
säger under tiden; ett hopp avbryter glidningen. En glidning kostar 1,2 sekunder andning, så den
som glider om och om igen kommer inte längre än den som spurtar (granskning 0092, fynd 2). Hoppar
man mot en kant mellan en och 1,9 meter över fötterna, med plats ovanpå, klättrar man upp på den:
hoppet börjar så mycket fortare som behövs för att fötterna ska nå upp. Allt det är reglernas
(`rules/src/motion.rs`, `geo::Ground::leap_speed`), så rummet och sidan räknar det lika, och sidan
visar det genast utan att vänta på rummet; rummet tar ett sent drag där dess stämpel säger, också
mitt i en glidning (fynd 5). Bottarna spurtar, glider och klättrar inte. I spurten bärs vapnet lågt
och snett över kroppen och studsar mer; den som glider sitter lågt med det ena benet framför sig.
Glidningen hörs mot det man glider på, och händerna och fötterna mot kanten man klättrar upp på. En
cykel klättrar inte och går bakåt i halv fart (granskning 0088, fynd 8; 0092, fynd 6 och 8). Åt
sidan går den lika fort som framåt, som ägaren ville (Arena 21): den vrids en bit mot det håll den
går och lutar sig in, och däcken tjuter som en bils som sladdar, på gräs och sand skrapar de som en
glidning. Cykeln hörs också när den rullar: navets snabba tickande och däckens sus, en gång varje
halvt varv av vevarna.

**Fraktionerna** (Arena 23). I utslagning och zonspelet drar rummet en fraktion till varje lag när
matchen börjar, olika för de två lagen, ur rummets frö och matchens nummer. I Sist kvar har ingen
någon. Varje fraktion har en egenskap som alltid gäller och en förmåga på X, som är redo när
rundans spel börjar och igen en stund efter att den använts. Infiltratörerna hörs knappt när de
går och blir nästan osynliga i fyra sekunder med Skugga, tills de skjuter; en bott ser dem då bara
inom fyra meter, och inte heller på hörnkartan. Barbarerna börjar med 110 i hälsa, deras kniv tar en och en halv gång så mycket,
och Stridsrop gör laget inom tio meter en tredjedel tåligare i fem sekunder. Magikerna ser den i det
andra laget som skjuter genom väggar i två sekunder, och Eldklot flyger i en båge som
granatkastarens skott, smäller och tänder en liten eld där det slår ner. Kemisterna bränns inte av
eld och ser inte röken, varken i bilden eller på hörnkartan, och Giftmoln är ett
grönt moln som skadar det andra laget i sju sekunder, men inte genom väggar. Cyborgerna får rustning
och hjälm varje runda, och Skanning visar det andra laget inom trettio meter genom väggar i tre
sekunder; lagets bottar går dit, men skjuter inte genom väggarna. Sidan säger i köptiden vilka lagen är, och visar förmågan och hur redo den är över
hälsan. Svaret säger lagens fraktioner, när spelarens förmåga är redo och vad förmågorna gör med
varje figur (trådens version 20). De lättaste bottarna använder inte förmågorna.

Varje fraktion har sina egna kläder (Arena 24), två agenter var som laget bär i tur och ordning:
infiltratörerna i svart med mörkerglasögon eller huva, barbarerna i päls och läder med vildt hår
eller horn och krigsmålning, magikerna i kåpor med runor och luva eller diadem, kemisterna i
skyddsdräkt med gasmask eller andningsskydd och tankar på ryggen, cyborgerna med plåtar, armar av
metall och ett lysande öga eller ett visir. Spelaren ser sin fraktions armar framför sig. I Sist
kvar bär alla de sex agenterna som förut. Sidan bygger fraktionernas delar efter granaterna, och
matchens två fraktioner före ljuden; en agent vars delar inte är klara ritas som sin fraktions
förste, eller som det blå lagets. Fallen `klader-*` visar varje fraktion.

Varje fraktion har sina egna vapen (Arena 25): butiken säljer sex eller sju, bland dem fraktionens
eget, och vapen som ligger på marken tar vem som helst. Infiltratörerna börjar med en ljuddämpad
pistol som knappt hörs och vars skott inte syns, och köper prickskyttegeväret; Barbarerna köper
stridsyxan, som hugger som kniven men når 2,2 meter och går genom västen; Magikerna köper staven,
vars lysande skott smäller lite där de träffar; Cyborgerna köper rälsgeväret, vars skott går genom
de flesta väggar; Kemisterna köper granaterna för halva priset och bär två napalm. Bottarna köper
det deras fraktion säljer. Vilka vapen varje fraktion har står i `docs/notes/arena-25.md`. Fallen
`kopyxa` och `kopralsgevar` visar två fraktioners butiker, och `yxa`, `stav` och `ralsgevar` deras
vapen i handen (trådens version 23).

**Landminor** (Arena 24). Sist bland granaterna i butiken: tre minor för 3 000, och inga fler förrän
de är lagda. Tangenten 8 tar en mina i handen, och avtryckaren lägger den på marken en halv meter
framför fötterna, eller vid fötterna där det inte finns plats framför (mot en vägg); nästa är i
handen en stund efter, och efter den sista vapnet. En mina är armerad en och en halv sekund efter
att den lagts, och smäller som en spränggranat när någon i det andra laget står på den, om inget
står emellan; där alla är för sig själva smäller den under vem som helst utom den som lade den.
Det egna laget ser sina minor, med ett rött ljus som blinkar när de är armerade, och hör när en
lagkamrat lägger en. Det andra laget får inget om minan i rummets svar, varken den eller när den
lades, förrän någon av det står inom två meter från den: då ser den ett svagt rött ljus. Rummet
har plats för trettio minor; en till tar platsen av läggarens äldsta. En mina vars läggare har
gått är ingens. Minorna försvinner när nästa runda börjar. I Sist kvar ligger minor där vapnen
ligger, två åt gången, och den som har färre än tre tar dem; bottarna lägger inga. Fallet `minor`
visar en mina i handen och två armerade på kajen (trådens version 21).

**Flaggan** (Arena 26). En mot en på en liten bana, Gården (52 × 34 meter, på gräs i sommarljus),
och sedan Arena 31 också på Skärgården (se nedan), som turas om med Gården match för match:
flaggan står på sin stång mitt på en låg stenyta, och den som når den bär den. Den som bär hem
flaggan till sin egen start, där den köper, vinner rundan, och först till fyra rundor av sju vinner
matchen; går tiden ut (tre minuter) vinner ingen. Den som slås ut tappar flaggan där den föll och
kommer tillbaka vid sin start tre sekunder senare, hel och med de vapen den köpt; inget faller av
den. En flagga som ligger går tillbaka till mitten efter femton sekunder. Varje start ligger bakom
tre höga tegelskärmar, förskjutna så att ingen start ser den andra, med en väg mellan dem; längs
norr en balkong med en trappa upp och en container, längs söder lådor och en låg mur, och kring
mitten två pelare, en låg mur och rabatter. Ett rum tar en människa i varje lag och fyller med en
bot; botten springer efter flaggan, hem med den, eller efter den som bär den, och skjuter medan den
springer. Raden i mitten säger vem som har flaggan och när spelaren kommer tillbaka, och den lilla
kartan visar flaggan. Fallen `flaggan`, `flaggbar`, `flaggtagen` och `flaggtillbaka` visar den
(trådens version 24; `docs/notes/arena-26.md`).

**Det som går sönder, och barrikaderna** (Arena 22). Kanalen och Varvet har dörrar av bräder
(DOOR), tunna väggar av gips på reglar (PANEL) och platser för barrikader (BARRICADE): tre nya sorter
av solid, och de enda som går sönder. Kanalen har en port där varje kulvert mynnar i sin gård, en
gipsvägg tvärs över en gränd i var stad och tre platser för barrikader på var sida: vid stadsänden av
varje bro och av slussporten. Varvet har en dörr i båthallens tredje dörröppning och platser i de
två andra och i tunneln in till dockan. En dörr tål 220 i skada, en gipsvägg 320 och en barrikad 260.
Ett skott tar sin skada av det det går igenom och av det det fastnar i, kniven tre gånger så mycket,
en spränggranat 400 inom två meter och mindre ut till sju, och napalm bränner trä: en dörr eller
barrikad i elden är borta på fem sekunder. Rummet håller vad som är borta som en bit för varje,
och marken, skotten och sidans förutsägelse hoppar över det, också sidans märken efter skott, elden
och hörnkartan. Ett skott som fastnar i en figur skadar inget bakom den. När något går sönder eller
byggs börjar alla figurer om från där de står, och de inom åtta meter från det kan inte få ett drag
taget bakåt förbi det ögonblicket; de längre bort kan det, som förut (granskning 0095). Det som går
sönder ritas för sig, mörkare ju mer det har tagit, och det hörs när trä knäcks och gips rasar.
Dörrar och barrikader låter som trä när ett skott eller en kniv träffar dem.

**Sprängdeg, och barrikader som håller** (Arena 27). En barrikad tar bara en tiondel av ett skott
och av kniven, en fjärdedel av en spränggranats smäll och av en eld: en karbins magasin rubbar den
knappt, och det krävs tre granater. Sprängdeg köps för 1 500 under Utrustning, en åt gången, på
banor där något går sönder, och tas i handen med 9. Avtryckaren lägger den en halv meter framför
fötterna, eller vid fötterna mot en vägg, och fyra sekunder senare smäller den: allt som går
sönder inom fyra meter är borta, och den skadar alla inom fem meter, också bakom det den sprängde,
mest 330 (den som står inom två meter utan väst slås ut). Den piper en gång i sekunden och fem
gånger i sin sista, och lampan blinkar i samma takt. Alla ser den och hör den, och bottarna
springer undan från den. En bot vid det andra lagets barrikad sätter sprängdeg om den har; annars
går den en annan väg, eller skjuter ner den om vägen till zonen eller flaggan går där. Listan över
vem som slog ut vem säger Sprängdeg, Mina och Eld. Fallen `sprangdeg` och `sprangdeglagd` visar
den i handen och lagd vid barrikaden (trådens version 25; `docs/notes/arena-27.md`).

**Fabriken** (Arena 28). En bana för Utslagning, 96 × 80 meter, inne i en enda fabrikshall under
ett tak tolv meter upp, med takfönster där solen faller in i strimmor och lampor längs takbalkarna.
Väggar sju meter höga, som ingen ser över, gör hallen till rum och korridorer, efter ägarens ord 15
december: ingen stor öppen yta att skjuta över, vägar som i en labyrint med öppna ytor som
komplement. Från varje lastkaj, där laget börjar, går tre vägar: lagret med hyllgångar, Linjen mot
mitten med pressen och transportbandet, och verkstaden med pannrummet. Förrådet, verktygsrummet,
kontoret och labbet mellan dem gör att man kan byta väg, och rörgångar längs ytterväggarna är
flankerna. Mitten är den enda öppna ytan, med ugnen som skydd och en balkong tre och en halv meter
upp, nådd av en trappa från kontoret. Dörrarna står inte i rad, så den längsta fria siktlinjen är
under 40 meter, och ingen når in på en lastkaj. Två stålportar på varje halva är igensvetsade och öppnas bara
med sprängdeg: från förrådet in i mitten och från pannrummet ut i rörgången (`look::WELDED`); en
barrikad kan byggas i kontorets dörr mot lagret och i labbets mot verkstaden. Allt står på hela
meter, så att bottarnas rutnät följer väggarna; planlösningen skrivs i `tools/fabriken.py`, som
också ritar den uppifrån. Banan har egna material: korrugerad plåt, gallerdurk, gult och svart,
räcken som stolpar och ledstänger, och hyllor med gods (trådens version 26;
`docs/notes/arena-28.md`).

**Djungeln** (Arena 29). En bana för Zoner, 96 × 80 meter. Djungeln står tät och sex meter hög
överallt utom där stigar och gläntor är huggna genom den, med trädkronor över stigarnas kanter. Från
varje läger går stigar norrut till en by på pålar vid en lagun, söderut till ett tempel, en pyramid i
tre avsatser, och österut till en ficka med en klippa framför mitten. Mitten är en glänta med en
klippa i hjärtat och murar av en ruin. Norr om den rinner en bäck med en spång, och söder om den
slingrar sig en ravin, och stigen österut från varje tempel går ner i den. Varje stig svänger innan
den öppnar sig mot nästa plats, så den längsta fria siktlinjen är 32 meter, och ingen linje på 20
meter eller mer når in i ett läger. Zonerna ligger på försvararnas halva: A på gården framför templet,
med rasade murar, en staty och en fallen pelare som skydd, B i byn, med en trave lådor och en
vedtrave. Försvararna har 28 meter till var zon, anfallarna 99 och 101, lika långt till båda.
Hyddornas golv, gångarna mellan dem och templets avsatser går att stå på. Banan har eget ljus (sol högt i en fuktig dis) och egna bilder:
djungelns blad, marken av jord och fallna löv, och bäckens vatten. Planlösningen skrivs i
`tools/djungeln.py` (trådens version 27; `docs/notes/arena-29.md`).

**Fjället** (Arena 30). En bana för Sist kvar, 120 × 120 meter, ett fjäll i snö i tre steg: dalen i
söder, en platå tre och en halv meter upp bakom en klippa, och toppen sju meter upp i nordost. Varje
steg är tät granskog, sex meter hög med granar över kanterna, utom där stigar och gläntor är huggna
genom den (`tools/fjallet.py`, en ruta var sjätte meter). Rakt genom alltihop går pisten, tolv meter
bred, från starthuset på toppen över platån ner i dalen, öppen som en huvudgata, med snövallar att ta
skydd bakom och en gångbro av trä över den i dalen som man går både på och under. I dalen ligger en
frusen sjö med två fiskebodar, tre stugor längs en bygata, ett värdshus och linbanans dalstation; på
platån hotellet, utsiktstornet, skiduthyrningen och två fjällstugor; på toppen bergstationen.
Linbanans vajer går över två stolpar med tre gondoler. Från dalen går en tunnel in i klippan, svänger
under platån och kommer upp i en nedsänkt gård med en trappa upp, och svängen gör att ingen ser rakt
igenom. Upp till platån går pisten, en backe i väster, trappan under linbanan och tunneln; upp till
toppen pisten, en backe på västra sidan och en trappa i öster. Av alla par av platser var tredje
meter ser 1,14 % varandra på trettio meter eller mer, och 0,28 % av dem utanför pisten; banans första
utkast hade 13,5 % och Staden har 5,5 % (`tests30`). Tunnelns mynning ligger tolv meter öster om dess
sista del, så att ingen ser igenom den, inte ens på snedden, och tornets utsikt har ett räcke en meter
över bröstvärnet, så att ingen hoppar ut på skogen. Den sista ringen hamnar alltid där man kan stå. Där cyklarna står på Staden står tio par
skidor, och den som tar ett par åker skidor som man cyklar, i samma fart, med stavarna i händerna
(trådens version 28; `docs/notes/arena-30.md`). Skidorna glider i snön varje stavtag, som på
Lavinen, och låter inte som cykeldäck (Arena 34).

**Skärgården** (Arena 31). En bana för Flaggan, 88 × 60 meter, en skärgård en sommarkväll: havet en
hand djupt överallt mellan öar av granit som står en, två och tre meter upp ur det, under täta
tallar (`tools/skargarden.py`, en ruta varannan meter). Var och en börjar på sin hemö i väster,
en meter upp, och dit ska flaggan bäras. Flaggan står mitt på banan på ett lågt skär, ett steg upp,
i en ring av fyra rösen. Från hemön går tre vägar dit: sundet i norr, i vattnet och genom en grotta
under åsen på mellanön; över mellanön, två meter upp förbi en röd stuga med vita knutar, och nerför
en trappa till viken; och bryggan i söder in i ett rött båthus, där man går in genom en dörr och ut
genom en annan runt ett hörn. Hällar söder om bryggan leder runt båthuset till sundet öster om det.
Åsen över grottan nås med en slänt från mellanön och har en trappa ner till viken, så att man går
både över och under. Varje väg svänger innan den öppnar sig mot nästa plats. Den längsta fria
siktlinjen, öga mot öga, är under 32 meter, som på Djungeln, och ingen linje på 20 meter eller mer
når en hemö (`tests31`). Bottarna tar flaggan var den än ligger på deras vägar och bär hem den, och
ingen fastnar i vattnet mellan klipporna. Nytt är granit, tallar och röda bräder, havet som golv
och en sommarkväll med låg sol över havet (trådens version 29; `docs/notes/arena-31.md`).

**Racet** (Arena 32). Sex cyklar med två på var, åtta varv på **Virveln**, och den som först
går i mål vinner. Föraren styr med musen och W, hoppar med Mellanslag och boostar med V, en boost
per tryck; passageraren sitter på pakethållaren, ser över förarens huvud, skjuter på de andra
cyklarna och köper med B för cykelns pengar: vapen, granater, skydd åt föraren, nitro, olja,
minor och radiostyrda drönare. Cykelns sak använder båda med X. Efter varje varv byter de två plats, och i
en halv sekund skjuter eller boostar ingen av dem; pengarna, köpen och saken är cykelns, och
vapnet i handen hör till platsen. Pengarna är mynt som den tar som kör över dem, och
150 för varje utslagen. Lådor på banan ger en sak efter placeringen: olja, mina, en radiostyrd
drönare som flyger till cykeln före, sköld, nitro, en pengasäck eller en störsändare som slår ut
kraften i alla andras cyklar en stund. En utslagen
cykel är tillbaka vid sista porten efter tre sekunder, och ingen skjuter de första tre sekunderna.
Cyklarna går igenom varandra. Virveln (160 × 80 meter, `tools/virveln.py`) är en oval en kväll på
en marknad, tolv meter bred, med två raksträckor om 80 meter och två doserade kurvor i fyra
trappsteg upp mot muren, läktare utanför och tält innanför. På bakrakan går yttre halvan upp på en
bro tre meter upp som slutar i ett hopp, och inre halvan under den i en tunnel; genom västra
kurvans insida går en genväg med en vägtull, en bom som betald är lite snabbare än kurvan och
obetald långsammare och kostar 30 i skada; fyra reklampelare står längs raksträckornas kanter.
Ett rum tar tolv. Människor fyller cyklarna två och två först, så att den som kommer in åker med
den som sitter ensam med en bott; annars väljer man i menyn att börja som förare, som passagerare
eller där det är ledigt, och bottar fyller resten. Två som ändå åker med var sin bott, för att en
tredje gick eller för att rummet bytte till Racet från ett annat spel, åker ihop från loppets start
eller från nästa mållinje där ingen av cyklarna är i luften: den som ligger efter i loppet går
över till cykeln som ligger före, i bottens plats, och båda får veta vem de åker med (Arena 34,
trådens version 32). Fallen `virveln`, `virvelnkurvan`, `virvelnbron`, `virvelntunneln`,
`virvelnpassagerare`, `virvelngenvagen`, `virvelnsaker`, `virvelncyklar` och `virvelnbutik` visar
det (trådens version 30; `docs/notes/arena-32.md`).

Racet har sedan Arena 33 en andra bana, **Lavinen** (140 × 110 meter, `tools/lavinen.py`): ett berg
i snö i polarskymningen, där föraren åker skidor och passageraren sitter i en släde bakom.
Nerför en ramp går skidorna fortare, mot 1,25 gånger takten, och uppför långsammare, mot 0,8,
och farten följer med en stund efter backen. Öppna rum kör Virveln och Lavinen i tur match för
match; i Eget rum väljer värden bana. Från mållinjen går startrakan österut i dalen förbi två
stenar, Backen åtta meter upp, brant först och flack sedan, med två boostplattor som liftens
band, och Krönet västerut åtta meter upp längs berget, över den nedre filen på Isbron, en bro
av is. Krönet slutar i Klyftan: hyllan ligger elva meter bort och fyra meter lägre, den som
hoppar vid kanten flyger i över en sekund, och den som kör över kanten utan att hoppa faller ner
och är ute i tre sekunder. Ingen boostplatta bär någon över, bara en boost av egen tangent; på
hyllan efter klyftan ger en platta fart ner i serpentinerna. Från hyllan går tre serpentiner
ner till norra dalen, och genom Toppen går en tunnel i ett S med
gruvgången rakt igenom bredvid, genvägen med tull. Den nedre filen går under Isbron tillbaka.
Oljan är is på den här banan, och butikens grupp heter Släden. Av paren av platser 30 meter
eller mer isär ser 1,04 % varandra (Virveln 14,4 %). Fallen `lavinen`, `lavinenbacken`,
`lavinenkronet`, `lavinenisbron`, `lavinenklyftan`, `lavinenserpentinerna`, `lavinentunneln`,
`lavinengruvan`, `lavinensaker`, `lavinenslador`, `lavinenpassagerare` och `lavinenbutik` visar
det (trådens version 31; `docs/notes/arena-33.md`).

En barrikad byggs med E nedhållen vid en plats för en, stilla: inom en och en halv meter, på sin
egen halva, inte där man själv står i vägen för den, och från köptiden till 20 sekunder in i
rundan; i zonspelet bara av försvararna, och inte alls där var och en är för sig. Efter tre
sekunder står den. Står någon där den ska stå väntar bygget en sekund, och sedan måste E släppas
och hållas igen. Släpper man, tar ett steg, skjuter eller dör blir den inte byggd. Under tiden
visar sidan en mätare, och vid en plats texten "E – håll för att barrikadera"; den som bygger hör
hammarslag varje sekund, och när den står hörs de av alla i närheten. Barrikaden ritas som plankor
kant i kant från marken till toppen, korslagda på båda sidor, så inget syns igenom den som ett skott
inte går igenom. Innan rummet har svarat ritar sidan inga barrikader och alla dörrar. Svaret
säger vad spelaren bygger och kan bygga, och vad som är borta och hur slitet varje är (trådens
version 19). Bottarnas vägar går där barrikader kan stå. En bott som har det andra lagets byggda
barrikad i vägen skjuter ner den, när ingen i det egna laget står nära skottlinjen; en bott som
möter sitt eget lags barrikad väljer en annan väg. Dörrar och gipsväggar står i deras vägar. Medan
ingen barrikad är byggd använder marken ett index utan barrikaderna, och varje ruta i indexen vet
vilka av det som går sönder som ligger nära den, så marken prövar bara det som är borta där något
borta ligger nära. Ett rum där en barrikad är byggd hela matchen kostar knappt 2 % mer än ett där
ingen är det (13 % före granskning 0095).

**Vapnen och butiken.** Butiken säljer i sex grupper: pistoler (pistolen, revolvern och den
tunga pistolen), tunga (hagelgeväret, k-pisten, den lätta kulsprutan med hundra skott i
magasinet och granatkastaren), gevär (jaktgeväret med kikare, karbinen, automatkarbinen och
prickskyttegeväret), skydd, granater och knivar. Granatkastaren (3 200, Arena 18) har en trumma
med fyra granater och åtta i reserv. Dess granat flyger från mynningen i drygt 30 meter i sekunden
och faller som en kastad. Den smäller där den först träffar något, golv, vägg eller figur, med upp
till 115 i skada inom fem meter, men passerar den som sköt, och en lagkamrat han står i, under
sina första 0,15 sekunder. Den avviker som ett skott när siktet har öppnat sig. Bottarna köper den
inte och tar inte upp den. En siffra väljer grupp och en till köper ur den (0 går tillbaka), och
ett klick köper det pekaren står på. Det pekaren står på visas som vapnets egen 3D-modell, som
vrider sig sakta på ett kort i butiken (`three::Showcase`, Arena 14), med skada, magasin, takt och
fart; innan banan är byggd, och i rök, en bländning eller ett sken, är bilden platt, ritad ur samma
bitar som modellen. Knivarna (fällkniv 100 $, dolk 150 $,
bajonett 200 $, jaktkniv 250 $, machete 300 $, fjärilskniv 350 $, böjd kniv 400 $) står i två
spalter, skär som den vanliga kniven och har man kvar rundan ut, vad som än händer; nästa runda
börjar med den vanliga.

**Vapen på marken.** Den som slås ut tappar sitt långa vapen, eller pistolen om den inte har något
långt, med skotten kvar i. Ett köpt vapen läggs i stället för det man hade, som hamnar på marken.
Den som går över ett vapen tar upp det om den inte har något av det slaget, och har kvar det den
har i handen; har den det byter E (det står på skärmen vad), och G släpper vapnet i handen en
armlängd framför figuren. Vid en ny runda är vapnen man har kvar laddade och fulla. Rummet har
inga tick och ser inte figuren gå över vapnet: sidan frågar när figuren står vid det, och rummet
prövar att den gör det. Tolv vapen kan ligga samtidigt, och de försvinner när rundan är slut.

**Kniven och granaterna i handen.** Vänster knapp med kniven är ett snabbt hugg, som går från höger
och från vänster om vartannat; höger knapp är ett tungt slag (65 i stället för 40, en gång i
sekunden), som dras bakåt och stöts fram. Ett hugg är ett svep: det träffar den närmaste framför
inom räckhåll också när siktet är upp till drygt 30° fel, på den del som ligger närmast siktet, och
ett hugg i ryggen gör dubbel skada. Ett hugg hörs som ett svep genom luften, och mot det det når:
sten och betong, metall, trä, gräs och sand låter var för sig, och en kropp som en dov, blöt stöt
(Arena 19). F med kniven i handen granskar den på knivens eget sätt, och kniven lämnar aldrig
handen: näven vänds så att båda sidorna syns, underarmen rullar kniven till ryggen och tillbaka,
eller handleden knycker spetsen ner framför ögat; den böjda kniven snurras runt fingret i ringen och
fjärilskniven slås igen och upp med handtagen kvar i näven. F igen medan kniven granskas låter nästa
trick följa direkt. En granat i handen hålls tillbaka så länge knappen hålls
in, och kastas när den släpps: ett tryck lobbar den kort, med tre fjärdedelar av den fart en bot
kastar med och ungefär halva vägen, och 0,7 sekunder in kastar den en femtedel hårdare än en bot. En
stapel vid siktet visar hur hårt.

**Rörelse.** Ingen går igenom någon annan: figurerna stannar mot varandra, och den som går in i
någon glider längs den. Man kan stå på någons huvud: den som hukar kan hoppas upp på, och när den
reser sig lyfts den som står ovanpå med, så att två tillsammans når högre (boost). Det går inte i
gårdarna där lagen börjar: därifrån skulle man se in i den andra gården. Den som hukar i
luften drar upp fötterna en knapp tredjedel meter, så ett hukhopp når upp på lite högre saker än
ett vanligt hopp.

**Eget lag.** Skott, hugg och granater skadar också det egna laget, med en tredjedel av skadan
(granater med 85 %). Den som slår ut en lagkamrat förlorar ett utslag och 300 $, och det sägs mitt
i bilden. En bot skjuter inte när en lagkamrat står i vägen, och ett skott går förbi en lagkamrat
som står i den som skjuter.

**Långsamma vapen.** Ett vapen som tar 0,4 sekunder eller mer mellan skotten (jaktgeväret,
prickskyttegeväret, hagelgeväret, den tunga pistolen, revolvern) visar en stapel under siktet som
fylls tills nästa skott går att avfyra, också medan vapnet tas fram.

**När datorn inte hinner.** Om en bild tog längre tid än klienten tillåter säger klienten till,
och sidan ritar enklare och bygger inga modeller i tre sekunder. Då står "Datorn hann inte med en
bild – ritar enklare en stund" högst upp. Sidan bygger aldrig andra banors modeller medan en runda
pågår.

**Skott genom väggar.** Ett skott går genom det som är tunt och tar mindre efter varje sak det
gått igenom: lådor, plank, plåt, containrar (som är ihåliga) och tunna väggar av tegel, puts och
sandsten. Betong, stenläggning, tak och hus stoppar det, och det gör också en vägg som skjuts på
längden. Det som står vid ett lags startgård släpper inte igenom något, och ett skott som har gått
igenom något stannar där det kommer in på en startgård: ingen skjuts blint från den andra gården. Hur mycket som går igenom beror på vapnet: en karbin behåller ungefär hälften genom en
låda och mindre genom en tegelvägg, prickskyttegeväret mer, en pistol lite eller inget.
Ett skott går också genom en figur, som tar lika mycket av det som en tunn vägg (`BODY_PIERCE`), och
kan slå ut den som står bakom: prickskyttegeväret slår ut två med ett skott i huvudet, en karbin
behåller ungefär två tredjedelar genom den första, en pistol en tredjedel och hagelgevärets hagel
inget. Det stannar i den tredje.

**Flödet.** Uppe till höger står vem som slog ut vem, med vad och hur: med små bilder för huvudskott,
genom vägg, genom en annan figur, genom rök och prickskyttegevär utan kikarsikte, och en ljusstråle
vid den som var bländad, den som slog ut eller den som slogs ut. Den som tog mer än 40 av den
utslagnas hälsa i rundan utan att slå ut den står efter ett plus (assist), och den som bländade den
med en granat från det andra laget, medan den ännu var bländad, står efter ett plus med en
ljusstråle (bländassist). En rad som gäller spelaren själv har en röd ram, och mitt på skärmen står
en assist, en bländassist och ett skott genom två. Ställningen har en kolumn för assists. Den som
kommer in i ett rum ser vilka som slagits ut de senaste sekunderna.

**Efter rundan.** Rummet räknar den skada varje spelare har gjort på det andra laget, i rundan och
i matchen, och utser rundans mest värdefulla spelare (MVP) i laget som vann: hundra poäng för varje
utslagen, en för varje skadepoäng och fyra för varje sekund i en zon som tas. När rundan är slut
visar skärmen MVP:n, med skada och utslagna, och spelarens egen skada i rundan och i matchen.
Ställningen (Tab) har kolumner för utslagna, assists, ute, skadan i rundan och i matchen (rundskada och
matchskada), den skada spelarens granater har gjort i matchen (granatskada) och antalet MVP.

**Den som är ute** följer sitt lag: blicken står bakom och över axeln på en lagkamrat som står, så
nära väggarna låter, och knapparna byter till nästa och förra. Följer man en bot kan E ta över
den, om rummet tillåter det (värden väljer, och det är på från början): spelaren står där boten
stod med dess hälsa och vapen och spelar rundan vidare, och boten är ute utan att det räknas som
dess död.

**Rörelsen.** En figur springer 4–5 meter i sekunden beroende på vapnet, smyger på hälften och
går knappt hälften så fort när den duckar. Ett hopp når en meter och tar 0,8 sekunder; med steget
på 30 centimeter som figuren ändå kliver över kommer den upp på det som är högst 1,3 meter. En
duckande figur är 1,25 meter hög i stället för 1,8, har ögat på 1,1 meter och ryms under det som
en stående inte ryms under; den reser sig först när det finns plats. Den som duckar skjuter
stadigare, och den som är i luften mycket sämre.

**Zonspelet.** Zonspelets banor har två zoner, A och B, på försvararnas halva, inne i en hall, en
gård, en borggård eller ett kapell med två eller tre ingångar för anfallarna och en från
försvararnas start: en ring på marken med fyra meters radie och en stolpe som syns på håll, och en
bokstav med avståndet på skärmen. En zon
tas medan minst en anfallare och ingen försvarare står i den, och står stilla medan båda lagen
gör det. Lämnar anfallarna zonen rinner tiden tillbaka, hälften så fort som den kom, och fyra
gånger så fort som det medan en försvarare står där ensam. 25 sekunder i en och samma zon vinner
rundan. Rundan är två minuter; går tiden ut medan en zon tas spelas den vidare tills zonen är
tagen eller släppt, dock högst en halv minut till. Faller de sista i båda lagen på en gång, av
samma granat, är rundan ingens; det gäller också i utslagning. Skärmen visar vad laget ska göra
och hur långt varje zon har kommit, och ringen byter färg och slår medan den tas. De som tar en
zon hör den ticka, och försvararna hör ett larm när en zon börjar tas och var fjärde sekund medan
den tas.

Mellan bottar på nivån medel vinner anfallarna 48 % av rundorna på Varvet, och en runda tar i
median 44 sekunder (120 rundor; `rules/examples/rounds.rs` mäter det, och
`rounds_of_bots_last_a_while_and_either_side_wins` håller det inom vidare gränser). Var trettonde
runda avgörs av en zon; de flesta slutar med att ett lag slås ut. Vad zonspelet blir mellan
människor vet ingen än.

**Sist kvar.** Spelet har två egna banor, Staden och Fjället (Arena 30, se ovan; Byn och Bruket turades om med
Staden tills de togs bort i Arena 19). Staden är 120 × 120 meter och tät: radhus i två
våningar vägg i vägg längs en huvudgata, med gränder bakom dem och mellan raderna, några så smala
att man går en i taget, och på första våningen en lång gång genom varje rad. I norr ligger en höjd
tre och en halv meter upp, med en bred trappa, två ramper, en tunnel in under den till en nedsänkt
gård och en gångbro över huvudgatan; uppe på den ett torg med stånd och en brunn, kyrkan,
klocktornet och fler rader. På gatorna står bilar, en buss och en skåpbil, träd, planteringar och
häckar, formade som figurerna i stället för lådor, och en liten marknad och ett hörn med
containrar. Där står också åtta cyklar (Arena 19), i sex färger: E vid en cykel sätter spelaren på
den, och den åker tre femtedelar fortare än den som springer med kniven, men skjuter inte och
duckar inte; den hörs när den rullar och tjuter när den sladdar åt sidan (Arena 21). E igen, eller
ett vapen i handen, och cykeln blir stående där; i full fart rullar den i stället vidare av sig
själv, allt långsammare, sex–sju meter på öppen mark, och lägger sig där den stannar (Arena 24).
Den som slås ut på en cykel lämnar den där den föll, och i full fart rullar den vidare på samma
sätt; bottarna tar inga. Den som kör på någon stannar där, som mot vem som helst i vägen, och i
full fart (inte sakta, och inte på den som cyklar bort lika fort) tar den 20 av hälsan, en gång;
en rullande cykel tar upp till 30 av den den kör på. Ingen av dem skadar det egna laget, och den
rullande aldrig den som hoppade av. Alla tio vaknar på var sitt ställe, minst tjugo meter från
varandra, med kniven, full hälsa och inga pengar; ingen butik finns och ingen bot tas över. Det
ligger något på 62 ställen när spelet börjar, de flesta inne i husen eller uppe i tornet: ett vapen
med fullt magasin, en granat eller en väst med hjälm. Det tas upp som andra vapen
på marken: den som går över det tar det om den inte har något av slaget, och E byter. En väst med
hjälm tas av den vars väst inte är hel eller som saknar hjälm, och en granat bara av den som inte
har en av det slaget.
Alla är allas fiender: skott, granater och flödets assists gäller vem som helst.

En ring täcker hela banan när spelet börjar. Den står en stund och krymper sedan i fem steg mot en
ny mitt inne i den förra ringen, till 55, 30, 15 och 6 meter och till sist till ingenting
(stå 60, 40, 30, 25 och 20 sekunder; krympa 40, 30, 25, 22 och 20). Den som står utanför ringen
tar skada varje sekund, 1 i första steget och sedan 2, 4, 7, 10 och 15, rakt igenom västen; den
som ringen slår ut har ingen slagit ut. Hela planen görs när spelet börjar, så sidan räknar fram
ringen själv ur samma plan som rummet. En karta uppe till vänster visar banan, ringen och nästa
ring (kartan i hörnet finns i alla spel sedan Arena 14: i lagens spel visar den laget och de
motståndare någon i laget ser, i en och en halv sekund efter att de senast syntes), och utanför ringen lyser skärmens kant och en rad säger hur långt in den är och åt vilket
håll. Mitt upptill står hur många som står kvar, när ringen krymper och hur många spelaren har
slagit ut. När en enda står kvar har den vunnit, ställningen räknar segrarna över rummets spel,
och nästa spel börjar efter en stund. Den som kommer in medan ett spel delas ut vaknar så långt från
de andra som går; i ett rum utan bottar slutar ett spel med en enda genast när någon mer kommer, så
att nästa är för båda.

Bottarna i spelet letar vapen: en bot med bara kniv går inte efter någon som står längre bort än sex
meter utan till närmaste sak den vill ha. Den som står utanför ringen, eller utanför den ring som
snart kommer, går in i den. En bot ser ingen längre bort än sjuttio meter, och den ser sig om mer
sällan ju längre bort den närmaste står. Mellan bottar på medel tar ett spel på Staden i median 118
sekunder (67–191), fyra av nio har ett vapen efter en halv minut, och ringen slår ut ungefär en av
160 (`rules/examples/last.rs` mäter det, `bots_play_the_town_to_its_end` håller det inom vidare
gränser). Bottarna hittar vägen genom husen, upp på höjden och upp i tornet längs vägar som räknas
fram ur banan och följer med den (`rules/src/ways_staden.rs`, skriven av `rules/examples/ways.rs`;
ett test prövar att filen är vad banan ger och att varje ställe går att nå från varje annat). En
bot som skickas till vapnet på övervåningen i det västligaste huset söder om huvudgatan söderifrån
blir stående (granskning 0090, fynd 5, ett ignorerat test).

**Granaterna.** Butiken säljer en spränggranat (300), en bländgranat (200), en rökgranat (300)
och napalm (800); man bär högst en av varje. Den tas fram med 4, 5, 6 eller 7 och kastas med vänster knapp dit
man siktar, i en båge som studsar mot väggar och golv, och går av efter 1,6 sekunder; rökgranaten
går av där den blir liggande, 0,3 sekunder efter (senast sex sekunder efter kastet).
Spränggranaten skadar inom sju meter, mest intill (upp till 110, och västen tar en del), också den
som kastade; en som går av när rundan redan är avgjord skadar ingen. Bländgranaten bländar den som har den inom synhåll: skärmen blir vit och det ringer i
öronen, upp till tre och en halv sekund för den som stod nära och såg rakt på den, och mycket
kortare för den som såg bort. Rökgranaten ger ett moln med tre och en halv meters radie i fjorton
sekunder, som ingen ser igenom, inte heller bottarna, och den som står i det ser bara grått. Det
väller ut ur granaten på marken och ritas som en hög av tussar som rullar in i varandra
(`models::cloud`), mörkare nertill, med mjuka tussar runt om: fem låga och breda längs marken,
fyra kring mitten och tre överst, som vrider sig sakta.
Napalmen skadar upp till 35 inom tre och en halv meter när den går av, och brinner sedan i sju
sekunder med blå och orange eld som växer till tre meters radie: den som står i elden tar 6 var
fjärdedels sekund, rakt igenom västen, men bara på eldens egen sida av en vägg. Bottarna köper den
inte.

**Bottarna** har tre nivåer. Lätta reagerar långsamt, siktar brett och träffar aldrig huvudet
med flit; medel är förvalet och ungefär som en ovan spelare; svåra är bottarna som de var före
den här versionen. I zonspelet går anfallande bottar mot en zon som laget har bestämt sig för
och ställer sig i den, och försvarande bottar vaktar zonerna och går dit när en tas. Som spelare
gör provar bottar ibland ett skott innan de tagit sikte, och skjuter några skott dit en motståndare
nyss försvann, också genom tunna väggar. Bottar på medel och svåra köper alla tre granaterna när de
har pengar över, och kastar en bländgranat eller en spränggranat mot den de har tappat ur sikte och
rök mellan sig och den när de är illa skadade.

**Vapnen och pengarna.** Alla börjar med 800 och en pistol. En vunnen runda ger 3 250, en
förlorad 1 400 och 500 till för varje förlust i rad, upp till 3 400. Att slå ut någon ger
300–1 500 beroende på vapnet. Butiken säljer en tung pistol, en k-pist, ett hagelgevär, en
karbin, ett prickskyttegevär, en väst och en väst med hjälm. Varje vapen har sin skada, sin
genomslagskraft mot väst, sitt fall med avståndet, sin takt, sitt magasin och sin spridning, som
växer när man springer och i en lång salva, där också siktet kastas uppåt i ett mönster. Ett skott
i huvudet tar fyra gånger så mycket som i bröstet: träffmärket blir rött, och den som slår ut någon
så får läsa "Huvudskott!" mitt på skärmen. Namnen på vapnen är vanliga ord.

**Skotten träffar direkt.** Inget flyger: ett skott följs från ögat till det första det möter,
en vägg, golvet eller en figur (ett huvud som klot och en kropp som cylinder, i hela tal).
Sidan stämplar skottet med rummets tid som den såg den, och rummet prövar det mot var alla var då,
högst 400 millisekunder bakåt (`arena_rules::LAG`). Det spelaren såg när den sköt är det skottet
möter. Samma sak gäller förflyttningen: rummet går figuren från den tid sidan stämplade, med
samma gångregel som sidan, så den egna figuren går, hoppar och duckar direkt på skärmen och hamnar
där rummet sedan har den.

Det är den första sidan där spelet inte räknas hos spelaren. Tre crates:

- `modules/arena/rules`: reglerna, `no_std`, bara heltal, inga beroenden. Tiden är hela
  millisekunder, och reglerna är definierade som ett steg per millisekund (`State::tick`). Motorn
  (`State::advance`) räknar i stället ut den första millisekund där något kan ändras och kör bara
  den. Testerna håller de två mot varandra genom hela matcher. Banorna står i `maps.rs`, en sida
  av varje som vänds ett halvt varv för det andra laget, så ingen sida är bättre.
- `modules/arena/room`: rummets modul, reglerna bakom sex exporter och utan en enda import.
  `tools/build_modules.sh` bygger den till `target/rooms/arena.wasm`, med profilen `room` som
  bygger för fart och inte för storlek, och servern kör den (`crates/vy-room`). Tio sekunders
  spel med nio bottar räknades på 27–39 miljoner av en begärans 100 miljoner bränsle (fyrtio rum,
  granskning 0074), och i Sist kvar på Staden i median på 38 miljoner och som mest 53,6 (104 rum,
  granskning 0087); testerna i `crates/vy-room/tests/arena.rs` håller ett rum av lagens spel under
  hälften och fem rum på Staden under tre femtedelar. Rummets regler har ett finare register över vad som står var
  (funktionen `fine`), som sidan inte bär med sig.
- `modules/arena`: sidan. Den frågar sin server med `fetch_begin`, en fråga i taget, och ritar
  rummet genom 3D-lagret ur spelarens egna ögon: banans ytor med bilder ur paketet
  (`modules/arena/res/`, 512 × 512, ritade av `make_textures.py` i samma katalog med en höjd som
  lyser upp dem snett ovanifrån: fogen ligger djupare än teglet, en plankas kant tar ljuset),
  solens skuggor, en skugga på marken vid foten av det som står på den, som går runt hörnen (där
  himlens ljus når mindre; inte på golv ovan mark),
  dimma, en himmel med moln som lyser upp mot banans sol och det som står bortom stängslet (kranar,
  hustak och klippor), vapnet med slipade kanter och armarna som håller
  det, mynningsflammor som ser olika ut för varje skott, tomhylsor som kastas ut, spår av skotten och
  hål där de tog, med damm, flisor och gnistor mot metall, solen som en skiva på himlen och
  det som är målat på marken: zonernas bokstäver A och B på Varvet. Varvet står i en klar
  morgon och Kanalen och Staden i en varm eftermiddag; sidan har åtta ljus (också middagssol,
  kväll, en grå dag, skymning, en sommardag och en höstdag), och de sex andra och deras golv av sand
  och gräs väntar sedan Arena 19 på nya banor. Gården har sommardagen och Fabriken ett nionde,
  hallens: solen i strimmor genom takfönstren och lampor i taket. Händerna är handskar med fyra fingrar i tre leder och en tumme, granaterna har
  sina former (en räfflad grön, en grå burk med hål, en högre mörk med vitt band) i handen och i
  luften, och pistolerna skiljs på färgen: pistolen har svart slide och sandfärgat grepp, den
  tunga pistolen är längre, med blank stålslide och trägrepp. På varje bana står också sådant som
  bara syns och inte är i vägen för någon: en tredje container på raden här och där, lådor och
  rör på lagerhusets tak, lyktor, skorstenar, balkonger, överliggare och kolonner. En
  spränggranat nära kastar blicken och lyser upp skärmen ett ögonblick. Banans modeller innehåller bara det
  som går att se: inte den del av en yta som en annan låda står mot, och inte det som vetter ut
  från banan. Figurerna är sex agenter, tre på varje sida (Arena 18): på den blå en i plåtväst
  med headset, en i mössa och softshell med ryggsäck och en i keps och lätt väst med glasögon; på
  den röda en i stickmössa och bröstsele med halsduk, en med en sjal lindad om huvudet och ett
  patronbälte, och en rakad och skäggig i öppen väst. En figur är den agent av sin sida som följer
  av hur många av sidan som står före den i rummets lista, och den som är ensam (Sist kvar) ser alla
  andra som röda. Varje del (höft, bål, huvud, hjälm, över- och underarm, hand, lår, underben,
  känga, och huvudet utan det agenten bär på det, för hjälmen) är skulpterad som ett avståndsfält
  av rundade former som flyter ihop, kläderna lagda på kroppen med veck, sömmar och fickor, och
  gjord till en yta i `res/make_figures.py` (`res/figurer.vyf`, 0,9 MB, 72 000 trianglar för de
  36 formerna). Varje hörn vet vad det är av och hur mycket av himlen en fördjupning släpper in, och
  sidan färgar det efter agenten (`figures::PALETTES`). Ett ben eller en arm är den högra, och den
  vänstra ritas speglad (`rig::sided`). Varje sidas första agent byggs med det banan behöver, de
  andra efter, och till dess ritas de som den första. `rig.rs` ställer delarna efter vad figuren
  gör: fötterna tar steg i den takt och åt det håll den rör sig och benen böjs för att nå dem,
  höften sjunker när den duckar och gungar när den springer, benen dras upp i ett hopp, överkroppen
  och armarna följer siktet och händerna håller vapnet, en träff rycker till i den, och den som
  slås ut faller baklänges. Handen är en vänsterhand med fingrar och tumme som sluter sig om ett
  hål lika djupt som ett grepp (`models::FIST`), böjda som `models::FINGERS` säger; den högra är
  den speglad. I förstapersonen
  läggs handen så att hålet är vapnets grepp och den andra handens hål handskyddet eller pumpen
  (`arms::grip`, `arms::fore`).

**Ljudet** (ABI 1.3). Spelets ljud är inspelade, som musiken: gjorda och framräknade av
`res/make_sounds.py`, en kanal vid 48 000 Hz, klientens egen takt, och liggande i sidan som QOA
(`res/ljud.vyl`, 1,37 MB, 69 ljud i 134 tagningar, 70 sekunder). Ett skott är lager för varje del
av det: kulans smäll, mynningens tryck och brus, dunsen, vapnets mekanik och hylsan som faller, och
luften närmast, under 0,6 sekunder; varje vapen har sitt eget, och ett skott på mer än 32 meters håll
hörs som ett avlägset (diskant borta). Ekot efter skotten är ett eget ljud för lätta, medel och
tunga vapen (1,5–2,6 sekunder), som spelas en gång när en salva är slut, inte efter varje skott
(Arena 14: ett eko efter varje skott lade sig på varandra och lät som i en skål). Steg hörs efter vad foten sätts på: gräs, sand, sten, trägolv
(husens golv) och plåt, liksom landningen efter ett hopp och det en kula slår i. En kula som
passerar närmare än 2,5 meter från örat hörs vina förbi, men inte en som träffar spelaren.
Omladdningen är händernas arbete på just det vapnet, ljud för ljud under omladdningens tid
(magasin ut och in och manteln, pistolens slid, hagelgevärets patroner och pump, slutstycket,
revolverns trumma, kulsprutans lock och band), och avbryts när ett annat vapen tas; hagelgeväret
pumpas och prickskyttegeväret och jaktgeväret får slutstycket draget efter varje skott. Dessutom
träff, huvudskott, att bli träffad, att ta upp och släppa ett vapen, köp, rundans början och slut,
kast, de tre granaternas smällar, ringningen i öronen och zonernas två signaler. De ofta hörda har
flera tagningar som spelas i tur, aldrig samma två gånger i rad. Sidan avkodar dem själv efter den
första banans modeller och före musiken, fyra frames QOA per frame i menyn och två i ett rum, och
lämnar varje tagning till klienten en gång (`sound.rs`). Ljudstyrkan i menyn gäller allt sidan
spelar. Det som händer blir något att höra (`Client::cues`) och spelas där det händer: starkare ju
närmare, och mer åt det håll det kommer ifrån. Stegen hörs på omkring femton meter och skotten
över hela banan. Den som smyger med Skift eller duckar hörs inte. Klienten låter 32 spelningar
låta samtidigt och tystar den äldsta för en till; sidan räknar sina och lämnar plats för
musikens, så att den aldrig är den som tystnar. Det som skulle ha hörts medan fliken var dold
spelas inte när den visas igen. Ctrl+M i Vy tystar fliken, och adressfältet säger "tystad" tills
samma tangent ger ljudet tillbaka.

**Musiken.** Sex stycken, inspelade och inte framräknade i sidan: menyns (16 takter som går runt),
sekunderna inför en runda, en vunnen och en förlorad runda, en vunnen och en förlorad match. De är
komponerade och framräknade av `res/make_music.py` (stråkar, piano, harpa, horn, trumskinn och en
sal att stå i), en kanal vid 24 000 Hz, och ligger i sidan som QOA (`res/musik.vym`, 1,1 MB), som
sidan avkodar själv (`vy_sdk::qoa`): klienten har ingen avkodare. En spelning har ingen slinga och
inget handtag, och en frame rymmer bara några sekunders ljud. Därför är ett stycke delat i delar
om högst 7,75 sekunder: så mycket musik (menyns delar är två takter, 5 sekunder) och därefter det
som klingar ut. Nästa del börjar ett steg efter den förra, över dess svans, så ingenting behöver
mötas på provet när (`music.rs`). Delarna avkodas efter ljuden, fyra frames QOA per frame i menyn
och två i ett rum, aldrig under en runda, och lämnas till klienten en i taget; allt är klart
omkring fem sekunder efter att sidan öppnats. Menyns stycke slutar när spelaren går in i ett
rum: den del som spelar tystas (`snd_drop`) och görs om senare. Rundans korta egna signal för
vunnet och förlorat spelas bara när musiken är av eller inte hunnit göras. Musiken har ett eget
reglage i menyn. Ljudstyrkan gäller allt sidan spelar, musiken också: musikens styrka är de två
reglagen gånger varandra, och med ljudstyrkan på noll är sidan tyst. Stängs musiken av medan ett
stycke spelas tystnar det. Det som ställs in i en meny sparas när knappen eller tangenten släpps,
också i startmenyn. Före det första trycket i sidan spelar klienten ingenting (SPEC-F.2.5): sidan
ber då om en spelning en enda gång, och väntar sedan på trycket.

**Från en adress, och med rätten att nå servern.** Sidan behöver `net` mot sin egen origin. På
`localhost` får den det utan fråga. Från en adress vars nyckel inte står i DNS, som Railways
eget namn för servern, körs den i begränsat läge och Vy frågar först om sidan får kontakta sin egen
server (SPEC-7.4.7). Muslåsningen kräver ingen capability och fungerar också i begränsat läge.

**Nätet.** Sidan tar rummets klocka från det snabbaste av de senaste 24 svaren och flyttar sin
egen högst 3 millisekunder per svar dit, så ett svar som fastnade på vägen varken flyttar klockan
eller får figurerna att hoppa. Före sitt första svar säger sidan inget om vart spelaren tittar, så
rummet behåller den riktning figuren får när en runda börjar. Ställningen visar pingen (medel och
den snabbaste), hur många svar som kommer i sekunden och hur många bilder sidan ritar.

**Konformansfallen** har ingen server. Sju visar startmenyn (över banan, i ett mindre fönster innan
banan är byggd, listan över rummen, flikarna Eget rum, Inställningar och Tangenter, och musiken som
avkodas), ett vad sidan säger när den inte når sin server, och nittioen visar ögonblick ur
matcher med serverns svar inspelade ur reglerna själva:
`(cd modules/arena && cargo run -p arena-rules --example moment -- 3 7200 map:0)` skriver ut ett,
och `python3 tools/arena_cases.py` skriver om alla fallen när trådformatet eller banorna ändras.
Fallen går in med Enter i startmenyn, och musen låses vid det trycket (headless ges låset direkt,
SPEC-E.2.8). Fyrtioåtta är på Kanalen (bland dem butikerna, fraktionerna, minorna, vapnen och sprängdegen): butiken med sidans egen pekare, laget mitt i språnget ut från
gården, ställningen med Tab under låset (SPEC-E.2.6), norra bron, vapnen och knivarna i handen,
blicken som följer en lagkamrat när spelaren är ute, granater i luften, rök och napalm,
pausmenyn, och spelaren som spurtar med vapnet lågt och andningen under hälsan och som glider
(`spurt`, `glid`, Arena 20). Två är på Varvet: zonspelet från ställningen vid fartyget och rundans MVP. Fyra visar Flaggan på Gården (se ovan). Tre visar Fabriken: Linjen med pressen, balkongen över mitten och en gång i lagret mellan hyllorna. Tre visar Djungeln: stigen från lägret, templet vid zon A och byn på pålar vid zon B. Sju visar Fjället: pisten med gångbron sedd nerifrån dalen, linbanan bakom värdshuset, pisten nerför toppens backe, tunnelns mynning i klippan, spelaren på skidor med stavarna i händerna, de andra tätt runt spelaren på var sina skidor, och två par skidor som ligger vid skiduthyrningen. Fem visar Skärgården: hemön med hällen upp på mellanön, sundet in i grottan, skäret med flaggan i ringen av rösen, båthuset inifrån och stugan på mellanön. Femton
visar Sist kvar på Staden: huvudgatan, torget på höjden, en gränd mellan två rader, tre andra tätt
runt spelaren, spelaren som duckar och hoppar in genom ett fönster, tornets utsiktsplats (i
1366 × 768, och i 1280 × 800 utan och med tre andra intill, den dyraste av alla fall, 92 %),
spelaren utanför ringen och ställningen när spelaren är ute; en cykel som står på huvudgatan,
spelaren på en cykel med styret och händerna nederst, de andra tätt runt spelaren på var sin
cykel, stilla, och en cykel som rullar vidare på huvudgatan sedan spelaren hoppat av i full fart
(`cykelrullar`, Arena 24). Fyra finns för vad en bild kostar att rita (nästa stycke): fyra rökmoln framför spelaren
med ställningen uppe (55 % av vad en bild får kosta), sex moln, där luften blir tjock i stället
för att bollarna ritas (61 %), samma sex moln i 1920 × 1080, där alla ritas (64 %), och en utsikt
genom kikarsiktet längs kanalen (48 %). Till och med Arena 18 visade nio fall banorna som togs bort
i Arena 19 (Bangården, Lagret, Borgen, Byn och Bruket); de fallen som inte gick att flytta togs
bort med dem, och de andra står nu på Kanalen, Varvet och Staden. En granat som går av syns inte i
något fall: det sidan ritar då kommer med ett senare svar från rummet, och ett fall har bara ett.
Det prövas i stället av sidans egna tester, som kör hela sidan mot en låtsasklient och ett rum
genom ett helt spel fullt av granater
(`review_0052_the_client_refuses_nothing_the_page_draws_in_a_whole_game`).

**Vad en bild får kosta.** Klienten räknar vad en bild kostar att rita, och en bild som kostar
för mycket ritas inte färdig; efter två i rad vilar sidan en kvarts sekund och fortsätter sedan
(SPEC-5.3.3, SPEC-11.3.10). Vy stoppar ingen sida för att den tar för lång tid; förut gjorde den
det. I 1280 × 800 kostar världen
med det som alltid står på skärmen 21–66 % av det en bild får kosta (1 200 utsikter: var femte
meter på de tre banorna, åt åtta håll), upp till 68 % med blicken höjd eller sänkt och upp till
80 % genom kikarsiktet, där allt långt bort är fyra gånger så stort. I ett större fönster är
andelen mindre: samma utsikter kostar högst 46 % i 1920 × 1080. Trängst är det i fönster om
ungefär en miljon pixlar som är breda och låga, och i små fönster med två pixlar per pixel:
från de dyraste platserna kostar världen 71–76 % i 1920 × 540 och 2048 × 512, och 69 % i
640 × 400 med två pixlar per pixel (granskning 0052, tredje omgången). Från ett torn som ser
över en hel bana tar skuggkartan det mesta: klienten tar rutan kring varje triangel (SPEC-9.3.3),
och en lång vägg eller väg som ligger snett i kartan får en ruta över halva kartan. Solen står
därför så att banans ytor, som ligger längs världens axlar, ligger längs kartans också (så var
det först på Byn, granskning 0058, fynd 1).
Därför läggs ingenting över hela bilden som en ruta. Rök om ögat och det vita efter en bländgranat
är scenens egen dimma, som inte kostar något, och menyernas, ställningens och butikens ytor är
täckande och raka i kanten. Bilden i linjärt ljus (`LOOK`, ABI 1.5) kostar två fönsterytor, som
sidan räknar av före allt annat, och hur ljuset faller (`SHADE`, ABI 1.6) en till; förpasset för
skuggan i vrår gör varje upplyst yta en sextondel dyrare (`docs/notes/motor-2.md`). Ett punktljus (eld, mynningsflammor, explosioner) gör det det når
en fjärdedel dyrare (SPEC-9.3.3); sidan ritar bara de ljus som bilden har råd med av det röken
lämnar av sin del, inga som bara lyser bakom ögat, och inga alls när den ritar sparsamt
(`three::chosen`).

Rökens och explosionernas bollar, och det skott lämnar efter sig (märken, blod, spårljus), är det
som kan kosta. Sidan räknar därför själv, på samma sätt som klienten (SPEC-9.3.3), vad varje
boll kommer att kosta innan den ritar den, och håller dem inom var sin del av bilden. Delarna
följer fönstret: de är det som blir över av en bild när världen har fått sitt mesta i just det
fönstret och bilden i linjärt ljus sitt (`three::Shares`). I 1280 × 800 är det tolv fönsterytor av
bildens sextiofyra: molnens bollar knappt åtta, tussarna på dem drygt en, explosionerna knappt två
och det skott lämnar drygt en och en halv.
I 1920 × 1080 är det dubbelt så mycket, och i ett brett, lågt fönster, i ett litet fönster med
två pixlar per pixel och genom kikarsiktet några få.

Ett moln ritas som en boll så stor som molnet är i reglerna, så att det skymmer för spelaren det
som det skymmer för alla. Ryms inte molnens bollar i sin del blir luften hitom dem tjock i
stället: dimman går in till där det närmaste molnet börjar, och bollarna ritas inte. Det som är
närmare än röken syns som förut; det som ligger bortom den syns inte, inte heller vid sidan av
molnen, vilket är mer än reglerna skymmer. I 1280 × 800 händer det ungefär när tre moln fyller
bilden; i 1920 × 1080 och större ryms alla sex moln ett rum kan ha, och det händer inte. En
explosion som är så nära att dess eld skulle ta mer än sin del ritas inte; dess sken ligger ändå
över hela scenen. Ett spårljus ritas i korta bitar (klienten tar annars rutan kring hela linjen
för var och en av dess långa sidor), och ingenting av det skott lämnar, och ingen granat i
luften, ritas närmare ögat än åtta decimeter, där det skärs av scenens närmaste gräns och kostar
som ett moln.

Skulle en bild ändå kosta för mycket varnar klienten sidan innan den stoppar den vid nästa
(`KIND_BUDGET`, SPEC-5.3.3). Sidan tar varningen: i tre sekunder ritar den utan rökens bollar
(luften är tjock i stället), utan tussar, explosioner och spårljus, så att nästa bild ryms. Det
hjälper när varningen kommer före nästa bild, och det gör den när bilderna går i takt. Tar en
bild längre än 16 ms att komma tillbaka från fönstret hinner sidan göra en bild till innan den
får veta, och är också den för dyr stoppar klienten sidan fast den redan sparar. Den ordningen
är klientens, och den är inte ändrad här (granskning 0053, fynd 3).

`the_page_counts_what_the_client_charges_for_a_ball` håller sidans räkning mot regeln skriven
steg för steg, `review_0052_the_rule_the_tests_count_by_is_what_the_client_charged` håller den
regeln mot tjugo mätningar från klienten, `the_balls_of_a_frame_cost_no_more_than_their_share`
håller delarna i 203 uppställningar av moln och explosioner, `the_world_costs_what_it_is_reckoned_to_at_most`
håller det sidan räknar med att världen kostar mot det den mättes kosta i 22 fönster, och
`after_the_client_s_warning_the_scene_is_drawn_sparely` håller varningen. Mätt genom klienten
själv: det dyraste av 512 uppställningar med rök från de dyraste platserna och ställningen uppe,
i åtta fönster från 800 × 600 till 2560 × 1440, kostade 83 % (i 1920 × 540). Fyra moln, en
explosion en och en halv meter bort, fem spårljus, en träff i huvudet, fyra lagkamrater tätt
framför ögat och ställningen, allt på en gång, kostade 84 % i 1280 × 800 och 76–79 % i de breda
och täta fönster där samma stapel förut gick över budgeten (i en kopia av sidan som kan visa
det som händer i ett fall).

**Inte prövat:** hur de sju nya ljuden låter (de är räknade fram och prövade som tal), hur
granaterna, zonspelet och menyerna känns med en riktig mus över ett riktigt nät, och om
bottarnas nivåer är lagom för en människa: balansen mellan anfall och försvar är mätt mellan
bottar, inte mellan människor. Sidans tester kör den mot reglerna genom ett låtsasnät, och
konformansfallen visar stillbilder; ägaren har spelat versionen före, med ljud, i ett provbygge.

## Däcket (`dacket`)

Referensscenen för 3D-lagrets studiografik (`docs/3d-lager/studio/README.md`): ett tecknat
skeppsdäck vid en kaj i solnedgång, där en svärdsman och en magiker slåss och en pirat anfaller,
medan kaptenen ropar vid rodret och en matros halar vid masten. Sidan kräver ABI 1.9
(SPEC bilaga L, under arbete), och ingen sådan klient är släppt än; den ligger inte på den publika
servern.

- **Ritstilen.** Lagret ritas som en teckning (`TOON`, SPEC bilaga L.6): två toner av solens ljus,
  en violett skuggsida, himlens ljus till största delen platt och tuschlinjer där djupet hoppar
  eller ytan viker sig.
- **Skärpedjupet.** Ögat står lågt bakom svärdsmannen och ser längs däcket mot solen, och lagret
  ritas som genom en lins (`FOCUS`, SPEC bilaga L.8): skarpt där striden är, fem meter bort och
  tre och en halv meter åt varje håll, och sedan mjukare över fjorton meter, så att kajen, husen
  och himlen blir en bakgrund. Det skarpa smetas inte ut över det mjuka bakom det.
- **Kantljuset.** Solen står lågt bakom det ögat ser, och figurernas bilder har en `RIM` (SPEC
  bilaga L.10): en ljus kant i solens färg där en figur vänder sig bort från ögat. Däcket och
  sakerna har ingen, så att däcket långt bort inte lyser.
- **Diset** ligger lågt (`AIR`, SPEC bilaga L.12): som scenen säger upp till en halv meter över
  vattnet och en del av 1/e tunnare för var tionde meter uppåt, så att den målade himlen har sina
  färger över det.
- **Sakerna** ritas en del i taget med alla platser den står på (`MANY`, SPEC bilaga L.16): en
  opkod för tunnornas delar med alla nitton tunnor, på däck och i grupper längs kajen, och
  likaså för lådorna och resten.
- **Lyktornas glas** lyser i sin egen färg (`MATTER`, SPEC bilaga L.18): kartan `lykta-sken.png`,
  gjord ur lyktans egen bild, säger var: dess ljusa varma rutor.
- **Skuggor långt bort**: husen och kajen får sina skuggor ur en andra, större skuggkarta (`FAR`,
  SPEC bilaga L.24), medan scenens egen ger skarpa skuggor kring däcket.
- **Seglet** står mellan ögat och solen, och solen lyser genom duken (`SHEER`, SPEC bilaga L.26):
  dess normal pekar mot ögat, så att det är baksidan som får solen, varm och ljus. Titeln har en
  mörk, genomskinlig platta under sig, så att den syns mot det ljusa seglet.
- **Molnens skuggor** driver över däcket och kajen (`CLOUDS`, SPEC bilaga L.30): `moln.png`, räknad av
  `res/bilder.py`, flyttas med sidans tid och tar som mest hälften av solen.
- **Havet speglar** skeppet, båten, kajen och staden (`MIRROR`, SPEC bilaga L.22): lagret ritas en
  gång till sett genom havets plan, och vattnet läser den bilden flyttad lite av sina vågor.
- **Vanten** är ett nät av rep från relingen upp mot masten, en platta på var sida med bilden
  `vant.png` urklippt efter sin alfa (`CUT`, SPEC bilaga L.20): repen finns, och mellan dem syns
  seglet och himlen, och nätets skugga faller på däcket.
- **Havet** är vatten (`WATER`, SPEC bilaga L.14): fyra vågor vid sidans tid ger varje punkt en
  normal, och ytan speglar himlen och solen, som glittrar mot ögat.
- **Figurerna**, fem, är tecknade, med skelett om 24 leder och var sitt klipp ("Hugg", "Kast",
  "Ropa", "Dra", "Anfall"). De är gjorda med AI-modeller för bild och för bild till 3D och ligger
  som glTF 2.0 i sidans katalog (`res/*.glb`, `res/FIGURER.md`), hämtade med `vy-dev import` till
  `res/*.vyt` och de målade bilderna `res/*-0.png`. Sidan tar tillgångarna med `include_bytes!`,
  läser en figur per frame, laddar upp en del per frame, räknar posen ur klippet vid bildens tid
  (`vy_sdk::asset`), och klienten böjer figurerna (`BEND`).
- **Sakerna** (`src/ting.rs`): tunnor, lådor, lyktor, rephögar, rodret, två kanoner, en fiskebåt
  och fyren, gjorda och hämtade på samma sätt, utan skelett. De står stilla, så sidan räknar deras
  meshar en gång. Testerna `dackets_figures_are_what_the_import_makes` och
  `dackets_things_are_what_the_import_makes` i `vy-dev` håller filerna till det importen gör av
  `.glb`-filerna.
- **Världen** bygger sidan själv, en del per frame: däcket, sidorna, masten, seglet, repen och
  lyktornas stolpar; havet; kajen och husen och ett skepp i diset; himlen. Ytornas bilder
  (`plankor.png`, `tra.png`, `segel.png`, `sten.png`, `kaj.png`), husens fasader
  (`fasad-korsvirke.png`, `fasad-tra.png`) och himlen (`himmel.png`) är målade i samma stil som
  figurerna; `gnista.png` och `band.png` för gnistor och band ritas av `res/bilder.py`.
- **Elden** är glas som lägger till sitt ljus, eldklotet och det blå i magikerns händer, med
  punktljus. Gnistorna efter klotet och där det slår ned, röken, klotets strimma, bågen efter
  svärdet och lyktornas sken är `SPARKS` och `TRAIL` (ABI 1.9, SPEC bilaga L.4): sidan säger var
  varje gnista och punkt är, ur ett frö och framens tid, och klienten gör kvadraterna och banden
  vända mot ögat.
- **Tiden** är framens egen, 16 ms i taget från den första framen med scenen, den 35:e, så samma
  frame är samma bild. Sidan tar ingen input.

Fallen: `dacket-1280x800@1` (hugget mitt i slaget, eldklotet på väg) och
`dacket-800x600@1-small` (elden har slagit ned).

## Djupet (`djupet`)

En bosstrid att spela i samma studiografik som Däcket: en svärdsman mot en jättekrabba på ett sjunket
skeppsdäck, i en valvsal under havet. Sidan kräver ABI 1.9 (SPEC bilaga L, under arbete), och ingen
sådan klient är släppt än; den ligger inte på den publika servern.

- **Att spela.** WASD eller pilarna går, J eller vänster musknapp slår (två gånger för en kombo),
  mellanslag eller höger musknapp rullar undan, E kallar på valen när slagen har fyllt mätaren, och
  Enter börjar. Slag och rullningar tar av orken, som kommer tillbaka av sig själv.
- **Reglerna** (`src/sim.rs`) är utan bild och tar ett steg i taget: samma tangenter ger samma strid.
  Krabban har fem slag: en klo ned där han står, båda klorna i en båge, en rusning, ett hopp med en våg
  över hela däcket och, när halva dess liv är borta, ett vrål som gör den snabbare. Varje slag har en
  varning, ett ögonblick då det tar och en stund efteråt då krabban är öppen, och inget slag kommer två
  gånger i rad. Mitt i en rullning träffar ingenting. Testerna spelar striden: den som står still
  förlorar, och den som gör rätt vinner på en dryg minut.
- **Varningarna** är rött på däcket (`GLASS`), en ring, en solfjäder, ett stråk eller ringar som går
  ut, som fylls medan slaget närmar sig (`src/fx.rs`).
- **Figurerna** (`src/figures.rs`, med `vy_sdk::figure`): svärdsmannen har klipp, och sidan går från det ena till det andra
  genom att blanda poserna. Krabban och valen har skelett men inga klipp: sidan räknar ledernas vridning
  ur vad striden säger att de gör, så att varje slag syns i kroppen lika länge som det varnar.
  Klienten böjer dem (`BEND`).
- **Vattnet** är diset, solens ljus brutet till ett nät av vågorna ovanför (`CLOUDS` med `ljus.png`,
  som driver med sidans tid), strålar genom takets hål, bubblor i strängar och tång som vajar (`WIND`).
- **Salen** är ett enda valv, ritat 21 gånger med `MANY` i två ringar runt däcket, den yttre med en
  grövre variant ur samma fil (`vy-dev import --triangles`), med en målad sal långt bort. Sakerna på däcket är Däckets, ur dess katalog.
- **Ögat** följer svärdsmannen snett bakifrån med krabban framför sig, svänger fort när krabban har
  rusat förbi honom och skakar när något tungt slår ned.
- **Ljuden och musiken** (`src/sound.rs`) räknar sidan själv medan salen byggs, några tusen sampel per
  frame. Musiken är enstaka toner som spelas när deras tid kommer, med trummor medan de slåss och
  snabbare när krabban är arg.

Fallen: `djupet-1280x800@1` (valen sprutar vatten på krabban), `djupet-800x600@1-start` (före striden)
och `djupet-800x600@1-small` (krabban varnar för sin rusning). GL-testet i `vy-shell`
(`draws_the_studio_pages`) ritar Däcket, Djupet, Hamnen och Ängen med grafikkortets väg och håller dem
till referensen.

## Hamnen (`hamnen`)

En trängsel att slåss mot, i samma studiografik: svärdsmannen på en kaj i solnedgång mot 140
skuggvarelser som reser sig i vågor, upp till 44 på en gång. Sidan kräver ABI 1.9 (SPEC bilaga L, under
arbete) och ligger inte på den publika servern.

- **Att spela.** WASD eller pilarna går, J eller vänster musknapp slår, mellanslag eller höger musknapp
  rullar undan, E släpper ljuset när mätaren är full och Enter börjar. Svärdet träffar alla i sin båge.
- **Reglerna** (`src/sim.rs`) är utan bild och tar ett steg i taget. Alla närmar sig, men bara en till
  fyra får slå på samma gång; de andra håller en ring runt honom och står inte i varandra. Den som ska
  slå stannar först, och marken framför den fylls med rött. Var nionde är en stor skugga
  som tål mer. Testerna spelar striden: den som står still förlorar, och den som gör rätt röjer kajen.
- **Trängseln** (`src/figures.rs`, med `vy_sdk::figure::Crowd`). Alla är en modell på 2 500 trianglar
  (`vy-dev import --triangles 2500`). De som springer delar på sex poser och de som väntar på fem, så
  bara den som slår, träffas eller faller kostar en egen pose. En full kaj tar runt två tredjedelar av
  vad en frame får kosta.
- **Hamnen** (`src/world.rs`): hus på båda sidor, marknadsstånd, tunnor och lådor, båtar och en fyr
  ritade med `MANY`, ett luftskepp som far förbi, flaggspel där varje flagga svänger för sig, molnens
  skuggor över stenarna (`CLOUDS`), husens skuggor från en egen karta (`FAR`) och ett hav som
  speglar alltihop (`WATER`, `MIRROR`).
- **Ögat** ser alltid ut över havet, lagom högt för att se över hopen, och följer honom.
- **Ljuden och musiken** är Djupets (`modules/djupet/src/synth.rs`).

Fallen: `hamnen-1280x800@1` (ljuset når skuggorna runt honom), `hamnen-800x600@1-start` (före striden)
och `hamnen-800x600@1-small` (bågen tar tre på en gång).

## Ängen (`angen`)

En vid värld att röra sig i, i samma studiografik: svärdsmannen och hans björn på en blomsteräng i
morgonljus, mot tre taggrötter som gjort ängen runt sig vissen. Sidan kräver ABI 1.9 (SPEC bilaga L,
under arbete) och ligger inte på den publika servern.

- **Att spela.** WASD eller pilarna går dit ögat ser, J eller vänster musknapp slår, mellanslag eller
  höger musknapp rullar undan, E får björnen att rusa när mätaren är full och Enter börjar.
- **Reglerna** (`src/sim.rs`) är utan bild och tar ett steg i taget. En rot i taget är målet. Den vaknar
  när han kommer nära: skuggor reser sig runt den, en till tre får slå på samma gång, och den skjuter
  upp taggar där marken blivit röd, en av dem där han står. En rot tål ett drygt tiotal hugg. När den faller går
  dess skuggor med den och han får liv tillbaka. Testerna spelar striden, som i Hamnen.
- **Björnen** går bredvid honom på vägen till målet, slår själv det som kommer för nära och rusar rakt
  igenom när han kallar, mot roten om den är nära. Hans rörelser är svärdsmannens och skuggans, flyttade
  till björnens skelett, och en egen (`res/FIGURER.md`).
- **Gräset** (`src/world.rs`) är fyra slags tuvor på 1,8 m, var och en omkring hundra strån med eller
  utan blommor, ritade med `MANY` bara där ögat ser och ut till 38 m. De svajar (`WIND`) och har inga
  tuschlinjer av sin egen (SPEC-L.17.2). Var tuva har sin höjd, sin färg och sitt slags blommor efter
  sin plats, så att fälten hänger ihop.
- **Det vissna.** `Fight::withered` säger hur vissen ängen är på en plats: tuvorna blir låga och bruna
  utan blommor. När en rot är borta går en våg ut från den, och gräset reser sig och blommar bakom den.
- **Figurerna och träden** ligger som filer i paketet bredvid modulen och läses en per frame med
  `vy_sdk::res` (`res_read`, SPEC bilaga L.32). Så ryms ett större spel: modulen får vara 8 MB, filerna 128 tillsammans.
- **Runt om** står skogen i två avstånd ur samma fil, den bortre så grov som dess sömmar tillåter, ett
  gammalt träd i fjärran, kullar, molnens skuggor (`CLOUDS`) och en målad dal med berg.

Fallen: `angen-1280x800@1` (den första roten går sönder), `angen-800x600@1-start` (före striden) och
`angen-800x600@1-small` (de springer mot roten genom blommorna).

## Ljud i rymden (`ljud`)

**Visar:** ljudlistan (ABI 1.10, SPEC bilaga M, under arbete) genom `vy_sdk::sound`: en gård och ett hus
uppifrån, där man går omkring och hör var allt är. Sidan kräver ABI 1.10 och ligger inte på den publika
servern.

- **Att lyssna på.** Ett bi flyger runt en stolpe, en hackspett sitter fyra meter upp i ett träd och en
  radio står i huset. Radion är dov genom väggen och klar när man står i dörren, och inne i huset ekar det.
- **Musiken** är en låt i tre lager, där trummorna och klockorna går att slå av, och en annan låt som tar
  över på nästa taktstreck. Den sjunker undan medan radion talar.
- **Väggarna** är fem sträckor och ett tak. Samma fråga, hur fri vägen är, stoppar den som går, dämpar
  ljudet och känner av rummet.
- **Ljuden** gör `modules/ljud/res/gora_ljud.py` från ingenting, med `tools/ljud/qoa.py`.

Fallen: `ljud-1000x760@1`, `ljud-420x760@2` och `ljud-1000x760@1-hus` (in genom dörren, med musikbytet och
radion), vars ljudlistor står i `conformance/sound/ljud-hus.txt`.

## Kullen (`kulle`)

Ett helt litet spel att börja sitt eget från: det är vad `vy-dev new <namn> --game` skriver. Fyren på toppen av en
kulle har slocknat och vaktas av tre skuggor. Man tar sig upp, slår dem och tänder den. Sidan kräver ABI 1.10 (SPEC
bilaga M, under arbete) och ligger inte på den publika servern.

- **Att spela.** WASD går, musen ser sig om, vänster musknapp eller E slår, höger musknapp eller Skift rullar undan och
  mellanslag hoppar. Handkontroll och telefon fungerar likadant. "Spela med andra" går till ett rum, det med koden
  om man skrivit en, med upp till fyra.
- **Reglerna** (`rules/`) är en egen crate utan bild, klocka och anrop. Sidan (`vy_sdk::table::Table`) och servern
  (`room/`, en rad) kör samma kod. Fem spelar spelet i proven: en bra och en van vinner på omkring 32 sekunder utan
  att falla, en långsam och en ny på drygt 40 och faller ibland, och den sämsta på två minuter. Ett annat går in i varje hörn av kullen.
- **Sidan** använder det mesta som finns för spel i SDK:n: laddning en sak i taget (`store`), handlingar i stället för
  knappar (`acts`), kamera bakom ryggen (`follow`), sikte utan mus (`aim`), fötter som står (`Figure::stands`), slagets takt (`beat`), gnistor
  (`burst`), mixerbordet (`sound`) och sparning, med en knapp i pausen för den som vill ha
  den under sitt Vy-ID (`keep`).
- **Proven på sidan** (`src/tests.rs`) går igenom varje meny i fyra fönster och säger om en text ligger på en annan, och
  att det går att vinna, börja om och hitta sitt sparade igen. `shots.txt` är bilderna som tas av den.

En bildruta kostar omkring 1,8 miljoner, och den dyraste, medan kullen byggs, 4,8. Fallen: `kulle-1280x800@1` och
`kulle-1280x800@1-start`.
