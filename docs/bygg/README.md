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

**Så här är det nu, på www.vyber.se:** en person loggar in på `/bygg`, får en länk (och en nyckel för den
som vill ha en), och låter Claude bygga. Sidan öppnas i vilken webbläsare som helst, på
`https://www.vyber.se/~<namn>/<sida>`. Se "I webbläsaren" och "En länk och en nyckel", sist. Det enda
ägaren behöver göra är att skapa byggtjänsten ("Steg 2 hos Railway"). DNS och `VY_SIDOR_ZONE` behövs bara
för `vy://`-adresserna i VyberWeb.

Steg 1 är byggt (sist, "Byggt"). Steg 2 är byggt efter ägarens beslut ("Steg 2: byggservern" och
"Steg 2: byggt"), och sätts på av ägaren hos Railway (sist i filen). Steg 3 är byggt på grenen
`bygg-mcp` ("Steg 3: byggt") och är på så snart steg 2 är det; "Steg 3: att koppla en assistent"
säger hur. "Kedjan för utomstående" säger vad grenen `bygg-kedjan` har gjort för den som bygger
utan Vy:s källkod.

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
| Släppta klienter (v0.7.0) | SPEC-7.4.7: "utgivaren är inte bekräftad", `net` mot egen origin, `identity` och `messaging` efter fråga, **ingen lagring**, ingen pinnad nyckel | som till vänster |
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

- `VY_SIDOR_OWNERS` (kontonamn, åtskilda med blanksteg) får se alla sidor som har funnits, på `/alla`
  (`docs/registret/README.md`).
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

## Kedjan för utomstående (grenen `bygg-kedjan`)

Ägaren, genom samordnaren den 20 december 2026: "Jag vill att hela kedjan för externa att bygga
vyber appar ska vara klar, ha alla api:er på plats och att allt funkar." Grenen gör det i tre delar;
steg 1 ovan är grunden.

| | Del | Läge |
| --- | --- | --- |
| A | Verktygen utan att bygga Vy: `vy-dev new` pinnar `vy-sdk` på commiten `vy-dev` byggdes av, provbygget för Windows har `vy-dev.exe` och `vy-cli.exe`, och handboken säger hur man kommer igång på Windows och publicerar på vyber.se | byggt |
| B | Steg 2, byggservern | byggt (grenen `bygg-server`); på när ägaren har gjort stegen sist i filen |
| C | Steg 3, kopplingen för assistenter | byggt (grenen `bygg-mcp`); på med steg 2 |

**A, byggt.** Ett projekt som `vy-dev new` gör utan `--sdk` pinnade taggen `v<version>`, som inte
finns förrän versionen släpps; nu pinnar det commiten som `vy-dev` byggdes av (`rev = "<hela
id:t>"`, `VY_BUILD_COMMIT`, som `tools/repro_env.sh` sätter för releasen och `windows-prov.yml` för
provbygget), och taggen bara när `vy-dev` inte vet sin commit. Provbygget har verktygen, och ett
steg i arbetsflödet gör ett nytt projekt med dem, bygger det mot SDK:t från GitHub, kontrollerar och
ritar det. Handbokens del 1 har "Kom igång på Windows" och "Publicera på vyber.se", och ett test
håller gränserna där till serverns. Kvar som kostnad: det första bygget hämtar Vy:s hela repo från
GitHub, 783 MiB i december 2026, en gång per dator (cargo hämtar en git-beroendes hela historia).
Det går att göra mindre: `vy-abi` och `vy-sdk` på crates.io (några hundra KB), vilket är ägarens
beslut, eller ett repo bara för SDK:t.

## Steg 2: byggservern

**Målet:** en sida byggd utan Rust på den egna datorn. Sidans filer in; kompilatorns fel, ABI-
kontrollen, modulen och en förhandsbild ut; sedan publicering som i steg 1. Det är det steg 3 bygger
på: en assistent i en chatt har ingen kompilator.

**Läget:** byggt på grenen `bygg-server` (avsnittet "Steg 2: byggt" nedan), efter ägarens beslut den
20 december 2026. Tjänsten är inte på förrän ägaren har gjort stegen sist i filen.

### Ägarens beslut (20 december 2026)

1. **En andra tjänst hos Railway**, `vy-bygg`, utan publik domän och utan hemligheter, som bara
   `vy-serve` når över Railways privata nät (`VY_BYGG_URL=http://vy-bygg.railway.internal:8080`).
   Ägaren skapar den själv.
2. **Det som byggs på sajten signeras av sajten**, med en nyckel per konto som sajten håller
   (aldrig ägarens nyckel, aldrig sajtens egen). Nycklarna ligger i `vy-serve`s datakatalog
   (`/data` hos Railway), aldrig i `vy-bygg`, i repot eller i loggen. Ett konto som redan har
   registrerat sin egen `publish.key` ska fortsätta fungera (regeln nedan).
3. **Inloggningen för kopplingen i steg 3** är en kod som godkänns i VyberWeb på sidan `koppla`.
   Steg 3 byggs inte nu, men bygget ska kunna anropas med ett konto, inte bara med en
   publiceringsnyckel.
4. **Inga crates** utöver `vy-sdk` och dess egna `vy-abi` och `vy-rules`, offline i bilden; **varje konto med en
   publiceringsnyckel** får bygga; **ett bygge åt gången**; tjänsten tar bara sidans egna filer och
   skriver `Cargo.toml` själv (inget `build.rs`, inga proc-makron, ingen `.cargo/`).

### Var den kör

En **egen tjänst hos Railway**, `vy-bygg`, i samma projekt som sajten, byggd ur `Dockerfile.bygg`,
**utan publik domän**: den nås bara över Railways privata nät, och bara från `vy-serve`. Allt
användare och assistenter anropar finns på www.vyber.se, i `vy-serve`, som prövar nyckeln, håller
kön och kvoterna, signerar och publicerar.

Varför inte i `vy-serve`s tjänst:

- **Volymen.** `/data` har ID-tjänstens nyckel, zonens nyckel, kontona, de förvaltade nycklarna,
  Brevs köer och webbutfärdarens nyckel i miljön. En kompilator läser filer åt den kod den
  kompilerar (`include_bytes!`, `include_str!`, `#[path]`, `env!`), och en sida kan be den läsa vad
  som helst processen når och lägga det i modulen eller i ett felmeddelande.
- **Processorn.** Ett bygge tar en processor i några sekunder till ett par minuter. Arenas rum
  delar processor med sajten och märker det.
- **Bilden.** Sajten är en statisk binär i en tom bild (`FROM scratch`). En byggtjänst behöver Rust
  med wasm-målet: omkring 1–1,5 GB.

**Byggtjänsten har ingen hemlighet**: ingen nyckel, ingen volym, inga variabler utom porten. Det
ett bygge kan läsa ut är verktygskedjan, SDK:t och bilden, som alla är publika, och sina egna
filer.

### Vad den tar emot

Inte ett Cargo-projekt, utan sidans filer (`vy_bygg::files`), prövade innan något skrivs:

- `src/**/*.rs` (högst 64 filer, sammanlagt 1 MiB, UTF-8), `manifest.json` (ett utkast), resurserna
  utkastet namnger, och **filerna under `res/`** (data som koden tar in med
  `include_bytes!("../res/…")`, som Arena gör); resurser och data sammanlagt högst 8 MiB och 64
  filer. `res/` står inte i planen som den såg ut förut: utan den går en sida som tar in egen data
  inte att bygga, och den är bara data.
- Ingenting annat: `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/` och `rust-toolchain` vägras
  med namn och skäl. En sökväg är `a`–`z`, `0`–`9`, `_`, `-`, `.` och `/`, inget led tomt eller
  med en punkt först (så inte `..` och inte dolda filer), högst 128 tecken.
- Tjänsten skriver själv `Cargo.toml` (`vy-sdk` som sökväg till SDK:t i bilden och ingenting annat,
  `build = false`, inga mål utom biblioteket, `crate-type = ["cdylib"]` och mallens
  `[profile.release]`) och `Cargo.lock`. Projektets egen pin (`rev`) läses inte: SDK:t är det
  tjänsten byggdes med, och svaret säger vilken commit.

### Sandlådan, lager för lager

Vad som håller nu, och hur det är prövat (`crates/vy-bygg/tests/sandbox.rs`):

