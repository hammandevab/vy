# Vy-ID: vem som sitter vid klienten

Du loggar in en gång, i Vy-klienten. Sedan kan varje Vy-sida du säger ja till få veta vem du är, och
sidans server kan kontrollera det själv. Förebilden är en kryptoplånbok: klienten håller en hemlig
nyckel åt dig, och en sida får aldrig se den.

Det här dokumentet beskriver hela tanken och vad som är byggt. Hoten och testerna som håller dem
borta står i `docs/reviews/hotanalys-identitet.md`.

## Läget

| Steg | Vad | Läge |
| --- | --- | --- |
| 1 | Konton, nycklar och ID-tjänsten på servern (`crates/vy-id`, `/_vy/id/` i `vy-serve`, `vy-cli id`) | **byggt** |
| 2 | Inloggningen i klienten, och att en sida får fråga vem du är (ABI 1.4) | nästa |
| 3 | Säkrare inloggning än lösenord, till exempel BankID, och att godkänna en åtgärd i klientens egen ruta | senare |

Steg 1 ändrar ingenting i klienten eller ABI:t. Det syns först i steg 2.

## Tanken på en minut

Tre parter:

- **Klienten** håller din identitet: en nyckel som bara finns hos dig. Med den signerar klienten ett
  intyg varje gång en sida du godkänt frågar vem du är.
- **ID-tjänsten** håller ditt konto: ditt namn, och nyckeln inlåst under ditt lösenord, så att du kan
  logga in från en annan dator. Tjänsten går också i god för att nyckeln hör till kontot, med ett
  certifikat som den signerar. Tjänsten ser aldrig ditt lösenord och kan inte låsa upp nyckeln.
- **Sidans server** vill veta vem du är. Den skickar en slumpad fråga, får tillbaka ett intyg och
  kontrollerar två signaturer. Den behöver ingen hemlighet och ringer ingen.

Ingen sida ser lösenordet eller nyckeln. Ett intyg gäller bara för den sajt och den fråga det
gjordes för, så det går inte att ta med sig till en annan sajt eller använda en gång till.

## Var räknas saker?

I Vy ligger sanningen på servern. Sidan i klienten visar och tar emot tryck.

- **Ett spel som Arena** räknar redan allt på servern (`docs/multiplayer/README.md`). Klienten
  gissar bara lite i förväg för att det ska kännas snabbt, och servern har sista ordet.
- **En bank** gör likadant utan gissningen: sidan skickar "för över 100 kr till X", servern avgör,
  och sidan visar svaret.

Servern behöver inte skicka färdiga bilder. Det räcker att den skickar *vad som ska visas*. Det
viktiga är tre saker: servern litar aldrig på vad en sida påstår, förbindelsen är krypterad (alla
`vy://`-sidor hämtas över HTTPS, SPEC-7.1.3), och servern vet vem den talar med. Det sista är vad
Vy-ID ger. För en bank kommer steg 3 till: du godkänner själva åtgärden i klientens egen ruta, som
sidan inte kan rita över, och klienten signerar just den texten.

## Så går det till

**Skapa konto** (i klienten):

1. Du väljer namn och lösenord.
2. Klienten gör en ny nyckel, din identitet.
3. Klienten räknar fram två saker ur lösenordet med Argon2id, en långsam räkning som gör det dyrt
   att gissa: en inloggningsnyckel och en låsnyckel.
4. Klienten låser identiteten med låsnyckeln och skickar till tjänsten: namnet, den *publika* halvan
   av inloggningsnyckeln, den *publika* halvan av identiteten och den låsta identiteten.
5. Tjänsten svarar med ett certifikat: "kontot heter så här och har den här nyckeln", signerat.

**Logga in från en annan dator:**

1. Du skriver namn och lösenord. Klienten frågar tjänsten hur just ditt lösenord ska räknas om.
2. Klienten räknar fram samma två nycklar och bevisar med inloggningsnyckeln att lösenordet var
   rätt, utan att skicka det.
3. Tjänsten lämnar ut den låsta identiteten. Klienten låser upp den med låsnyckeln.

**En sida frågar vem du är** (steg 2):

1. Sidans server hittar på en fråga: slumpade byte som den minns.
2. Klienten frågar dig första gången: "Får sidan veta vem du är?".
3. Klienten signerar sidans adress och frågan med din identitet och lägger till certifikatet. Det är
   intyget.
4. Sidans server kontrollerar att certifikatet är tjänstens, att det inte har gått ut, och att
   identiteten har signerat just den här sajtens adress och just den frågan.

## Vad tjänsten sparar

Per konto: namnet, kontots nummer, hur lösenordet räknas om (ett salt och Argon2id:s tre tal), två
publika nycklar och den låsta identiteten. Det ligger i `accounts.log` i tjänstens katalog, en rad
per konto. Bredvid ligger `issuer.key`, tjänstens egen nyckel, som den signerar certifikat med.

Den som stjäl filen kan inte logga in som någon. Den kan börja gissa lösenord, och varje gissning
kostar då 64 MiB minne och tre varv Argon2id. Därför är ett långt lösenord viktigt: minst tio tecken
krävs, och en fras är bäst.

