# Exempelsidor

Sju större sidor under `modules/`, skrivna mot `vy-sdk` som vilken sida som helst. De visar vad
formatet klarar utöver referenssidorna och prövar att `vy_sdk::ui` räcker för riktiga appar. Varje
sida är en egen crate med bara `vy-sdk` som beroende, har sitt manifestutkast i
`conformance/manifests/<namn>.json` och sina fall i `conformance/cases.toml`.

| Sida | Modul | Capabilities | Storlek |
| --- | --- | --- | --- |
| Tavlan | `kanban` | `ime`, `storage` 16 KB | 54 KB |
| Kalkylark | `kalkyl` | `ime`, `storage` 256 KB | 64 KB |
| Ritbord | `rita` | `storage` 64 KB | 37 KB |
| Anteckningar | `skriv` | `ime`, `storage` 16 KB | 61 KB |
| Block | `block` | `storage` 1 KB | 22 KB |
| Rymd | `rymd` | inga | 39 KB |
| Hopp | `hopp` | inga | 111 KB |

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

Byt `kanban` mot `kalkyl`, `rita`, `skriv`, `block`, `rymd` eller `hopp`. Utan `--public-key` kör servern
varje sida i begränsat läge, vilket är ett enkelt sätt att se sidorna utan capabilities. En enskild
bild utan klient: `cargo run -p vy-cli -- render target/wasm/rymd.wasm --out rymd.png --size 1280x800`.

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

**Visar:** ett spel som går i bildtakt, och hur mycket en sida kan rita i en bild. Ett litet
plattformsspel i 3D: en robot springer och hoppar över öar i himlen, högt över ett hav, åker på
plattformar som rör sig, kastas upp av en fjäder, tar mynt och når en fyr. Medan spelet går begär
varje frame nästa; världen går i fasta steg om 4 ms hur långa bilderna än är, så samma tangenter i
samma frames ger samma spel och samma display list (SPEC-2.1.5), och en långsam bild kan inte trycka
figuren genom ett golv.

Kropparna projiceras från en kamera som följer figuren, klipps mot närplanet och ritas som fyllda
`PATH`-ytor; sidor som vetter bort från ögat ritas inte. Det finns ingen djupbuffert: hela ting
ordnas så att de skymda ritas först. Det är exakt för lådor längs axlarna som inte går in i varandra
och inte skymmer varandra i ring, vilket är öarna. Av två ting som går in i varandra (figuren i ett
träd, vid en flagga eller vid fyren) ritas det vars mitt ligger längst bort först. Figurens egna
delar ordnas efter mittpunktens djup, med huvudet sist, och det som flyger i luften (damm, gnistor,
papper) ritas sist av allt. Havet är band av `RECT` tvärs över fönstret, mellan vågkammar som ligger
stilla i världen och därför kommer emot en när figuren springer. Kamerans lutning är triangeln
8, 15, 17. Det enda som vrids, mynten och fyrens sten, använder en sinus som sidan räknar själv
med addition och multiplikation, så bilden blir densamma på varje maskin.

**Grafiknivåer:** fem, valda med tangenterna 1–5 eller knappen "Grafik" i raden överst. Sidan
börjar på 3. Varje nivå skickar ungefär dubbelt så mycket som den före upp till den fjärde, och
den femte hälften till. Mätt före start i 1280 × 800:

| Nivå | Vad som kommer till | Ritsteg | Display list | Bränsle av 8 M |
| --- | --- | --- | --- | --- |
| 1 | öarna med sin klippa, mynten, figuren, fyren, havet i grova band | 114 | 7 kB | 0,67 M (8 %) |
| 2 | moln, öar vid sidan av banan, träd som block, gräskant, pilar på plattformarna | 341 | 16 kB | 1,44 M (18 %) |
| 3 | rutor i gräset, blommor, gräs som vajar, öar långt nedanför, glitter på vattnet, skuggor, damm och gnistor | 672 | 32 kB | 2,68 M (34 %) |
| 4 | gräs som hänger över kanterna, träd i tre delar, sken kring mynt och fyr, mer av allt | 1 107 | 49 kB | 3,92 M (49 %) |
| 5 | tätast: över fyra gånger så mycket gräs som nivå 3, finare rutor, flest moln | 1 768 | 71 kB | 5,33 M (67 %) |

