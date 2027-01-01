# Exempelsidor

De större sidorna under `modules/`, skrivna mot `vy-sdk` som vilken sida som helst. Arena, Brev och Kullen
är de som utvecklas; Anteckningar, Block, Hopp och Hopp 3D är kvar som prov, för att proven av klienten,
webbvisningen och 3D-lagret körs mot dem. Elva äldre exempelsidor togs bort 30 december 2026 och finns i
repots historia (sista commit med dem: `5d83a6fe`). Varje
sida är en egen crate med `vy-sdk` som beroende (Hopp 3D och Arena har också `libm`,
och Arena sina regler i en egen crate), har sitt manifestutkast i
`conformance/manifests/<namn>.json` och sina fall i `conformance/cases.toml`.

| Sida | Modul | Capabilities | Storlek |
| --- | --- | --- | --- |
| Anteckningar | `skriv` | `ime`, `storage` 16 KB | 61 KB |
| Block | `block` | `storage` 512 KB | 22 KB |
| Hopp | `hopp` | `storage` 512 KB | 154 KB |
| Hopp 3D | `hopp3d` | `storage` 512 KB | 274 KB och fem bilder om 88 KB |
| Arena | `arena` | `net` mot sin egen server, `storage` 512 KB, `ime` | 7,5 MB och 115 filer om 19 MB, några av dem Kullens, och en regelmodul om 1,2 MB på servern |
| Ljud i rymden | `ljud` | inga | 39 KB och sju ljudfiler om 620 KB |
| Kullen | `kullen` | `net` mot sin egen server, `storage` 64 KB, `ime`, `identity` | 608 KB, 41 bilder, 15 modeller och platsens ljud om 16 MB, och samma regelmodul på servern |
| Gläntan | `glantan` | inga | 304 KB, 35 bilder och 12 filer om 12 MB med ljudet, de flesta Kullens |
| Vinterbyn | `vinterbyn` | inga | 297 KB, 37 bilder och 13 filer om 12 MB med ljudet, några av dem Kullens |
| Kullen, spelmallen | `kulle` | `net` mot sin egen server, `storage` 64 KB, `ime`, `identity` | 263 KB, två figurer om 1,3 MB, tre bilder, och en regelmodul på servern |

Gemensamt: Tab och Skift+Tab går mellan kontrollerna (fokus är värdens, SPEC-10.3.1) och sidan
ritar ringen. Fönster från 400 × 600 till 1600 × 1000 och skalorna 1, 1,5 och 2. Utan `storage`
(nekad, eller begränsat läge enligt SPEC-7.4.3) fungerar sidan som vanligt med tillståndet i minnet
och skriver "sparas inte" i sin statusrad. Utan `ime` nekas `ime_begin` (SPEC-5.2.6): fälten tar
fortfarande den text tangentbordet ger (`TEXT_INPUT`), men ingen komposition öppnas vid fältet.

Sparad data läses som indata. Ett värde som sidan inte själv kan ha sparat (okänt format, avklippt,
fler kort, punkter eller mer bläck än sidan tar emot, en cell två gånger) ersätts av exemplet eller
en tom sida, och det sidan visar håller budgeten vad värdet än är. `budget_tests` i `vy-cli` startar
Anteckningar, Block och Hopp på 300 slumpade värden, på avklippta värden och på hela sin kvot (granskning 0013).

## Köra dem lokalt

```sh
tools/publish_site.sh /tmp/vy-sajt     # bygger modulerna och signerar varje utkast till <namn>.vyp
cargo run -p vy-serve -- --dir /tmp/vy-sajt --port 8090 --public-key /tmp/vy-sajt/dev.key.pub
cargo run -p vy-shell -- vy://localhost:8090/skriv
```

Byt `skriv` mot `block`, `hopp` eller `hopp3d`. Utan `--public-key` kör servern
varje sida i begränsat läge, vilket är ett enkelt sätt att se sidorna utan capabilities. En enskild
bild utan klient: `cargo run -p vy-cli -- render target/wasm/block.wasm --out block.png --size 1280x800`.

