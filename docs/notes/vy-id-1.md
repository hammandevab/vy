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
