# Granskning 0138 – vy-serve: reläets gränser (granskning 0113, fynd 2 och 3)

Granskat: `1bbd6fc` på grenen `brev-relagranser`, ovanpå `8940766` (origin/main). Jag skrev inte
koden. Mina prov gjordes i en kopia utanför repot; inget av dem ligger kvar.

**Dom.** Slå ihop. Rättningen gör det 0113 bad om: en avsändare som fyller reläet genom sina egna
köer stänger inte längre någon annans kö, och enheterna och hasharna har ett tak. Räkningen är
rätt, och den kan inte användas mot någon annans brev eller enheter. Men två saker i dokumenten
och testet stämmer inte, och de ska rättas före en publik lansering:

- **Bör, före publik lansering:** reläet kan ta omkring 560 MB av volymen, inte "under 500 MB"
  (fynd 1). När taket för enheter är fullt kan ett konto som redan finns inte byta till en ny dator,
  och 3 334 konton räcker för att fylla taket, inte 10 000 (fynd 2).
- **Liten:** inget test visar att en adress får tillbaka sina fem efter en kvittering (fynd 3).
- **Godkänt:** att reläet glömmer äldre hashar (fynd 4). Räkningen, låsningen, adresserna,
  omstarten och 503 (fynd 5).

**Vad ändrades.** Taket på 50 000 kuvert finns kvar. När det är fullt tar varje kö ändå fem kuvert
till, och varje adress får ha fem sådana som väntar. Reläet håller högst 10 000 enheter och minns
högst 65 536 hashar av kvitterade kuvert för alla enheter tillsammans. Förut minns det 4 096 per
enhet, utan något tak totalt.

**Spec-id som berörs.** Inga. `spec_trace.py` ger 301 av 301. Commiten ändrar fem filer: tre i
`crates/vy-serve` samt `docs/brev/README.md` och hotanalysen. Inget fryst är rört.

**Risk.** Om räkningen är fel kommer inte breven fram, eller så tar reläet mer av volymen och
minnet än det säger. Volymen delas med ID-tjänstens konton.

**Bevis** (felsökningsbygge).

- `vy-serve --lib`: 78 gröna och 1 ignorerat (0111 fynd 5, som godtogs i beslut 21). 1 test är rött
  av en orsak i miljön: `arena_is_played_over_a_socket` hittar inte `target/rooms/arena.wasm` i
  arbetskopian, eftersom `tools/build_modules.sh` inte har körts där. Commiten rör inte rummen.
  Clippy med `-D warnings` och `cargo fmt --all --check` går igenom.
- De två testerna från 0113 är inte längre ignorerade, och de är gröna. Testet för fynd 2 är
  oförändrat. Testet för fynd 3 var ren aritmetik (300 000 enheter × 8 KiB mot 200 MB) och kunde
  aldrig bli grönt. Nu prövar det samma olikhet med reläets eget tak. Det visar också på disken att
  taket håller med taket satt till 7, och det prövar minnet och hela volymen. Testet är alltså inte
  svagare än påståendet i 0113. Dess svaga punkt är modellen för disken (fynd 1).
- Tio mutanter av `brev.rs`. Nio fäller minst ett test:
  - 503 som förut när reläet är fullt: fäller 3 tester, bland dem granskarens.
  - Inget tak för enheter: fäller 2.
  - Inget tak för hashar: fäller 1.
  - Ändelsen `-p` glöms vid omstart: fäller 1.
  - Totalen för löftet minskar inte vid kvittering: fäller 1.
  - Ingen gräns per kö: fäller 2.
  - Ingen gräns per adress: fäller 1.
  - Inget byte vid taket: fäller 1.
  - Inget kuvert märks som löfte: fäller 2.
  - Mutanten som överlever: adressens räkning minskar inte vid kvittering (fynd 3).

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. Hotanalysens punkt 9 är bättre än förut: volymen och minnet har nu ett
tak. Talen för taket är dock fel (fynd 1), och ett nytt sätt att stänga ute användare tillkommer
(fynd 2).

## Fynd

