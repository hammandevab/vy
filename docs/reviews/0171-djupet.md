# PR #132 – Djupet: en bosstrid att spela

Granskat: `bd9a795` mot `github/grafik-trangsel`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En ny exempelsida: en svärdsman mot en jättekrabba på ett sjunket skeppsdäck. Provbygget för Windows får
en startfil för den, och GL-testet ritar nu två hela spel mot referensen.

**Spec-id som berörs.** Inga. Klientens kod är inte ändrad, bara testerna runt den.

**Risk.** Liten. Sidan ber om inga rättigheter, når inget nät och sparar inget. Ett fel syns i spelet och ingen annanstans.

**Fynd.** Inga i den här PR:en. Startfilen har fått ett fel av en senare ändring; det står i 0187, fynd 2.

**Bevis.** CI är grön. Spelets sju egna tester är gröna här. Jag tog bort regeln att en rullning skyddar, och två av dem
föll. Ett test i `vy-dev` håller figurerna till det importen gör av källfilerna.

**Nya beroenden.** Inga. `libm`, som sidan hade här, försvinner i #134.

**Hotbild.** Oförändrad. Modellfilerna bär inga namn eller sökvägar från den dator de gjordes på. Figurerna är gjorda med
AI-modeller, och `FIGURER.md` säger hur och att ägaren har sagt ja.

**Inte prövat.** Spelkänslan och ett riktigt grafikkort, som PR-texten också säger.

**Att göra för ägaren.** `CLAUDE.md` räknar inte upp `djupet`, `hamnen` och `angen` bland modulerna.

**Rekommendation.** Merge.
