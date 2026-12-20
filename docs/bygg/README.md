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

Steg 1 är byggt (sist, "Byggt"). Steg 2 och 3 står i detalj efter steg 1, med det ägaren behöver
besluta innan de byggs, och "Kedjan för utomstående" säger vad grenen `bygg-kedjan` har gjort för
den som bygger utan Vy:s källkod.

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

## Kedjan för utomstående (grenen `bygg-kedjan`)

Ägaren, genom samordnaren den 20 december 2026: "Jag vill att hela kedjan för externa att bygga
vyber appar ska vara klar, ha alla api:er på plats och att allt funkar." Grenen gör det i tre delar;
steg 1 ovan är grunden.

| | Del | Läge |
| --- | --- | --- |
| A | Verktygen utan att bygga Vy: `vy-dev new` pinnar `vy-sdk` på commiten `vy-dev` byggdes av, provbygget för Windows har `vy-dev.exe` och `vy-cli.exe`, och handboken säger hur man kommer igång på Windows och publicerar på vyber.se | byggt |
| B | Steg 2, byggservern | planen nedan; väntar på ägaren |
| C | Steg 3, kopplingen för assistenter | planen nedan; väntar på B och på ägaren |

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

### Var den kör

En **egen tjänst hos Railway**, `vy-bygg`, i samma projekt som sajten, byggd ur en egen
`Dockerfile.bygg` i repot, **utan publik domän**: den nås bara över Railways privata nät
(`http://vy-bygg.railway.internal:8080`), och bara från `vy-serve`. Allt användare och assistenter
anropar finns på www.vyber.se, i `vy-serve`, som prövar nyckeln, håller kön och kvoterna och
skickar vidare.

Varför inte i `vy-serve`s tjänst:

- **Volymen.** `/data` har ID-tjänstens nyckel, zonens nyckel, kontona, Brevs köer och
  webbutfärdarens nyckel i miljön. En kompilator läser filer åt den kod den kompilerar
  (`include_bytes!`, `include_str!`, `#[path]`, `env!`), och en sida kan be den läsa vad som helst
  processen når och lägga det i modulen eller i ett felmeddelande.
- **Processorn.** Ett bygge tar en processor i några sekunder till ett par minuter. Arenas rum
  delar processor med sajten och märker det.
- **Bilden.** Sajten är en statisk binär i en tom bild (`FROM scratch`). En byggtjänst behöver Rust
  med wasm-målet: omkring 1–1,5 GB.

**Byggtjänsten har ingen hemlighet**: ingen nyckel, ingen volym, inga variabler utom porten. Det
ett bygge kan läsa ut är verktygskedjan, SDK:t och bilden, som alla är publika, och sina egna
filer. Konton, nycklar, kvoter, signering och publicering finns bara i `vy-serve`.

### Vad den tar emot

Inte ett Cargo-projekt, utan sidans filer:

- `src/**/*.rs` (högst 64 filer, sammanlagt 1 MiB), `manifest.json`, och resurserna manifestet
  namnger (sammanlagt högst 8 MiB, paketets gräns i steg 1).
- Ingenting annat: ingen `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/` eller `rust-toolchain`.
  En sökväg är `a`–`z`, `0`–`9`, `_`, `-`, `.` och `/`, utan `..`, utan inledande `/`, inte
  längre än 128 tecken; ingen länk och inget annat än vanliga filer.
- Tjänsten skriver själv `Cargo.toml` (mallens, `crate-type = ["cdylib"]` och mallens
  `[profile.release]`) med `vy-sdk` som sökväg till SDK:t i bilden, och `Cargo.lock`. Projektets
  egen pin (`rev`) läses inte: SDK:t är det tjänsten byggdes med, och svaret säger vilken commit.
- **Inga andra crates** i första versionen. En lista över tillåtna crates är ägarens beslut:
  förslaget är ingen alls till att börja med, och sedan bara crates utan `build.rs` och utan
  proc-makron, vendrade i bilden (`cargo vendor`), granskade och med en pinnad version.

### Sandlådan, lager för lager

