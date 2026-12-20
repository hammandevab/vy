# Bygga via Claude och publicera på vyber.se

Plan, skriven före koden, och sist läget när den är byggd ("Byggt"). Grenen `bygg-publicera`, från
`429d462`. Ägaren vill att folk bygger Vy-sidor och spel "via Claude" och får ut dem utan en egen
server. I dag behövs det en egen värd, en signeringsnyckel och en TXT-post i DNS (`_vy.<värd>`,
SPEC-7.4.5). Planen har tre steg, och varje steg är ett eget PR som ägaren kan pröva.

| | Vad | Ägaren kan pröva |
| --- | --- | --- |
| 1 | Publicera på vyber.se med en publiceringsnyckel som hör till ditt Vy-ID: skapad i VyberWeb, går att ta tillbaka. Sidorna hamnar på `vy://<namn>.sidor.vyber.se/<sida>`, utan egen server och utan egen DNS. | `vy-dev publish` i ett projekt, sidan öppnas i VyberWeb i fullt läge |
| 2 | En byggserver: tar emot källkod, bygger den i en sandlåda (bara `vy-sdk`), kontrollerar ABI:t, ritar en förhandsbild och publicerar | en sida byggd utan Rust på den egna datorn |
| 3 | vyber.se som anpassad koppling i claude.ai (en MCP-server): Claude bygger, tittar på förhandsbilden och publicerar från en vanlig chatt | en chatt i claude.ai som publicerar en sida |

Steg 1 byggs nu. Steg 2 och 3 står kort sist, med frågorna som ägaren behöver svara på innan de
byggs.

## Steg 1: frågan om origin

**En användares sida får inte ha samma origin som sajtens egna sidor.** Allt klienten beslutar om
gäller per origin, schema + värd + port (SPEC-9.5.1): lagring, beviljade capabilities, pinnade
nycklar, svaret på frågan om identitet (SPEC-G.2.1), och intygets origin (SPEC-G.2.4). På
www.vyber.se finns det som en främmande sida då skulle nå:

| Sajtens | Vad en sida med samma origin får |
| --- | --- |
| `net` mot egen origin, utan fråga (SPEC-8.2.3) | Arenas rum (`/_vy/room/`), ID-tjänsten (`/_vy/id/`), Brevs relä (`/_vy/brev/`), och publiceringens eget gränssnitt |
| Användarens ja till `identity` för www.vyber.se | ett intyg för `vy://www.vyber.se`: `/_vy/keep/` och ID-tjänstens `check` godtar det, så sidan läser och skriver det Arena sparat under kontot |
| Lagringen för www.vyber.se (SPEC-9.5.2 skiljer bara origins åt) | Arenas inställningar i klienten, och allt annat sajtens sidor sparat |
| Webbvisningens `net` mot sin egen origin (SPEC-7.2.6 i `docs/webb/W4.md`, steg B) | samma vägar som ovan, i en webbläsare |

### Varför inte en sökväg på www.vyber.se

`vy://www.vyber.se/~ada/spel` går inte att göra säkert, och inte heller användbart:

- **Signerad med sajtens nyckel** är sidan en av sajtens sidor i allt ovan. Servern skulle signera
  främlingars kod med den nyckel som klienterna har pinnat för sajten (SPEC-7.4.4).
- **Signerad med användarens egen nyckel** pinnar klienten den aldrig: vid första besöket litar
  den bara på nycklar som står både i sajtens nyckelfil och i `_vy.www.vyber.se` (SPEC-7.4.5),
  och efter det bara på pinnade nycklar och deras efterträdare. Sidan körs i begränsat läge utan
  en enda capability (SPEC-7.4.3), och SPEC-7.4.7 gäller inte heller, eftersom sajten har en post.
  Att lägga användarens nyckel i sajtens nyckelfil och DNS är detsamma som att signera med
  sajtens.

Det finns inget mellanläge: en sida är sin origin, och origin är värden.

### Beslut: en värd per användare, `<namn>.sidor.vyber.se`