Av ritstegen är 101, 223, 438, 660 och 897 `PATH`-ytor; resten är rektanglar (havet, glittret,
blommorna, dammet) och molnens rundade rektanglar.

Raden nederst visar vad som händer, till exempel `Grafik 5 av 5 · 60 bilder/s · 16,7 ms ·
1768 ritsteg · 71 kB · budget ≈ 70 %`. Bildtakten är medel över de 32 senaste bilderna av den tid
värden ger (`dt_ms`). Ritsteg och kB är vad världen skickade i just den bilden. Budgetandelen
räknar sidan ut själv ur vad den har skickat, eftersom en sida inte kan se sitt bränsle; därför
står det 70 och inte 67 i exemplet. Testet `spec_5_3_3_hopp_keeps_the_budget_through_a_run` håller
den mot vad runtimen debiterade: som mest 2,5 hundradelar av budgeten under och 3,7 över i
mätningen, och gränserna är 4 och 5,5.

**Används:** piltangenterna eller WASD springer, mellanslag hoppar (håll in för ett högre hopp; ett
tryck strax före landningen eller strax efter kanten räknas ändå). I luften behåller figuren farten
från plattformen den lämnade, så ett hopp rakt upp från en plattform som åker landar på den.
Escape pausar. 1–5 byter grafiknivå när som helst. Faller figuren börjar den om från den flagga
den kommit längst till. Mellanslag, Enter eller ett klick startar; vid fyren spelar Enter en gång
till.

**Capabilities:** inga, och inget sparas. Sidan går därför att köra fullt ut också i begränsat
läge, till exempel från en adress utan DNS-post.

**Gränser:** genom ett helt spel på nivå 5 i 1280 × 800 kostar den dyraste bilden 5,57 M bränsle
(70 % av budgeten; konformansfallet `hopp-1280x800@1-max`), i 1920 × 1080 5,8 M och i 3440 × 1440
6,2 M. Vid `BUDGET` går sidan ned en nivå. I ett fönster bredare än någon skärm (prövat:
3000 × 600) skulle nivå 5 kosta mer än en bild får; där ritar sidan resten av bilden som nivå 1
när den har räknat till 6,6 M, så det närmaste i bilden blir kalt men bilden håller budgeten.
Träden och öarna vid sidan av banan finns bara i bilden: figuren springer genom träden, och öarna
ligger utom räckhåll för ett hopp från varje plattform (`what_is_only_seen_is_out_of_reach`).
Dold (`VISIBILITY`, `vy_suspend`) pausar spelet, och i vila står bilden stilla. Spelet styrs bara
med tangentbord. Tangenterna läses en gång per frame, så samma tryck över bilder av annan längd
ger ett annat spel på några hundradels enheter när; samma tangenter i samma frames ger samma spel.
Banan är prövad av en spelare i kod: testet `the_page_can_be_played_to_the_end` tar sig till fyren
med alla tolv mynt, utan fall, genom sidans egna tangenthändelser, på nivå 1, 3 och 5.
Modulen är byggd för fart och inte för storlek (`opt-level = 3`): 111 KB i stället för 78, och en
femtedel mindre bränsle per bild (5,33 M mot 6,32 M på nivå 5).

Vad klienten gör av bilderna är det sidan är till för att visa, och det beror på datorn.
Mjukvaruvägen (den Mac-klienten ritar med) tog på byggmaskinen 1,8, 3,6, 5,3, 6,8 och 7,3 ms per
bild på nivå 1 till 5, i 1280 × 800 mitt i ett hopp (`vy-cli bench`, P50 av 100; maskinen har två
kärnor och talen svänger med någon millisekund). I fönstret på Windows och Linux ritar grafikkortet
rektanglarna, medan varje `PATH`-yta först rasteriseras på processorn; nivå 5 har omkring 900
sådana per bild. Hur det går i ett riktigt fönster är inte mätt här: ingen människa har spelat
den här versionen.
