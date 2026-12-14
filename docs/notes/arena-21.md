# Arena 21: glidning med dubbeltryck, och cykeln som sladdar

Grenen `cykelglid`. Ägarens två önskemål efter Arena 20 (PR 49).

## Vad som är gjort

- **Glidningen kräver två snabba tryck på ducka.** Sidan räknar trycken: ett andra tryck inom
  0,3 sekunder (`DOUBLE_TAP_MS`, samma som för spurt med två tryck på framåt) är en glidning, om
  figuren springer eller spurtar. Draget som trycker ner ducka säger det med en ny flagga,
  `Input::Move::slide`, bit 5 i dragets flaggor. Trådens version är 18. Rummet ger en glidning
  bara när flaggan är satt och draget trycker ner ducka (`State::moved_as`). Det första trycket
  duckar som förut och avslutar en spurt, så glidningen börjar ur löpningen. Den är lika snabb.
- **Cykeln går åt sidan igen.** Rummet och sidan låter den gå åt sidan lika fort som framåt; bakåt
  går den som förut i halv fart. Det var ägarens beslut i granskning 0088, fynd 8, och 0092, fynd 8,
  som han nu ändrar.
- **Cykeln hörs.** `ride` (navets frihjul, kedjan och däckens sus, 0,55 s, tre tagningar) spelas
  varje halvt varv av vevarna medan cykeln rullar fortare än 1,5 m/s, som steg för den som går.
  `screech` (gummi som fäster och släpper, runt 1,1–1,3 kHz med övertoner, 0,8 s, tre tagningar)
  spelas var 0,6 s medan cykeln går mer än 3 m/s åt sidan. På gräs och sand spelas glidningens
  ljud för det underlaget i stället. `ljud.vyl` är 1 723 954 byte, och de gamla ljuden är
  oförändrade byte för byte.
- **Cykeln sladdar synligt.** En annan spelare på cykel som går åt sidan vrids upp till 0,64
  radianer mot det håll den går och lutar sig upp till 0,18 radianer in, mer ju fortare den går.

## Mått

- `glid` börjar två bilder senare (Ctrl, släpp, Ctrl). Guldbilden är ny och visar samma glidning.
- Det sidan håller av ljud är 13 892 562 byte, mot 13 503 522 förut.

## Att pröva

- Två tryck på Ctrl när du springer: en glidning. Ett tryck: du duckar.
- Cykla och håll A eller D: åt sidan i full fart, med tjut på asfalt och skrap på gräs.
