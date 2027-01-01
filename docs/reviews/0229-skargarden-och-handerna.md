# #185 – Arenas Skärgården i ny dräkt, egna händer, tre nya vapen och ny meny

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
