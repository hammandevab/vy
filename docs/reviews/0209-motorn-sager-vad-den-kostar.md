# PR #167 – Motorn säger vad den kostar, och webbvisningen hör båda musknapparna

**Vad ändrades.** Verktygen säger vad varje frame och dess delar kostar (`conformance --frames`, `vy_sdk::span!`)
och hur nära sidan är klientens gränser. Några räkningar i SDK:t är billigare. Webbvisningen får den andra
musknappen, helskärm (SPEC-7.2.15) och ett tryck där fingret är (`touch.taps`).

**Spec-id som berörs.** SPEC-7.2.4, SPEC-7.2.10, SPEC-7.2.15 (ny), SPEC-8.1.2. Ingen fryst del.

**Risk.** Fel i webbvisningens helskärm drabbar den som spelar: raden och vägen ut. `taps` är ett nytt
manifestfält: en klient eller server byggd före PR:en avvisar hela sidan som säger det (ingen släppt klient har
`touch` alls).

## Fynd

1. **Bör rättas. En sida som stoppas medan musen är låst i helskärm tar med sig hörnknappen.** `stop()` släpper
   låset, men `pointerlockchange` gör inget när `stopped` är satt. `data-lock="held"` står kvar och tangenterna
   (Esc, W, T, N) är fortsatt begärda. Kvar är bara en mörk remsa med "Sidan körs inte längre", som inte går att
   trycka på: inget hörn, ingen knapp. Ut kommer man genom att hålla ned Esc, vilket inget säger. SPEC-7.2.15
   lovar att knappen alltid syns när musen inte är låst och att raden kommer fram när sidan stannat. Det händer
   mitt i spel, till exempel när en sida går över sin tid. *Visat:* koden, och `webb.css` i headless Chrome med
   de tre attributen satta: `#vy-corner` `display: none`, `.bar` `pointer-events: none`. Inte kört i den riktiga
   visningen. *Rättning:* låt `stop()` tömma `data-lock` och släppa tangenterna.

2. **Bör rättas. Fyra-sekunders-regeln döljer raden också för den som har slagit av kontrollen.** Timern i
   `viewer.mjs` (`ROW_READ_MS`) frågar aldrig efter `choice`. Med "Knappar: av" sparat försvinner raden ändå vid
   varje besök, och den som slår av inom fyra sekunder får den dold strax efter. SPEC-7.2.10 säger att den får
   ligga dold "tills användaren ... slår av kontrollen". Samma sak för en mus eller tangent före de fyra
   sekunderna på en enhet utan `hover`: `atComputer` återvänder direkt och timern går vidare. Hörnknappen tar
   fram raden, så det är ingen fälla. *Visat:* koden; inte kört på pekskärm.

3. **Mindre. W, T och N är kvar hos sidan medan frågan om identitet står.** `answerId` släpper låset utan att gå
   genom `lockRow`, och `pointerlockchange` återvänder eftersom `rules.held()` redan är falskt. `keepKeys` körs
   först när frågan är besvarad. I helskärm stänger Ctrl+W därför inte fliken då, fast SPEC-7.2.15 bara begär de
   tangenterna under låset. *Visat:* koden.

4. **Mindre. Märken kan gömma fel för `vy-cli`.** Varje loggrad som börjar med `span: `, också på nivå fel,
   tas ur loggen när `marks` är på, så `page_errors` i konformanssviten ser den inte. Efter 1 024 märken kastas
   resten tyst, och deras bränsle räknas till den sista delen. *Visat:* koden (`Host::is_mark`). Klienten har
   `marks: false` och påverkas inte.

5. **Mindre. "Alla gränser" stämmer inte.** `docs/SDK.md` säger att bygget skriver alla gränser klienten håller
   sidan till. `room.rs` saknar 32 MB per resurs (SPEC-4.1.5) och antalet levande modeller (4 096,
   `m3::MAX_MODELS`). *Visat:* koden.

6. **Mindre. Exemplet `conformance --frames ut.jsonl fight`** i `docs/SDK.md` (och bygghandboken) pekar på ett fall
   som inte finns i `conformance/cases.toml`. Byt till ett som finns.

## Prövat utan fynd

- `as_laid`: alla typerna är `repr(C)` eller fält utan utfyllnad (60, 20 och 36 byte, provat i test); tomma listor
  går bra. Bytena är desamma som förut.
- `sqrtf`: en provmodul mot `vy-sdk` för wasm32 (debug, opt 1, release, `z` utan lto) har inga importer.
  `f32.sqrt` rundar rätt, och NaN görs till samma NaN som förut.
- `Runtime::tapped`: `tap_at` nollas också efter fel, och bara `tapped` sätter den. Andra sidor får mitten
  (bilaga E). Slutar låset under fingret går släppet med fingrets plats, som vilken pekare som helst.
- `chordOf`: bara knapp 0–4, ett finger rörs inte, och ingen knapp trycks två gånger. `room.rs`: talen är
  klientens egna konstanter, och ingen väg till panik hittades.

**Bevis.** Gröna: `vy-sdk cheap_` (6), `vy-runtime parts_ spec_7_2_10` (4), `pad.mjs` (18), `spec_trace.py`
(469 av 469), `vy-publish --lib` 13 av 14. Den fjortonde (`arena_is_fitted_to_a_site`) saknar `arena.wasm` här.

**Inte prövat.** `served.mjs`, konformanssviten, clippy, `vy-cli`, `vy-shell`, `vy-manifest`, riktig telefon,
Keyboard Lock i en synlig webbläsare, och vad de billigare räkningarna sparar i bränsle.

**Nya beroenden.** Inga. **Hotbild.** `hotanalys-pekskarm.md` har fått ett stycke om helskärm; fynd 1 bryter mot
det den säger om knappen i hörnet.

**Rekommendation efter första läsningen.** Merge efter rättning av 1 och 2.

## Omkontroll av 84593b90

Alla sex fynd är lösta, och jag hittade inget nytt fel i rättningarna.

1. `stop()` kör `lockAway`: låset glöms, `data-lock` töms och inga tangenter begärs av en stoppad sida.
2. Timern avstår för den som har slagit av kontrollen (`choice`) eller har tagit mus eller tangent (`computer`).
   Kvar är en kant: i en webbläsare utan eget muslås räknas en tangent inte (`keydown` går då inte till
   `atComputer`), så raden kan döljas ändå. Hörnknappen tar fram den. Stoppar inte.
3. `keepKeys` körs när frågan ställs, och W, T och N lämnas då tillbaka.
4. Bara debug-nivån kan vara ett märke, och märken över taket blir vanliga loggrader. Kommentaren vid
   `Options::marks` kan säga att det gäller debug-nivån.
5. Raderna för största resursen och levande modeller finns, med klientens egna konstanter.
6. `angen` finns i `conformance/cases.toml`.

**Kört om.** `vy-runtime parts_` 4 gröna (med det nya provet för fel på felnivå), `pad.mjs` 18 av 18,
`cargo fmt --check` utan diff, `vy-publish --lib` 13 av 14 (samma saknade `arena.wasm`). `served.mjs` är enligt
byggaren grön i Chrome 159; jag har inte kört den. Rättningarna 1–3 är kontrollerade genom att läsa koden.

**Slutligt omdöme: Merge.**