1. **Ingen kod körs under bygget utom verktygskedjans.** Tjänsten skriver `Cargo.toml`, så sidan
   kan inte ha byggskript eller proc-makron, och `vy-sdk` och `vy-abi` har inga (ett test i repot
   håller det). Det som körs är `cargo`, `rustc` och `rust-lld` ur bilden.
2. **Ingen konfiguration utifrån.** `cargo build --release --offline --frozen --target
   wasm32-unknown-unknown`, med `CARGO_HOME` och arbetskatalog som tjänsten gör för varje bygge,
   under en katalog utan `.cargo/` ovanför, och med en tom miljö (bara `PATH`, `HOME`,
   `CARGO_HOME`, `RUSTUP_HOME`, `RUSTUP_TOOLCHAIN`, `CARGO_TARGET_DIR` och `TMPDIR` i
   arbetskatalogen): `env!` och `option_env!` når ingenting. `--remap-path-prefix` gör att inga
   sökvägar i tjänsten syns i felen.
3. **En användare utan rättigheter.** Bygget körs som en egen uid som bara äger arbetskatalogen,
   med `no_new_privs`, så det når inte tjänstens egna filer eller `/proc` för tjänstens process.
4. **Inget nät.** Ett seccomp-filter vägrar `socket` för `AF_INET`, `AF_INET6` och `AF_NETLINK`,
   och `ptrace`, för bygget och allt det startar. Nätet behövs inte (`--offline`), så filtret gäller
   bara om lager 1 skulle brista.
5. **Bara de egna filerna.** Landlock (Linux 5.13 och senare) ger läsning av verktygskedjan, SDK:t
   och arbetskatalogen och skrivning bara av arbetskatalogen. Om Railways kärna inte ger landlock
   säger tjänsten det i loggen när den startar, och lager 3 och tjänstens tomhet på hemligheter får
   bära. Seccomp och uid är krav: utan dem vägrar tjänsten att bygga (självprov vid start). Vilka
   lager Railway ger vet ingen förrän tjänsten har startat där en gång.
6. **Tak.** Per bygge: `RLIMIT_CPU` 120 s, väggklocka 180 s (hela processgruppen dödas),
   `RLIMIT_AS` 3 GiB per process, `RLIMIT_FSIZE` 256 MiB, `RLIMIT_NPROC` 64, arbetskatalogen högst
   1 GiB; kompilatorns utdata tillbaka högst 64 KiB. Arbetskatalogen tas bort efter varje bygge.
7. **Ett bygge åt gången** i tjänsten. Fler samtidigt är fler repliker hos Railway, inte fler
   trådar.
8. **Förhandsbilden** ritas av `vy-cli render` i en egen process under samma lager: modulen körs i
   `vy-runtime` som i klienten, med budget och minnestak, utan nät och utan lagring, efter
   `check-abi`.

**Snabbt:** SDK:t är förbyggt för wasm32 i bilden, och varje bygge får en kopia av den
målkatalogen, så bara sidans egen crate kompileras. Mallens sida byggs på några sekunder; en stor
sida på upp till en minut.

### API:t, på www.vyber.se

Det `vy-dev` och steg 3 anropar. JSON, eftersom en assistent ger filerna som JSON och ett format
räcker för båda (`serde_json` finns redan i trädet genom `vy-dev`; ingen ny crate). Nyckeln är
publiceringsnyckeln från steg 1, i `Authorization: Bearer vypk_…`, aldrig i adressen och aldrig i
loggen.

| Väg | Med | Svar |
| --- | --- | --- |
| `POST /_vy/bygg/build` | `{"version": 1, "files": {"src/lib.rs": "…", "manifest.json": "…", "bilder/a.png": {"base64": "…"}}}` | `202 {"job": "<id>", "queue": n}`; `429` när kontot redan bygger eller timmens kvot är slut; `503` när kön är full |
| `GET /_vy/bygg/job/<id>` | – | `{"state": "queued" \| "building" \| "failed" \| "built", "sdk": "<commit>", "log": "…", "abi": "ABI 1.0: OK", "size": n, "budget": "…", "module": "<sha256>"}` |
| `GET /_vy/bygg/job/<id>/preview.png?size=800x600&frames=30&grant=ime` | – | förhandsbilden, högst 100 KB (en assistent ser den) |
| `GET /_vy/bygg/job/<id>/module.wasm` | – | modulen |
| `POST /_vy/bygg/job/<id>/publish` | `{"page": "<sida>"}` | sidans `vy://`-adress, efter beslutet om signering nedan |

