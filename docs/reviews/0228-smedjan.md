# #184 – Smedjan: en assistent får figurer och platser ur ett recept

Granskad gren: **smedjan**. Granskaren skrev inte koden. Fynd 1 och 2 är rättade av granskaren, med prov.

**Dom.** Godkänd, när byggservern är grön. Den är av tills sajten får en adress och en nyckel.

**Vad ändrades.** Den som bygger sidor på sajten genom en assistent får två verktyg till: `vy_recipe_guide`, som säger hur ett recept skrivs, och `vy_smith`, som skickar
receptet till smedjan, en egen tjänst på det privata nätet, och lägger det som kommer tillbaka i ett utkast att bygga av. Byggtjänsten kan bygga sidor med en plats
(`vy-place`), säger vad bildens dyraste ruta kostade, och skickar en stor bild i färre färger i stället för att utelämna den.

**Spec-id som berörs.** Inga. ABI:t är orört. **Risk.** En ny väg in i en sidas filer. Den prövas ord för ord (`Thing::read`), och det som skrivs i källkod är a till z,
siffror och ändliga tal. Undantaget, `klipp` för figurer med svärd, är sagt i hotanalysen och har inte mer makt än det assistenten själv skriver.

**Fynd.**

1. *Medel, rättat här:* **ett svar som fick sajtens kod att stanna hade stoppat smedjan för alla** tills servern startades om, och kontot hade väntat för evigt: tråden som
   skickar recepten hade inget skydd (`smedja.rs`, `dispatch`). Nu misslyckas det receptet, och nästa börjar.
2. *Medel, rättat här:* **en smedja som inte svarar kunde hålla sajtens alla platser.** Guiden hämtades om för varje fråga, fem sekunder var, en åt gången. Nu frågas den
   en gång var tjugonde sekund. Prov: `a_silent_smithy_is_not_asked_by_everybody`.
3. *Litet:* `roll` i ett svar har ingen längsta längd (`forged.rs`). Hela svaret är högst 16 MiB, och rollen jämförs bara med kända ord.
4. *Litet:* ett konto kan hålla smedjan en stor del av en timme. Sagt i hotanalysen. Bör följas när den är på.
5. *Att göra före start:* Dockerfilerna är inte byggda. Byggtjänstens avbild byggs av byggserverns jobb `bilden`; smedjans har inget sådant än.

**Bevis.** `smedja`-proven 5 av 5, `vy-bygg` 12 av 12, och kedjan recept till publicerad sida körd lokalt av byggagenten med två egna recept. **Inte prövat:** på nätet, och en
assistent som aldrig sett guiden.

**Nya beroenden.** Inga. **Hotbild.** Ny: `docs/reviews/hotanalys-smedjan.md`, läst och i linje med koden. **Rekommendation.** Merge.
