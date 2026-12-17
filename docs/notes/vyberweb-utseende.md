# VyberWeb: utseendet

Ägaren bad den 16 december 2026: "Kom också ihåg att hotta upp själva Vy platformen och döpa om
browsern till VyberWeb." Namnet bytte grenen `vyberweb` (notes/vyberweb.md). Den här grenen
(`vyberweb-utseende`) gör två saker: förstasidan på www.vyber.se för en vanlig webbläsare, och
VyberWeb-fönstrets egen yta. Specen är oförändrad, inga nya beroenden, och inget i de frysta delarna
eller i sidornas guldbilder är rört.

## 1. www.vyber.se i en vanlig webbläsare

`crates/vy-serve/src/html.rs`. Förstasidan är en landningssida för VyberWeb:

- mörk, med systemets egna typsnitt, stilen inline och inget skript;
- överst VyberWeb-märket (en egen rundad fyrkant med ett V, inline SVG, inget lånat varumärke),
  "Sidor", "Ladda ner" och "GitHub";
- rubriken VyberWeb och meningen "Webben utan HTML, CSS och JavaScript. Sidorna är små program som
  ritar sig själva och körs i en sandlåda.";
- knappen **Ladda ner VyberWeb för Windows (provbygge)** mot
  `https://github.com/hammandevab/vy/releases/download/provbygge/VyberWeb-Windows-provbygge.zip`
  (`html::DOWNLOAD`), med en rad om zip-filen och att Windows kan fråga först (programmet är inte
  signerat, som `Instruktioner.txt` säger);
- ett VyberWeb-fönster ritat i CSS med den första framlyfta sidans bild (dekoration: samma sida har
  ett kort längre ner);
- **Prova först**: de av Arena, Brev och Hopp 3D som sajten har (`html::FEATURED`), i den ordningen,
  med bild och en kort rad var. Manifestens sammanfattningar är för långa för ett kort, så raderna
  står i `FEATURED`. En framlyft sida utan bild får en yta med sin första bokstav;
- **Alla sidor**: rutnätet som förut, med bild, namn, sammanfattningen (tre rader syns, hela texten
  finns kvar för skärmläsare) och "Öppna i VyberWeb: vy://…";
- en fot med utgivarnyckeln, källkoden och "Sajten har ingen spårning och hämtar inget från andra
  sajter."

Reservsidan per paket (`html::page`) och sidan för en adress utan paket har samma stil.
Reservsidan visar "Öppna i VyberWeb" med adressen som knapp, bilden, reservtexten och paketets
identitet som förut.

Varje HTML-svar har nu `Content-Security-Policy` (`CSP_HTML` i `lib.rs`): bara sidans egen stil och
serverns egna bilder, inget skript, ingen form, ingen ram hos en annan sajt. Löftet om inga externa
resurser hålls alltså av webbläsaren och inte bara av koden. Chrome ritar sidan likadant med
huvudet.

**Tester som beskrev den gamla layouten och är ändrade** (i `vy-serve`):
- `index_lists_packages`: titeln är "VyberWeb – sidor på …", korten har `h3` (under avsnittens `h2`)
  och raden heter "Öppna i VyberWeb:";
- `index_escapes_and_links`: samma, och bilden länkar som förut till reservsidan.

Nya: `the_front_page_is_vyberweb` (rubrik, mening, knappen, framlyfta sidor i ordning, inga skript,
ingen `<link>`, inga andra externa länkar än nedladdningen och källkoden) och CSP-huvudet i
`html_fallback_for_browsers` och `index_lists_packages`.

## 2. VyberWeb-fönstret

`crates/vy-shell/src/chrome.rs` och `shell.rs`.

**Färgerna.** Raderna (flikraden och adressraden) är en lugn mörk skiffer; vald flik har samma färg
som adressraden, så att de hänger ihop, och en violett linje överst. De andra flikarna står som
mörkare plattor på raden med dämpad text. Bakåt, framåt och ladda om är runda knappar som syns när
de går att trycka på; adressfältet är en mörk, rundad ruta som får en violett ring när den har
tangenterna. Markörerna i fältet (capabilities, "begränsat läge", ljud, låst mus) har mörka varianter
med samma betydelse: grönt beviljat, grått inte, rött varning. Kontrasten är minst 4,5:1 för all text
i raderna utom de avstängda pilarna.

Det som ligger över sidan eller raderna som ett blad är ljust som förut, med kallare grå:
kontopanelen, sökrutan, devtools och statusraden. **Frågeraden** (SPEC-11.3.8, SPEC-11.3.11) är
samma gula rad med samma bakgrund (`DIALOG_BG`, som testerna i vy-cli läser) och en varmare kant, i
klientens egen mörka rad: den ser ut som klientens och aldrig som en sida. Knapparna är violetta i
stället för blå, också i det skalet ritar i sidytan (fel och "Sidan stannade"); texterna där
(fel, reservtext, "Sidan stannade", "Hämtar sidan…") har samma färger som förut. Värdens
textmarkering över en sida är violett i stället för blå, sökträffarna som förut.

**Den tomma fliken** visar en välkomst: märket och VyberWeb, "Webben utan HTML, CSS och
JavaScript.", ett stort fält i mitten och fyra genvägar, och tangenterna längst ner.
- Fältet i mitten ger adressfältet tangenterna (som Ctrl+L) och visar det som skrivs där. Det är
  ingen egen ruta: adressen skrivs i adressfältet som förut.
- Genvägarna är `chrome::SHORTCUTS`: Arena (`vy://www.vyber.se/arena`), Racet, Brev
  (`vy://www.vyber.se/brev`) och Hopp (`vy://www.vyber.se/hopp`). Racet är ett spel i Arenas meny:
  sidan får inte veta varifrån den öppnades, så Racets platta säger "i Arenas meny" och öppnar
  Arena. Pekaren över en platta visar adressen nere till vänster och handen, som för en länk.