Ett jobb tillhör kontot bakom nyckeln och ingen annan; resultatet glöms efter 30 minuter. Utan
`VY_BYGG_URL` svarar allt under `/_vy/bygg/` 404, som steg 1 utan zonen.

`vy-dev` får `vy-dev build --remote` (bygget på sajten, modulen och bilden tillbaka, utan Rust) och
`vy-dev publish --remote` (som `publish`, med modulen från sajten, signerad med `publish.key` på
den egna datorn). Det behöver inget nytt beslut: signeringen är densamma som i steg 1.

### Vem signerar det som byggs på sajten

`vy-dev publish --remote` signerar på den egna datorn, som i steg 1. Men en assistent i en chatt
(steg 3) har ingen dator och ingen `publish.key`. Tre vägar:

| | Förvaltad nyckel | VyberWeb signerar | Bara `vy-dev` |
| --- | --- | --- | --- |
| Hur | sajten håller en signeringsnyckel per konto som valt det, i `/data/sidor`, och signerar det byggservern byggt | `publicera` ber klienten signera paketet med en nyckel i plånboken | inget publiceras från sajten; steg 3 ger modulen och bilden, och människan kör `vy-dev publish --remote` |
| Ny ABI eller capability | nej | ja: en import och en hotanalys | nej |
| Vem går i god för sidan | sajten, för konton som valt det | användaren | användaren |
| Ett intrång i servern | kan signera nya versioner av de kontonas sidor, också för dem som har pinnat nyckeln | kan inte | kan inte |
| En stulen publiceringsnyckel | räcker då för att lägga ut (i dag inte) | räcker inte | räcker inte |