**1 (bör, före publik lansering). Reläet tar omkring 560 MB av volymen, inte under 500.**

- Testet och README räknar en enhet som 8 KiB: dess katalog och filen `device`. Men reläet skapar
  också katalogen `q/` vid det första kuvertet och tar aldrig bort den. En ersatt enhet får dessutom
  filen `replaced`. Uppmätt på ext4 med block om 4 KiB tar en ersatt enhet med kö 16 KiB och en
  nuvarande 12 KiB.
- Det värsta fallet blir då 410 MB för kuverten och omkring 150 MB för 10 000 enheter, där högst två
  tredjedelar är ersatta. Det blir 560 MB. Utan några ersatta enheter alls blir det ändå 532 MB.
- Talet "under 500 MB" står fel på tre ställen: i README, i hotanalysen och i dokumentationen till
  `Limits::default`, som anger 80 MB för enheterna. Minnet på "under 64 MiB" är räknat på filens
  längd, inte uppmätt.
- Rättning: räkna med `q/` och `replaced` i `review_0113_the_relays_devices_fit_its_own_budget` och
  skriv det verkliga talet. Ett annat sätt är att sänka taken eller ändra hur filerna ligger, så att
  500 MB håller. Före rättningen fanns inget tak alls (2,5 GB), så fyndet hindrar inte en
  sammanslagning.

**2 (bör, före publik lansering). När taket för enheter är fullt kan ett konto som redan finns inte
byta dator.**

- Bara ett konto som redan har tre enheter (en nuvarande och två ersatta) får en ny enhet i stället
  för sin äldsta. Ett konto med en eller två enheter får 503. Prövat med taket satt till 2 och till
  3.
- Avsändare får då fortfarande nycklarna till den gamla enheten. Breven hamnar alltså på en enhet som
  användaren kanske inte läser längre. Sidan visar bara "reläet svarade inte som det ska" och
  försöker igen utan slut, med en paus som växer till en minut.
- Varje konto kan ha tre enheter. Därför räcker 3 334 konton för att fylla taket, inte 10 000 som
  README säger; testet visar själv att två konton tar sex platser. Hos ID-tjänsten motsvarar det 334
  adressdygn. Platserna går att hålla för gott: en ny enhet per konto inom 30 dagar räcker.
- README:s "Enheterna som redan finns fungerar som förut" stämmer, men det står inte att en ny dator
  för ett konto som redan finns inte fungerar.
- Rättning: skriv båda sakerna i README. Ta också ställning till om konton som redan har en enhet på
  reläet ska få reserverad plats, till exempel genom att nya konton vägras vid 9 000. Sidan kan också
  säga att reläet är fullt.

**3 (liten). Adressens fem efter en kvittering är inte prövade.**

- Om `promised_by` inte minskar vid en kvittering går alla tester ändå igenom. En adress vars fem
  kvitterats skulle då vara stängd ända till nästa omstart.
- Koden är rätt: `unhold` minskar räkningen. Men README säger att
  `brev_relay_keeps_a_promise_to_each_queue_when_it_is_full` visar räkningen per adress efter en
  kvittering, och det visar bara räkningen per kö.
- Rättning: en kontroll till i testet, före omstarten.

**4 (godkänt). Reläet glömmer äldre hashar.**

- Med ett tak för alla tillsammans kan vem som helst tömma minnet av hashar genom sina egna köer:
  65 536 kvitteringar tar omkring 18 timmar från en adress, eller en timme från tjugo. Förut tömdes
  en mottagares 4 096 bara av kuvert som mottagaren själv kvitterade.
- En uppspelning når då kön igen, men plånboken avvisar den. Ett brev i en pågående session har en
  nyckel som redan är använd (`OldMessage`, `crates/vy-brev/src/tests.rs` 251–270). Ett första brev
  stoppas av engångsnyckeln eller av enhetens 4 096 senaste basnycklar (`device.rs` 673).