- **Namnet** är kontots namn i Vy-ID med `_` utbytt mot `-` (ett namn får `_` men inte `-`, och
  en värd får `-` men inte `_`; bytet är entydigt). `ada_l` publicerar på
  `vy://ada-l.sidor.vyber.se/`. Ett konto har ett namn för alltid, och ett borttaget kontos namn
  förblir upptaget (`docs/identitet/README.md`), så en värd byter aldrig ägare.
- **Varje användare har en egen origin.** Två användare når aldrig varandras lagring, och ingen
  av dem sajtens. Ett intyg som en användares sida får gäller `vy://ada.sidor.vyber.se`, och
  `check` och `/_vy/keep/` på www.vyber.se vägrar det.
- **En användares värd serverar bara sidorna, nyckeln och delegeringen** (tabellen under
  "Servern"). Inga rum, ingen ID-tjänst, inget `/_vy/keep/`, inget relä, ingen webbvisning och
  inget av publiceringens gränssnitt. Den tar ingen `POST`.
- **Några namn är reserverade** för publicering (`www`, `id`, `api`, `mail`, `vy`, `vyber`,
  `sidor`, `admin`, `static`, `cdn`, `webb`): ett konto med ett sådant namn kan inte publicera.
- **En egen domän** (som `github.io`, gärna på Public Suffix List) vore starkast för vanliga
  webbläsare, som räknar `ada.sidor.vyber.se` och `www.vyber.se` som samma *sajt* (inte samma
  origin). En Vy-klient känner inget sådant: origin är exakt värden. I steg 1 serverar en
  användares värd ingen HTML som användaren skrivit, inget skript och inga kakor, och sajten
  sätter inga kakor alls, så samma sajt ger ingenting att nå. Zonen är en variabel
  (`VY_SIDOR_ZONE`), så en egen domän är ett byte av den och av DNS, inte av koden. Ägaren bör
  ta ställning innan användares HTML eller webbvisning kommer till användares värdar.

### Hur klienten litar på en användares nyckel

Med en jokerpost i DNS (`*.sidor.vyber.se`) kan ingen användare ha en egen TXT-post: uppslaget av
`_vy.ada.sidor.vyber.se` träffar jokerns CNAME, följer den till Railway och hittar ingen TXT. Två
sätt:

| | Utan ändring i klienten | Med delegering (föreslaget) |
| --- | --- | --- |
| Släppta klienter (v0.8.0) | SPEC-7.4.7: "utgivaren är inte bekräftad", `net` mot egen origin, `identity` och `messaging` efter fråga, **ingen lagring**, ingen pinnad nyckel | som till vänster |
| En ny klient | som ovan | fullt läge: nyckeln pinnas som för en värd med egen post, lagring enligt standardpolicyn |
| Vad ägaren gör | en jokerpost | en jokerpost och en TXT-post för zonen, en gång |

**Delegeringen.** Zonens ägare går i god för nycklarna för värdarna en nivå under zonen:

1. En TXT-post vid `_vy.sidor.vyber.se`: `v=vy1; d=<zonens nyckel>`, 64 gemena hextecken.
2. Varje användares värd serverar `https://ada.sidor.vyber.se/.well-known/vy-delegation`: en rad
   per nyckel, hex av `"vy-delegation 1"`, en nollbyte, värdens namn med längden i en byte först,
   nyckeln (32 byte) och en Ed25519-signatur med zonens nyckel över allt det.
3. Vid första besöket, när `_vy.<värd>` saknar post: klienten slår upp `_vy.<zon>`. Har den en
   `d=`-post litar klienten på de nycklar som står både i värdens `/.well-known/vy-key` och i en
   delegering som håller, och går vidare som för en nyckel i DNS: loggen (SPEC-7.6.2) och pinnen
   (SPEC-7.4.4). Har zonen ingen `d=`-post gäller SPEC-7.4.7 som i dag.