**Glömt lösenord går inte att återställa i steg 1.** Identiteten är låst under lösenordet och ingen
annan kan öppna den, som i en plånbok. I steg 3 kan ett konto som är knutet till BankID få en ny
nyckel i stället: kontots nummer är detsamma, och det är numret som sidor känner dig på.

## Regler

- **Namn:** 3–20 tecken av `a`–`z`, `0`–`9` och `_`, det första en bokstav. Inga versaler och inga
  bokstäver som liknar andra, så att ett namn har en enda stavning.
- **Lösenord:** minst 10 tecken, och inte samma som namnet.
- **Certifikat:** gäller i sju dagar. Klienten förnyar det med identiteten, utan lösenord.
- **Fel lösenord:** fyra försök är fria. Efter det femte måste namnet vänta 30 sekunder, och varje
  nytt fel dubblar väntan, högst en timme. Den som redan är inloggad märker ingenting, för ett
  certifikat förnyas med nyckeln.
- **Ta bort konto:** allt utom namnet försvinner från tjänsten. Namnet förblir upptaget, så att
  ingen annan kan bli du.

## För den som bygger en sidas server

En server behöver en enda funktion och ID-tjänstens publika nyckel:

```rust
let who = vy_id::verify_assertion(
    &assertion,                 // det sidan skickade
    "vy://spel.example",        // serverns egen sajt, aldrig något ur begäran
    &challenge,                 // frågan servern själv gjorde och nu tar en enda gång
    now_in_seconds,
    &[vy_id::Issuer { host: "id.example", key: issuer_key }],
)?;
// who.uid är kontot: det servern sparar saker under. who.name är namnet att visa.
```

Tre saker är serverns ansvar: frågan ska vara färsk och slumpad, den ska användas en gång, och
adressen ska vara serverns egen och inte tas ur en begäran.

En sida utan egen server kan låta ID-tjänsten svara, när sidan ligger på samma sajt: `nonce` ger en
fråga och `check` säger vem intyget är från.

## Tjänsten över HTTP

En `vy-serve` som startas med en katalog för konton (`--id-dir`, `VY_ID_DIR`) är en ID-tjänst. Den
signerar som det värdnamn sajten startades med (`--host-name`), aldrig som ett namn en begäran bar
med sig. Dess publika nyckel står på `/.well-known/vy-id`.

Varje anrop är en `POST` till `/_vy/id/<verb>` med en binär kropp på högst 1 024 byte, som börjar
med versionen 1. Ett svar med annan status än 200 är några ord på engelska.

| Verb | Kropp efter versionen | Svar efter versionen |
| --- | --- | --- |
| `nonce` | – | en fråga att signera över: 88 byte som gäller i två minuter, en gång |
| `params` | namnet | hur lösenordet räknas om: tre tal och ett salt |
| `register` | namn, kontonummer, omräkning, salt, inloggningsnyckel, identitet, låst identitet, nonce, signatur | certifikatet |
| `login` | namn, nonce, signatur med inloggningsnyckeln | den låsta identiteten och certifikatet |
| `renew` | kontonummer, nonce, signatur | ett nytt certifikat |
| `password` | kontonummer, ny omräkning, salt, inloggningsnyckel, låst identitet, nonce, signatur | – |
| `delete` | kontonummer, nonce, signatur | – |
| `check` | nonce, intyg | nivå, kontonummer och namn |

Signaturerna är Ed25519. Varje signerad sak börjar med en egen etikett (`vy_id::tag`) och tjänstens
värdnamn, så att en signatur gjord för ett ändamål eller en tjänst aldrig gäller för ett annat.
Exakt vilka byte som står var finns i `crates/vy-id/src/service.rs` och `client.rs`.

## Prova utan fönster

```sh
vy-serve --dir site --id-dir id-data &                 # en tjänst på localhost:8080
vy-cli id register localhost:8080 ada --file ada.id    # lösenordet läses från tangentbordet
vy-cli id who --file ada.id
vy-cli id check --file ada.id                          # tjänsten säger vem filen är
vy-cli id login localhost:8080 ada --file annan-dator.id
```

Filen som `--file` pekar ut **är** identiteten: den som läser den är kontot.

## På Railway

Bilden startar tjänsten med kontona i `/data/id`. Utan en volym på `/data` börjar tjänsten om från
noll vid varje ny version: kontona försvinner och tjänsten får en ny nyckel. Lägg därför till en
volym i Railway med monteringsvägen `/data`. Serverns logg säger vid start hur många konton den har.

## Det som inte är byggt än

- Inloggningen i klienten och frågan från en sida (steg 2, ABI 1.4).
- Återställning av ett glömt lösenord, och inloggning med något säkrare än lösenord (steg 3).
- Att en server litar på flera ID-tjänster går i funktionen ovan, men `vy-serve`s egen `check` litar
  bara på sig själv.
- Arena använder inte identiteten än. När den gör det kan inställningar, tangenter och statistik
  sparas på servern under kontot.