| Lager | Håller | Prövat |
| --- | --- | --- |
| 1. Ingen kod körs under bygget utom verktygskedjans | ja: tjänsten skriver `Cargo.toml`; `vy-sdk`, `vy-abi` och `vy-rules` har inga byggskript, proc-makron eller andra beroenden | filerna vägras vid dörren; en sida med `#[proc_macro]`, med `serde` och med `extern crate` byggs inte; ett test håller SDK:t utan byggskript och beroenden |
| 2. Ingen konfiguration utifrån | ja: verktygskedjans egen `cargo` och `rustc` med sina sökvägar (ingen `rustup`), `--offline --frozen`, tomt `CARGO_HOME` per bygge, tom miljö (`PATH`, `HOME`, `CARGO_HOME`, `CARGO_TARGET_DIR`, `TMPDIR`, `RUSTC` och några av cargos), ingen `.cargo/` ovanför arbetskatalogen (prövas när tjänsten startar), `--remap-path-prefix` och tjänstens sökvägar bortskrivna ur det som går tillbaka | `vy-bygg serve` startad med en hemlig variabel: `env!` bygger inte, `option_env!` ger inget, värdet står inte i modulen; inget svar nämner en sökväg i tjänsten |
| 3. En egen uid | ja, när tjänsten är root (i bilden): uid och gid 61000 utan extra grupper, äger bara sin katalog; varje process med den uid:en dödas efter varje körning | beviset vid start: barnet har uid:en och kan inte läsa en fil som bara tjänsten får läsa (prövat som root här; i CI, som inte är root, att tjänsten vägrar utan uid) |
| 4. `no_new_privs` | ja | (en förutsättning för seccomp-filtret, som håller) |
| 5. seccomp | ja, krav: `socket` för annat än `AF_UNIX` ger `EPERM`, likaså `ptrace`, `process_vm_*`, `io_uring_*`, `bpf`, `perf_event_open`, `userfaultfd`, nyckelringar, namnrymder, montering, moduler, `reboot` och swap; en annan arkitekturs anrop (x32 och 32-bitars) dödar processen | sonden i sandlådan får `EPERM` för IPv4, IPv6 och netlink och för `ptrace`; utan filtret når samma sond nätet |
| 6. landlock | där kärnan har det (ABI 1–7): läsa bara verktygskedjan, SDK:t, systemets bibliotek och `/etc/ld.so.cache`; skriva bara byggets katalog (inga länkar, inga enheter där); ingen TCP alls (ABI 4); inga signaler och abstrakta socketar ut (ABI 6). Inte `/proc`, inte `/sys`, inte resten av `/etc` | en sida med `include_str!("/etc/hostname")`, `include_bytes!("/proc/1/environ")`, `../` ovanför katalogen och `#[path = "/etc/passwd"]` byggs inte; sonden får en TCP-anslutning vägrad av landlock ensamt |
| 7. Tak | processortid 120 s per process (SIGXCPU, som loggen förklarar), väggklocka 180 s för hela processgruppen, adressrymd 3 GiB per process för kompilatorn, 1 GiB data för kontrollen (wasmtime reserverar adressrymd den aldrig rör), filer 256 MiB, 64 processer, 1024 öppna filer, katalogen 1 GiB och 50 000 filer (tittad på var 200:e ms och efter körningen), utdata tillbaka högst 64 KiB (huvudet och svansen) | med mindre tak i testerna: en oändlig konstant stoppas av processortaket och av väggklockan; en stor `static` av filtaket och av katalogens tak; en konstant större än minnestaket vägras av kompilatorn; 1500 fel kortas till 64 KiB |
| 8. Ett bygge åt gången | ja: ett andra samtidigt får `503`, och sajten köar | prövat |
| 9. Förhandsbilden | `vy-bygg check` i en egen process under samma lager: ABI-kontrollen (`check-abi`), utkastet mot modulen och bildrutorna mot 8 ms (`vy-publish build`, SPEC-13.4.1, med en nyckel alla får känna, paketet publiceras aldrig) och bilden (`vy-cli render`), med modulen i `vy-runtime` som i klienten | mallen och referenssida 0 byggs, prövas och ritas |

Arbetskatalogen tas bort efter varje bygge, och ingenting delas mellan byggen utom verktygskedjan och
SDK:t, som bygget bara kan läsa. **SDK:t är inte förbyggt** (planen sade en förbyggd målkatalog som
varje bygge får en kopia av): med `lto` och `opt-level = "s"` tar hela bygget av mallens sida, SDK:t
med, 1,5–2 s på två kärnor, och utan en delad målkatalog finns ingen cache att förgifta.

Om Railways kärna inte har landlock säger tjänsten det i loggen och bygger ändå; uid:en, tomheten på
hemligheter och seccomp bär då. Utan seccomp, eller utan uid när tjänsten inte körs med
`VY_BYGG_DEV=1`, vägrar den att bygga och säger varför. `VY_BYGG_DEV=1` är till för en utvecklares
dator och vägras när Railways variabler är satta. När tjänsten startar bygger den referenssida 0 som
varje sida byggs, med alla lager, och bygger inget om det inte går. Vilka lager Railway ger syns i loggen första
gången tjänsten startar där (stegen sist i filen).

### API:t, på www.vyber.se

JSON, eftersom en assistent ger filerna som JSON och ett format räcker för båda (`serde_json` fanns
redan i trädet). Nyckeln är publiceringsnyckeln från steg 1, i `Authorization: Bearer vypk_…`,
aldrig i adressen och aldrig i loggen.

| Väg | Med | Svar |
| --- | --- | --- |
| `GET /_vy/bygg/` | – | `{"on": true, "service": {"ready": …, "sdk": …}, "queue": n}`; frågar inte tjänsten (det gör sajten var 30:e sekund) |
| `POST /_vy/bygg/build` | `{"version": 1, "files": {"src/lib.rs": "…", "manifest.json": "…", "bilder/a.png": {"base64": "…"}}, "preview": {"size": "800x600", "frames": 30, "grant": ["ime"]}}` (`preview` får utelämnas) | `202 {"job": "<id>", "queue": n}`; `400` med skälet när filerna inte håller; `401` utan nyckel; `403` för en okänd, tillbakatagen eller spärrad; `429` när kontot redan bygger eller timmens eller dygnets kvot är slut; `503` när kön är full |
| `GET /_vy/bygg/job/<id>` | – | `{"state": "queued" \| "building" \| "failed" \| "built", "queue": n, "sdk": "<commit>", "log": "…", "abi": "…ABI 1.0: OK", "frames": "…", "seconds": s, "size": n, "module": "<sha256>", "preview": true}` |
| `GET /_vy/bygg/job/<id>/module.wasm` | – | modulen |
| `GET /_vy/bygg/job/<id>/preview.png` | – | förhandsbilden |
| `POST /_vy/bygg/job/<id>/publish` | `{"page": "<sida>"}` | sidans `vy://`-adress; `409` när kontots nyckel är dess egen eller bygget inte höll |

Ett jobb tillhör kontot bakom nyckeln och ingen annan (ett annat kontos nyckel får `404`); resultatet
glöms 30 minuter efter att det är klart. Att sidan har byggts, vad den heter, kontot och tiden står kvar i sajtens register
(`docs/registret/README.md`), som bara sajtens ägare ser; `/bygg` säger det till den som bygger. Utan `VY_BYGG_URL`, eller utan användares sidor
(`VY_SIDOR_ZONE`), svarar allt under `/_vy/bygg/` 404.

Mellan `vy-serve` och `vy-bygg` (bara på det privata nätet): `GET /hello`, `GET /health` och
`POST /build` med samma JSON; svaret har modulen och bilden i base64. Ett bygge åt gången, i en egen
tråd i `vy-serve`.

### Vem signerar det som byggs på sajten

**Regeln: ett konto har en signeringsnyckel, och dess första sida bestämmer vilken**, som i steg 1.

- Ett konto utan nyckel som publicerar ett bygge från sajten får en **förvaltad nyckel**: sajten gör
  den då (32 slumpade byte i `accounts/<konto>/managed.key` bredvid kontot i `/data/sidor`, läsbar
  bara för servern), registrerar den som kontots nyckel och signerar den sidan och alla senare byggen
  med den. Ingen `publish.key` behövs.
- Innan sajten gör eller använder en förvaltad nyckel prövar den själv modulen: ABI-kontrollen och
  versionen i utkastet (`check_abi_bytes`, ingenting körs). Håller den inte svarar sajten 422 och
  signerar ingenting, vad byggtjänsten än sade.
- Ett konto vars första sida var signerad med en **egen nyckel** (`vy-dev publish`) behåller den.
  Sajten publicerar inget bygge åt det (`409`, och svaret säger hur); `vy-dev publish --remote`
  hämtar då modulen och signerar den med `publish.key` på den egna datorn och laddar upp den som i
  steg 1. Den gör ingen ny `publish.key`: saknas den säger `vy-dev` var den ska komma ifrån.
- Ett konto med förvaltad nyckel kan inte ladda upp en sida signerad med en annan nyckel; svaret säger
  att `vy-dev publish --remote` gäller, eller **Börja om**.
- **Börja om** på `publicera` glömmer kontots nyckel, egen eller förvaltad (filen tas bort), som
  förut, och ett borttaget konto tar den med sig. `publicera` får flaggan 4 i läget när nyckeln är
  sajtens, och säger det sedan steg 3.

