# Förstudie: Vy i de stora webbläsarna

Gren `webb-forstudie`. Ägaren bad om en första titt på att bygga klienten som ett tillägg i de stora
webbläsarna. Resultatet är `docs/webb/README.md`. Ingen kod är ändrad.

## Efter granskningen

Granskningen (`docs/reviews/0067-webb-forstudie.md`) prövade varje påstående mot källorna och mot
klienten. Den fann tre fel som måste rättas, sex saker som borde in innan ägaren beslutar och tre
små. Alla tolv är inarbetade, och dokumentet är omskrivet efter dem:

- **Fynd 1.** Förstudien lät en besökare utan tillägg logga in med namn och lösenord i
  webbvisningen. Det är borta: sajten väljer programmet som tar emot lösenordet, och en oärlig sajt
  kunde då vara besökaren överallt. Utan plånbok är besökaren okänd.
- **Fynd 2.** Ett tillägg kan inte ta emot `vy://`, varken i Firefox eller i Chrome. Den enkla
  vägen står nu i stället: klienten anmäler sig hos systemet för `vy://`, vilket den inte gör i
  dag.
- **Fynd 3.** Konformanssviten kräver inte samma bränsleräkning som klientens. Skälet till samma
  räkning är determinismen (princip 5), och det står nu så.
- **Fynd 4.** Ett eget avsnitt säger rakt ut att säkerheten blir en webbsidas: signaturen, kontrollen
  mot DNS, nyckelloggen, det begränsade läget och frågorna skyddar ingenting när sajten själv
  serverar programmet.
- **Fynd 5.** Att plånboken är litet och släpps igenom av butikerna var inte visat. Avsnittet säger
  nu vad som inte är visat, och att Mozilla ska frågas först.
- **Fynd 6 och 7.** Bränslet är svårare än det stod, och tabellen sa "inget" där det finns glapp.
  Båda är rättade, och raderna om att skriva text, tillgänglighet och urklipp har kommit till.
- **Fynd 8.** Webbvisningen kallas inte längre en klient, och ett av ägarens beslut är om den
  säkerheten räcker.
- **Fynd 9.** "Butikerna förbjuder" var för starkt. Det står nu att reglerna är osäker mark, och de
  bättre skälen står först: ingen installation, och det fungerar där tillägg inte finns.
- **Fynd 10–12.** Kostnaderna, ordet för grafikkortets ritprogram och småsakerna.
- **Språket.** Granskarens förslag till enklare ord är tagna, och webbläsarens egna namn står nu i
  en kolumn som säger att de är just det.

W0 svarar nu på tre frågor i stället för två, som granskaren föreslog.