Arena räknas på servern och öppnas därför alltid från en adress, aldrig som en fil.
`tools/publish_site.sh` lägger dess regelmodul bredvid paketet och skriver sajtens origin i sidan:
`http://localhost:8080` om inget annat sägs, så kör servern på port 8080, eller sätt
`VY_SITE_ORIGIN=http://localhost:8090` när sajten byggs. Servern säger `rooms for: arena` när den
startar och vilken adress sidan är signerad att nå, och `http://localhost:8080/_vy/room/arena`
visar i en webbläsare hur många rum och spelare den har.

Sidor som kräver ABI 1.1 (`hopp3d` och referenssidan `sprites`) är med på
sajten sedan v0.4.0, den första klient som har 1.1, och `arena` sedan v0.5.0; sedan v0.6.0 kräver
`arena` ABI 1.3, för ljudet, och från Arena 16 ABI 1.5, för ljuset och glaset, som v0.9.0
har. Med motor 2 krävde den ABI 1.6, för skugga i vrår, relief och bildens färg, och från Arena 36 ABI 1.10, för Skärgårdens vatten, växter och rådata, som v0.9.0 har.
Med v0.9.0 kom också `brev` (ABI 1.8), `lagret` (1.9), `ljud` och `kullen` (1.10).
En äldre klient visar deras reservtext. Ett
paket går också att bygga själv och öppna som en fil:

```sh
cargo run -p vy-publish -- keygen --out /tmp/prov.key
cargo run -p vy-publish -- build --manifest conformance/manifests/hopp3d.json \
  --module target/wasm/hopp3d.wasm --key /tmp/prov.key --out /tmp/hopp3d.vyp
cargo run -p vy-shell -- /tmp/hopp3d.vyp
```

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
Lavinen, och låter inte som cykeldäck (Arena 34). Från Arena 38 har Fjället en egen dräkt, som Skärgården: en klar eftermiddag i februari,
skogsväggar av snötyngda granar, stup med snökanter, hus i panel och virke och en linbana, allt gjort av reglernas egna klossar
(`recept/fjallet.toml` i smedjan, `docs/notes/arena-38.md`). Reglerna är orörda.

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
ingen fastnar i vattnet mellan klipporna (trådens version 29; `docs/notes/arena-31.md`).

Från Arena 36 har Skärgården en egen dräkt, med samma regler: släta hällar med lavar och en mörk rand i vattenbrynet, täta snår
av en och ung tall med martallar som reser sig ur dem, vatten med stenbotten, tång i vikarna, en röd stuga med tegeltak, ett båthus, en bod och
bryggor på stenkistor, och svaga måsskrik. Allt kommer ur ett recept (`recept/skargarden.toml` i smedjan) som läser banans klossar ur reglerna
(`tools/banfacit`), och ritas av `crates/vy-place` genom `src/skar.rs`. `skar_tests` drar 120 000 blickar mellan platser där man kan stå, också
i hopp, och kräver att bilden skymmer den som reglerna skymmer och ingen annan, utom en kant på tolv centimeter (`docs/notes/arena-36.md`).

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

## Ljud i rymden (`ljud`)

**Visar:** ljudlistan (ABI 1.10, SPEC bilaga M) genom `vy_sdk::sound`: en gård och ett hus
uppifrån, där man går omkring och hör var allt är. Sidan kräver ABI 1.10, som
klienten har från v0.9.0.

- **Att lyssna på.** Ett bi flyger runt en stolpe, en hackspett sitter fyra meter upp i ett träd och en
  radio står i huset. Radion är dov genom väggen och klar när man står i dörren, och inne i huset ekar det.
- **Musiken** är en låt i tre lager, där trummorna och klockorna går att slå av, och en annan låt som tar
  över på nästa taktstreck. Den sjunker undan medan radion talar.