Vad det kostar: för ett konto med förvaltad nyckel räcker **publiceringsnyckeln ensam för att
publicera**, vilket den inte gör i steg 1. Den som kommer över den kan lägga ut sidor på kontots värd
tills nyckeln tas bort på `publicera`, där den syns som "senast använd". Det gäller bara konton som
valt det genom att publicera ett bygge först. Ett intrång i `vy-serve` kan signera nya versioner av
de kontonas sidor, också för dem som har pinnat nyckeln; för konton med egen nyckel kan det inte.
Steg 3 ska ha en egen sorts token för assistenter, så att en publiceringsnyckel inte behöver
lämnas till en assistent.

### Byggen för ett konto, inte för en nyckel (för steg 3)

Allt i `vy-serve`s `bygg.rs` görs för ett konto (`Who`: kontonumret och namnet), vad som än visade
vem det är: `Bygg::take_turn`, `Bygg::submit_turn`, `Bygg::status`, `Bygg::file`, `Bygg::built` och
`Sidor::publish_built`. HTTP-vägen ovan gör en publiceringsnyckel till ett konto
(`Sidor::who_by_bearer`) och anropar dem. Steg 3:s MCP-server gör sin token (godkänd med en kod på
`koppla`) till ett konto och anropar samma funktioner, med samma kö, kvoter och regel för nyckeln.

### Gränser, i `vy-serve`

| | Gräns |
| --- | --- |
| Ett bygge | filerna högst 1 MiB källkod och 8 MiB resurser och data, kroppen högst 16 MiB; 120 s processor, 180 s väggklocka i tjänsten; sajten väntar högst 300 s på tjänsten |
| Per konto | ett bygge åt gången, också medan filerna skickas; 20 i timmen och 100 om dygnet, där varje försök räknas |
| Kön | högst 16 som väntar; sedan `503` |
| Resultat | 30 minuter, högst 64 jobb och 192 MiB i minnet |
| Kroppen | högst fyra läses åt gången, i egna trådar, efter att nyckeln, kontots tur och längden prövats; högst 120 s, och högst 30 s tystnad |
| Spärrade konton | inga byggen (`VY_SIDOR_BLOCKED` gäller som i steg 1) |
| Publicering | som en uppladdning i steg 1: paketets 8 MiB, 20 sidor, 32 MiB och 30 i timmen per konto |

### Vad det kostar hos Railway

Railway tar betalt för det som används, i december 2026: 20 USD per vCPU-månad (0,000463 per
minut), 10 USD per GB minne och månad (0,000231 per GB-minut), 0,05 USD per GB ut. Hobby-planen
kostar 5 USD i månaden med 5 USD användning inräknad, för alla tjänster tillsammans; en tjänst får
upp till 48 vCPU och 48 GB, och en bild upp till 100 GB.

- **När ingen bygger:** en liten server i väntan, omkring 30–50 MB minne: 0,3–0,5 USD i månaden.
- **Ett bygge:** mallens sida omkring 2 processorsekunder, en stor sida upp till två minuter, med
  1–2 GB minne medan det pågår: från en tiondels cent till omkring sex cent.
- **Tusen byggen i månaden**, en halv minut var: omkring 0,5 USD till. Med väntan och marginal:
  **1–3 USD i månaden** utöver sajten vid måttlig användning.
- Ett tak sätts i tjänstens inställningar hos Railway (förslag: 2 vCPU och 3 GB), så att ett fel
  aldrig kostar mer än det.

### Hotanalysen, i korthet

Hela står i `docs/reviews/hotanalys-byggserver.md`.

- **Kod som körs under bygget**: ingen, utom verktygskedjans (inget `build.rs`, inga proc-makron,
  ingen konfiguration utifrån).
- **Kompilatorn som läser filer åt sidan**: en tjänst utan hemligheter, en uid utan rättigheter,
  landlock där det finns, en tom miljö.
- **Nätet**: `--offline`, seccomp, landlock, och ingen publik domän för tjänsten.
- **Att hålla eller fylla tjänsten**: taken, en åt gången, kön och kvoterna i `vy-serve`.
- **En annans bygge**: ett åt gången, katalogen bort efteråt, inget delat att skriva i, jobbet
  bundet till kontot.
- **Modulen**: körs bara i `vy-runtime`, som i klienten, och publiceras bara som i steg 1.
- **En stulen publiceringsnyckel**: räcker för att publicera för ett konto med förvaltad nyckel
  (ovan), inte för ett med egen.
- **En byggtjänst som ljuger**: sajten prövar själv modulen mot ABI:t innan den signerar.
- **Länkar i projektet**: `vy-dev` följer inga symboliska länkar, så inget utanför projektet skickas.

### Steg 2: byggt

Grenen `bygg-server`. Vad som finns, vad testerna visar och vad som bara är planerat.

**Koden:**

- `crates/vy-bygg`: tjänsten. `files.rs` (reglerna för en sidas filer, delade med `vy-serve` och
  `vy-dev`), `wire.rs` (JSON:en, base64 och en klient för vanlig HTTP), `sandbox.rs` (lagren),
  `builder.rs` (ett bygge), `check.rs` (`vy-bygg check`: ABI:t, utkastet, bildrutorna och bilden),
  `server.rs` och `main.rs` (`vy-bygg serve`, `selftest`, `hello`). Utan sin funktion `service` är
  craten bara reglerna och JSON:en; så tar `vy-serve` och `vy-dev` den.
- `Dockerfile.bygg`: verktygskedjan med wasm-målet (inte skrivbar för byggets uid), tjänsten och
  SDK:t i `/opt/vy/sdk`; ett steg i bygget bevisar att SDK:t räcker offline, och tjänsten bygger
  referenssida 0 när den startar. `railway.toml` anger inte längre en Dockerfile: sajten bygger
  `Dockerfile`, som är standard, och `vy-bygg` väljer sin med `RAILWAY_DOCKERFILE_PATH`. Railway läser
  inte filen för nya tjänster och slutar läsa den den 1 januari 2027, så hälsokontrollen och
  omstartsregeln sätts i varje tjänsts inställningar (sist i filen).
- `crates/vy-serve`: `bygg.rs` (vägarna, kön, kvoterna, resultaten och tråden till tjänsten),
  `sidor.rs` (`who_by_bearer`, `publish_built`, de förvaltade nycklarna och ett gemensamt
  `keep` för det som publiceras), `VY_BYGG_URL` och `--bygg-url`.
- `crates/vy-dev`: `remote.rs`, `vy-dev build --remote` och `vy-dev publish --remote`.

**Testerna och vad de visar** (hotanalysens numrering):

| Test | Visar |
| --- | --- |
| `vy-bygg` `files::tests` (1) | varje sorts fil som inte är en sidas vägras med namn och skäl innan något skrivs; gränserna; resurserna utkastet namnger måste finnas |
| `vy-bygg` `tests::the_image_has_the_sdk_alone_and_no_secret` | bilden har verktygskedjan som repot pinnar, SDK:t ensamt, ingen `USER`, ingen hemlighet; SDK:t har inga byggskript, proc-makron eller andra beroenden |
| `sandbox.rs` `each_layer_is_proven_before_anything_is_built` (3) | lagren bevisas när tjänsten startar; uid:en hålls som root, och utan root vägrar tjänsten när den kräver uid |
| `sandbox.rs` `no_network_from_the_sandbox` (3) | inga socketar utom `AF_UNIX` och ingen `ptrace` under seccomp; ingen TCP under landlock ensamt; utan lagren når sonden nätet |
| `sandbox.rs` `a_page_is_built_checked_and_drawn` (1, 5) | referenssida 0 byggs, håller ABI:t och utkastet och ritas; ingen sökväg i tjänsten i svaret; katalogen borta och SDK:t orört efteråt |
| `sandbox.rs` `the_compiler_reads_nothing_for_a_page_but_its_own` (2) | `/etc/hostname`, `/proc/1/environ`, `../` ovanför katalogen och `#[path]` byggs inte |
| `sandbox.rs` `the_services_environment_is_not_the_builds` (2) | en variabel i tjänstens miljö finns inte för bygget: inte i `env!`, inte i modulen |
| `sandbox.rs` `nothing_of_a_page_runs_while_it_is_built` (1) | `Cargo.toml` vägras vid dörren; ett proc-makro, `serde` och en annan crate finns inte |
| `sandbox.rs` processortaket, väggklockan, filtaket, katalogens tak, minnestaket och utdata (4) | var och en stoppar bygget och säger varför |
| `sandbox.rs` `one_build_at_a_time` (5) | ett andra bygge samtidigt vägras |
| `sandbox.rs` `the_service_over_http` | `/hello`, `/health`, `/build`; en tjänst som inte kan bygga säger det och bygger inget |
| `vy-serve` `bygg::tests` (6) | ett bygge åt gången per konto, 20 i timmen, 100 om dygnet, 16 i kön; ett jobb är kontots och glöms efter 30 minuter; av utan tjänst |
| `vy-serve` `tests/bygg.rs` (6) | av utan tjänst eller zon; publicerat med den förvaltade nyckeln (0600, i nyckelfilen på användarens värd, signaturen håller); ett konto med egen nyckel behåller den; nyckel som saknas, är okänd, tillbakatagen eller spärrad; misslyckat bygge publiceras inte; "Börja om" glömmer nyckeln; längden prövas före kroppen; binärens logg har ingen nyckel och ingen kropp |
| `vy-bygg` `tests/chain.rs` (7) | mallen från `vy-dev new` byggs på riktigt genom `vy-dev`, `vy-serve` och `vy-bygg` på loopback och publiceras på en lokal zon, signerad av sajten; ett konto med egen nyckel får samma bygge signerat på den egna datorn |
| `vy-dev` `remote::tests` | projektets egna filer går, och det som inte gör det sägs; en symbolisk länk under `src/` eller `res/`, på vägen till en resurs eller som manifest vägras med sitt namn; en egen nyckel läses och görs aldrig |
| `vy-serve` `tests/bygg.rs` `the_site_signs_nothing_on_the_build_services_word` | en byggtjänst som säger "built" om en modul som inte håller ABI:t får 422: ingen nyckel görs, inget publiceras |
| `vy-serve` `bygg::tests::one_turn_at_a_time_and_every_turn_counts`, `sidor_tests::a_keys_last_use_is_written_to_the_minute` | en tur åt gången per konto, varje försök räknas; nyckelns användning skrivs en gång i minuten |
| `sandbox.rs` `the_developers_setting_is_refused_on_railway`, `the_services_environment_is_not_the_builds` | `VY_BYGG_DEV=1` vägras hos Railway; tjänsten bygger referenssida 0 innan den lyssnar |