4. En zon som delegerar men vars delegering inte håller (filen saknas, fel värd, fel signatur,
   ingen gemensam nyckel) ger begränsat läge **utan fråga**: zonens ägare har sagt något, och det
   stämmer inte. Misslyckas uppslaget av `_vy.<zon>` gäller SPEC-7.4.8.

**Varför det är säkert.** Den som äger `sidor.vyber.se` i DNS kan redan i dag ge varje värd under
den vilken TXT-post den vill; delegeringen ger ingen mer makt än den. Den gäller bara uttryckligen
(`d=`), bara en nivå ned, och bara för en värd utan egen post. Zonens nyckel ligger på servern
(`/data/sidor/zone.key`), som ID-tjänstens `issuer.key`. Den som stjäl den kan gå i god för en egen
nyckel för en användares värd, men måste också kunna servera på den värden, och den som redan har
besökt sidan har sin nyckel pinnad och ser begränsat läge.

**Specen.** Regeln står i §7.4, som inte är fryst: `docs/SPEC-fryst.txt` håller §5 och bilagorna
A, C, D, E, F, G och H. SPEC-7.4.5 får en hänvisning och en ny mening, SPEC-7.4.9, säger regeln.
SPEC-7.4.3 och SPEC-7.4.7, som bilaga G hänvisar till, står orörda och handlar om samma sak.
SPEC-G.2.7 berörs inte: en sida som zonen går i god för är inte i begränsat läge. Ändringen är ett
eget `spec:`-commit med sina tester i `vy-proto`. Ingen ABI-import, ingen event-typ, ingen opkod.

## Steg 1: publiceringsnyckeln

Två nycklar, med olika uppgifter:

| | Signeringsnyckeln | Publiceringsnyckeln |
| --- | --- | --- |
| Vad | Ed25519, signerar manifestet (SPEC-7.4.1) | 32 slumpade byte, `vypk_<64 hex>` |
| Görs | av `vy-dev publish` första gången, i klientens katalog (`publish.key`, inte i projektet) | av servern, på sidan `publicera` i VyberWeb |
| Servern har | den publika halvan, och lämnar ut den i nyckelfilen och delegeringen | bara SHA-256 av den |
| Klienten ser | den, och pinnar den | aldrig |
| Tas tillbaka | "Börja om" på `publicera`: nyckeln, alla sidor och alla publiceringsnycklar tas bort | "Ta bort" på `publicera`, en i taget; alla vid "Börja om" |

**Två saker krävs för att byta en sida:** publiceringsnyckeln och den registrerade
signeringsnyckeln. Den första uppladdningen registrerar signeringsnyckeln; sedan vägrar servern
ett paket som är signerat med en annan. Att byta signeringsnyckel kräver `publicera`, alltså Vy-ID,
inte publiceringsnyckeln. Den som kommer över en publiceringsnyckel kan därför inte lägga ut något
eget, bara ta bort sidor, tills nyckeln tas tillbaka. Undantaget är tiden innan den första
uppladdningen: då registrerar den första som laddar upp sin signeringsnyckel. `publicera` visar
signeringsnyckelns id, och `vy-dev publish` skriver ut sin, så att användaren ser om de stämmer.
"Börja om" tar tillbaka varje publiceringsnyckel, så att en som har läckt (skälet att börja om)
aldrig hinner registrera en egen signeringsnyckel; en ny nyckel görs efteråt på `publicera`.

**Signeringsnyckeln går inte att byta utan kostnad.** Klienten pinnar den vid första besöket
(SPEC-7.4.4) och glömmer aldrig en pinne; en ny nyckel godtas bara genom ett manifest som är
signerat med den gamla (`next_key_id`). Efter "Börja om", eller om `publish.key` försvinner, ser
därför **varje den som har besökt sidorna förut dem utan rättigheter, för alltid**; bara nya
besökare får dem som förut. `publish.key` ska sparas, och en kopia av den ska finnas någon
annanstans. Det säger `publicera` vid "Börja om", och `vy-dev publish` varje gång den publicerar.

**Så går det till:**

