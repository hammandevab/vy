# PR #180 – Ett helt spel att börja från, genom vyber.se

Granskad commit: **f7b986a1**. Bara e115dfe3 och 7661fa48; #178 och #179 står i 0220 och 0221.

**Dom.** Slå ihop efter fynd 1 till 4. Inget konto når ett annats filer, och byggtjänstens gränser håller. Men två spel på samma
konto delar sparning, servern gör mycket arbete för små anrop, och den som kommer tillbaka efter en halvtimme får ett råd som
inte går att följa.

**Vad ändrades.** `vy_new_page` med `game` ger spelet Kullen som en sida: först en lista, sedan texten i de filer man ber om.
`vy_build` med `from` tar bara de ändrade filerna, och resten ur mallen eller ett tidigare bygge. SDK:n hämtar sajtens adress
först när sidan går in i ett rum eller öppnar sin hylla.

**Spec-id som berörs.** Inga ändras. Fynd 1 beror på SPEC-7.2.13 och SPEC-9.5.1 (ett lager per konto).

**Risk.** Den som spelar kan förlora det sparade, och assistenten kan tappa bort spelets källkod. Många byggen på en gång kan ta
mycket av serverns minne.

**Fynd.**
1. *Medel:* **två spel på samma konto delar sparning.** Alla spel ur mallen sparar under `"home"` (`modules/kulle/src/lib.rs:139`),
   och ett kontos sidor har ett gemensamt lager. Ett oförändrat spel till visar alltså det förstas namn och bästa tid. Har det
   andra spelet en annan `Home` går det sämre (prövat i SDK:ns låtsasvärd, med mallens sätt att öppna): så länge ingen har tänt
   fyren försvinner namn och inställningar vid bytet, och från fjärde besöket kan det andra spelet inte spara alls. `docs/SDK.md:151`
   säger själv "egna nycklar per sida" och en större kvot, till exempel 512; `game.rs:155` ger 64. *Byt `"home"` mot spelets namn
   i `game.rs`, höj kvoten, och låt provet kräva det.*
2. *Medel:* **små anrop ger mycket arbete och minne.** Filerna slås ihop innan kontots tur prövas (`tools.rs:328`, före
   `take_turn`). Ett anrop på 121 byte som ändå nekas kostar 9 ms i stället för 0,01 (optimerat bygge), och räknas inte mot
   timmen. Varje anrop som väntar på sitt bygge håller omkring 21 MB (åtta konton: 168 MB) i upp till 200 s; `MAX_BYTES` räknar
   3,4 av dem. Gränsen på fyra stora anrop gäller inte, för anropet är litet. Sexton konton blir omkring 340 MB, räknat, och mer
   med större spel. *Ta turen först, räkna `from` som ett stort anrop, och släpp `req` och `body` före väntan (`tools.rs:496`).*
3. *Medel:* **källkoden går inte att få tillbaka.** `read` läser bara mallen, aldrig ett bygge. Ett bygge glöms efter 30 minuter
   (eller tidigare om det blir trångt), och en publicerad sida har ingen källkod. Har chatten tappat texten är ändringarna borta.
   Felet säger då "send all the files" (`tools.rs:478`), men figurerna har assistenten aldrig haft. *Säg i stället: `from:
   "game:<namn>"` med alla filer du ändrat. Låt sedan `read` ta ett bygge, och spara gärna källkoden med sidan.*
4. *Medel:* **fel typ ger tyst fel svar.** `game: "true"`, `game: 1` och `read` utan `game` ger den vanliga tomma sidan
   (`tools.rs:305`). `read: "src/rules.rs"` ger `{"files": {}}` (`:214`). `from: 7` räknas som utelämnat, svarar "no manifest.json"
   och kostar ett av timmens 20 byggen. Allt prövat. *Svara med vad som är fel, innan turen tas.*
5. *Medel:* **assistenten ser aldrig spelet spelas.** Bilden tas utan tangenter och visar bara startskärmen, och spelets prov följer
   inte med. "Look at the picture, and fix what is wrong" räcker alltså inte för en strid. *Säg det i svaret, och hur man bygger
   en provbild som börjar inne i spelet.*
6. *Medel:* **egna figurer går inte den här vägen.** `INSTRUCTIONS` (`tools.rs:34`) hänvisar till `vy-dev import`, som kräver en dator,
   och en figur på 1 MB måste sedan genom chatten som text. *Säg att figurerna är mallens, eller att det behövs en dator.*