- **Väggarna** är fem sträckor och ett tak. Samma fråga, hur fri vägen är, stoppar den som går, dämpar
  ljudet och känner av rummet.
- **Ljuden** gör `modules/ljud/res/gora_ljud.py` från ingenting, med `tools/ljud/qoa.py`.

Fallen: `ljud-1000x760@1`, `ljud-420x760@2` och `ljud-1000x760@1-hus` (in genom dörren, med musikbytet och
radion), vars ljudlistor står i `conformance/sound/ljud-hus.txt`.

## Gläntan (`glantan`)

En skogsglänta med en bäck, strax efter soluppgången, att gå omkring i med Kullens vandrare. Sidan är en fil på 440 rader: gubben, ögat bakom
honom och tangenterna. Själva platsen är inte skriven i den, utan gjord av ett recept på en sida (`recept/glantan.toml` i smedjan) och ritad av
`crates/vy-place`: `Place::new`, `builds`, `ground` att gå på, `frames`, `meshes`, `matters`, `many` och `waters`. Kopiera den för en egen plats;
handboken heter `docs/PLATS.md` i smedjan.

Skogen är 165 träd och 317 stenar. När de som syns blir för dyra ritas de enklare på håll, så att en bildruta kostar högst omkring 5,4
miljoner (`vy_sdk::thrift`). Bäcken speglar det som står vid den (`MIRROR` i den höjd vattnet har närmast ögat). Fallet: `glantan-1280x800@1`.

Ljudet är ett anrop till (`vy_place::Heard`): vind och sus från två håll, bäcken där den rinner, mesar och en hackspett på olika ställen, och
steg efter vad man går på. Allt är räknat av `platsljud.py` i smedjan, och `vy-cli sound glantan-1280x800@1 --headphones --out fil.wav` gör det
till en fil att lyssna på.

## Vinterbyn (`vinterbyn`)

En liten by som går ned mot en frusen sjö, en natt med månsken och norrsken, att gå omkring i med Kullens vandrare. Också den är ett recept på
några sidor (`recept/vinterbyn.toml` i smedjan), ritad av `crates/vy-place`. Receptet säger att det är vinter och natt, och då görs resten: snö på
marken, taken, murarna och grenarna, drivor i lä, en upptrampad stig, istappar, fönster som lyser ut på snön, rök, snöfall och is med sprickor i.
Det stora huset går att gå in i: `Place::open` håller ögat under innertaket där.

Det hörs också: vind, en uggla långt bort, isen som knakar över sjön, elden i det stora huset när man är inne, och snö, trä och is under
stövlarna. Under tak är vinden dämpad.

Norrskenet är ridåer utan bild som glider mellan fyra former, stjärnorna fyrkanter med en mjuk fläck, och snöfallet och röken räknas ur tiden
ensam (`weather.rs`), så att samma ögonblick alltid är samma bild. Isen är en `WATER` utan vågor med en `MIRROR`: byn och ljusen speglar sig i den.
Fallen: `vinterbyn-1280x800@1` och `vinterbyn-844x390@2`.

## Kullen (`kullen`)

Spelet i mallen nedan, på en ö i kvällssol och med en strid att växa i. Reglerna är egna (`modules/kullen/rules`): havet
runt ön, som man kan vada ut i en bit, och striden ur `vy_sdk::fight`. Den ligger på `vy://www.vyber.se/kullen` och går att spela i
webbläsaren. Sidan kräver ABI 1.10, som klienten har från v0.9.0.

- **Allt man ser** är skrivet som kod och bakat till Vy:s egna modeller (`.vyt`) och bilder: figurerna, träden med bark
  och kvistar, stenarna, murarna, fyren, gräset, sanden och skummet. Bara skeletten i de två figurerna är köpta,
  och hjältens inspelade rörelser.