1. Användaren öppnar `vy://www.vyber.se/publicera` i VyberWeb. Sidan frågar först sajten om den tar
   emot användares sidor (`POST /_vy/sidor/on`); gör den inte det står "Inte påslaget än" och
   ingenting annat. Sidan publiceras på www.vyber.se vid nästa driftsättning, också innan zonen är
   på. Annars ber sidan om en fråga
   (`/_vy/id/nonce`), ber klienten intyga vem användaren är (`id_sign`; klienten frågar första
   gången, i sin egen rad) och öppnar en session med intyget (`POST /_vy/sidor/open`). Servern
   prövar intyget med sin egen `check`, som `/_vy/keep/` gör.
2. Sidan visar värden (`ada.sidor.vyber.se`), signeringsnyckelns id om en är registrerad, sidorna
   och publiceringsnycklarna (när de gjordes och användes senast). "Ny publiceringsnyckel" ger en
   nyckel som visas en gång; Ctrl+C kopierar den (SPEC-8.2.4, ingen capability).
3. I terminalen: `vy-dev publish --save-key [--to <sajt>]` läser nyckeln från tangentbordet utan att
   visa den och sparar den i klientens katalog (`publish.token`, läsbar bara för användaren), med
   den sajt den är för; eller `VY_PUBLISH_KEY` i miljön, för sajten i `VY_PUBLISH_SITE`. `vy-dev`
   skickar nyckeln bara till sin sajt: en annan `--to` vägras. Claude behöver aldrig se den.
4. `vy-dev publish` i projektet bygger sidan, signerar med signeringsnyckeln och laddar upp. Svaret
   är adressen: `vy://ada.sidor.vyber.se/<sida>`. `vy-dev unpublish <sida>` tar bort en sida.

**Sidan heter `publicera`.** `docs/webb/W4.md` steg C har en egen sida, `koppla`, där en webbläsare
kopplas till ett Vy-ID; de två är skilda sidor på sajten.

## Steg 1: servern

`vy-serve` får `VY_SIDOR_ZONE` (`--sidor-zone`) och `VY_SIDOR_DIR` (`--sidor-dir`). Utan zonen, och
på en sajt som inte är en ID-tjänst, finns ingenting av det här: allt svarar 404 som i dag. Bilden
sätter katalogen till `/data/sidor` på volymen; zonen sätter ägaren när DNS är på plats.

**På sajtens egen värd** (www.vyber.se), alla `POST` med en binär kropp som börjar med versionen 1:

| Väg | Med | Svar |
| --- | --- | --- |
| `/_vy/sidor/open` | en fråga från `/_vy/id/nonce` och ett intyg över den | en biljett (32 byte, tio minuter) och läget |
| `/_vy/sidor/state` | biljetten | läget |
| `/_vy/sidor/create` | biljetten | en ny publiceringsnyckel, en gång, och läget |
| `/_vy/sidor/revoke` | biljetten och nyckelns id (8 byte) | läget |
| `/_vy/sidor/restart` | biljetten | signeringsnyckeln glömd, alla publiceringsnycklar tillbakatagna och sidorna borttagna; läget |
| `/_vy/sidor/remove` | biljetten och sidans namn | läget |
| `/_vy/sidor/on` | – | zonen, eller 404 när sajten inte tar emot användares sidor |
| `/_vy/sidor/upload/<sida>` | i kroppen efter versionen: publiceringsnyckeln (32 byte), signeringsnyckeln (32 byte) och paketet | sidans `vy://`-adress |
| `/_vy/sidor/unpublish/<sida>` | i kroppen efter versionen: publiceringsnyckeln (32 byte) | – |

Ett spärrat konto får bara `state`: allt annat svarar 403.

Läget är värden, signeringsnyckelns id, publiceringsnycklarna (id, gjord, senast använd) och
sidorna (namn, storlek, när). Kroppar och nycklar skrivs aldrig i loggen.

**På en användares värd** (`<namn>.sidor.vyber.se`), bara `GET` och `HEAD`:

