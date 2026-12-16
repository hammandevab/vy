# PR #56 – vy-shell: Ctrl+W två gånger för en flik vars sida har haft musen låst

Granskad: `e1bd8d0..2da2205` på grenen `ctrlw-guard`, två commits (`spec:` för SPEC-11.3.7 och
`vy-shell:`). Jag skrev inte koden och har inte ändrat den. Mina två tester ligger sist i
`crates/vy-shell/src/lib.rs`.

**Rekommendation.** Merge efter fynd 1 och 2. Spärren skyddar inte i ägarens fall:

1. **Håller spelaren W stängs fliken ändå** (fynd 1). En nedhållen tangent upprepas, på Windows
   ungefär 30 gånger i sekunden efter en halv sekund. Klienten räknar varje upprepning som ett nytt
   tryck. Det första trycket sätter fram texten, och den första upprepningen stänger fliken och, om
   det är den sista fliken, hela Vy. Det enda ägaren märker är att det dröjer en halv sekund.
2. **Troligen är detta själva felet** (fynd 2). Tappar fönstret fokus ett ögonblick på Windows
   medan spelaren håller Ctrl, så glömmer klienten att Ctrl hölls när låset släpptes. Orsaken är
   ordningen som winit skickar händelserna i. Därefter är Ctrl+W klientens igen, och upprepningarna
   av W stänger fliken. Det bryter mot den mening i SPEC-11.3.7 som redan gäller.

**Vad ändrades.** Har sidan i en flik fått musen låst sedan den laddades, stänger Ctrl+W fliken
först vid ett andra tryck inom 2 s. Efter det första trycket står "Ctrl+W igen stänger fliken" i
adressfältet i 2 s. Cmd+W och flikar som aldrig haft låset fungerar som förut.

**Spec-id som berörs.** SPEC-11.3.7, som är klientens eget mått och får ändras. Jag jämförde raden
tecken för tecken: den gamla texten står kvar ordagrant och tre meningar har lagts till sist. Inget
fryst är rört (`docs/SPEC-fryst.txt`, §5, bilaga A och C–F, `docs/ABI-*.md`, `crates/vy-abi`), och
frystesten är gröna. `spec_trace.py` ger 204 id av 204 spårade.

**Risk.** Om spärren är fel åt det ofarliga hållet behövs ett tryck för mycket. Den verkliga risken är
att ägaren tror att Ctrl+D+W är rättat, när det inte är det.

**Bevis.** fmt och `clippy -p vy-shell --all-targets` ger ingen anmärkning. Jag körde de 51 tester
i `vy-shell --lib` som rör låset, tangenterna, flikarna och chrome. Alla är gröna, och mina två är
röda och ignorerade. Ett test föll en gång när jag körde alla tillsammans, men gick igenom när jag
körde det ensamt: `spec_9_1_1_tabs_start_the_running_image` kopierar testprogrammet, och samtidigt
byggde ett annat bygge i samma träd. Grenen rör inte den filen. Resten av arbetsytan körde jag inte,
eftersom disken var nästan full.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Sidan kan varken rita märket eller slå av spärren.
En sida som tar låset kan bara göra stängningen ett tryck längre: Escape, Cmd+W och stängknappen
fungerar som förut.

## Fynd

**1 (måste). En upprepning räknas som det andra trycket.** Grenen `(hid::W, true, _)` i `Shell::key`
tittar inte på `repeat`. Specen säger "ett andra tryck", och en tangent som hålls nere är ett enda
tryck. Grenens eget test släpper W mellan trycken och prövar därför inte detta. Rättningen: bara ett
tryck med `repeat = false` beväpnar spärren eller stänger fliken. En upprepning tas av klienten men
gör ingenting. Rött test: `review_0056_a_held_ctrl_w_repeats_but_is_one_press`, där den första
upprepningen stänger fliken.

