# Hotanalys: tangenter med Ctrl medan musen är låst (ABI 1.3, SPEC-F.3.1)

Skriven av den som föreslår meningen, före koden (CLAUDE.md). Ägaren bad den 7 december 2026 om att
ducka med Ctrl i Arena. Det går inte utan den här meningen: Ctrl+W stänger fliken, och en spelare som
duckar och går framåt håller just de två tangenterna. Bilaga F är under arbete och fryses med v0.6.0.

## Vad

Ingen ny import, händelse eller opkod. En mening om vem en tangent tillhör: medan musen är låst
(SPEC-E.2.3) är en tangent som trycks med Ctrl sidans. Den levereras som `KEY_DOWN` och `KEY_UP` med
Ctrl-biten, och klienten gör inget eget kommando av den: ingen flik stängs, öppnas eller byts, adress-
och sökfälten öppnas inte, zoomen ändras inte och inget klistras in. Det följer SPEC-E.2.6, som redan
ger sidan Tab under låset. Två tangenter är klientens också då: Escape (SPEC-E.2.4) och den som tystar
fliken (SPEC-F.2.8, i Vy Ctrl+M).

## Vem kan missbruka

- **En sida som vill hålla kvar användaren.** Med låset tar den Ctrl+W, Ctrl+T, Ctrl+L och Ctrl+Tab,
  så användaren kan inte stänga eller lämna fliken med de tangenterna.
- **En sida som vill se vad användaren gör.** Den får veta att användaren tryckte Ctrl+L eller
  Ctrl+V, som den annars inte hade sett.
- **En sida som vill ha urklippet.** Ctrl+V klistrar utan lås in urklippets text i sidan.
- **En sida som vill tysta sig själv eller hindra tystning.**

## Hur begränsas det

1. Låset är redan begränsat (bilaga E, fryst): det kräver ett tryck i sidan inom en sekund, att
   fliken visas och att fönstret har fokus, och fönstrets process prövar det själv (SPEC-E.2.7).
   Meningen ger ingenting till en sida som inte har låset.
2. Användaren kommer alltid ur låset: Escape släpper det, och varken tangenten eller dess släpp når
   sidan (SPEC-E.2.4). Klienten visar i sin egen yta att musen är låst och att Escape släpper den
   (SPEC-E.2.5). Efter släppet är varje kommando klientens igen, och det krävs ett nytt tryck för
   att låsa. Fokusbyte och flikbyte släpper också låset. Det som fönstersystemet äger (Alt+F4,
   Alt+Tab) når aldrig klienten och ändras inte.
3. Sidan får veta att en tangent trycktes med Ctrl, inte mer. Tangenterna utan Ctrl fick den redan.
   Under låset klistras inget in: Ctrl+V är en tangent som alla andra, och urklippet lämnar inte
   klienten.
4. Tangenten som tystar fliken är klientens också under låset och når inte sidan, så sidan kan
   varken hindra den eller se den (SPEC-F.2.7: en sida får inte veta om den hörs).
5. Utan lås är allt som förut. Vad klienten gör av sina egna kommandon där står utanför bilagan.

## Test som bevisar begränsningen

- `spec_f_3_1_a_key_with_ctrl_is_the_pages_under_the_lock` (vy-shell): under låset når Ctrl+W, T, L,
  F, V, A, plus, minus, 0, Tab och Skift+Tab sidan med Ctrl-biten; ingen flik stängs, öppnas eller
  byts, inget fält öppnas, zoomen står kvar och ingen text klistras in. Ctrl+M tystar och når inte
  sidan. Escape släpper låset, och sedan stänger Ctrl+W fliken.
- `spec_e_2_7_the_main_process_decides_the_lock` (vy-shell, sedan 1.2): låset ges bara efter
  fönstrets egen prövning, och Escape släpper det utan att sidan ser tangenten.
- `review_0051_ctrl_m_silences_under_a_lock` (vy-shell): tystningen fungerar medan musen är låst.