| Väg | Vad |
| --- | --- |
| `/<sida>` | paketet eller manifestet efter `Accept` (SPEC-7.2.1), och för en webbläsare en fast HTML-sida utan skript: sidans namn och sammanfattning och "Publicerad av ada på vyber.se" |
| `/_vy/<sha256>` | modulen och resurserna i användarens paket (SPEC-7.3.1) |
| `/.well-known/vy-key` | den registrerade signeringsnyckeln |
| `/.well-known/vy-delegation` | delegeringen, signerad med zonens nyckel |
| `/` | en lista med användarens sidor, för en webbläsare |
| allt annat | 404 |

En värd under zonen som ingen har publicerat på svarar 404 på allt, och en spärrad 410.

**På disken** (`/data/sidor`):

```
zone.key                       zonens nyckel, 32 byte, läsbar bara för servern, görs första gången
accounts/<kontonummer>/account namn, signeringsnyckel, och "deleted" för ett spärrat konto som tagits bort
accounts/<kontonummer>/tokens  en rad per publiceringsnyckel: SHA-256, gjord, senast använd
accounts/<kontonummer>/pages/<sida>.vyp
accounts/<kontonummer>/pages/<sida>.idx  sidans namn, sammanfattning och blobbarnas hashar
```

**Gränser** i steg 1, alla i koden som konstanter:

| | Gräns |
| --- | --- |
| Ett paket | 8 MiB |
| Sidor per konto | 20 |
| Byte per konto | 32 MiB |
| Hela zonen | 2 GiB (`VY_SIDOR_MAX_MB`): sedan vägras nya uppladdningar |
| Volymen | en uppladdning som skulle lämna mindre än 512 MiB fritt vägras (507) |
| Uppladdningar | 30 i timmen per konto, en åt gången per konto, fyra åt gången på servern |
| Uppladdningar vars huvud inte har kommit | 16 åt gången, två från en adress; huvudet ska komma inom 10 s |
| Publiceringsnycklar | fem per konto |
| Biljetter | tio minuter, högst fyra per konto |
| En sidas namn | `a`–`z`, `0`–`9`, `-` och `_`, 1–64 tecken, börjar med bokstav eller siffra; inte `index` (varje namn `vy-dev new` ger ett projekt) |

Uppladdningens kropp läses inte av serverns fyra arbetstrådar. Huvudet (versionen och de två
nycklarna, 65 byte) ska komma inom 10 sekunder och prövas först: publiceringsnyckeln,
signeringsnyckeln, kontots tur och timme, och om ett paket av den längden får plats hos kontot, i
zonen och på volymen. Först då tas en av de fyra platserna, och resten läses i en egen tråd, som
får ta högst 120 s och vänta högst 30 s på data. Servern prövar att paketet går att packa upp
(`Package::unpack`, hashar och storlekar), att manifestet är signerat med nyckeln och att
publiceringsnyckeln fortfarande gäller. Den kör ingenting av det: att modulen håller ABI:t prövar
klienten, och i steg 2 byggservern.

**Ett borttaget konto** (ID-tjänstens `delete`) tar med sig sina sidor och nycklar; namnet förblir
upptaget, så värden går aldrig till någon annan. Ett spärrat konto som tas bort behåller sina
sidor, dolda (410), tills ägaren tar bort dem (nedan).

### Rum

Inga rum för användares sidor i steg 1. Ett rum kör en modul på servern (`vy-room`) och vill ha
sin egen hotanalys för kod som någon annan än ägaren har skrivit. En sida som behöver en server
når i steg 1 bara sin egen värd, och där finns ingen.

### Moderering

Ägarens beslut (genom samordnaren, 20 december 2026):

- `VY_SIDOR_BLOCKED` (kontonamn eller värdnamn, åtskilda med blanksteg), satt hos Railway, spärrar
  konton: deras värd svarar **410** på allt, och de kan varken ladda upp, ta bort sidor, göra eller
  ta tillbaka nycklar eller börja om, varken på `publicera` eller med `vy-dev`.