- **Havet** är sex ringar vatten (SPEC-L.14) med fyra vågor i, tätare nära och längre långt ut, och speglar det som står
  vid stranden (SPEC-L.22). Över det ligger det grunda som ett glas med en bild på: sand, grönt och skum, som tunnas ut
  tolv meter från land, så att bottnen inte har några trappsteg.
- **Striden**: tre hugg i rad, ett tungt som man håller och släpper, skydd som parerar i sista stund, rulle, rusning, hugg
  ned ur ett språng, och en andning som rulle, rusning, tungt hugg och ett buret slag tar av. En väktares slag med gul
  solfjäder går att parera, och då raglar den och är öppen en stund. Ett med violett går det bara att rulla undan från.
  Skyddet vänder honom mot den som slår först. Det ligger på F, och på Ctrl: i en webbläsare stänger Ctrl och W fliken.
- **Hjälten** rörs av `vy_sdk::moves`: tyngden i huggen, lutningen i svängen, knäna i landningen. Manteln, kjolen och
  lyktan är räknade av vår egen kod och följer med i varje rörelse.
- **Gräset** läggs i rutor kring kameran, och glesas när fler spelar, så att en bild håller budgeten.
- **Titeln** står bredvid ön i ett brett fönster och över den i ett smalt.
- **I ett rum** är man upp till fyra.

En bildruta kostar mellan 2,5 och 5,4 miljoner av de 8 en sida får, det senare med fyra spelare i strid, och den dyraste,
medan ön byggs, 5,9. Fallen: `kullen-1280x800@1` och `kullen-844x390@2-start`.

## Kullen, spelmallen (`kulle`)

Ett helt litet spel att börja sitt eget från: det är vad `vy-dev new <namn> --game` skriver. Fyren på toppen av en
kulle har slocknat och vaktas av tre skuggor. Man tar sig upp, slår dem och tänder den. Sidan kräver ABI 1.10 (SPEC
bilaga M), som klienten har från v0.9.0, och ligger inte på den publika servern: där ligger den stora.

- **Att spela.** Samma strid och samma tangenter som i Kullen ovan: vänster musknapp eller E hugger, tre gånger i rad;
  höger musknapp eller R hålls in till ett tungt hugg; F eller Ctrl är skyddet, som i sista stund kastar av slaget; Skift
  rullar undan, och hålls den in rusar man; mellanslag hoppar, och ett hugg i luften går i marken. Vart tredje slag från en
  vakt är violett: det går bara att komma undan. Handkontroll och telefon fungerar likadant. "Spela med andra" går till
  ett rum, det med koden om man skrivit en, med upp till fyra.
- **Reglerna** (`rules/`) är en egen crate utan bild, klocka och anrop. Sidan (`vy_sdk::table::Table`) och servern
  (`room/`, en rad) kör samma kod. Fem spelar spelet i proven: en bra och en van vinner på omkring 40 sekunder utan
  att falla, en långsam och en ny på omkring 50 och faller ibland, och den sämsta på en och en halv minut. Ett annat går in i varje hörn av kullen.
- **Sidan** använder det mesta som finns för spel i SDK:n: laddning en sak i taget (`store`), handlingar i stället för
  knappar (`acts`), kamera bakom ryggen (`follow`), sikte utan mus (`aim`), fötter som står (`Figure::stands`), striden (`fight`) och kroppen i
  den (`moves`), slagets takt (`beat`), gnistor (`burst`), mixerbordet (`sound`) och sparning, med en knapp i pausen för den som vill ha
  den under sitt Vy-ID (`keep`).
- **Proven på sidan** (`src/tests.rs`) går igenom varje meny i fyra fönster och säger om en text ligger på en annan, och
  att det går att vinna, börja om och hitta sitt sparade igen. `shots.txt` är bilderna som tas av den.

En bildruta kostar omkring 1,9 miljoner, och den dyraste, medan kullen byggs, 5,4. Fallen: `kulle-1280x800@1` och
`kulle-1280x800@1-start`.