Inget test är markerat `#[ignore]`: ett riktigt bygge tar 1,5–2 s, och taken prövas med mindre
värden än tjänstens.

**Beroenden:** inga nya crates i `Cargo.lock`. `vy-bygg` använder `libc` (seccomp, landlock,
rlimits, uid), `tiny_http` (den lappade kopian), `getrandom` och `serde_json`, som alla redan finns i
trädet, och arbetsytans egna crates (`vy-manifest`, `vy-runtime`, `vy-publish`, `vy-cli`). `vy-serve`
och `vy-dev` tar `vy-bygg` utan dess `service` och `serde_json`, som redan fanns där genom
`vy-manifest`. seccomp-filtret, landlock-reglerna, base64 och HTTP-klienten mot tjänsten är egen kod,
var och en under 200 rader.

**Skiljer sig från planen:** `res/` tas emot; SDK:t är inte förbyggt; kontrollen och bilden har ett
tak för data i stället för adressrymd (wasmtime reserverar gigabyte den aldrig rör); landlock tar
också TCP och signaler där kärnan har det; förhandsbildens storlek ges i begäran (`preview`), inte i
adressen; `GET /_vy/bygg/` säger om bygget är på.

**Bara planerat:**

- En ny bild med andra mått eller capabilities utan ett nytt bygge (steg 3:s `vy_preview`); i dag
  är det ett nytt bygge med `preview` i begäran.
- Att `publicera` visar att kontots nyckel är sajtens (flaggan 4 finns i läget): byggt i steg 3.
- Att CI bygger bilden: `Dockerfile.bygg` läses av ett test och byggs bara hos Railway; att
  sandlådans lager håller där syns i loggen första gången.
- Fler repliker av `vy-bygg`: `vy-serve` skickar ett bygge åt gången.
- Att ett konto med förvaltad nyckel laddar upp en modul det byggt själv för sajten att signera; ett
  sådant konto bygger med `--remote`.
- Inte gjort med flit: namnrymder och cgroups (Railways behållare); `clone` med flaggor för nya
  namnrymder filtreras inte (`unshare` och `setns` gör det); tjänsten kör som root för att kunna ge
  byggen en egen uid och nås bara från det privata nätet, utan nyckel mellan `vy-serve` och
  `vy-bygg` (ägarens "inga hemligheter").

### Efter granskning 0149

- **Fynd 1:** testservern i `wire::tests::http_is_plain_and_to_a_host` läser hela begäran innan den
  svarar; testet föll ungefär varannan gång och är nu grönt 40 gånger av 40.
- **Fynd 2:** sajten signerar inget på byggtjänstens ord. Innan en förvaltad nyckel görs eller
  används prövar `vy-serve` själv modulen: ABI-kontrollen (`check_abi_bytes`, samma kod som
  `vy-cli check-abi`, wasmparser över modulens byte; ingenting körs) och att den inte importerar
  något som en senare minor-version lagt till än utkastet säger (SPEC-4.3.4). Annars svarar sajten
  422 och signerar ingenting. `vy-serve` tar `vy-runtime` utan motorn (`wasmtime`). `vy-bygg check`
  skriver sin dom till `out/verdict.json`, som läses som allt bygget lämnar, i stället för en rad ur
  blandad utdata. Kvar står hotanalysens punkt 8: en tjänst som tagits över kan lämna en elak men
  giltig modul.
- **Fynd 3:** `vy-dev --remote` följer inga symboliska länkar. Varje led på vägen till en fil prövas
  med `symlink_metadata`, och en länk vägras med sitt namn, under `src/`, under `res/`, för
  manifestet och för resurserna utkastet namnger; en resurs vars sökväg leder ut ur projektet läses
  aldrig.
- **Fynd 4:** stegen hos Railway (sist i filen) sätter hälsokontrollen och omstartsregeln i båda
  tjänsternas inställningar, säger att ändringar väntar tills ägaren trycker **Deploy**, och vad som
  gäller om den första driftsättningen byggde fel Dockerfile. Kommentaren i `railway.toml` är rättad.
- **Fynd 5:** ett konto har en tur åt gången (`Bygg::take_turn`), från att nyckeln och gränserna
  prövats tills bygget köas eller vägras, så att det håller högst en av de fyra platserna för kroppar
  som läses; varje tur räknas mot timmen och dygnet, vad som än blir av den.
- **Fynd 6:** en nyckels senaste användning skrivs högst en gång i minuten, och `vy-dev` frågar en
  gång i sekunden och efter en halv minut var tredje.
- **Fynd 7:** kvar som en känd gräns: `clone` och `clone3` med flaggor för nya namnrymder filtreras
  inte; montering, `unshare`, `setns` och nätet är stängda.
- **Fynd 8:** `VY_BYGG_DEV=1` vägras när Railways variabler är satta, och tjänsten bygger
  referenssida 0 som byggets uid när den startar och skriver det i loggen; går det inte bygger den
  inget. landlock är fortfarande valfritt; raden `landlock:` i loggen säger vad Railways kärna ger.
- **Fynd 9:** `vy-dev publish --remote` gör ingen ny `publish.key` åt ett konto med egen nyckel:
  saknas den säger `vy-dev` var den ska komma ifrån.

## Steg 3: vyber.se som koppling för assistenter

**Målet:** en chatt i claude.ai som bygger en sida, tittar på förhandsbilden och publicerar den, utan
någonting på människans dator utom VyberWeb. Samma server ska gå att koppla till andra assistenter som
talar MCP.

### Var

En MCP-server i `vy-serve`, på **`https://www.vyber.se/_vy/mcp`** (Streamable HTTP), som anropar steg
2:s API inifrån. Planen sade förut en egen värd, `mcp.vyber.se`, så att inloggningen aldrig delar
origin med sajten. Ägaren beslutade den 20 december 2026 en väg på sajten, med de här skälen:

- Hobby-planen har två anpassade domäner per tjänst, och båda används (`www.vyber.se` och
  `*.sidor.vyber.se`). En tredje värd är en ny tjänst eller Pro-planen.
- Det som kopplas är ingen webbsida: claude.ai:s servrar anropar vägen med en `Bearer`-token, utan
  kakor, så ingen sida på sajten kan använda den åt någon.
- Inloggningssidan (nedan) visar bara en kod och tar ingen inmatning; den är HTML utan skript, med
  `frame-ancestors 'none'`, och laddar om sig själv (`<meta http-equiv="refresh">`) tills koden är
  godkänd.

Vill ägaren ändå ha `mcp.vyber.se` är det en domän och ett byte av adress, inte av koden.

### Verktygen

