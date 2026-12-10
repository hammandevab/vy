# Vy-ID steg 1: konton, nycklar och ID-tjänsten

Gren `vyid1`. Ägarens beställning: en säker identitet som man skaffar en gång och som gäller mot alla
Vy-sidor, som en kryptoplånbok, med användarnamn och lösenord som första steg. Tanken står i
`docs/identitet/README.md` och hoten i `docs/reviews/hotanalys-identitet.md`.

## Vad som ändrades

- **Ny crate `vy-id`.** Formaten (certifikat, intyg), kontrollen en sidas server gör
  (`verify_assertion`), ID-tjänsten (`service`) och det en klient gör med ett konto (`client`, bakom
  featuren `client`). Tjänsten läser ingen klocka och öppnar ingen förbindelse: tid och adress kommer
  från den som anropar, så testerna kör klient och tjänst i samma process.
- **`vy-serve` kan vara en ID-tjänst.** Med `--id-dir` (`VY_ID_DIR`) svarar den på `/_vy/id/<verb>`
  och visar sin nyckel på `/.well-known/vy-id`. Bilden sätter `VY_ID_DIR=/data/id`. Tjänsten signerar
  som sajtens värdnamn och aldrig som en begärans.
- **`vy-serve` vet vem som frågar.** `RequestInfo::from` är anslutningens adress, eller den som en
  proxy framför skrev i `X-Real-IP` (`--behind-proxy`, `VY_BEHIND_PROXY`; av sig självt på Railway).
- **`vy-cli id`.** Skapa konto, logga in, visa, förnya, låta tjänsten säga vem man är, byta lösenord
  och ta bort, utan fönster. Det är samma kod som klienten ska använda i steg 2.
- **CI** prövar tjänsten i serverbilden: nyckelfilen, en nonce, och att nyckeln finns kvar efter en
  omstart när `/data` är en volym.

Ingenting i klienten, ABI:t eller SPEC är ändrat.

## Beslut

- **Identiteten är en nyckel i klienten, kontot ett certifikat från tjänsten.** Sidor känner en
  användare på kontots nummer, inte på nyckeln. Då kan nyckeln bytas senare (glömt lösenord med
  BankID i steg 3) utan att användaren blir någon annan.
- **Samma identitet mot alla sajter**, som en plånboks adress, och en fråga per sajt första gången
  (steg 2). Alternativet, en nyckel per sajt som inte går att koppla ihop, gör att en ID-tjänst inte
  kan gå i god för en person mot en sajt utan att veta vilken sajt det är. Ägaren bad om plånbokens
  modell.
- **Tjänsten får aldrig lösenordet.** Argon2id i klienten ger 64 byte: 32 blir fröet till en nyckel
  som signerar inloggningen, 32 låser identiteten. Tjänsten sparar den första nyckelns publika halva.
  Det ger samma skydd som att skicka en lösenordshash, men inget lösenordslikt går över nätet och
  det tjänsten sparar går inte att logga in med.
- **Argon2id, inte PBKDF2.** PBKDF2 finns redan i trädet (ring) och hade inte kostat något nytt
  beroende, men det är billigt att gissa mot på grafikkort. Lösenordet är det enda som skyddar
  identiteten mot den som har tjänstens fil, så det minnestunga alternativet är värt två små crates.
- **Binära meddelanden med fast form**, som rummen. Kroppen ryms i det `tiny_http` redan har läst
  (1 024 byte), så servern väntar aldrig på en kropp.
- **Nonces är signerade av tjänsten själv** i stället för sparade: tjänsten minns bara de tagna.
- **Ett byte av lösenord och en borttagning skriver om hela kontofilen**, så att det gamla låset
  och det borttagna kontot inte ligger kvar på disken. Ett nytt konto läggs till sist i filen.
- **Tjänsten startar inte utan sin nyckel när det finns konton.** En ny nyckel hade gjort alla
  klienters certifikat ogiltiga utan att någon fick veta varför.

## Nya beroenden

| Crate | Vad | Varför inte själv | Drar in |
| --- | --- | --- | --- |
| `argon2` 0.6 | Argon2id (RFC 9106) utan PHC-strängar | Kryptografi skriver man inte själv; en egen hade varit runt 600 rader och ogranskad | `blake2` 0.11, och `ctutils` och `cmov` genom `digest`; `base64ct` och `cpufeatures` fanns redan |
| `ring` 0.17, nu direkt | ChaCha20-Poly1305 för låset | – | ingenting: fanns genom `ureq` och `rustls` |
| `zeroize` 1, nu direkt | nollar lösenordets nycklar och identiteten i minnet | utan `unsafe` går en nollning inte att skydda mot optimeraren | ingenting: fanns genom `rustls` |

`argon2`, `ring` och `zeroize` ligger bakom `vy-id`s feature `client`. `vy-serve` bygger utan den och
får bara `ed25519-dalek`, `sha2` och `getrandom`, som den redan hade.

`argon2` och `blake2` byggs optimerade också i debug (`[profile.dev.package]`), annars tar varje test
som räknar om ett lösenord flera sekunder.

## Inte ändrat, och kvar att göra

