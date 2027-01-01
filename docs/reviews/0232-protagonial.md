# #188 – Flaggan börjar på Skärgården, egna buffertar i proven och en kort väg för första sidan

Granskad gren: **protagonial**. Granskaren skrev inte koden.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Ett rum i Arena som byter till Flaggan från en bana där spelet inte spelas börjar nu på Skärgården. I sidornas prov på datorn har
varje tråd en egen textbuffert, så att ett prov inte läser ett annats bytes (`review_0068_text_events_are_still_text` föll så en gång i bygget).
En ändring som bara rör `sajt/` prövas av ett litet jobb (`sajt.yml`) i stället för hela sviten. Protagonial på första sidan, på Gläntans plats,
har redan gått ut för sig i #189, på ägarens begäran; Gläntan finns kvar på `/exempel`.

**Spec-id som berörs.** Inga. **Risk.** Låg. Andra spel väljer bana som förut, och sidan får banan av rummet. I wasm är bufferten som förut: en enda,
lika stor. `unsafe` håller: ingen tråd når en annans buffert. Det lilla jobbet har bara `contents: read`, och dess tre åtgärder är låsta till samma
SHA som i `ci.yml`. Bara filerna i `sajt/` går förbi sviten; rörs något annat samtidigt körs hela. Av dem används listan och bilderna, av
`Dockerfile` och av provet som jobbet kör.

**Fynd.**

1. *Litet, rättat:* provet för Flaggan anropade bara `opens_on`. Nu går det genom `pick_map` i rummet, och en vald bana prövas. Att turen går
   vidare efter en match prövas fortfarande bara som `next_for`, inte genom rummet, fast kommentaren säger det.
2. *Litet, kvar:* ett rum som redan står på Gården behåller den för nästa som kommer in i det tomma rummet, så länge servern har rummet kvar.
3. *Litet, kvar (ute i #189):* första sidan säger inte att Protagonial är på engelska.
4. *Litet, kvar:* `unsafe impl Sync for Arena` behövs nu bara för wasm32. Med `#[cfg(target_arch = "wasm32")]` på den skulle kompilatorn själv
   hålla vad kommentaren lovar på datorn.
5. *Litet, kvar:* `sajt.yml` väljer prov med ordet `flagship` (i dag två). Byter de namn körs noll prov och jobbet blir ändå grönt.
6. *Litet, kvar:* en ändring i bara `sajt/` bygger inte längre serverns avbild före utgivningen. Läst ur `Dockerfile` kan den bara falla om listan
   eller alla bilder saknas, och det fångar provet. Skulle `gates` göras obligatoriskt för `main` (i dag är grenen oskyddad) fastnar sådana
   ändringar och väntar på ett jobb som aldrig startar.

**Bevis.** Byggaren: reglernas 534 prov och det första nya gröna, vy-sdk 245 gröna, clippy rent för båda målen, första sidan sedd som bild.
Granskaren har läst koden och arbetsflödena. För #189: bilden är 1440×900, listan har de fält servern läser, Protagonials adresser och de andra
korten svarade 200, och texten stämmer med serverns egen. Det som gick ut är samma filer i `sajt/` som granskades.

**Inte prövat:** granskaren har inte kört något cargo-kommando. `sajt.yml` har aldrig körts på GitHub, och det är inte känt att dess kommando
körts för sig. Inte heller hur GitHubs sökvägsfilter räknar en fil som flyttas in i `sajt/`. Konformanssviten för de här ändringarna väntar på
byggservern. Protagonial har inte spelats.

**Nya beroenden.** Inga. **Hotbild.** Inga nya rättigheter och ingen ny kod på sajten. Första sidan länkar till ännu en server utanför sajten, som
två kort redan gör.

**Rekommendation.** Merge. Fynd 4 och 5 är enradiga och kan tas nästa gång filerna rörs.