- Kvar är bara ett första brev utan engångsnyckel som är äldre än 4 096 andra. Det kan bara spelas
  upp av den som har kuvertets bytes, alltså reläet eller Railways TLS-kant. Avsändaren kan lika
  gärna skicka ett nytt.
- Testets kommentar "the wallet refuses it" stämmer, men det prövas i `vy-brev`, inte i testet.

**5 (godkänt). Räkningen, låsningen, adresserna, omstarten och 503.**

- **Låsning.** Varje verb körs under ett enda `Mutex<State>`. `fetch` släpper det bara medan det
  väntar på sin `Condvar`. Det finns alltså inga kapplöpningar mellan räknarna.
- **Räknarna.** Kvittering, utgång, `delete`, `forget`, bytet av en äldsta enhet och utgången av en
  ersatt enhet går alla genom `unhold`. Den minskar totalen, adressens räkning och räkningen för
  löftet.
- **Adresser.** De räknas med `counted()`: IPv4 som hel adress och IPv6 per /64, som de andra
  gränserna.
- **Filnamn.** Det är bara reläet som skriver dem. En kvarlämnad `.new` och andra udda namn hoppas
  över som förut. Uträkningen av taket kan inte gå under noll.
- **Omstart.** Räkningen per adress börjar om vid en omstart, vilket README säger. Det som överlever
  omstarten är räkningen per kö och totalen, inte adressens, som commit-meddelandet kan läsas.
- **Taket för enheter.** Bytet räknar och tar bort bara enheter med samma kontonummer, och det
  kommer ur ett Vy-ID-certifikat som reläet prövar mot sin egen tjänst. Ingen annan än kontot kan
  alltså tränga ut en enhet. En enhet som redan finns, också en ersatt som tar tillbaka sin plats,
  prövas inte mot taket.
- **503.** Svaret stämmer med `send` ("the relay is full") och `nonce` ("busy"). Bilaga J och K
  säger inget om reläets statuskoder.
- **Notering för den som driftsätter.** Går man tillbaka till en version före `1bbd6fc` läses
  inte filerna som slutar på `-p`. De breven kommer då inte fram förrän versionen är tillbaka.

## Det jag inte prövade

- Det verkliga minnet med 10 000 enheter. En enhet som publicerar nya engångsnycklar när reläet
  redan har 100 kan fördubbla sin vektors kapacitet (`Published::update`). Det är inte uppmätt.
- Railways volym, minne och blockstorlek.
- Sidans svar på 503 vid registrering. Det är bara läst i koden, inte kört.
- `cargo test --workspace` och clippy för hela arbetsytan. Jag körde bara `vy-serve`.
- IPv6 över Railway, som saknar AAAA-post.

## Rekommendation

Slå ihop. Rätta fynd 1 och 2 före en publik lansering, och ta fynd 3 i samma commit som fynd 1.

## Efter rättningen

Granskat: `bb39b72`. Fem egna prov av flytten och kanten kring taket körde jag i en kopia utanför
repot. `vy-serve --lib` ger 79 gröna och 1 ignorerat. Arenatestet är rött av samma orsak som
förut: modulerna är inte byggda i arbetskopian. Clippy och fmt går igenom. `modules/brev` ger 26
gröna och 2 ignorerade, och `a_full_relay_is_said_as_such` är ett av de gröna.

- **Fynd 1, rättat.** Alla köer ligger nu i `brev/queue/`, och en ersatt enhet märks med en tom fil.
  Testet mäter filerna på disken: en enhet tar 8 192 byte, med eller utan märket, och ett kuvert
  4 096. Det ger 83 MB för enheterna och 425 MB för kuverten, och testet håller summan under
  520 MB. README säger 510 MB, vilket stämmer. Minnet för enheterna och hasharna är räknat till
  44 MB, men inte uppmätt.
- **Fynd 2, rättat.** När reläet är fullt och ett konto som redan har en enhet där registrerar en ny,
  tas kontots egen äldsta enhet bort, först en ersatt och sist den nuvarande. Bara enheter med samma
  kontonummer kan tas bort, och numret kommer ur det prövade certifikatet. Tas den nuvarande bort
  försvinner också det som väntade i dess kö. Det står i README, och för provet godtar jag det, men
  avsändaren får inte veta det. Ett nytt konto får 503, och sidan säger "Brev är fullt just nu".