- Filerna ligger kvar på volymen, så att en spärr går att häva och ett innehåll går att visa för den
  som frågar. Tar ett spärrat konto bort sig självt ligger sidorna kvar, dolda (410), också efter
  en omstart.
- `VY_SIDOR_REMOVE` (samma form) tar bort kontons sidor och nycklar när servern startar. Ett
  spärrat konto som har tagits bort försvinner då helt, och likaså när spärren hävs.
- En ändrad variabel ger en ny driftsättning hos Railway, så det gäller inom några minuter.

### Vad ägaren gör

I den här ordningen; posterna hos Simply får man av Railway, och zonens TXT-post av servern.

1. **Railway:** lägg till den anpassade domänen `*.sidor.vyber.se` på tjänsten. Railway visar tre
   poster: en CNAME för `*.sidor`, en CNAME för `_acme-challenge.sidor` (mot
   `authorize.railwaydns.net`, för certifikatet) och en TXT som visar att domänen är ägarens.
   Hobby-planen har två anpassade domäner per tjänst: `www.vyber.se` och den här.
2. **Simply:** lägg in de tre posterna som Railway visar dem. Har vyber.se en CAA-post måste den
   tillåta Let's Encrypt (`0 issue "letsencrypt.org"`); utan CAA-post behövs ingen.
3. **Railway:** se hur stor volymen på `/data` är (Hobby: 5 GB som standard). ID-tjänstens konton
   och Brevs köer ligger där också. Sätt `VY_SIDOR_MAX_MB` så att användarnas sidor och 512 MiB
   till får plats bredvid dem, till exempel 2048 på 5 GB. Sätt sedan
   `VY_SIDOR_ZONE=sidor.vyber.se`. Servern startar om och skriver i loggen raden
   `sidor: the zone's TXT record (SPEC-7.4.9): _vy.sidor.vyber.se. IN TXT "v=vy1; d=…"`; samma rad
   står på `https://www.vyber.se/.well-known/vy-dns`.
4. **Simply:** lägg in en TXT-post med namnet `_vy.sidor` och värdet `v=vy1; d=<64 hextecken>`,
   **utan citattecknen** från raden. Med citattecknen går posten inte att läsa, och då körs varje
   användares sida i begränsat läge utan fråga, vilket är värre än ingen post alls.

**Kontroll efteråt:**

- `dig +short TXT _vy.sidor.vyber.se` ger `"v=vy1; d=…"` (dig visar själv citattecken runt värdet);
- `dig +short x.sidor.vyber.se` ger Railways mål, och `dig +short TXT _vy.x.sidor.vyber.se` ingen
  TXT-post;
- `curl -sI https://x.sidor.vyber.se/` ger `404` från `vy-serve` med ett giltigt certifikat. Railway
  säger att ett certifikat för en jokerdomän kan ta upp till 72 timmar;
- `https://www.vyber.se/publicera` visas för en webbläsare, och i VyberWeb säger sidan inte längre
  "Inte påslaget än".

Vet ingen om Simply godtar `*` som namn på en CNAME-post, prövas det först; annars får zonen
flyttas till en DNS-tjänst som gör det.

## Steg 1: hotanalysen, i korthet

Hela står i `docs/reviews/hotanalys-publicering.md`.

- **En användares sida når sajten**: egen värd per användare, ingen av sajtens vägar på den.
- **En användare når en annans sidor**: värden väljs av kontot bakom nyckeln, aldrig av något i
  begäran; signeringsnyckeln måste stämma.
- **En stulen publiceringsnyckel**: räcker inte för att lägga ut något utan signeringsnyckeln; tas
  tillbaka på `publicera`; syns som "senast använd".
- **En stulen zonnyckel eller ett intrång i servern**: nya besökare kan få en annan nyckel; de som
  besökt sidan har sin pinnad. Ingen logg för användares värdar i steg 1.
