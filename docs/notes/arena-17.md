# Arena 17: kniven som stannar, ramper och två dubbelt så stora banor

Gren `arena17`. Ägarens önskemål (12 december): zonbanor ungefär dubbelt så stora som de som
finns, med höjdskillnader (ramp, tunnel, bro, trappa) så att inte allt står på en platta, och samma
slags bana för utslagning. Dessutom försvann kniven man köpt efter en runda.

## Vad som är gjort

- **Kniven.** Varje runda började med att figurens kniv sattes tillbaka till den vanliga
  (`f.blade = 0`). Nu behåller figuren den kniv den köpte senast, rond efter rond och match efter
  match (`a_knife_of_another_make_is_kept`).
- **Kanalen** (utslagning, 80 × 60 m, karta 8). En torrlagd kanal mellan lagen, staden 2,5 m över
  dess botten. Två broar och gången på en slussport över den; en trappa längs varje kajs mur och en
  slipramp skuren in i varje kaj ner i den; pråmar och lådor på botten. Startgården ligger nere på
  botten med en ramp upp i staden, en trappa upp till gatan norrut och en gränd söderut in i en
  kulvert: under staden till en gård öppen mot himlen, med en trappa upp åt var sida, och vidare
  under kajen ut i kanalen. Ett lager har ett platt tak fem meter upp med en trappa.
- **Varvet** (zoner, 96 × 80 m, karta 9). Zon A i en båthall med ett galleri längs bakväggen;
  zon B nere i en docka med kajer på tre sidor, en ramp upp på en av dem och en tunnel under en
  annan ut till där försvararna börjar. Mitt på står ett fartyg på sina pallar: däcket fem meter
  upp nås med en trappa till en ställning och en ramp därifrån, och under skrovet går man igenom.
- **Ramper.** Fyra nya utseenden (`look::RAMP_PX` … `RAMP_NY`, ett per riktning, vänds med sin
  låda). Reglerna går på en ramps steg som på en trappas (25 cm upp, 50 cm djupa), men varje steg
  ligger ett halvt steg lägre, så att sidan kan rita stegens toppar som en enda lutning genom deras
  mitt (`models::Slope`). En figur som står på ett av rampens steg ritas på lutningen, och reglerna
  ser den, skjuter från dess öga och träffar den där (`shot::shown`, granskning 0082, fynd 1).
  Står den på något annat (kajen vid sliprampen, toppen rampen leder upp till) ritas och träffas
  den där den står. Ett hopp från en ramp lyfter den ritade figuren på några frames. Steg på en tiondels meter provades först: rampen blev 25 lådor att gå upp
  och se bland, och en bild där figurer gick på dem kostade en femtedel av en frame mer.
- **Bottarnas karta** (`nav.rs`) rymmer nu 96 × 80 kvadratmeter (förut 64 × 64), höjderna i
  fyrtiondels meter i en byte. Den vet också hur högt det är ovanför varje punkt: en väg går inte
  från en bro ner till golvet under den, för en figur går ut på bron och inte ner. Bottarna går
  under broar och fartyg, inte över dem. Så ändrades också några vägar på de gamla banorna, där en
  väg från en container in under en container ovanpå den inte finns (det fallet är `lagret`:
  bottarna står annorlunda vid zonen).
- **Stora ytor i bitar.** Klienten tar betalt för rutan kring varje triangel i fönstret och i
  skuggkartan (SPEC-9.3.3), och kajernas släta ovansidor var två trianglar med rutor som täckte
  det mesta av fönstret. Sidan ritar nu en yta i bitar om högst åtta meter
  (`models::PIECE`): Kanalens bilder gick från 62–79 % av rasteriseringens budget till 41–53 %.
  Fyra meter gav 35–46 %, men gjorde byns tyngsta modell en fjärdedel av en frame dyrare att bygga.
- **Kartan i hörnet** visar det man går på högre upp (kajerna, broarna, rampen) ljusare ju högre
  det är.

## Mått

- Frames i Arenas fall: dyraste 73 % av budgeten (`fonsterhopp`, 72 % före). Kanalens och Varvets
  egna fall 57 % och 56 %. Den dyraste framen i `lagret` och `borgen` blev 7–8 enheter dyrare (60
  och 61 %); rasteriseringen blev billigare nästan överallt (dyraste bilden 62 %, 77 % före).
- Rummet: Arenas regelmodul 799 kB (641 före), mest för att bottarnas karta är större. Ett rum som
  hämtar ikapp tio sekunder i taget i tio minuter, med början på Kanalen, kostar som mest 46,6
  miljoner bränsle av 100 (32,1 i staden före); provets gräns är nu hälften, som för Byn. Det
  dyraste anropet i ett rum: 7,2 % på Kanalen och 9,6 % på Varvet, där bottarna första gången
  räknar ut vägarna över hela banan; gränsen är en tiondel, och Varvet har ett eget prov.
- Testernas trådar får 16 MB stack (`modules/arena/.cargo/config.toml`): ett test håller mer än en
  kopia av regelmodulens tillstånd på stacken i ett debugbygge. Filen gäller när cargo körs i
  `modules/arena`, som `tools/test_modules.sh` gör.

## Öppet

- Bottarna går inte på broar eller fartygets däck (kartan har en höjd per punkt).
- Inställningar per konto på servern är nästa steg (se arbetslistan).