- Klienten (`vy-shell`) och ABI:t: steg 2. Där bestäms också hur klienten förvarar identiteten och
  hur tjänstens nyckel byts.
- Arena vet inte vem spelaren är. När den gör det kan inställningar och statistik sparas under
  kontot på servern, utan egen domän.
- Ägaren behöver lägga till en volym på `/data` i Railway för att kontona ska finnas kvar mellan
  versioner.

## Efter granskningen

Granskningen (`docs/reviews/0065-vy-id-1.md`) hade två fynd som borde rättas före merge och nio som
kunde vänta. Alla elva är rättade, och granskarens femton röda tester är gröna och inte längre
ignorerade. Tre av rättningarna ändrar formatet mellan klient och tjänst; ingen klient är släppt och
ingen tjänst har haft konton, så det kostar ingenting nu.

- **Fynd 1, ett konto efter en trasig rad.** Ett nytt konto börjar på en ny rad när filen inte
  slutar med radslut, och ett skrivfel tar bort det halva som hann skrivas. Går början av en
  trasig rad att läsa förblir dess namn och nummer upptagna. Filen skrivs inte om vid start: det
  oläsliga ligger kvar tills nästa lösenordsbyte, så att den som driver tjänsten kan se det.
- **Fynd 2, tabellen över misslyckade namn.** Fel för ett namn som är någons räknas i kontot
  (`failed`, per kontonummer, aldrig fler än kontona). Namn som inte är någons har en egen tabell;
  är den full lämnar det namn vars väntan tar slut först plats, så att ett nytt namn alltid räknas.
- **Fynd 3, IPv6.** Gränserna per adress räknar ett IPv6-nät (/64) som en adress, och en
  IPv4-adress skriven som IPv6 som sig själv.
- **Fynd 4, kontots nummer.** Tjänsten slumpar numret. Begäran om ett nytt konto har inget fält
  för det, och förseglingen av identiteten binds till identitetens publika nyckel i stället för
  till numret, som klienten inte känner när den förseglar. README säger att en server sparar under
  tjänst och nummer tillsammans.
- **Fynd 5, namn med och utan konto.** Tjänsten har en kostnad (`Limits::kdf`) och nekar ett konto
  eller ett lösenord gjort med en annan. Klienten får kostnaden med varje nonce (svaret på `nonce`
  är nu 88 byte och tre tal) och går bara med på en som ligger inom sina egna gränser.
  `client::register` och `client::change_password` tar därför ingen kostnad längre. `params`
  räknar fram saltet för alla namn, så att svaret tar lika lång tid.
- **Fynd 6, två nycklar för en tjänst.** `verify_assertion` prövar varje betrodd nyckel med
  certifikatets värdnamn.
- **Fynd 7, en för lång adress.** `Identity::assert` ger inget intyg alls för en adress över 255
  byte eller en fråga som är tom eller för lång (den returnerar nu `Option`).
- **Fynd 8, två tjänster på en katalog.** Tjänsten håller filen `lock` låst (`File::try_lock`); en
  andra startar inte. Ett andra konto med ett namn som redan finns i filen tas inte.
- **Fynd 9, två `X-Real-IP`.** Då tros ingen av dem, och den som frågar delar gräns med dem som
  saknar adress. Det är rätt vare sig proxyn lägger sitt huvud först eller sist.
- **Fynd 10.** `vy-cli id` gör identitetsfilen till ägarens ensam också när den skrivs över en
  fil som fanns. Det en tjänst säger när den nekar visas utan styrtecken.
- **Fynd 11.** En tjänst utan värdnamn, eller med ett som inte är ett värdnamn, startar inte.
  README och hotanalysen säger nu det granskningen fann att de sa fel eller för mycket.

Utöver fynden, av det granskningen skrev under Risk:

- **Sajten startar utan ID-tjänst** när katalogen inte går att använda (nyckeln saknas medan
  kontona finns, en annan tjänst har den), i stället för att inte starta alls. Loggen säger varför.
- **Ingen ID-tjänst på Railway utan volym.** Bilden pekar ut `/data/id`, och utan volym vore
  katalogen ny vid varje version: alla konton borta och alla namn lediga. Servern är därför
  ID-tjänst på Railway bara när `RAILWAY_VOLUME_MOUNT_PATH`, som Railway sätter, rymmer katalogen.
  Grenen kan alltså driftsättas före volymen utan att något går förlorat.

Granskarens tester är ändrade där formatet ändrades, och bara där: hjälparen som gör ett konto för
hand har inget nummer att välja, svaret på `nonce` är längre, `assert` ger `Option`, och testerna
kör tjänsten med den lägsta kostnaden (`limits()`), som förut var klientens val. Tre påståenden i
dem gällde hur det var och är omskrivna till hur det är, med en rad om vad som ändrades: ett
borttaget kontos nummer (ingen kan längre be om det), kontot med ett annat kontos nummer (det blir
ett eget konto), och servern som inte startade utan nyckel (den startar, utan ID-tjänst).

Inte gjort: att byta ett kontos eller tjänstens nyckel och att spärra en stulen identitet (steg
2), och att skriva kontofilen utan att hålla de andra anropen väntande.