| Verktyg | Gör | Läser bara |
| --- | --- | --- |
| `vy_handbook` | handboken, en del i taget (hela är 150 000 tecken, claude.ai:s tak för ett svar) och innehållsförteckningen | ja |
| `vy_new_page` | mallens filer (`src/lib.rs`, `manifest.json`) för ett namn; med `game` spelmallens (`crates/vy-serve/src/mcp/game.rs`): en lista med vad varje fil är, och med `read` texten i några av dem | ja |
| `vy_build` | bygger filerna (steg 2), väntar högst 200 s (claude.ai väntar 240 s på ett verktyg) och svarar med felen, ABI-kontrollen, storleken, budgeten och förhandsbilden som bild. Med `from` (ett av kontots jobb, eller `game:<namn>`) skickas bara det ändrade; `null` tar bort en fil | nej |
| `vy_preview` | en annan storlek, fler frames eller andra capabilities för ett byggt jobb, som bild; eller med `read` texten i några av dess källfiler | ja |
| `vy_publish` | publicerar ett byggt jobb som en sida och svarar med adressen | nej |
| `vy_pages` | kontots värd och sidor med adresser | ja |
| `vy_unpublish` | tar bort en sida | nej |

Verktyg som bara läser märks `readOnlyHint`, så att ChatGPT inte ber om bekräftelse för dem och
claude.ai kan låta dem gå direkt. Ett jobb och en sida är alltid kontots eget.

### Inloggningen

OAuth 2.1 med PKCE (S256), där `vy-serve` är både MCP-servern och auktoriseringsservern:
`/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server`, registrering
med Dynamic Client Registration och Client ID Metadata Document, `/_vy/mcp/authorize` och
`/_vy/mcp/token` (formulärkodat, roterande förnyelsetokens). Ett anrop utan token får `401` med
`WWW-Authenticate: Bearer resource_metadata="…"`.

Inget lösenord till Vy-ID skrivs i en webbläsare (W4). Därför godkänns kopplingen i VyberWeb, som en
webbläsare kopplas i W4 steg C:

1. claude.ai skickar människans webbläsare till `/_vy/mcp/authorize`. Sidan visar en kod på åtta
   tecken och "Godkänn den i VyberWeb: vy://www.vyber.se/koppla".
2. I VyberWeb öppnar människan `koppla`, skriver koden och ser vad den godkänner: "En assistent
   (claude.ai) får bygga och publicera sidor på ada.sidor.vyber.se tills du tar bort den." Intyget
   (`id_sign`) säger vem; tjänsten prövar det med sin egen `check`, som för en webbläsare.
3. Inloggningssidan ser att koden är godkänd och skickar webbläsaren tillbaka till claude.ai med en
   kod för token-utbytet.

En assistents token gäller bara verktygen ovan och bara kontots egen värd: ingen identitet, inget
`/_vy/keep/`, ingen Brev. Högst fem per konto, och de listas och tas bort på `publicera`. Ett nytt
lösenord tar bort dem, som kopplade webbläsare.

Ett enklare alternativ är att klistra in en publiceringsnyckel på inloggningssidan. Det kräver ingen
ändring i `koppla`, men en nyckel skrivs då i en webbläsare, och med förvaltad signering vore
publiceringsnyckeln ensam nog för att publicera. Förslaget är koden genom `koppla`.

### Vad claude.ai kräver, och andra assistenter

Från Anthropics dokumentation, december 2026 (planen; vad koden följer, prövat mot dokumentationen
när den byggdes, står under "Steg 3: byggt"):

- En **anpassad koppling** läggs till med serverns adress, på planerna Free (en koppling), Pro, Max,
  Ultra, Team och Enterprise; ingen granskning av Anthropic. Servern ska nås över internet på port 443, och
  Anthropics anrop kommer från `160.79.104.0/21`.
- **Transport:** Streamable HTTP (den äldre HTTP+SSE går också men fasas ut).
- **OAuth:** DCR eller CIMD, PKCE med S256, `401` med `resource_metadata` för att börja,
  återanropet `https://claude.ai/api/mcp/auth_callback` (och en loopback-adress på valfri port för
  Claude Code), svar från tokenvägen inom 10 s.
- **Svar:** text och bilder; högst omkring 150 000 tecken per svar och 240 s per verktyg.
- **ChatGPT** tar MCP-servrar med SSE eller strömmande HTTP, med OAuth (DCR eller CIMD) eller utan
  inloggning, och ber om bekräftelse för varje verktyg som inte är märkt `readOnlyHint`.
- **Claude Code**: `claude mcp add --transport http vyber https://www.vyber.se/_vy/mcp`. Där finns
  också den lokala vägen: `vy-dev` och projektets `CLAUDE.md`, utan sajten.
- En assistent utan MCP (Gemini i webbläsaren och andra) använder handboken och verktygen på den
  egna datorn, som i dag.

En plats i Anthropics katalog kräver en granskning och är ett eget beslut för ägaren; en anpassad
koppling räcker för att pröva.

### Hot, utöver steg 2:s

Hela står i `docs/reviews/hotanalys-mcp-koppling.md`, skriven när koden var byggd.

- **En token som läcker** (hos en assistent eller i en logg): räcker för att bygga och publicera på
  kontots värd, inget annat; tas bort på `publicera`; syns med senaste användning.
- **Nätfiske med koden**: samma skydd som W4 steg C (koden är kortlivad, `koppla` säger vad som
  godkänns och från vilket nätverk koden begärdes).
- **Instruktioner i det verktygen svarar**: kompilatorns fel och handboken är text som assistenten
  läser. Felen kommer ur människans egen kod; handboken är sajtens. Inget svar innehåller
  någon annans text.
- **Assistenten publicerar något människan inte ville**: `vy_publish` är inte märkt som läsande, så
  klienten frågar; sidan går att ta bort med `vy_unpublish` eller på `publicera`.

### Ordning, efter steg 2

1. MCP över Streamable HTTP i `vy-serve` med `vy_handbook`, `vy_new_page` och `vy_pages` (utan
   bygget), och OAuth med koden genom `koppla`: **byggt**, prövat hela vägen i Rust över loopback.
   Med MCP Inspector och som anpassad koppling prövar ägaren när det är på.
