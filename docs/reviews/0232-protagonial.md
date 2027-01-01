# #188 – Protagonial bland huvudspelen, och Flaggan börjar på Skärgården

Granskad gren: **protagonial** (de två senaste commiterna). Granskaren skrev inte koden.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Första sidan har fått spelet Protagonial, som ligger på en egen server, på Gläntans plats; Vinterbyn har flyttat ett steg ned.
Gläntan finns kvar bland alla sidor (`/exempel`, länkad längst ned). Ett rum i Arena som byter till Flaggan från en bana där spelet inte spelas
börjar nu på Skärgården.

**Spec-id som berörs.** Inga. **Risk.** Låg. Andra spel väljer bana som förut (bara Skärgården har den nya dräkten, och den spelar bara Flaggan),
turen efter en match går vidare (Skärgården, Gården, Skärgården) och en vald bana står. Sidan får banan av rummet och räknar inte ut den själv.
Protagonials länkar beror på att den andra servern är uppe, som för Neon Night och Aruvana.

**Fynd.**

1. *Litet, rättat efter granskningen (provet går nu genom rummet):* det nya provet (`the_flag_opens_on_the_archipelago`) anropar bara `opens_on`. Sätts raden i `pick_map` tillbaka till `next_for`
   är provet ändå grönt. Att turen går vidare, som provets kommentar säger, och att en vald bana står prövas inte av det.
2. *Litet, kvar:* ett rum som redan står på Gården, till exempel efter en match på Skärgården, behåller Gården för nästa som kommer in i det
   tomma rummet, så länge servern har rummet kvar. Ändringen gäller bytet till Flaggan, inte varje ny omgång besökare.
3. *Litet:* första sidan säger inte att Protagonial är på engelska. Titelbilden och sidans egen text är det, resten av korten är på svenska.

**Bevis.** Byggaren: reglernas 534 prov och det nya gröna, första sidan sedd som bild med sex spel. Granskaren har läst koden och sett att:
bilden finns och är 1440×900 som de andra; `flagships.json` har de fält `front` läser, med `https://` och `vy://`; `/webb/protagonial`,
`/protagonial` och manifestet svarar 200, liksom de andra fem korten i webbläsaren och Gläntan. Kortets text stämmer med serverns egen
(fem mot fem, en jagad i varje lag, de fyra andra monster) och med varningen på titelbilden. Flaggans guldfall anger banan själva.

**Inte prövat:** granskaren har inte kört något cargo-kommando. Inte kända som körda: `vy-serve`s prov (bland dem `the_public_sites_flagships_are_whole`),
konformanssviten, clippy och format. Protagonial har inte spelats, varken i webbläsare eller i VyberWeb, och inte på telefon.

**Nya beroenden.** Inga. **Hotbild.** Ingen ny kod körs på sajten. Första sidan länkar till en tredje server utanför sajten, som två kort redan gör;
bilden ligger hos oss och inget hämtas därifrån förrän besökaren trycker.

**Rekommendation.** Merge.
