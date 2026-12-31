# Kullen: ny ö, ny hjälte och nya väktare

Granskad gren: **kullen-ny** (5712e9aa), mot `main`. Granskaren slog ihop de två grenarna men skrev inte formerna, världen eller figurerna.

**Dom.** Godkänd, när byggservern är grön. Sidan är vackrare i varje bild, kostar lika mycket som förut och går i webbläsaren.

**Vad ändrades.** Allt i Kullen är gjort om av projektets egen kod: himlen är räknad ur luften, marken är en tabell som reglerna och bilden delar,
träden har vuxit, ängen har elva växter, och hjälten och väktaren har kläder som faller. Rörelserna för hjältens strid är de som ägaren gav.
SDK:n får två nya funktioner (`Figure::bends_as`, `Figure::moves_to`) och figurer med leden `lock` blinkar.

**Spec-id som berörs.** Inga. ABI:t är orört.

**Risk.** Liten för andra sidor: SDK:ns tillägg är frivilliga. Den som spelar Kullen laddar 12,5 MB i stället för 10.

**Fynd.**

1. *Bör mätas:* **fyra spelare samtidigt är inte mätt.** Dyraste bildrutan med en spelare är 6,0 miljoner bränsle av 8, i en hel runda 6,4. Tre hjältar till
   på nära håll kostar omkring en miljon. Det ryms troligen, men med liten marginal. *En enklare form för hjälten på långt håll, som väktaren har.*
2. *Litet, rättat här:* titelns text gick inte att läsa framför träden på en telefon. Skuggan bakom den är mörkare.
3. *Litet:* höjden på marken läses ur en tabell med 0,3 m mellan punkterna. Utanför tabellen gäller kanten, och ett tal som inte är något ger noll:
   ingen väg till en panik i rummet. Läst.
4. *Litet:* `glodvakt-mellan.vyt` ritas från 11 meter. Bytet är inte sett i rörelse.

**Bevis.** Sidans 2 prov och reglernas 11 är gröna, clippy utan varningar, 469 av 469 spec-id spårade. Båda konformansfallen är sedda innan guldbilderna byttes.
Öppnad i Chrome genom webbvisningen, från titeln in i spelet med ett klick. **Inte prövat:** en riktig telefon, fyra spelare, farten på ett riktigt grafikkort.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. **Rekommendation.** Merge.