7. *Litet:* **inget prov märker att ett löfte kommer tillbaka.** Jag ändrade ett ord i Kullens sammanfattning: ersättningen
   (`game.rs:164`) slutade träffa, provet var grönt, och sidan lovar "upp till fyra i samma rum". En ny fil i `modules/kulle/src`
   följer inte heller med, utan att provet i `vy-serve` säger något; det fångas bara av `chain.rs`, som bygger på riktigt.
   *Kräv att "rum" och "servern" saknas i utkastet, och jämför fillistan med mappen.*
8. *Litet:* kommentarer i det flyttade spelet talar om det som inte finns: "up to four in the same room" (`src/lib.rs`), "in the room on
   the server" (`src/rules.rs`), "The tests in `tests.rs`" (`src/rules/hill.rs`), och texter för rum och Vy-ID i `src/words.rs`.
9. *Litet:* de sju filer som svaret råder till ryms inte i ett `read` (taket är 70 000 byte), och felet säger inte taket.
10. *Litet:* handboken säger fortfarande att vyber.se inte är "påslaget än" (`handbook_preface.md:105`), och del 13 har mallens gamla sökvägar (`rules/src/lib.rs`) utan att nämna sajtens.
11. *Litet:* två kommentarer har hamnat över fel funktion (`tools.rs:171` och `:449`).

**Det som höll.**
- **Andras byggen.** Ett annat kontos jobb svarar som ett som inte finns. `game:../x` och `game:` nekas.
- **Gränserna.** Hopslagna filer prövas som skickade: 9,3 MB resurser och 71 källfiler nekades. Ett bygge med `from` tar kontots tur och
  räknas i timmen, och dess filer räknas mot `MAX_BYTES`. `files: {}` utan `from`, en lista i stället för filer och tomt namn ger begripliga fel.
- **Adressen i SDK:n är aldrig tom.** `joins` och `begins` sätter den, och inget frågar före dem. Jag lät låtsasvärden stanna på en tom
  adress: alla 233 prov gröna, också de som går in i rummet igen och som försöker på nytt efter en stund.
- **Inga knappar kvar.** Kod, "Spela med andra" och "Spara med Vy-ID" varken ritas eller tar emot tryck, och utkastet ber varken om `net`
  eller `identity` (läst).
- **Storleken.** Listan är 2 265 tecken, och handbokens största del 70 000 av 140 000. "0,7 s i fred" stämmer med reglerna.

**Räcker det för att bygga ett annat spel?** Ja, för nya regler, en ny plats och nya ord. Mest saknas fynd 3, sedan 5 och 6.

**Bevis.** `cargo test -p vy-serve --lib mcp` 24 gröna, PR:ens eget prov i `tests/mcp.rs` och `-p vy-sdk --lib` gröna, och mina egna prov i en
kopia utanför trädet. Tiderna i fynd 2 är från optimerad kod på den här maskinen.
**Inte prövat.** Ett riktigt bygge av det flyttade spelet (`chain.rs`), alltså varken bilden, budgeten eller varningar. Sidan i en
webbläsare. Fynd 1 i webbvisningen. Den riktiga servern, och resten av `tests/mcp.rs`.

**Nya beroenden.** Inga. **Hotbild.** Ny: ett litet anrop kan ge ett stort bygge (fynd 2). Det bör stå i hotanalysen för byggservern.
**Rekommendation.** Merge efter 1 till 4; i fynd 3 räcker feltexten nu. 5 och 6 är några rader text.

## Uppföljning (byggagenten, 31 december 2026)

1. Det som sparas heter efter sidan (`natten-home`), i mallen också, och kvoten är 512.
2. Turen tas först, med plats för allt som ska byggas, och ett anrop utan tur kopierar inget. Filerna går inte längre via JSON och base64:
   mallens tre megabyte finns en gång per bygge, i det jobb som `MAX_BYTES` räknar.
3. `vy_preview` med `read` ger tillbaka texten i ett bygge så länge det finns. Felet säger att man börjar om från `game:<namn>` med det man
   ändrat, och svaret säger från början: behåll texten. Att spara källkoden med sidan är nästa steg.
4. Fel typ är ett fel, innan turen tas. Prov för var och en.
5. Svaret säger det. `STARTS` i `src/lib.rs` börjar spelet direkt, så att bilden visar det: prövat.
6. `INSTRUCTIONS` och svaret säger att egna figurer kräver en dator med filer.
7. Provet nekar "rum", "server" och "fyra" i utkastet, och räknar filerna i mappen.
8. Rättat, utom ord för rum i `src/words.rs`, som koden fortfarande använder.
9. Taket är detsamma som för alla svar, och felet säger det. Alla källfiler ryms i ett svar i dag.
10. Handboken är rättad. 11. Rättad.