- **Fynd 3, rättat.** Testet fäller nu den som tar bort minskningen. Jag prövade det.

**Flytten till den nya ordningen.** Den håller med ett undantag, A nedan.

- **Två starter i rad** ger samma filer, och varje kuvert finns en gång.
- **Avbruten halvvägs.** Jag lät ett kuvert vara flyttat och två ligga kvar i `q/`, och märket finnas
  i båda formerna. Efter starten fanns alla tre en gång, `q/` var borta och enheten var fortfarande
  ersatt.
- **En flytt som misslyckas** lämnar kuvertet i `q/`. Det går inte förlorat, men syns inte förrän en
  senare start kan flytta det. Reläet fungerar under tiden.
- **Enhetsfilerna** rörs aldrig. En enhet som starten inte läser behåller sin `q/`.
- **Udda namn.** I `queue/` tas en kvarlämnad `.new` bort, och annat hoppas över och ligger kvar. I
  `q/` tas allt som inte går att läsa bort. Namnformen har varit densamma sedan reläets första
  commit, `004539e`, så på servern kan bara kvarlämnade `.new` träffas av det.

**A (rätta före nästa driftsättning).** Kan det nya märket inte skrivas, ligger filen `replaced` kvar,
men `replaced_at` läser den inte längre. Den ersatta enheten räknas då som nuvarande igen.

- Prövat: ett kuvert till den gamla enheten fick 200 i stället för 410, och kontot hade två
  nuvarande enheter, så `keys` kan lämna ut vilken som helst av dem.
- Det kräver en disk som vägrar en tom fil, men flytten körs på riktiga data.
- Rättning: låt `replaced_at` falla tillbaka på den gamla filen. Det är en rad.

**B (liten, kan inte hända vid nästa driftsättning).** Har reläet redan fler enheter än taket, tas ett
kontos egna enheter bort en efter en, och sedan får kontot ändå 503.

- Prövat med taket sänkt under antalet: Adas enda enhet och kuvertet i dess kö försvann, och hon fick
  ingen ny.
- Det kan bara hända om taket sänks eller om fler enheter ligger på disken. Pröva först om det
  räcker, och ta bort först efter det, innan taket någonsin sänks.

**Notering.** Går man tillbaka till en version före `bb39b72` syns varken kuverten i `queue/` eller
de nya märkena. Enheter som ersatts efter driftsättningen ser då nuvarande ut. README nämner bara
kuverten.

**Rekommendation.** Slå ihop när A är rättad, eftersom nästa driftsättning kör flytten på
www.vyber.se. B kan vänta, men ska rättas innan taket sänks.

### A och B

Granskat: `483a6ae`. `vy-serve --lib` ger 81 gröna och 1 ignorerat. Arenatestet är rött av samma
orsak som förut. Clippy och fmt går igenom.

- **A, rättat.** Reläet läser den gamla filen `replaced` tills det nya märket finns, och tar bort den
  först efter det. En enhet som tar tillbaka sin plats tar bort båda märkena. Utan den gamla filen
  som reserv, eller utan att den tas bort vid återtagandet, fäller
  `brev_relay_keeps_a_device_replaced_when_its_mark_cannot_be_moved`.
- **Flytten avbruten halvvägs** håller också med den nya ordningen. Jag lät ett kuvert vara flyttat
  och ett ligga kvar i `q/`, och båda märkena finnas med samma tid. Efter två starter fanns båda
  kuverten en gång, den gamla filen var borta, och den ersatta enheten fick 410.
- **B, rättat.** Reläet prövar först om kontots egna enheter räcker för att göra plats, och tar
  annars inte bort något och svarar 503. Utan den prövningen fäller
  `brev_relay_drops_nothing_when_that_would_not_make_room`.

**Slutlig rekommendation.** Slå ihop. Inget kvar som hindrar en driftsättning på www.vyber.se.