- **Disken fylls**: gränserna ovan, och hela zonens tak.
- **Arbetstrådarna hålls**: kroppen läses utanför dem, efter att nyckeln prövats.
- **Nätfiske med ett namn som liknar sajtens**: reserverade namn; HTML-sidan säger vem som
  publicerat; klientens adressfält visar hela värden.
- **Olagligt eller skadligt innehåll**: spärren, och sidan körs i klientens sandlåda som varje
  annan sida.

## Ordning

1. Den här planen.
2. Delegeringen i `vy-manifest` och `vy-proto`, med tester; `spec:` med SPEC-7.4.5 och SPEC-7.4.9.
3. `vy-serve`: zonen, nycklarna, uppladdningen och användarnas värdar, med tester end to end mot
   `vy-proto`.
4. `vy-dev publish`, `--save-key` och `unpublish`.
5. Sidan `publicera`.
6. Hotanalysen, bilden (`VY_SIDOR_DIR`) och handboken.

## Steg 2 och 3, kort

**Steg 2, byggservern.** Tar emot ett projekt (källkod, högst några hundra KB), bygger det med
`cargo build --offline --locked` mot en `vy-sdk` som ligger i bilden, i en egen process utan nät,
med tak för tid, minne och disk, i en egen tjänst hos Railway och inte i `vy-serve`s process (en
byggd modul är främmande kod, men ett bygge kör också byggskript och makron). Sedan
`check-abi`, `vy-cli render` till en förhandsbild, och publicering som i steg 1. Frågor till
ägaren:

- **Vem signerar?** Utan egen dator finns ingen egen signeringsnyckel. Antingen håller servern en
  signeringsnyckel per konto (förvaltad, enklast, men då är det servern som går i god för
  sidorna), eller så signerar VyberWeb på `publicera` med en nyckel som klienten håller. Det första
  föreslås för steg 2, med att den som vill ha sin egen nyckel använder `vy-dev publish`.
- **Kostnad**: en byggtjänst med Rust och wasm-målet är en bild på över en gigabyte och minuter
  av CPU per bygge.

**Steg 3, MCP.** En MCP-server med verktygen `build`, `preview` (en bild Claude ser) och
`publish`, på en egen värd (förslagsvis `mcp.vyber.se`), så att dess inloggning aldrig delar
origin med sajten eller användarnas sidor. claude.ai kopplar med OAuth. Frågan till ägaren:
**inloggningen.** W4 har beslutat att inget lösenord till Vy-ID skrivs i en webbläsare. En väg som
håller det: claude.ai:s inloggning visar en kod, och användaren godkänner den i VyberWeb, på sidan
`koppla` där W4 steg C kopplar en webbläsare.

## Öppna frågor

1. Egen domän för användares sidor i stället för `sidor.vyber.se` (avsnittet om origin).
2. Spärrade konton: beslutat (Moderering ovan); kvar är om filerna ska tas bort av sig själva efter
   en tid.
3. Steg 2: förvaltad signeringsnyckel eller VyberWeb som signerar.
4. Steg 3: inloggningen genom `koppla` (W4 steg C).

## Byggt

Steg 1 är byggt som planen säger, med det här som skiljer sig eller som planen inte sade.

- **Klienten:** SPEC-7.4.9 och SPEC-7.4.5 (`spec:`-commit), formatet i `vy-manifest`
  (`delegation.rs`) och beslutet i `vy-proto` (`fetch.rs`, `delegated`). En zon som delegerar men
  inte håller ger `Restriction::DelegationFailed`, som `vy-shell` visar som "zonens delegering
  håller inte". Regeln når användarna med nästa släppta klient; till dess ser en släppt klient en
  användares sida som obekräftad (SPEC-7.4.7): den går att köra, men utan lagring.
- **Servern:** `crates/vy-serve/src/sidor.rs`. Katalogen är `sidor` bredvid ID-tjänstens när
  `VY_SIDOR_DIR` inte sägs, alltså `/data/sidor` i bilden, och på Railway bara på en volym. En
  användares värd ger hela paketet när klienten tar det (sajtens egna sidor ger manifestet), så
  att en sida kostar en begäran; manifestet och blobbarna finns för en klient som bara tar
  manifestet. Upp till 256 MiB av användarnas paket hålls i minnet, de senast använda.