2. `vy_build`, `vy_preview`, `vy_publish`, `vy_unpublish` ovanpå steg 2: **byggt**.
3. Hotanalysen för kopplingen och handbokens del om den: **byggt**
   (`docs/reviews/hotanalys-mcp-koppling.md`, `docs/DEVELOPING.md` "Bygg med en assistent genom
   vyber.se").

### Vad ägaren beslutar

1. Vägen: **beslutad** den 20 december 2026, `/_vy/mcp` på sajten.
2. Inloggningen: **beslutad** den 20 december 2026, koden genom `koppla`.
3. Signeringen: **beslutad** (steg 2): sajten signerar med kontots förvaltade nyckel, och steg 3
   anropar bygget för ett konto ("Byggen för ett konto, inte för en nyckel").
4. Om kopplingen ska sökas in i Anthropics katalog senare: **inte nu** (beslut den 20 december
   2026); en anpassad koppling räcker för att pröva.

### Steg 3: byggt

Grenen `bygg-mcp`, ovanpå `bygg-server`. Vad som finns, vad testerna visar och vad som bara är
planerat.

**Koden:**

- `crates/vy-serve/src/mcp.rs`: MCP-servern på `/_vy/mcp`, JSON-RPC i båda MCP:s epoker, och
  `Site::mcp_pairing`, som svarar `webb-code` och `webb-approve` för en assistents kod.
- `crates/vy-serve/src/mcp/oauth.rs`: metadata, registrering, sidan med koden och tokenvägen.
- `crates/vy-serve/src/mcp/tools.rs`: de sju verktygen, och handboken (`docs/BYGGHANDBOK.md`,
  inbyggd i binären) i delar.
- `crates/vy-serve/src/sidor/assistants.rs`: assistenterna i kontots katalog (`assistants`, en rad
  per assistent med SHA-256 av dess tokens), och `disconnect` på `/_vy/sidor/`.
- `crates/vy-serve/src/lib.rs`: `mcp_request`, som läser ett anrops kropp i en egen tråd efter att
  `Origin` och token prövats; `/_vy/id/password` tar bort kontots assistenter.
- `crates/vy-bygg/src/template.rs`: mallens filer, delade av `vy-dev new` och `vy_new_page`.
- `modules/koppla`: en assistents kod granskas och godkänns i samma fält som en webbläsares;
  `modules/publicera`: assistenterna listas och tas bort, och en förvaltad nyckel sägs vara sajtens.

**Vägarna**, på sajtens egen värd och bara när användares sidor och byggen är på (annars 404):

| Väg | Vad |
| --- | --- |
| `POST /_vy/mcp` | ett JSON-RPC-meddelande med `Authorization: Bearer vyat_…`; `401` med `WWW-Authenticate: Bearer resource_metadata="…", scope="vy"` utan giltig token; `GET` och `DELETE` får `405` |
| `GET /.well-known/oauth-protected-resource/_vy/mcp` (och utan `/_vy/mcp`) | `resource` (`https://www.vyber.se/_vy/mcp`), `authorization_servers` (`https://www.vyber.se`), `scopes_supported` (`vy`) |
| `GET /.well-known/oauth-authorization-server` | ändpunkterna, `code_challenge_methods_supported: ["S256"]`, `token_endpoint_auth_methods_supported: ["none"]`, `authorization_response_iss_parameter_supported: true`, `client_id_metadata_document_supported: false` |
| `POST /_vy/mcp/register` | Dynamic Client Registration (JSON): ett klient-id som är det registrerade med sajtens MAC; inget sparas |
| `GET /_vy/mcp/authorize` | begäran prövas och hålls, webbläsaren skickas till `?request=<handtag>`, sidan med koden, som laddar om sig var tredje sekund och skickar webbläsaren tillbaka med `code`, `state` och `iss` när koden är godkänd |
| `POST /_vy/mcp/token` | formulär: `authorization_code` med `code_verifier`, eller `refresh_token`; svaret har `access_token` (`vyat_…`, en timme), `refresh_token` (`vyrt_…`) och `expires_in`; fel är `invalid_grant` |
| `POST /_vy/sidor/disconnect` | biljetten och assistentens id (8 byte): läget, som har assistenterna sist |

**Bygget.** `vy_build` och `vy_preview` tar kontots tur som `/_vy/bygg/build` gör
(`Bygg::take_turn` och `Bygg::queue_turn`, granskning 0149 fynd 5): ett bygge åt gången, och varje
försök räknas mot timmen och dygnet. `vy_publish` publicerar genom `Sidor::publish_built`, som
prövar modulen mot ABI:t och utkastets version innan den signeras (granskning 0149 fynd 2).

**Protokollet.** En klient som börjar med `initialize` talar 2025-11-25, 2025-06-18 eller 2025-03-26
(den äldre klientens val när det är en av dem, annars 2025-11-25), utan `Mcp-Session-Id`. En klient
som har sin version i varje begärans `_meta` talar 2026-07-28: `server/discover`, `resultType`,
`ttlMs` och `cacheScope`, och huvudena `MCP-Protocol-Version`, `Mcp-Method` och `Mcp-Name` prövas mot
kroppen (`-32020`); en version sajten inte talar får `-32022` med de den talar.

**Testerna och vad de visar** (hotanalysens numrering, `docs/reviews/hotanalys-mcp-koppling.md`):

| Test | Visar |
| --- | --- |
| `vy-serve` `tests/mcp.rs` `an_assistant_is_connected_with_a_code_and_calls_the_tools` (1, 2, 8) | hela vägen som claude.ai går den: 401 med metadatans adress, metadatan, registrering, sidan utan skript med koden, koden granskad och godkänd som `koppla` gör, koden bytt mot tokens med PKCE, verktygen i båda epokerna, ett bygge med bild, publicerat med sajtens nyckel för kontot och borttaget, förnyelse med rotation, och en ersatt förnyelsetoken som avslutar assistenten |
| `an_assistants_token_is_for_its_own_account_at_the_connector_alone` (2, 3, 5, 8) | en annan assistent når inte jobbet; ingen token på `/_vy/bygg/`; ingen publiceringsnyckel på `/_vy/mcp`; fel `Origin` 403; fel verifierare; en kod två gånger; oregistrerad adress och förfalskat klient-id utan omdirigering |
| `who_approves_how_many_and_how_they_go` (1, 2, 4, 9) | ett webbcertifikat och ett spärrat konto godkänner inget; fem och inte sex; borttagen på `publicera`, av ett nytt lösenord och av **Börja om** |
| `tokens_are_kept_hashed_and_hold_across_a_restart` (2, 10) | bara SHA-256 på disken; tokens håller efter en omstart |
| `a_loopback_client_is_called_back_on_any_port` | Claude Codes adress utan port registrerad, anropad på en annan port, visad som `localhost` |
| `a_long_token_request_is_read_apart` (6) | ett långt klient-id läses i egen tråd; en för lång kropp får 413 olast |
| `a_body_that_never_comes_holds_no_worker` (6) | kroppar som deklarerats och aldrig skickas, till tokenvägen, registreringen och `/_vy/mcp`, håller ingen av serverns arbetstrådar |
| `nothing_of_a_token_or_a_code_is_logged` (11) | binärens logg |
| `the_connector_is_off_without_builds` | 404 på varje väg utan byggen |
| `vy-serve` `mcp_tests.rs` (1, 2, 6) | tiderna: koden tio minuter, auktoriseringskoden två, åtkomsttoken en timme, den ersatta förnyelsetoken en minut, ett godkännande utan tokens en kvart; åtta koder per nätverk; fyra anrop per konto; protokollets kanter |
| `vy-serve` `mcp::oauth::tests` (3) | HMAC mot RFC 4231, PKCE mot RFC 7636, base64url, klient-id:t, redirect-adresserna, formulär |
| `vy-bygg` `tests/chain.rs` `a_page_goes_from_a_chat_through_the_connector_and_is_published` | mallen från `vy_new_page` byggd på riktigt av `vy-bygg` genom `vy_build`, med ABI-kontrollen och bilden, och publicerad med `vy_publish`, signerad av sajten |
| `koppla` `an_assistants_code_says_what_is_approved`, `publicera` `the_assistants_are_listed_and_removed` och konformansfallen `koppla-800x600@1-assistent`, `-assistent-kopplad`, `publicera-800x1000@1-assistenter` | vad sidorna säger; de tidigare fallens bilder är oförändrade |
| `vy-dev` `handbook::tests::part_one_…` | handbokens del om kopplingen håller sajtens adress och gränser |

**Vad koden följer, prövat mot dokumentationen** den 20 december 2026:

- MCP 2026-07-28 tog bort sessionerna och `initialize`, och kräver `server/discover`, versionen i
  `_meta` och huvudena `MCP-Protocol-Version`, `Mcp-Method` och `Mcp-Name`
  ([ändringarna](https://modelcontextprotocol.io/specification/2026-07-28/changelog),
  [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http),
  [versioner](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md),
  [server/discover](https://modelcontextprotocol.io/specification/2026-07-28/server/discover.md)).
  En server får tala båda epokerna, och gör det här.
- Auktoriseringen: skyddade resursens metadata med `authorization_servers`, på vägen eller roten,
  metadatan på `/.well-known/oauth-authorization-server` för en utfärdare utan väg, `resource`
  (RFC 8707), `iss` i svaret (RFC 9207), DCR utfasad till förmån för CIMD men kvar
  ([auktorisering](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/index.md),
  [upptäckt](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/authorization-server-discovery.md)).
- Claude: `401` krävs för att börja, `resource` ska vara adressen som människan skriver, Claude
  använder CIMD bara när metadatan säger både `client_id_metadata_document_supported: true` och
  `"none"` och faller annars tillbaka på DCR, PKCE med S256, återanropet
  `https://claude.ai/api/mcp/auth_callback` och för Claude Code en loopback-adress på valfri port
  (`localhost` och `127.0.0.1`), tokenvägen formulärkodad och svar inom 10 s (förnyelse 30 s),
  roterande förnyelsetokens med `invalid_grant`, förnyelse vid 401 och fem minuter före slutet,
  anropen från `160.79.104.0/21`
  ([autentisering](https://claude.com/docs/connectors/building/authentication.md)). Svar högst
  omkring 150 000 tecken och 240 s per verktyg i claude.ai, 25 000 token i Claude Code; text och
  bilder; Claude följer auktoriseringen i 2025-03-26, 2025-06-18 och 2025-11-25
  ([bygga en server](https://claude.com/docs/connectors/building.md)). En anpassad koppling läggs
  till under **Customize > Connectors** på Free (en), Pro, Max och Ultra, av en ägare på Team och
  Enterprise ([lägga till](https://claude.com/docs/connectors/custom/add-unlisted.md)).
- ChatGPT: egna MCP-servrar med SSE eller strömmande HTTP, OAuth med CIMD och DCR, och bekräftelse
  för varje verktyg utan `readOnlyHint`
  ([Developer mode](https://developers.openai.com/api/docs/guides/developer-mode.md)).
- Claude Code: `claude mcp add --transport http <namn> <adress>`, inloggning med `/mcp`
  ([MCP i Claude Code](https://code.claude.com/docs/en/mcp.md)).

**Beroenden:** inga nya crates i `Cargo.lock`. HMAC-SHA-256, base64url, formulären och JSON-RPC
är egen kod på den SHA-256 (`vy_manifest::Hash`), base64 (`vy_bygg::wire`) och `serde_json` som
`vy-serve` redan har; ingen del är över 200 rader.

**Skiljer sig från planen:**

- Koden godkänns genom `koppla`s egna anrop (`webb-code`, `webb-approve`), som `vy-serve` svarar
  för en assistents kod, i stället för en ny väg: sidan behöver inte fråga om kopplingen är på, och
  en webbläsares kod går som förut. En kod är åtta tecken ur samma alfabet som en webbläsares.
- `koppla` visar värden som koden skickas till (redirect-adressens), inte klientens namn, som vem
  som helst kan registrera.
- Registreringen sparar ingenting (klient-id:t bär det registrerade under sajtens MAC), så att DCR
  inte fyller volymen hur många registreringar Claude än gör.
- CIMD är inte byggt (se nedan).
- Assistentens token gäller en timme; förnyelsetoken gäller tills assistenten tas bort.
- `vy_preview` med en annan storlek bygger om (ett nytt jobb), som steg 2 sade.
- `vy_build` svarar med JSON i ett stycke, utan SSE och förlopp: claude.ai väntar 240 s, och ett
  bygge som inte är klart efter 200 s väntas på med `vy_preview`.
- `publicera` säger när kontots nyckel är sajtens (flaggan 4), som steg 2 lämnade som planerat.

**Bara planerat:**

- Client ID Metadata Documents: sajten skulle hämta en adress som klienten väljer (en ny väg ut på
  nätet, skydd mot SSRF, `ureq` i binären). Claude och ChatGPT faller tillbaka på DCR.
- En återkallelseväg (RFC 7009); en assistent tas bort på `publicera`.
- Att pröva med MCP Inspector, claude.ai, ChatGPT och Claude Code mot den riktiga sajten: görs av
  ägaren när steg 2 är på (nedan). ChatGPT är inte prövat alls.
- En plats i Anthropics katalog: inte nu.

### Steg 3: att koppla en assistent

Kopplingen är på när steg 2 är det: `vy-serve` säger i sin logg `mcp: assistants connect at
https://www.vyber.se/_vy/mcp`. Ingen ny variabel, ingen ny tjänst, inget i DNS.

**Kontroll först**, i en terminal: `curl https://www.vyber.se/.well-known/oauth-protected-resource/_vy/mcp`
ska svara med `"resource":"https://www.vyber.se/_vy/mcp"`, och
`curl -si -X POST https://www.vyber.se/_vy/mcp` med `401` och `WWW-Authenticate: Bearer
resource_metadata=…`. Svarar den 404 är steg 2 inte på.

**I claude.ai:**

1. Öppna **Customize > Connectors** (claude.ai/customize/connectors) och tryck **Add custom
   connector**.
2. Skriv namnet `Vy` och adressen `https://www.vyber.se/_vy/mcp`. Låt OAuth Client ID och Secret
   under **Advanced settings** vara tomma: Claude registrerar sig själv. Tryck **Add**.
3. Tryck **Connect** på kopplingen. En sida på vyber.se öppnas med en kod på åtta tecken.
4. Öppna `vy://www.vyber.se/koppla` i VyberWeb, skriv koden och tryck **Granska koden**. Sidan ska
   säga "En assistent (claude.ai) får bygga och publicera sidor på <ditt namn>.sidor.vyber.se tills
   du tar bort den". Tryck **Godkänn**, och svara Tillåt i klientens rad.
5. Sidan i webbläsaren går vidare av sig själv, och claude.ai säger att kopplingen är klar. I en
   chatt slås den på under **+**, **Connectors**. Be om en sida: "Bygg en Vy-sida som räknar ned
   till jul, visa mig bilden och publicera den som jul."
6. `vy://www.vyber.se/publicera` visar assistenten under **Assistenter**, och tar bort den.


## Smedjan: figurer och platser ur ett recept

Den som bygger genom en assistent har ingen dator med filer och ingen bildtjänst, så en egen figur har
varit det som saknats. **Smedjan** ger den: assistenten skriver ett recept, en text på en sida, och får
en figur med kläder, ansikte och rörelser, eller en plats med mark, träd, gräs, vatten och ljus,
färdig i sidans utkast. Assistenten ser aldrig filerna och aldrig koden som gör dem.

```text
assistenten  --recept-->  vy-serve  --recept, nyckel-->  smedjan (privat nät)
assistenten  <--bild, utkastets id--  vy-serve  <--filer, bild--  smedjan
assistenten  --from: utkastet-->  vy_build  -->  vy-bygg
```

| Verktyg | Gör | Bara läser |
| --- | --- | --- |
| `vy_recipe_guide` | hur ett recept skrivs: början med listan, handboken för figurer, den för platser, och hur en sida använder det smidda (`crates/vy-serve/src/mcp/smedja.md`); `recipe` ger ett färdigt recept att ändra | ja |
| `vy_smith` | smider receptet. `sketch: true` ger bara en bild i lera, på sekunder. Annars läggs filerna i ett utkast: en ny sida (`page`) eller en man har (`from`). Är receptet fel: raden, och vad man kan skriva i stället | nej |

**Utkastet** är ett jobb som ingen har byggt: `vy_build` börjar från det, `vy_preview` läser dess källkod,
och `vy_publish` vägrar det. I det ligger filerna under `res/`, deras rader i `manifest.json`, `src/forged.rs`
som säger vad varje nummer är, och `res/forged.json` som gör att nästa sak kan läggas till. En ny sida
börjar som `crates/vy-place/examples/stage`: figurerna går omkring på platsen, den första styrs, och de
andra vänder sig och hälsar när den kommer.

**Gränserna:** ett recept åt gången per konto, 20 i timmen och 100 om dygnet, räknade för sig och med
proven medräknade; högst åtta väntar; högst 32 KiB; högst fyra utkast per konto, i en halvtimme. Smedjan
gör en sak åt gången, och samma recept en gång till svaras ur dess lager.

**Vad det tar**, mätt den 1 januari 2027 på en delad maskin med två kärnor: ett prov av en figur 15 till 40
sekunder, av en plats 2; en figur 3,5 till 4,5 minuter, en liten plats 1 till 2,5; högst 450 MB minne. En figur
väger 1,7 till 2 MB och en liten plats omkring 4, av de 8 som en sida får ha.

**Det är av** tills sajten har både `VY_SMEDJA_URL` (`http://<värd>:<port>` på det privata nätet) och
`VY_SMEDJA_KEY` (minst 32 tecken, samma som tjänsten har), och byggen är på. Då finns verktygen inte i
listan. Byggtjänstens sandlåda har `vy-place` med, och en sida som nämner den får den som beroende.

Hotanalysen: `docs/reviews/hotanalys-smedjan.md`.

## Öppna frågor

1. Egen domän för användares sidor i stället för `sidor.vyber.se` (avsnittet om origin).
2. Spärrade konton: beslutat (Moderering ovan); kvar är om filerna ska tas bort av sig själva efter
   en tid.
3. Steg 2: beslutat den 20 december 2026 (en egen tjänst, inga crates utöver SDK:t, varje konto
   med en publiceringsnyckel).
4. Steg 2 och 3: beslutat, förvaltad signeringsnyckel per konto; ett konto med egen nyckel behåller
   den.
5. Steg 3: beslutat, vägen på sajten och inloggningen genom `koppla`.
6. SDK:t på crates.io, så att det första bygget hos en utomstående inte hämtar hela repot.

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

## Steg 2 hos Railway: vad ägaren gör

Byggtjänsten är en ny ruta i samma projekt som sajten. Den får ingen adress på internet och inga
hemligheter; bara sajten når den, inne i Railway. Sajtens bild vet redan vad den heter
(`VY_SIDOR_BROWSER=1` och `VY_BYGG_URL=http://vy-bygg.railway.internal:8080` i `Dockerfile`), så steg 10
behövs bara om tjänsten heter något annat. Tills den finns säger `/bygg` att byggtjänsten inte är igång.

**Två saker att veta först.**

- **Ändringar väntar tills du trycker Deploy.** Det mesta du ändrar hos Railway (variabler,
  inställningar, en ny tjänst) läggs som väntande ändringar. Högst upp på projektets sida står då en
  rad om att det finns ändringar. Ingenting av dem gäller förrän du trycker **Details** på den raden
  och sedan **Deploy**; då startar de tjänster som berörs om. Bara ändringar under **Networking**
  gäller direkt.
- **Filen `railway.toml` i repot slutar gälla.** Railway läser den inte för nya tjänster, och från
  den 1 januari 2027 inte alls. Sajtens hälsokontroll och omstartsregel står där i dag. Därför
  skriver du in dem i varje tjänsts egna inställningar nedan, sajtens också.

Gör så här, i den här ordningen.

1. **Öppna projektet** hos Railway där sajten www.vyber.se finns.
2. **Sajtens hälsokontroll och omstartsregel, i sajtens inställningar.** Klicka på sajtens ruta (den
   som har www.vyber.se), välj **Settings** och gå ned till **Deploy**. Fyll i samma värden som står
   i `railway.toml` i dag:
   - **Healthcheck Path**: `/hello`
   - **Healthcheck Timeout**: `60`
   - **Restart Policy**: **On Failure**, med **Max Retries** (antal försök): `3`
3. **Lägg till en ny tjänst ur samma repo:** tryck **+ Create** (på vissa skärmar **+ New**), välj
   **GitHub Repo** och samma repo som sajten, `hammandevab/vy`. En ny ruta dyker upp bredvid
   sajtens.
4. **Ge den namnet `vy-bygg`:** klicka på den nya rutan, välj **Settings**, och skriv `vy-bygg` som
   tjänstens namn högst upp. Namnet blir dess adress inne i Railway.
5. **Ingen adress på internet:** längre ned under **Settings**, under **Networking**: tryck **inte**
   på **Generate Domain**. Står det redan en adress under **Public Networking**, ta bort den. Under
   **Private Networking** ska det stå `vy-bygg.railway.internal`; står där något annat, ändra det
   till det.
6. **Samma gren som sajten:** under **Settings**, **Source**: samma gren som sajtens tjänst (`main`).
7. **Hälsokontroll, omstartsregel och tak för `vy-bygg`:** under **Settings**, **Deploy**:
   - **Healthcheck Path**: `/hello`
   - **Healthcheck Timeout**: `60`
   - **Restart Policy**: **On Failure**, med **Max Retries**: `3`
   - **Resource Limits** (finns rutan): 2 vCPU och 3 GB minne.
8. **Två variabler:** välj fliken **Variables** på `vy-bygg`, tryck **New Variable** och lägg in,
   en i taget:
   - `RAILWAY_DOCKERFILE_PATH` med värdet `Dockerfile.bygg`
   - `PORT` med värdet `8080`

   Inga andra variabler, och ingen volym. Sätt aldrig `VY_BYGG_DEV` här: den är till för en
   utvecklares dator, och tjänsten vägrar att bygga om den ser den hos Railway.
9. **Driftsätt:** tryck **Details** på raden om väntande ändringar högst upp, se att ändringarna i
   steg 2–8 står där, och tryck **Deploy**. Sajten startar om med samma bild som förut. Det första
   bygget av `vy-bygg` tar 10–20 minuter. Under `vy-bygg`, **Deployments**, **View Logs**, **Deploy
   Logs**, ska det sedan stå ungefär:

   ```
   vy-bygg: seccomp: on (no sockets but AF_UNIX)
   vy-bygg: landlock: on (ABI 6)
   vy-bygg: uid: on (61000:61000)
   vy-bygg: selftest: reference page 0 built, checked and drawn in 2.1 s
   vy-bygg 0.8.0: builds against vy-sdk <commit>, one at a time
   vy-bygg: listening on port 8080
   ```

   `landlock: OFF: …` går bra: tjänsten bygger ändå, med de andra lagren. Raden `selftest` betyder
   att tjänsten har byggt en sida på riktigt, som byggets egen användare, innan den tar emot någon.
   Står det `vy-bygg: does NOT build: …` bygger den ingenting; skicka raden till samordnaren. Visar
   **Build Logs** att den byggde `Dockerfile` i stället för `Dockerfile.bygg` är variabeln i steg 8
   felstavad, eller så startade den första driftsättningen innan variabeln fanns. Rätta variabeln
   om den är fel, och välj sedan **Redeploy** i menyn (de tre prickarna) på den senaste
   driftsättningen under **Deployments**.
10. **(Bara om den inte heter `vy-bygg`.) Säg till sajten var tjänsten finns:** klicka på sajtens ruta, fliken **Variables**, **New
    Variable**: `VY_BYGG_URL` med värdet `http://vy-bygg.railway.internal:8080`. Tryck **Details**
    och **Deploy** på raden högst upp. Sajten startar om, och i dess **Deploy Logs** ska det stå
    `bygg: pages are built on the site by the build service at
    http://vy-bygg.railway.internal:8080`. Står det `bygg: NO builds on the site: builds need users'
    pages …` är `VY_SIDOR_ZONE` inte satt än.

**Kontroll efteråt:**

- I en terminal: `curl https://www.vyber.se/_vy/bygg/` ska inom en minut ge
  `{"on":true,"service":{"ready":true,"sdk":"<commit>"},"queue":0}`. `"ready":false` har en rad
  `"said"` som säger varför; `404` betyder att sajten inte har `VY_BYGG_URL` (steg 10) eller inte
  tar emot användares sidor.
- I ett projekt, med en publiceringsnyckel sparad (`vy-dev publish --save-key`):
  `vy-dev build --remote` ska skriva `built on https://www.vyber.se in … s, against vy-sdk …`, och
  `vy-dev publish --remote` sluta med `published: vy://<namn>.sidor.vyber.se/<sida>`.
- Under sajtens och `vy-bygg`s **Settings**, **Deploy**, står `/hello`, `60`, **On Failure** och `3`
  kvar efter driftsättningen.

**Att stänga av:** ta bort variabeln `VY_BYGG_URL` från sajten och tryck **Details** och **Deploy**
(då svarar `/_vy/bygg/` 404), och ta bort `vy-bygg`-rutan om den inte ska finnas kvar. Sidor som
redan är publicerade ligger kvar.

**Bra att veta:**

- Varje gång något läggs på `main` byggs båda tjänsterna om; byggtjänstens bild tar längre tid än
  sajtens. Sajten fungerar under tiden, men bygger inga sidor medan `vy-bygg` startar om.
- `railway.toml` anger inte längre vilken Dockerfile som byggs: sajten bygger `Dockerfile`, som är
  standard, och `vy-bygg` `Dockerfile.bygg` genom sin variabel. Hälsokontrollen och omstartsregeln
  står kvar i filen så länge Railway läser den för sajten, med samma värden som i steg 2; när den
  inte läses längre gäller det som står i inställningarna.

## I webbläsaren

`VY_SIDOR_BROWSER=1` (`--sidor-browser`) visar användares sidor på sajten själv, i webbvisningen
(SPEC-7.2.13). Då behövs inget i DNS:

| Adress | Vad |
| --- | --- |
| `/~ada/` | Adas sidor, som en lista |
| `/~ada/spel` | sidan, körd i webbläsaren; i raden ovanför står "av ada" |
| `/~ada/spel?om` | sidans text, var den öppnas och ett formulär för att anmäla den |
| `/~ada/_vy/<hash>`, `/~ada/.well-known/vy-key` | sidans filer och Adas nyckel, för webbvisningen |

**Varför det går här och inte i VyberWeb.** "Varför inte en sökväg på www.vyber.se" ovan gäller klienten:
där är en sida sin origin. I webbvisningen är det sajtens egen kod som avgör vad en sida får, och den ger
en användares sida ingenting av sajtens: inget nät, ingen identitet, och ett eget lager per konto. Sidans
program är WebAssembly och når bara det webbvisningen räcker det. Det som blir kvar är att sidan ritar på
www.vyber.se: den kan rita något som liknar en inloggning, men den har inget nät att skicka det någon
skriver med, och raden ovanför säger vem som har gjort den.

**Vad en användares sida inte kan än:** ha flera spelare (rum är sajtens egna), eller spara på sajten.
Den sparar i besökarens webbläsare.

**Anmälningar** skrivs i sajtens logg (`sidor: REPORTED …`) och i `reports.log` bredvid kontona, högst 60 i
timmen. `VY_SIDOR_BLOCKED=<namn>` hos Railway tar ned ett kontos sidor, som förut.

## En länk och en nyckel

`/bygg` är sidan för den som vill bygga. Koden är `tools/webb-prov/web/bygg.mjs`, och på servern
`crates/vy-serve/src/connect.rs`.

1. Logga in med Vy-ID (`docs/identitet/README.md`, "I webbläsaren").
2. **I Claude:** klistra in länken, `https://www.vyber.se/_vy/mcp`, som en anpassad koppling. Claude öppnar
   sajten, som frågar "Koppla Claude?". Ett tryck på Tillåt räcker; ingen kod skrivs av. Den som är
   inloggad i VyberWeb och inte i webbläsaren kan fortfarande godkänna med koden på `koppla`.
3. **I Claude Code**, och annat som tar en nyckel: "Hämta min nyckel" ger en rad att köra, med länken och
   nyckeln (`vybk_…`) i. Nyckeln visas en gång, gäller i ett år och öppnar det en godkänd assistent får
   göra och ingenting annat. Servern har bara dess SHA-256.
4. Be om en sida. `vy_publish` svarar med adressen som fungerar i webbläsaren.

Att godkänna en assistent eller göra en nyckel kräver en inloggning alldeles nyss (en minut, eller tio för ett konto utan passnyckel). Kontot
har högst fem assistenter och nycklar tillsammans, och `/bygg` visar och tar bort dem. Hoten står i
`docs/reviews/hotanalys-lank-och-nyckel.md`.