**2 (måste). På Windows blir en Ctrl som hålls genom ett ögonblick utan fokus klientens.** Det här
har jag läst i winit 0.30.13 (`platform_impl/windows`), inte sett på Windows. När fönstret tappar
fokus skickar winit i tur och ordning:

- ett påhittat släpp av varje nedtryckt tangent, Ctrl först,
- `ModifiersChanged(tom)`,
- `Focused(false)`.

`set_focused(false)` släpper låset och sparar om Ctrl hölls (`ctrl_from_lock`). Det läses ur
`self.modifiers`, som just har tömts. Ctrl räknas alltså som släppt, trots att spelaren aldrig
släppte den. När fokus kommer tillbaka skickar winit påhittade nedtryck av D, W och Ctrl med tomma
modifierare, och sedan `ModifiersChanged(Ctrl)`. Låset kommer inte tillbaka utan ett nytt klick. W
hålls fortfarande och fortsätter att upprepas med Ctrl. Före grenen stängde den första upprepningen
fliken, och med grenen gör den andra det. Det förklarar Ctrl+D+W utan att Arena behöver ha gjort
något. Det förklarar också varför felet inte gick att återskapa headless: inget test skickade
händelserna i den ordning Windows gör.

Rättningen hör till `window.rs` och `shell.rs`. Varken winits påhittade släpp och tömda modifierare
när fokus går, eller de påhittade nedtrycken med tomma modifierare när fokus kommer, får räknas som
att spelaren släppte Ctrl. Händelserna kan kännas igen på `is_synthetic`. Rött test:
`review_0056_a_ctrl_held_through_a_moment_without_focus_is_the_pages` spelar upp precis den
ordningen.

**3 (kan). Märket står kvar under låset.** Klickar spelaren sig tillbaka in i spelet inom 2 s efter
det första Ctrl+W, står både "musen är låst" och "Ctrl+W igen stänger fliken" kvar tills tiden har
gått, fast Ctrl+W då går till sidan. Släpps låset igen inom samma 2 s stänger nästa Ctrl+W fliken
direkt. Rättningen: glöm det första trycket när låset ges. Det här har jag läst i koden, inte provat.

**Smått.** Jag kontrollerade följande, och det håller:

- Ctrl+W är den enda tangent som stänger en flik.
- Spärren gäller den flik som trycket gjordes i, och märket visas bara för den flik som syns.
- Märket försvinner efter 2 s också i fönstret: `poll_in` väcker fönstret och `poll` ritar om.
- Märkets bredd är med när adressfältet räknar ut om "begränsat läge" får plats med sitt skäl.
- F5 och en ny sida i fliken nollställer `held_lock`, som "sedan den laddades" säger.

`held_lock` sätts när klienten ger låset, inte när fönstret faktiskt håller musen. Det är ofarligt.
SDK.md säger "från v0.6.1", och det stämmer bara om nästa släpp får det numret.

## Mina tester

| Test | |
| --- | --- |
| `review_0056_a_held_ctrl_w_repeats_but_is_one_press` | röd, ignorerad, fynd 1 |
| `review_0056_a_ctrl_held_through_a_moment_without_focus_is_the_pages` | röd, ignorerad, fynd 2 |

## Vad jag inte kunde pröva

Windows och fönstret. Jag antar att Windows fortsätter att upprepa W när fokus har kommit tillbaka.
Gör det inte det räcker det att spelaren trycker W en gång till, så öppnas samma väg i fynd 2.

> Sedan grenen `brev-1` står fönstrets tester av låset, tangenterna under det och ljudet i
> `crates/vy-cli/src/shell_lock_tests.rs`, oförändrade, så att `vy-shell` ryms i SPEC-12.3.1
> när bilaga J kom till; `spec_f_2_9_a_replay_is_told_once_that_its_plays_are_not_taken` står kvar i
> `vy-shell`, eftersom den behöver något av skalet som bara dess egna tester når.