- Ett klick öppnar adressen med `Shell::navigate`, som om den skrivits. Ingen ny auktoritet: samma
  hämtning, signatur, nyckelkontroll och frågor som för en skriven adress.
- Tab och Skift+Tab går runt genvägarna (även från adressfältet i en ny flik), Enter öppnar den som
  har ringen och Escape släpper den. Skärmläsaren får dem som länkar med namn och adress
  (`Shell::a11y_snapshot`), och kan flytta till dem (Focus) och trycka på dem (Click).
- Under 684 punkters bredd står plattorna två och två, i stället för fyra i en rad.

**Det som är som förut:** geometrin (flikradens och adressradens höjd, var knapparna och fältet
står), tangenterna, tillgänglighetsträdet för en sida, och allt som frågar.

**Guldbilder.** De sex skalfallen (`shell-*` i `conformance/cases.toml`) ritar fönstret med sidan,
och deras rader är nya. Sidytan är pixel för pixel densamma i alla sex (jämfört under raderna, 78
punkter gånger skalan). Inga sidors guldbilder är ändrade. `tests/bin.rs` läser flikradens färg i
övre vänstra hörnet och är ändrat till den nya.

**Nya tester** i `crates/vy-cli/src/shell_welcome_tests.rs` (vy-shell ligger nära taket i
SPEC-12.3.1): välkomsten i tre fönsterstorlekar från det smalaste, genvägen som adress (pekare,
hand, klick, fältet i mitten), och Tab, Enter och skärmläsaren.

**Taket.** vy-shell med SPEC.md och CLAUDE.md är 392 882 tokens av 400 000 efter grenen (förut
389 105): kvar är cirka 7 100. Nästa ändring i fönstret bör flytta tester till vy-cli först.

## Skärmbilder

I `docs/notes/vyberweb-utseende/`:

| Fil | Vad |
| --- | --- |
| `tom-flik-1024x720.png` | tom flik i fönstrets startstorlek |
| `tom-flik-skriver-1024x720.png` | efter ett klick i fältet, med en adress skriven |
| `tom-flik-tab-1024x720.png` | två flikar, Hopp vald med Tab |
| `tom-flik-480x600.png` | det smalaste fönstret |
| `fonster-chat-1024x720.png` | fönstret med Teamkanalen (lokal fil: "begränsat läge", net, ime) |
| `fonster-hopp3d-1024x720.png` | fönstret med Hopp 3D |
| `sajten-1440.png`, `sajten-390.png` | förstasidan, bred och i en telefon |
| `sajten-reserv-arena.png` | Arenas reservsida |

Så togs de: fönstret med `vy-shell --screenshot <png> --size 1024x720 [--manifest <utkast>]
<modul>`, den tomma fliken med `VY_SHOT_DIR=<katalog> cargo test -p vy-cli --lib shell_welcome`
(testerna skriver det fönstret visar). Sajten med Chrome utan fönster mot HTML:en från
`vy_serve::index_page` för alla utkast i `conformance/manifests/` utom Studio, med en guldbild per
sida som förhandsbild: på sajten är bilderna de `tools/publish_site.sh` ritar, och Brevs är en
annan än i bilden här.

## Grindar

På grenen, i den här miljön: `cargo test -p vy-serve` (59 + 12 gröna), `cargo test -p vy-shell`
(130 + 5 gröna, GL-testet hoppas över utan skärm som förut), vy-cli:s tester för fönstret
(`shell_welcome`, granskningarna 0069–0116, helskärm, identitet, Brev, `shell_*`, förseglat: 132
gröna, 7 ignorerade som förut) och `tests/review_0114`, `review_0115`, de sex skalfallen i
konformansen (0,000 %), `cargo fmt --all --check`, clippy med `-D warnings` för vy-serve, vy-shell
och vy-cli, och spec_trace (297 av 297). Resten av vy-cli (budgettesterna, hela konformansen) är
inte körd här: uppdraget gällde fönstrets tester, maskinen delades med Arenas bygge, och ingen
sidas ritning är ändrad. CI kör hela sviten.

## Det som återstår, och ägarens beslut

1. **Racet** finns på grenen `racet` (Arena 32), inte på `main`. Tills den är inne öppnar Racets
   platta en Arena utan Racet i menyn. Ska plattan stå kvar så, vänta, eller ska sidor kunna öppnas
   på en viss plats (det vore en specfråga: en sida får i dag inte veta sin adress)?
2. **Genvägarna pekar på www.vyber.se**, inbyggt i klienten. För VyberWeb som ägarens produkt är det
   meningen; för en Vy-klient i allmänhet vore det en sajt som klienten gynnar. Ska de gå att byta,
   eller stå fast?
3. **Ljust läge.** Fönstret följer inte systemets ljusa eller mörka läge; raderna är alltid mörka.
4. **Märket** är en platshållare som går att byta: en fyrkant med ett V i violett och turkos, samma
   i fönstret och på sajten.
5. **Nedladdningen** pekar på provbygget. När en släppt klient finns ska `html::DOWNLOAD` och raden
   "Provbygge för Windows" bytas.
6. **Bara huvudlöst sett.** Fönstret ritar raderna med samma mjukvara som skärmbilderna (raderna går
   aldrig genom GL-vägen), men ett riktigt fönster på Windows är inte provat här: kolla flikarna,
   fältets ring och den tomma fliken i provbygget.
7. **Arena och Brev** säger "Vy frågar" om klienten i sina egna texter (notes/vyberweb.md); det
   kräver nya guldbilder för sidorna och är inte gjort här.
8. **Granskningssidan** skrivs av en annan agent.
