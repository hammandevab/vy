# VyberWeb: utseendet

Ägaren bad den 16 december 2026: "Kom också ihåg att hotta upp själva Vy platformen och döpa om
browsern till VyberWeb." Namnet bytte grenen `vyberweb` (notes/vyberweb.md). Den här grenen
(`vyberweb-utseende`, PR #71) gör två saker: VyberWeb-fönstrets egen yta och förstasidan på
www.vyber.se för en vanlig webbläsare. Specen är oförändrad, inga nya beroenden, och inget i de
frysta delarna eller i sidornas guldbilder är rört.

## Riktningen

Den första versionen var mörk, med violetta accenter, en glöd bakom namnet och en sajt med
gradienter. Ägaren svarade: "Jag ville ju att du skulle hotta upp själva viberweb klienten
primärt!" och "Sen ser viber.se väldigt AI-genererat ut...". Han valde stilen **skandinavisk ren:
ljus, luftig, stark typografi, få färger, som en svensk designbyrå**, och det viktigaste först:
**flikarna och adressfältet**, fönstrets topp som syns hela tiden.

Så nu är allt papper och bläck med tunna linjer:

| Namn | Färg | Var |
| --- | --- | --- |
| papper | `#FFFFFF` | adressraden, vald flik, den tomma fliken, sajten |
| sten | `#F0F0ED` | flikraden, adressfältet |
| linje | `#D4D4CF` | hårlinjerna |
| kant | `#8A8A84` | kanten på en knapp eller ett fält (3:1), pilar som inte går att trycka på |
| grå | `#62625C` | text i andra hand (6,1:1 på papper, 5,4:1 på sten) |
| bläck | `#1A1A18` | text och glyfer |
| gran | `#1F5F45` | den enda accenten (7,6:1): fältet med tangenterna, en beviljad capability, svaret som gör det, laddningen |

Två färger är signaler och inte accenter: tegelrött `#B63E22` varnar ("begränsat läge",
sandlådan, grafikkortet), och frågeraden är blekgul `#FFF4D6` som förut. Inga gradienter, ingen
glöd, inga skuggor, ingen violett. Typsnittet i fönstret är DejaVu Sans i 400 och 700, de enda
vy-render har; på sajten systemets egna (Helvetica Neue på en Mac, Segoe UI på Windows).

## 1. VyberWeb-fönstret

`crates/vy-shell/src/chrome.rs`. Geometrin är densamma som förut: flikradens och adressradens
höjd, var knapparna, fältet, märkena och Vy-ID-knappen står, och alla tangenter.

**Flikarna.** Flikraden är sten med en hårlinje under. Vald flik är papper inom hårlinjer och
öppen mot adressraden under, som en mapp, med titeln i fet bläck; de andra har grå titel och en
hårlinje emellan. Inga plattor och inga linjer i accenten. "+" och helskärmsknappen är bara
glyfer i bläck.

**Adressraden.** Papper med en hårlinje mot sidan. Bakåt och framåt är tunna vinklar i bläck, eller
i kantens grå när de inte går att trycka på; ladda om är en glyf. Fältet är sten utan kant, och
papper inom en ring av gran när det har tangenterna. Markeringen i fältet är ljust grön.

**Märkena** står i fältet som förut, som små textmärken på papper med en kant runt:
- en beviljad capability (`net`, `ime`, `messaging` …) är **fylld** med gran och har vit fet text;
  en som inte är beviljad är **öppen**, grå inom kantens grå. Fylld eller öppen säger det utan
  färgen (WCAG 1.4.1), och ett klick byter som förut;
- "begränsat läge", sandlådan och grafikkortet är fet tegelröd text inom tegelröd kant;
- låst mus, ljud och "Ctrl+W igen" är gran inom gran; zoom, "otillgänglig" och "+2" är grå inom
  en hårlinje.

**Vy-ID-knappen** står till höger om fältet som förut, som de andra knapparna: papper inom kantens
grå, text i bläck.

**Frågeraden** (SPEC-11.3.8, SPEC-11.3.11) ligger kvar över adressraden från kant till kant, blekgul
med en ockra kant, med vem som frågar i fetstil och vad ett svar betyder under: den är den enda
gula ytan i fönstret, står där ingen sida ritar och ser ut som klientens. "Tillåt" och "Logga
in" är gran med vit text; "Neka" och "Avbryt" papper inom kanten. Testerna i vy-cli som läser
`DIALOG_BG` är oförändrade.

Kontopanelen, sökrutan, statusraden, raden i helskärm och utvecklarverktygen följer samma
färger. Skalets egna vyer i sidytan (fel, reservtext, "Sidan stannade") har bläck i stället för
den gamla svarta och knappar i gran.

**Den tomma fliken** står på papper, i en spalt på högst 680 punkter, vänsterställd:
- **VyberWeb** som ordbild, 56 punkter fet, tätt satt: bokstav för bokstav, var och en där den
  slutar i ordet, lite närmare för varje (DejaVu Sans är luftig och har ingen spärrning);
- "Webben utan HTML, CSS och JavaScript." i grått;
- fältet: det som skrivs i adressfältet, stort, på en linje i bläck som blir gran när det har
  tangenterna, och "Ctrl+L" till höger;
- genvägarna (Arena, Racet, Brev, Hopp) som ett register: en linje över var, namnet i fetstil och
  raden under i grått, fyra i bredd eller två och två; den som har tangentbordet har en ram i gran;
- tangenterna längst ner, tangenten i fet bläck och vad den gör i grått, utan mittpunkter.

Funktionen är densamma som förut (`chrome::SHORTCUTS`, `Shell::open_shortcut`, Tab och Skift+Tab,
Enter, Escape, länkar för skärmläsaren). I ett lågt fönster faller raden under namnet och
tangenterna bort, så att alla genvägar syns: det rättar granskning 0118:s fynd 3, och testet
`review_0118_every_shortcut_is_in_sight_in_a_low_window` är grönt.

## 2. www.vyber.se i en vanlig webbläsare

`crates/vy-serve/src/html.rs`. Samma färger, typografin som bärande element och ett rutnät med
hårlinjer:
- överst ordet **VyberWeb** i fetstil (ingen bildlogga, ingen SVG), "Sidor", "Ladda ner" och
  "Källkod", och en hårlinje;
- rubriken **VyberWeb** mycket stor och tätt satt, en linje i bläck under, och två spalter:
  meningen om vad VyberWeb är till vänster och nedladdningen till höger, en grön knapp
  **Ladda ner VyberWeb för Windows (provbygge)** och raden om zip-filen;
- **Prova först** och **Alla sidor** med rubriken till vänster och ingressen till höger över en
  linje i bläck, och sidorna i ett lugnt rutnät: bilden inom en hårlinje, namnet, raden och
  "Öppna i VyberWeb: vy://…" i gran;
- en fot i tre spalter.

Borta: gradienterna, glöden, piller-raden, ögonbrynsetiketten, fönstret som var ritat runt Arenas
bild i hjälten, och SVG-märket. Reservsidan per paket och sidan för en adress utan paket har
samma stil. CSP:n (`CSP_HTML`) och allt den lovar är oförändrat: en stil inline, inga skript,
inget utifrån.

## Tester

- `vy-serve`: `the_pages_are_light_and_plain` (nytt) läser stilen: ljus, inga gradienter,
  skuggor, oskärpa, filter, `url(` eller typsnitt utifrån, varje textfärg i AA på papper och på
  sten och vitt i AA på accenten, och ingen kulör utom accentens. `the_front_page_is_vyberweb`
  och granskning 0118:s två tester säger nu att hjälten inte har något fönster och att Arenas bild
  står två gånger (Prova först och Alla sidor), inte tre.
- `vy-cli`: `shell_welcome_tests` läser ordbilden som ett ord och har fått det låga fönstret
  480 × 360; granskning 0118:s kontrasttest (`..._the_rows_and_the_welcome_read_at_aa`) gäller
  de nya färgerna oförändrat, och fynd 3:s test är inte längre ignorerat. Brevs fönstertest
  (`spec_j_2_1_...`) skriver frågeraden och den beviljade `messaging` med `VY_SHOT_DIR`.
- `vy-shell`: `tests/bin.rs` läser flikradens nya färg i övre vänstra hörnet.
- **Guldbilder.** De sex `shell-*` är gjorda om med `conformance --update shell-`. Fem skiljer sig
  bara i raderna (de översta 78 punkterna, 156 vid skala 2). Den sjätte,
  `shell-document-300x200@1`, är skalets egen reservtext i sidytan, och den har det nya bläcket.
  Inga sidors guldbilder är ändrade.

**Taket** (SPEC-12.3.1): vy-shell med SPEC.md och CLAUDE.md är nu 392 088 tokens, mot 392 901
före grenens andra varv: cirka 7 900 kvar. Det nya är kortare än det mörka.

## Skärmbilder

I `docs/notes/vyberweb-utseende/`:

| Fil | Vad |
| --- | --- |
| `tom-flik-1024x720.png` | tom flik i fönstrets startstorlek |
| `tom-flik-skriver-1024x720.png` | efter ett klick i fältet, med en adress skriven |
| `tom-flik-tab-1024x720.png` | två flikar, Hopp vald med Tab |
| `tom-flik-480x600.png`, `tom-flik-480x360.png` | det smalaste fönstret, och ett lågt |
| `fonster-chat-1024x720.png` | Teamkanalen som lokal fil: "begränsat läge", `net` och `ime` inte beviljade |
| `fonster-brev-1024x720.png` | Brev som lokal fil: `net`, `ime` och `messaging` inte beviljade |
| `fonster-hopp3d-1024x720.png` | fönstret med Hopp 3D |
| `fragerad-brev-800x600.png` | frågan om `messaging` i fönstrets egen rad (SPEC-11.3.11) |
| `beviljad-brev-800x600.png` | efter "Tillåt": `messaging` fylld, och Vy-ID-knappen |
| `sajten-1440.png`, `sajten-390.png` | förstasidan, bred och i en telefon |
| `sajten-reserv-arena.png` | Arenas reservsida |

Så togs de: fönstret med en sida med `vy-shell --screenshot <png> --size 1024x720 --manifest
<utkast> <modul>`. Den tomma fliken med `VY_SHOT_DIR=<katalog>` och vy-cli:s tester
`shell_welcome` (som förut), frågeraden och det beviljade märket med samma variabel och
`spec_j_2_1_asked_at_the_first_msg_device_and_answered_by_the_wallet`. Sajten med Chrome utan
fönster mot HTML:en från `html::index`, `html::page` och `html::not_found` för alla utkast i
`conformance/manifests/` utom Studio, med en guldbild per sida som förhandsbild. Chrome ritade
med Inter, som systemets typsnitt här; på en Mac blir det Helvetica Neue och på Windows Segoe UI.

## Grindar

På grenen, i den här miljön: `cargo fmt --all --check`; clippy med `-D warnings` för vy-serve,
vy-shell och vy-cli; `cargo test -p vy-serve` (63 + 12 gröna, 3 ignorerade som förut);
`cargo test -p vy-shell` (129 + 5 gröna och doktesterna; GL-testet hoppas över utan skärm som
förut; `spec_9_7_1_reproducible_build` grönt i första körningen och utelämnat i den sista, efter
en färgändring i kontopanelen); vy-cli:s tester för fönstret (`shell_`, `review_`, helskärm,
identitet, Brev, förseglat: 134 gröna, 8 ignorerade, förut 133 och 9) och `tests/review_0114`
(8) och `review_0115` (10); de sex `shell-*` i konformansen (0,000 %); spec_trace (297 av 297).
Resten av vy-cli (budgettesterna, hela konformansen) är inte körd här: maskinen delades med en
annan agents bygge, och ingen sidas ritning är ändrad. CI kör hela sviten.

## Det som återstår, och ägarens beslut

1. **Racet** finns på grenen `racet` (Arena 32), inte på `main`. Tills den är inne öppnar Racets
   platta en Arena utan Racet i menyn (granskning 0118, fynd 2; testet är ignorerat till dess).
2. **Genvägarna pekar på www.vyber.se**, inbyggt i klienten. Ska de gå att byta, eller stå fast?
3. **Mörkt läge.** Fönstret följer inte systemets ljusa eller mörka läge; raderna är alltid ljusa.
4. **Logga.** Det finns ingen: VyberWeb är en ordbild i typografin, i fönstret och på sajten. Har
   ägaren en logga kan den ersätta ordet överst på sajten och i den tomma fliken.
5. **Accenten** är gran (`#1F5F45`). Den går att byta på ett ställe i vardera `chrome.rs` och
   `html.rs`; testerna kräver bara AA och en enda kulör.
6. **Nedladdningen** pekar på provbygget. När en släppt klient finns ska `html::DOWNLOAD` och
   knappens text bytas.
7. **Bara huvudlöst sett.** Raderna ritas med samma mjukvara som skärmbilderna, men ett riktigt
   fönster på Windows är inte provat här: kolla flikarna, fältets ring och den tomma fliken i
   provbygget.
8. **Arena och Brev** säger "Vy frågar" om klienten i sina egna texter (notes/vyberweb.md); det
   kräver nya guldbilder för sidorna och är inte gjort här.
