# Tassar på servern före frysningen

Skrivet av byggagenten den 4 december 2026.

## Vad ägaren bestämde

Ägaren bad om att få Tassar på den publika servern, för att prova spelet så som en Vy-sida
hämtas på riktigt: över HTTPS, som ett signerat paket. Tassar kräver ABI 1.1 (3D-lagret, SPEC
bilaga D), som inte är fryst och som ingen släppt klient har. Fram till nu hoppade
`tools/publish_site.sh` över varje sida som kräver mer än 1.0.

Ingen klient är släppt, och ingenting är fryst. `release.yml` vägrar fortfarande en release
medan bilaga D är under arbete.

## Vad som är byggt

- **`VY_SITE_AHEAD`** i `tools/publish_site.sh`: namnen på de utkast som publiceras fast de
  kräver en nyare ABI än 1.0. Utan variabeln är sajten som förut, tjugo sidor. Ett namn som inte
  är ett utkast med nyare ABI är ett fel, och felet kommer innan något byggs, så ett felstavat
  namn ger inte en sajt utan sidan.
- **`Dockerfile`** sätter `VY_SITE_AHEAD=tassar`. Det är bilden Railway bygger, alltså den
  publika servern. Releasens sajt (`release.yml`) och Mac-appens sätter den inte.
- **Skriptet säger vilka sidor det hoppar över** (granskning 0032:8 noterade att det teg), och
  `tools/publish_site.sh --list` skriver namnen det skulle publicera utan att bygga något.
- **Tassars förhandsvisning tas vid bildruta 24** i stället för den första. Vid den första är
  världen inte byggd: två knappar över öppet vatten. Trädgården är byggd vid bildruta 17, och 24
  är vad sidans första konformansfall ritar.
- **`Spela Tassar via servern.cmd`** i provbygget för Windows öppnar
  `vy://vy-production-d83b.up.railway.app/tassar`.

De andra tre sidorna som kräver 1.1 (`sprites`, `hoppsprite`, `hopp3d`) ligger inte på servern.
Ägaren bad om Tassar. Fler läggs till med citattecken i `Dockerfile`,
`VY_SITE_AHEAD="tassar hopp3d"`, och i samma commit i testet, som namnger listan.

## Vad det betyder

- **Den som har en släppt klient** (v0.3.x, ABI 1.0) och öppnar adressen får sidans reservtext,
  som säger att sidan kräver ABI 1.1 och att den inte är släppt än. Meningen om att den inte är
  släppt ska strykas ur `conformance/manifests/tassar.json` när en klient med 1.1 släpps
  (`docs/RELEASING.md`). Ingenting av sidan körs: klienten avvisar modulen före
  laddning, eftersom den importerar `m3_model`, `m3_drop`, `dl_scene` och `dl_mesh`, som 1.0
  inte har (`unknown import`, SPEC-5.2, och reservtexten enligt SPEC-8.3.1). De släppta
  klienterna läser manifestets version men prövar den inte; raden om vilken version sidan
  kräver och vilken klienten har (SPEC-4.3.3) kom till efter v0.3.2 och finns i byggen från
  `main`. Läst i koden vid taggen `v0.3.2`, inte kört med den släppta binären.
- **Servern visar Tassar** bland de andra sidorna i sin lista för webbläsare, med
  förhandsvisningen och reservtexten.
- **Sidan byggs om vid varje deploy**, ur samma commit som servern. Ändras bilaga D före
  frysningen följer sidan med, och provbygge och server måste då höra ihop: ett äldre provbygge
  kan avvisa serverns sida, och ett nyare bygge från en gren kan avvisa den. Klienten säger då
  bara att modulen avvisas, inte att versionerna skiljer sig, för båda säger 1.1. Ur mappen
  fungerar sidan alltid, eftersom paketet där är byggt tillsammans med klienten.
- **Adressfältet visar "begränsat läge"** för alla sidor på den här servern: nyckeln kan inte
  publiceras i DNS under `railway.app` (`docs/notes/m4-security.md`). Tassar begär inga
  rättigheter och märker ingen skillnad.
- **Ta bort den igen:** stryk `VY_SITE_AHEAD=tassar` i `Dockerfile` och namnet i testet, i
  samma commit, och pusha.

## Prövat här

- Skriptet kört med de färdigbyggda verktygen: 21 paket och 21 förhandsvisningar med namnet, 20
  utan, och `tassar.vyp` finns bara i det första fallet.
- `vy-serve` över den katalogen: listan säger 21 sidor, `/tassar` ger reservtexten till en
  webbläsare och paketet till en klient, och paketets modul har samma SHA-256 som
  `target/wasm/tassar.wasm` (den som testerna kör).
- `a_page_ahead_of_its_release_is_on_a_site_only_where_named` i `vy-cli` håller regeln:
  vilka namn som publiceras med och utan variabeln, att fel namn vägras, och att bara
  `Dockerfile` nämner Tassar.
- `the_site_script_publishes_what_it_lists` kör hela skriptet mot låtsasverktyg som skriver upp
  vad de blir ombedda om: det som byggs är just namnen i listan, Tassars bild tas vid bildruta
  24 och de andras vid den första, och ett fel namn stoppar skriptet innan något verktyg anropas
  (granskning 0044:1).

## Inte prövat här

- **Docker-bygget** är inte kört: det finns ingen Docker här. Skriptet är kört med samma
  argument som `Dockerfile` ger det, utom nyckeln.
- **Fönstret mot servern.** Att en klient med 1.1 hämtar och ritar sidan från den riktiga
  servern prövas av ägaren på hans dator. Härifrån hämtas paketet med `curl` efter deployen och
  jämförs med modulen som testerna kör.
- **Vad en släppt binär visar** för adressen är läst i koden vid `v0.3.2`
  (`vy-runtime/src/abi_check.rs` och `vy-shell/src/shell.rs`), inte kört med den släppta
  binären.

## Efter frysningen

Sedan v0.4.0 är ABI 1.1 fryst och släppt, och sajten har alla fyra sidorna för 1.1.
`Dockerfile` sätter inte längre `VY_SITE_AHEAD`, och Tassars reservtext säger inte längre att
klienten inte är släppt. Variabeln finns kvar i `tools/publish_site.sh` för nästa sida som ska
upp på en sajt före sin release.
