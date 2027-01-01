# #186 (först #185) – Arenas Skärgården i ny dräkt, egna händer, tre nya vapen och ny meny

Granskad gren: **arena-skar**. Granskaren skrev inte banan, händerna eller platsernas hus, men rättade fynd 1 och 2, bytte första sidans lista och
skrev menyn. Menyn är därför granskad för sig av en annan agent, sist på sidan.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Skärgården ritas av en plats ur smedjans recept: häll, snår, vatten, träd, stugor och båthus som växer ur reglernas egna klossar. Spelaren har händer i
handskar, och pistolen, automatkarbinen och kniven är nya, med omladdning del för del. `vy-place` kan nu ha hus, murar, staket, bryggor, båtar och lyktor. Hjorten i
Gläntan går runt stammar, och väktarens stål i Kullen håller på nära håll. Kullen och Gläntan ligger bredvid de andra två på första sidan, med knappen Spela.

**Spec-id som berörs.** Inga. Arena går från ABI 1.6 till 1.10, som är fryst och släppt i 0.9.0: en äldre klient visar reservtexten.

**Risk.** Att det man ser inte är det man kan skjuta. Den prövas hårt: `skar_tests` drar 120 000 blickar mellan platser där någon kan stå och jämför reglernas svar med
trianglarna som ritas, högst tolv centimeter fel vid en kant. Reglerna och rummet har inte en ändrad rad.

**Fynd.**

1. *Medel, rättat här:* Arenas prov föll ibland när många sidor kördes på en gång: räkningen av trianglar delades mellan dem (`three.rs`). Nu har varje prov sin egen.
   I sidan finns bara en, så spelaren har aldrig märkt det.
2. *Medel, rättat här:* smedjans provscen `vy-place/examples/stage` byggde inte sedan vattnet fick veta vem som ser det. Byggtjänsten hade sagt nej till varje plats.
3. *Medel, kvar:* modulen är 7,1 MB av 8. De gamla gubbarna och vapnen ligger i den. De ska ut till filer innan nästa bana läggs in.
4. *Medel, kvar:* de gamla armarna syns tills de nya är laddade, flera sekunder på en långsam dator. De borde laddas i lobbyn.
5. *Litet, kvar:* en enstaka bild kostar 7,8 miljoner av 8 när vapnen byggs med tio figurer i bild. Två i rad hade gett ett hack, och proven ser till att det inte blir två.
6. *Litet, rättat här:* menyns val av spel låg för tätt när fönstret är lägre än 600 punkter, och menyn såg gammal ut bredvid banan. Den är omgjord.
7. *Litet, kvar:* ett recept som skickas in till smedjan får inte bygga hus än. Den säger nej i klartext.

**Bevis.** Arenas 374 prov två gånger i rad, reglernas 534, `vy-place`, Kullen och Gläntan gröna. 29 guldbilder omgjorda och sedda, övriga Arenabilder gröna hos byggagenten.
Spelad av granskaren i Chrome med webbvisningen och ett riktigt rum: start på 12 sekunder på en dator utan grafikkort, Flaggan, musen låst, flaggan tagen av en robot.
**Inte prövat:** ett riktigt grafikkort, telefon, två människor i samma rum, och hur måsarna låter.

**Nya beroenden.** Arena använder `vy-place`, som redan finns i repot. **Hotbild.** Oförändrad. **Rekommendation.** Merge.

## Menyn (Arena 37), granskad av en egen agent

**Dom.** Inget sätt att fastna hittat. Flikarna var trasiga i låga fönster. Det är rättat, och ett prov vaktar det i tio fönster, på alla flikar, med noll till nio rum
(`menu::tests::nothing_lies_over_another_in_any_window`).

**Vad ändrades.** Startmenyn öppnar på de fem spelen, stora till vänster över Skärgården, som ses från fyra håll i tur. Flikarna och namnet ligger i en list överst, rummen i
en egen ruta. Pausmenyn har samma list. Bakom menyn byggs bara första banan, det alla banor behöver och Skärgården.

**Fynd.**

8. *Medel, rättat:* panelen var för låg i fönster under 640 punkters höjd: knappar låg på val, och rutorna för tangenterna var fyra punkter höga. Låga fönster har nu
   lägre rader, kortare ord och vägen in bredvid koden. Smala fönster har två spalter och tangenterna i en.
9. *Medel, rättat:* de andra banornas bitar byggdes mellan ronderna i ett rum, och en del tar mer än en hel bild (mätt: 9,6 miljoner i den gamla sidan, 11,7 med den nya
   bakom). Nu bygger ett rum bara sin egen bana.
10. *Medel, rättat, äldre än ändringen:* Enter på en knapp man tabbat till startade en match. Nu är Enter knappens, och i namnfältet gör Enter det fliken säger.
11. *Medel, rättat:* rumslistans spalter gick ihop med långa koder. Bredare ruta, och under 500 punkter bara rum, spel och spelare.
12. *Litet, rättat:* felraden låg under panelen, "Ansluter" stod på ljus bild, mätaren räknade banor som inte byggs, gräset räknades från fel öga, en gul ram låg kvar
    efter musklick, skärmläsaren fick inte beskrivningen, och "Ingen spelar just nu" stod innan servern svarat.
13. *Litet, rättat:* "sex cyklar" stämmer inte på Lavinen, där man åker skidor och släde. Det heter "sex lag om två".
14. *Litet, kvar:* försvinner det valda rummet ur listan gör Enter ingenting förrän man klickar någon annanstans.
15. *Litet, kvar:* fönster smalare än 360 eller lägre än 390 punkter är inte prövade.
16. *Medel, rättat, hittat av byggservern:* sidans största funktion hade 1 704 förgreningar, och provet vill ha högst en tredjedel av klientens gräns, 1 365. Klienten hade
    tagit emot sidan. Delarna hålls nu isär (`inline(never)`).

**Bränsle.** 1 500 bilder i menyn: som mest 5,3 miljoner av 8, medan allt byggs. Förut 9,6.