- **Sidnamn** får också `_` och 64 tecken, som varje namn `vy-dev new` ger ett projekt.
- **`vy-dev`:** `vy-dev publish [<dir>] [--to <sajt>] [--key <fil>]`, `vy-dev publish --save-key`
  och `vy-dev unpublish <sida>`. Signeringsnyckeln är `publish.key` i klientens katalog, skild från
  dev-nyckeln, som `vy-dev serve` lämnar till agenten i miljön.
- **`publicera`:** `modules/publicera`, ABI 1.4, med sajtens origin inskriven som Arenas. Fyra
  konformansfall, två av dem en session med inspelade svar.
- **Testerna end to end:** `crates/vy-serve/tests/sidor.rs` gör ett konto, en nyckel och en
  uppladdning över HTTP mot en `vy-serve` på loopback och hämtar sidan med `vy-proto`, betrodd
  genom zonen och obekräftad utan den; `crates/vy-dev/tests/publish.rs` laddar upp och tar bort
  med `vy-dev`s egen kod.
- **Inte med:** en nyckellogg för användarnas värdar; om Simply tar `*` som namn på en CNAME-post
  är inte prövat. Handboken (`docs/BYGGHANDBOK.md`) sade inget om att publicera förrän grenen
  `bygg-kedjan`; där har del 1 "Publicera på vyber.se", och `publicera` säger "Inte påslaget än"
  tills ägaren har satt på zonen.

### Efter granskning 0147

- **Specen** (fynd 1): SPEC-7.4.2 och SPEC-7.6.3 nämner delegeringen, och SPEC-7.4.9 säger om en
  `d=`-post som inte går att läsa det koden gör.
- **"Börja om"** (fynd 2 och 3) tar tillbaka alla publiceringsnycklar, och en uppladdning som var på
  väg publicerar ingenting. `publicera`, `vy-dev publish` och planen säger vad en ny
  signeringsnyckel kostar de tidigare besökarna, och att `publish.key` ska sparas med en kopia.
- **Uppladdningens huvud** (fynd 4) ska komma inom 10 s och prövas innan en av de fyra platserna
  tas. `tiny_http` har fått `Request::set_read_timeout` (`vendor/tiny_http/VY.md`, punkt 9).
  Prövat med tysta anslutningar: sex sådana håller ingen plats, en sjunde från samma adress vägras
  genast, och de tysta får 408. Biblioteket tar en ny anslutning i en ny tråd bara när ingen tråd
  är ledig, och en skur av anslutningar kan köas bakom trådar som strax väntar på en tyst kropp;
  med tidsgränsen frigörs de inom 10 s.
- **Ägarens steg** (fynd 5) står i rätt ordning, utan citattecken, med kontroller efteråt; servern
  lämnar 512 MiB fritt på volymen.
- **Spärren** (fynd 6) som ägaren beslutat: 410, ingenting går att ändra, och ett spärrat konto som
  tas bort ligger kvar dolt tills `VY_SIDOR_REMOVE` eller tills spärren hävs.
- **`publicera`** (fynd 7) frågar först om sajten tar emot användares sidor.
- **`vy-dev`** (fynd 8) skickar publiceringsnyckeln bara till den sajt den sparades för, och visar
  den inte medan den klistras in (`stty` på Unix, konsolens läge i Windows; Windows-vägen är inte
  byggd i den här miljön).
- **Namn** (fynd 9) som skulle ge en värd som börjar med `xn--`, har `--` på plats 3–4 eller slutar
  med `-` kan inte publicera.
- **Index** (fynd 10): `<sida>.idx` bredvid paketet; listan och en blob som inte finns packar inte
  upp något.
- **Smått** (fynd 11): kvoterna prövas på huvudet, `X-Forwarded-Host` tros bara med
  `--behind-proxy`, och felet för ett sidnamn säger 64.