**Förslag:** förvaltad nyckel, som ett uttryckligt val på `publicera` ("Låt sajten signera mina
sidor"), med en egen sorts nyckel för assistenter (steg 3) i stället för publiceringsnyckeln, så att
en publiceringsnyckel som läcker fortfarande inte räcker. Ett konto har en signeringsnyckel: att
byta mellan egen och förvaltad kostar som "Börja om" (de som har besökt sidorna ser dem utan
rättigheter). Det är ägarens beslut.

### Gränser, i `vy-serve`

| | Gräns |
| --- | --- |
| Ett bygge | filerna högst 1 MiB källkod och 8 MiB resurser, 120 s processor, 180 s väggklocka |
| Per konto | ett bygge åt gången, 20 i timmen, 100 om dygnet |
| Kön | högst 16 som väntar; sedan `503` |
| Resultat | 30 minuter, högst 64 i minnet |
| Spärrade konton | inga byggen (`VY_SIDOR_BLOCKED` gäller som i steg 1) |

### Vad det kostar hos Railway

Railway tar betalt för det som används, i december 2026: 20 USD per vCPU-månad (0,000463 per
minut), 10 USD per GB minne och månad (0,000231 per GB-minut), 0,05 USD per GB ut. Hobby-planen
kostar 5 USD i månaden med 5 USD användning inräknad, för alla tjänster tillsammans; en tjänst får
upp till 48 vCPU och 48 GB, och en bild upp till 100 GB.

- **När ingen bygger:** en liten server i väntan, omkring 30–50 MB minne: 0,3–0,5 USD i månaden.
- **Ett bygge:** mallens sida några processorsekunder, en stor sida upp till två minuter, med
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
- **Nätet**: `--offline`, seccomp, och ingen publik domän för tjänsten.
- **Att hålla eller fylla tjänsten**: taken, en åt gången, kön och kvoterna i `vy-serve`.
- **En annans bygge**: ett åt gången, katalogen bort efteråt, jobbet bundet till kontot.
- **Modulen**: körs bara i `vy-runtime`, som i klienten, och publiceras bara som i steg 1.

### Ordning, när ägaren har sagt ja

1. `crates/vy-bygg`: filerna till en crate, sandlådan och bygget (`cargo`, `check-abi`, `render`),
   med tester: varje sorts fil som vägras, ett bygge som försöker läsa `/etc/hostname`, `env!`,
   en socket, en oändlig konstant och en jättefil, och mallen som byggs.
2. `Dockerfile.bygg` och tjänstens självprov.
3. `vy-serve`: `/_vy/bygg/`, kön, kvoterna och resultaten, med tester end to end mot `vy-bygg` på
   loopback.
4. `vy-dev build --remote` och `vy-dev publish --remote`.
5. Publicering från sajten, efter beslutet om signering.

### Vad ägaren beslutar och gör

Beslut, innan något av det byggs:

1. **En andra tjänst hos Railway**, `vy-bygg`, för 1–3 USD i månaden vid måttlig användning (ovan).
   Utan den byggs inget av steg 2: allt annat än en egen tjänst bär hemligheter eller Arenas rum.
2. **Vem signerar** det som byggs på sajten (tabellen ovan). Steg 2 med `vy-dev publish --remote`
   behöver inget beslut; steg 3 behöver det.
3. **Tillåtna crates** utöver `vy-sdk`: förslaget är inga.
4. **Vilka som får bygga**: förslaget är varje konto som har en publiceringsnyckel, med kvoterna
   ovan.

Det ägaren klickar, när koden finns: en ny tjänst från samma repo hos Railway med variabeln
`RAILWAY_DOCKERFILE_PATH=Dockerfile.bygg`, utan att skapa en domän för den, med taket i
inställningarna; och variabeln `VY_BYGG_URL=http://vy-bygg.railway.internal:8080` på sajtens
tjänst.

## Steg 3: vyber.se som koppling för assistenter

**Målet:** en chatt i claude.ai som bygger en sida, tittar på förhandsbilden och publicerar den, utan
någonting på människans dator utom VyberWeb. Samma server ska gå att koppla till andra assistenter som
talar MCP.

### Var

En MCP-server i `vy-serve`, på **`https://www.vyber.se/_vy/mcp`** (Streamable HTTP), som anropar steg
2:s API inifrån. Planen sade förut en egen värd, `mcp.vyber.se`, så att inloggningen aldrig delar
origin med sajten. Förslaget nu är en väg på sajten:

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
| `vy_new_page` | mallens filer (`src/lib.rs`, `manifest.json`) för ett namn | ja |
| `vy_build` | bygger filerna (steg 2), väntar högst 200 s (claude.ai väntar 240 s på ett verktyg) och svarar med felen, ABI-kontrollen, storleken, budgeten och förhandsbilden som bild | nej |
| `vy_preview` | en annan storlek, fler frames eller andra capabilities för ett byggt jobb, som bild | ja |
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

Från Anthropics dokumentation, december 2026:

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
   bygget), och OAuth med koden genom `koppla`; prövat med MCP Inspector och som anpassad koppling.
2. `vy_build`, `vy_preview`, `vy_publish`, `vy_unpublish` ovanpå steg 2.
3. Hotanalysen för kopplingen och handbokens del om den.

### Vad ägaren beslutar

1. Vägen på sajten (`/_vy/mcp`) eller en egen värd.
2. Inloggningen: koden genom `koppla` (förslaget) eller en publiceringsnyckel på inloggningssidan.
3. Signeringen (steg 2): steg 3 kan inte publicera utan den.
4. Om kopplingen ska sökas in i Anthropics katalog senare.

## Öppna frågor

1. Egen domän för användares sidor i stället för `sidor.vyber.se` (avsnittet om origin).
2. Spärrade konton: beslutat (Moderering ovan); kvar är om filerna ska tas bort av sig själva efter
   en tid.
3. Steg 2: en egen tjänst hos Railway, tillåtna crates och vilka som får bygga.
4. Steg 2 och 3: förvaltad signeringsnyckel, VyberWeb som signerar, eller bara `vy-dev`.
5. Steg 3: vägen på sajten eller en egen värd, och inloggningen genom `koppla`.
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
