# En egen sajt för en Vy-sida: ett repo och Railway

För den som vill bygga en sida eller ett spel för Vy och få ut det på nätet, utan att installera något
på den egna datorn. Det enda som behövs är ett konto på GitHub och ett på Railway. En annan värd som
bygger en `Dockerfile` går lika bra.

Ett projekt som `vy-dev new` skriver, eller en kopia av [`mall/`](../mall), har allt i sig: sidan
(`src/lib.rs`, `manifest.json`), reglerna för den som bygger den (`CLAUDE.md`), och en `Dockerfile` som
hämtar Vy:s verktyg, bygger sidan, kontrollerar den och kör den som en sajt.

## Kom igång

1. **Repot.** Skapa ett tomt repo på GitHub och lägg innehållet i `mall/` i det. Bygger du med Claude
   räcker det att be om det, om din Claude kan skriva i repot (Claude Code på webben, eller Claude med
   GitHub kopplat):

   > Hämta mappen `mall/` ur https://github.com/hammandevab/vy till det här repot. Läs `CLAUDE.md` i
   > den, byt namn på sidan till `<namn>` och bygg sedan `<det du vill ha>`.

   Namnet står på två ställen: `name` i `Cargo.toml` och överallt där `min-sida` står i `Dockerfile`.

   **Ska det bli ett spel** tar du [`mall-spel/`](../mall-spel) i stället. Det är ett helt litet 3D-spel med rum
   för fyra, och Claude ändrar det till ditt. Där heter sidan `mitt-spel`, och namnet står i tre `Cargo.toml`,
   i `Dockerfile` och i `CLAUDE.md`.
2. **Railway.** *New Project → Deploy from GitHub repo*, och välj repot. Railway hittar `Dockerfile`
   själv. Första bygget tar längst tid, för då byggs Vy:s verktyg; de ligger sedan kvar i cachen.
3. **Adressen.** I tjänstens *Settings → Networking*: *Generate Domain*. Sidan finns på
   - `https://<adressen>/webb/<namn>` i en vanlig webbläsare, och
   - `vy://<adressen>/<namn>` i VyberWeb.
4. **Ändra.** Varje push till huvudgrenen bygger om och byter sidan. Går bygget inte igenom ligger den
   förra versionen kvar, och felet står i Railways bygglogg.

Inga variabler, ingen nyckel och ingen volym behövs för det här.

## Vad en sida får på en adress från Railway

Vy visar vem som har gett ut en sida genom en post i DNS för domänen (SPEC-7.4.5). På en adress som
slutar på `up.railway.app` kan ingen lägga en sådan post. VyberWeb visar därför sidan som "utgivaren är
inte bekräftad" (SPEC-7.4.7): den körs, och frågar innan den når sin egen server, men den får inte spara
något på besökarens dator.

Med en egen domän försvinner det.

1. Lägg till en **volym** på tjänsten, med valfri monteringsväg (till exempel `/data`). Vid nästa start
   skapar sajten utgivarens nyckel där (`vy/signing.key`) och behåller den.
2. Lägg till domänen i *Settings → Networking → Custom Domain*, och sätt variabeln `VY_HOST_NAME` till
   den.
3. I tjänstens logg står nu en rad för DNS, `_vy.<domänen>. IN TXT "v=vy1; k=…"`. Lägg in den hos den
   som har domänens DNS. Samma rad finns på `https://<domänen>/.well-known/vy-dns`.

**Behåll volymen.** Den som har besökt sidan en gång känner igen den på nyckeln (SPEC-7.4.4). Är den borta
ser alla som varit där förut sidan utan rättigheter, och det går inte att ta tillbaka. Vill du ha nyckeln
som en hemlighet hos värden i stället, sätt variabeln `VY_KEY` till 64 hextecken
(`openssl rand -hex 32`) och spara en kopia. Nyckeln hör aldrig hemma i repot; `.gitignore` och
`.dockerignore` håller `*.key` utanför.

## Besökarna loggar in med sitt Vy-ID

Det är på från början. En besökare trycker "Logga in", loggar in på `www.vyber.se` om den inte redan är
det, och kommer tillbaka inloggad. Du ställer inte in något, och sajten ger inga egna konton.

En sida kan också spara upp till 32 KiB per person på sajten, så att det följer med från dator till dator.
För det behövs en **volym**, som ovan. Utan den loggas besökarna ut när sajten startar om.

Vill du ta en annan tjänsts konton:

1. Sätt variabeln `VY_ID_TRUST` till raden på tjänstens `/.well-known/vy-id`, utan det första ordet:

   ```sh
   VY_ID_TRUST="www.vyber.se dac89a93feb5b5965d3e0c5d9629d3b85f88605f68eeb579fdd3ee1c7417f581"
   ```

2. `VY_ID_TRUST=nej` stänger av inloggningen helt.

Loggen säger då att sajten tar tjänstens konton. Hur sidan frågar och sparar står i
`docs/identitet/README.md`, "Det en sida sparar" och "Konton från en annan tjänst".

## Vad första sidan visar

En sajt med flera sidor visar dem alla på sin första sida. Vill du ha något överst lägger du filen `flagships.json` i
mappen som servern visar (`/srv` i bilden), och en bild för vart och ett i `previews/`:

```json
{
  "flagships": [
    { "name": "Mitt spel", "line": "En mening om det.", "image": "mitt-spel",
      "browser": "https://spelet.exempel.se/webb/mitt-spel", "address": "vy://spelet.exempel.se/mitt-spel" }
  ],
  "pages": ["en-av-sajtens-sidor"]
}
```

`image` är `previews/mitt-spel.webp`, gärna 1 440 × 900 punkter. Spelet får ligga på en annan server. `pages` är de av
sajtens egna sidor som kommer efter, och listan med alla flyttar till `/exempel`. Så är www.vyber.se gjord (`sajt/`).

## Vad som händer i bygget

| Steg | Vad | Hur länge |
| --- | --- | --- |
| `verktyg` | hämtar Vy vid commiten i `ARG VY` och bygger `vy-dev` och webbvisningen | länge första gången, sedan ur cachen |
| `sida` | `vy-dev build`: bygger modulen, kontrollerar ABI:t och manifestet, provkör den mot tidsbudgeten | någon minut |
| det som körs | `vy-dev host`: signerar sidan med utgivarens nyckel, skriver in sajtens adress om sidan talar med sin egen server, och serverar den | direkt |

Har projektet en regelmodul i `room/` (spel med flera spelare, `docs/multiplayer/README.md`) bygger `vy-dev
build` den med, och sidan får sina rum. Så är det i det spel `vy-dev new <namn> --game` ger.

## En nyare Vy

SDK:t i mappen `vy/` och verktygen i `Dockerfile` (`ARG VY=…`) är samma commit. `vy-dev upgrade` byter
båda på en gång. En sida som behöver en ABI-version som ingen släppt klient har visas i webbläsaren, av
din egen sajts webbvisning, men i en släppt VyberWeb visas bara dess reservtext (SPEC-4.3.3).

## Prova på den egna datorn

Det behövs inte, men med Docker går det:

```sh
docker build -t min-sida . && docker run -p 8080:8080 min-sida
```

Sidan finns då på <http://localhost:8080/webb/min-sida>. Med Rust i stället för Docker är `vy-dev serve`
snabbare: den bygger om vid varje ändring (`docs/DEVELOPING.md`).
