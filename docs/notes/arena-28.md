# Arena 28: Fabriken

Ägaren 15 december: nya banor ska vara stora och inte återanvända miljön med tegel och containrar,
utan till exempel "innanför en stor industri-fabrik utan utsida". Och när den första versionen var
en enda öppen hall: "vi inte kan ha en enda stor öppen sniperyta, blir liksom inget gameplay ... lite
mer labyrintig hantering med öppna ytor som komplement likt hur alla andra spel bygger banor".

## Vad som byggdes

- **Banan** (`maps::FACTORY`, nummer 4): Utslagning, 96 × 80 meter, turas om med Kanalen match för
  match. Ett rum öppnar på den ena eller den andra efter sitt frö, och Eget rum kan välja den.
  - Ytterväggar och tak tolv meter upp med takfönster, takbalkar med en lampa på varannan längd,
    en travers nio meter upp och ett rör längs norra väggen.
  - Inne i hallen väggar sju meter höga, en meter tjocka, på hela meter. Planlösningen skrivs i
    `tools/fabriken.py` (`python3 tools/fabriken.py plan.png` ritar den, `check` söker springor
    som testet, `rust` skriver halvan till `maps.rs`).
  - Tre vägar från varje lastkaj: lagret med fyra rader hyllor (4,5 m), Linjen mot mitten med press
    och transportband, och verkstaden med svarvar, fräs och pannrummet. Förrådet, verktygsrummet,
    kontoret och labbet mellan vägarna, och rörgångar med rörbuntar längs ytterväggarna.
  - Mitten är den enda öppna ytan, 24 × 24 meter, med ugnen (4 m) och en balkong 3,5 m upp längs
    norra sidan, nådd av en trappa i kontoret.
  - Dörrarna står inte i rad, väggar tvärs över rörgångarna gör deras vägar krokiga, och lådtravar
    står där en dörr annars ser rakt in i nästa rum. Den längsta fria siktlinjen, öga mot öga, är
    39,6 meter, och ingen på 20 meter eller mer når in på en lastkaj (granskning 0106, fynd 2; i
    den granskade versionen var den längsta 80 meter).
- **Igensvetsade stålportar** (`look::WELDED`): går sönder som en dörr men tar inget av skott, kniv,
  granat eller eld (`look::blast_only`). Bara sprängdeg tar bort dem. Två på varje halva: från
  förrådet in i mitten och från pannrummet ut i rörgången, pannrummets enda väg dit.
- **Barrikader** i kontorets dörr mot lagret och i labbets dörr mot verkstaden.
- **Nya utseenden:** korrugerad plåt, målat stål, gallerdurk, maskin, gult och svart, räcke, lampa
  och hylla (`look::CLADDING` till `look::RACK`). Fyra nya bilder ur `res/make_textures.py`:
  `hazard.png`, `grating.png`, `cladding.png` (korrugerad plåt, inte containerbilden) och
  `goods.png` (godset på hyllorna). Sidan ritar räcken som stolpar och ledstänger och hyllor som
  stolpar, hyllplan och gods. I reglerna är räcket bara dess överliggare, så att sikt och skott går
  under den som på sidan, och godset fyller hyllan så att det som stoppar ett skott syns.
- **Ljuset** (tema 8, hallens): solen hög genom takfönstren med strålar i dammet, dämpat ljus i
  övrigt, lamporna lyser själva. Inget utanför hallen ritas.
- **Tråden** har version 26, eftersom bana 4 är ny.

## Vad det kostade

- `arena.wasm` är 7,11 MB (taket 7,4) och regelmodulen 948 kB.
- Bottarnas rutnät läser inte det som ligger högre än en figur når (tak, balkar, travers, lampor).
  Annars kostade det 13 miljoner bränsle att öppna ett rum på servern, där taket är 10
  (granskning 0106, fynd 1).
- Klienten tar betalt för rutan om varje triangel, i fönstret och i skuggkartan. Därför är långa
  saker (ytterväggar, tak, balkar, travers, räckenas ledstänger) delade i längder om 10–12 meter.
  Hyllor, räcken och väggar väger mer i `models::look_weights`, så att ingen bild bygger för mycket.
- Tre nya fall (`fabriken`, `fabrikenbalkong`, `fabrikenlagret`), pausmenyns träd och bild med
  Fabriken bland banorna, och alla fall om, för trådens version.
- Testerna för en karta per spel, ljusen och gårdarna räknar med Fabriken. Två tester av sidans
  modeller håller inte räcken och hyllor mot lådornas sidor.

## Det som återstår

- Mer detaljerade föremål (tankar och rör som cylindrar, fat, gaffeltruck), som ägaren sa kommer
  senare.
- Golvmålning, gula gångar på betongen.
- Bottarna går inte genom sprängda stålportar och inte upp på balkongen: deras rutnät är banan som
  den ser ut när rundan börjar, med en höjd per punkt (granskning 0106, fynd 6). Samma sak gäller
  trasiga dörrar på Kanalen. Ett rutnät som byggs om när en port går sönder är ett eget arbete.

## Ett test som fick en regel till

`review_a_room_moves_every_figure_one_step_a_millisecond` (granskning 0063) följer varje figur med en
skugga. På Fabriken stod en bot på en spelares huvud när spelarens sena drag kom: spelaren reste sig
ur ducken i efterhand, och rummet lyfte boten med (Arena 9). Skuggan gjorde det bara när en figur
tog sitt eget steg. Nu godtar testet samma lyft efter ett drag, för de andra figurerna.
