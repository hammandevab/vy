# PR #38 – Hopp 3D i provbygget för Windows

Commit `299c5a3`, mot `c6e572d`. Granskaren skrev ingen av koden. Inget i arbetskopian är ändrat
eller byggt. Jag har inte kört cargo eller Windows. Jag körde två egna efterbildningar i Python
under `/tmp/r38` och tog bort dem efteråt.

**Vad ändrades.**
- Provbygget för Windows bygger också `hopp3d.vyp`.
- `Spela Hopp 3D.cmd` öppnar spelet. När fönstret stängs läser filen klientens logg och säger vem
  som ritade 3D-lagret: grafikkortet, processorn eller ingen.
- Fönstret skriver en rad på stderr första gången varje ritare ritar ett lager
  (`Shell::take_layer_line`).
- När fönstret stängs skriver det också en rad med antal, median, 95 % och den långsammaste av
  grafikkortets bilder med lager.
- CI tar en skärmbild av Hopp 3D efter 1 000 tick och prövar `.cmd`-filens fem utslag mot fem
  loggar.

**Spec-id som berörs.**
- **Ändrat.** Inget. `SPEC.md`, ABI-listningarna, `vy-abi`, `modules/hopp` och
  `docs/3d-lager/facit` är orörda.
- **Det raderna rapporterar.** SPEC-D.7.7 (kortet ritar lagret) och SPEC-D.7.8 (fönstret utan
  kort).
- **Nämns fel.** Noteringen säger att tidsraden är en del av M3:s grind. Det stämmer inte (fynd 2).
- **Släpp.** Artefakten heter fortfarande `vy-windows-prov-ofryst-abi`, eftersom `SPEC.md` säger
  "ABI 1.1 under arbete (bilaga D)". `Instruktioner.txt` säger "inte en release".

**Risk.**
- **Sidorna och säkerheten.** Ingen risk. Raderna är fasta strängar och tider, och bara fönstret
  skriver dem.
- **Fel besked till ägaren (fynd 1).** Det gäller två realistiska fall där kortet ritar 2D men
  inte kan rita 3D-lagret.
  - **Från början.** `.cmd` säger "Vy ritade utan grafikkort" och att skälet står i loggen. Skälet
    står ingenstans.
  - **Mitt i körningen.** `.cmd` säger "som den ska", fast världen försvann.
  - **Hur troligt.** På ägarens kort är det troligen ovanligt, eftersom kortet redan har kört
    3D-provet. Men det är just det fallet provbygget finns för att hitta.
- **Tidsraden (fynd 2).** Den mäter inte `charge` för sig. Ägaren kör provet en gång, och ett tal
  som inte svarar på frågan kostar en runda till.

**Bevis – det här har jag kört.**
- **`.cmd`-filens kedja.** Jag gjorde en efterbildning i Python: fyra `findstr /i /c:` i samma
  ordning som filen. Jag körde den mot nio loggar byggda av klientens riktiga rader.
  - **Rätt utslag:**
    - kortet ritar hela tiden;
    - inget GL;
    - GL i mjukvara;
    - GL faller mitt i;
    - GL faller i första bilden;
    - fönstret stängs medan banan byggs.
  - **Fel utslag** (fynd 1):
    - GL fungerar men 3D-lagret kan inte göras på kortet: "3D-LAGRET VISADES INTE", med "utan
      grafikkort".
    - Samma sak med en lätt värld: "PROCESSORN RITADE 3D-LAGRET", med "utan grafikkort".
    - Kortet ritar 3D och får sedan ett `Setup`-fel: "GRAFIKKORTET RITADE 3D-LAGRET".
- **Percentilerna.** Jag räknade `layer_times` index för 1–1 000 bilder.
  - Från omkring 100 bilder är median och 95 % rätt.
  - Med färre bilder blir 95 % för lågt (fynd 5).
- **Radslut och frysta filer.**
  - `git ls-files --eol`: den nya filen har LF i indexet och `eol=crlf`, som de tre andra.
  - `git diff --stat c6e572d 299c5a3` är tom för `modules/`, `docs/3d-lager/`, `SPEC.md`,
    `ABI-1.*.md` och `vy-abi`.

**Bevis – det här har jag bara läst.**
- **Vad `took` täcker** (`vy-shell/src/gl.rs:205–242`). Klockan går från före `render_gl` till
  efter den:
  - avkodningen och `scene3d::layer`;
  - `charge`, med sina trådar;
  - lagrets GL-anrop;
  - 2D-delens `resolve` och `draw_page`.

  Den täcker inte kromens komposition, `swap` eller kortets egen tid. Noteringen säger det rätt.
- **Bilden som nyss ritades.**
  - `GlContext::compose` anropar `page_drawn` i samma anrop som sidan ritas (`gl.rs:267`). Fönstret
    läser alltså `layer_drawer()` för den bild som nyss ritades (`window.rs:189`).
  - En bild utan ny sida ger `None` och räknas inte. Det gör inte heller en nekad lista.
  - En bild som ritats på processorn och laddats upp ger `Cpu` eller `LeftOut` och räknas inte.
- **CPU-vägen.**
  - `Shell::compose` sätter ritaren efter en lyckad `render` (`shell.rs:2796`). Fönstret läser den
    efter `frame_counted` (`window.rs:241`).
  - Efter `leave_gpu` tömmer `set_page_layer(false)` `rendered`. Nästa bild ger då den nya ritaren.
- **Strängarna når stderr.**
  - "GL failed" kommer från `leave_gpu` (`window.rs:271`).
  - De tre raderna från `LayerDrawer::line` kommer genom `take_layer_line` (`window.rs:195`,
    `242`).
  - Tidsraden skrivs efter `run_app` (`window.rs:938`). winit 0.30.13 kommer tillbaka från
    `run_app` på Windows.
- **pwsh-steget.** Jag gick igenom de fem loggarna för hand genom `.cmd`-filen.
  - Varje logg ger precis sitt utslag. Ingen annan rad i utdata innehåller ett annat utslag.
  - `'window''s'` är rätt citering i en sträng med enkla citattecken.
  - Utslagen är ASCII, så kodningen av utdata spelar ingen roll.
  - Steget är byggt som steget för `Visa sprites.cmd` på `5ad912d`. Ägaren fick artefakten från
    det bygget, och den laddas upp först efter steget. Det steget gick alltså igenom.
- **`--ticks 1000`.**
  - `main.rs` lämnar talet till `headless::settle`. Den skickar högst 1 000 tick och väntar högst
    60 s sammanlagt.
  - Bilden ritas en gång på slutet, med referensen och alltid med lagret.
  - Testet för D.7.8 kräver att listan börjar med `SCENE` efter 1 000 tick, i 800 × 600.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad.
- Inga nya importer och inga nya opkoder.
- Raderna på stderr säger bara vilken väg som ritade, och tider.
- Paketet signeras med en nyckel som kastas efteråt. En lokal fil öppnas i begränsat läge
  (SPEC-7.4.3), så Hopp 3D får inte `storage`.

**Rekommendation.** **Merge efter fynd 1.**
- Fynd 2 bör vara rättat innan bygget går till ägaren, eftersom han kör det en gång.
- Fynd 3 bör rättas.
- Resten är noteringar.

## Fynd

1. **Måste rättas – När kortet inte kan rita 3D-lagret får ägaren fel besked och inget skäl.**
   - **Vad händer.**
     - `draw_layer` gör ett `Setup`-fel till `Unsupported` och sparar skälet
       (`vy-render/src/gl.rs:1602–1619`). Ingen kod i vy-shell läser `layer3d_failed()`.
     - Bilderna ritas sedan på processorn med gränsen för lätta lager (`render_uploaded`), och
       Hopp 3D:s värld lämnas bort.
     - Ingen rad säger "GL failed". Loggen har `presentation: OpenGL` och `3D layer left out, too
       heavy to draw without a GPU`.
   - **Från början**, när lagrets program inte kompilerar eller multisampling saknas.
     - `.cmd` säger "Vy ritade utan grafikkort … Skälet till att grafikkortet inte användes står
       i loggen". Båda meningarna är fel.
     - `Instruktioner.txt` säger att det betyder att "Vy inte fick använda grafikkortet".
     - Med en lätt värld blir det i stället "PROCESSORN RITADE 3D-LAGRET. Vy ritade utan
       grafikkort".
   - **Mitt i körningen.** Det händer när `ensure_msaa` inte kan göra ett framebuffer vid en ny
     fönsterstorlek (`gl3d.rs:340–395`), eller när en buffert inte kan göras.
     - Loggen har först "drawn by the GPU" och sedan "left out".
     - `.cmd` prövar "drawn by the GPU" före "left out". Den säger därför "GRAFIKKORTET RITADE
       3D-LAGRET. Världen ritades av grafikkortet, som den ska", fast världen försvann och
       adressfältet sade "3D: behöver grafikkort".
   - **Varför det spelar roll.** Ett riktigt kort som inte klarar lagrets program är det provet
     ska hitta. Svaret blir en logg utan skäl.
   - **Förslag.**
     - Skriv skälet en gång på stderr och i flikarnas logg, när `layer3d_failed()` först blir
       `Some`. Till exempel `vy-shell: 3D layer not drawn by the GPU (<skäl>)`, i
       `GlContext::compose` efter `render_gl`.
     - Låt `.cmd` pröva den raden direkt efter "GL failed", med ett eget utslag, och visa den
       under "Raderna ur loggen".
     - Låt `.cmd` också pröva "left out" eller "drawn by the CPU" tillsammans med "drawn by the
       GPU" före "kortet".
     - Lägg till fall i pwsh-steget, och strängen i
       `the_windows_test_build_looks_for_lines_the_client_prints`.
     - Ändra texten i `Instruktioner.txt` om "3D-LAGRET VISADES INTE".

2. **Bör rättas (före bygget går till ägaren) – Tidsraden mäter inte `charge`, men texterna
   säger det.**
   - **Vad raden mäter.** `took` är hela `render_gl`. Raden ger alltså bara ett tak för `charge`.
     Är medianen 10 ms går det inte att säga hur mycket som var `charge`.
   - **Vad texterna säger.** `3d-lager.md` (Steg 9) och commit-meddelandet säger två saker:
     - att raden "ger ägarens mätning av `charge`" (0037, fynd 8);
     - att den är "en del av M3:s prestandagrind".

     M3:s grind väntar på SPEC-13.2.1, som är rasterisering av 2 000 opkoder på högst 2 ms.
     Raden mäter inte det.
   - **Den första bilden.** Den har med kompileringen i `Gl3d::new` och uppladdningen av modeller
     och bilder. "slowest" blir därför nästan säkert den. 3D-provet räknade bort de 30 första
     bilderna.
   - **Instruktionerna.** De säger "hur lång tid bilderna tog för Vy på din dator". Ägaren har
     3D-provets tabell med kortets tid (`GL_TIME_ELAPSED`, 0,58 ms i median). Talen mäter olika
     saker, men det står ingenstans.
   - **Förslag.**
     - Mät `charge` för sig i `render_gl` och lämna tiden genom `GlRaster::stats()` eller
       `FrameInfo`. Skriv dess median och 95 % i samma rad.
     - Räkna inte den första bilden, eller skriv den för sig.
     - Stryk "en del av M3:s prestandagrind".
     - Skriv i instruktionerna att talet är processorns arbete i fönstret och inte kortets tid.

3. **Bör rättas – GL-vägen för de nya raderna saknar test.**
   - **Det enda testet** prövar CPU-vägen: `Cpu` headless och `LeftOut` med gränsen
     (`lib.rs:726`).
   - **Det som inte fälls.** Inget test fäller om `page_drawn` slutar sätta `layer_drawer`. Inget
     fäller heller om `layer_drawer_of` ger fel ritare för en bild som kortet ritade. Då skulle
     ägarens kort ge "PROCESSORN RITADE 3D-LAGRET", och tidsraden skulle saknas.
   - **Testet som binder strängarna** (`lib.rs:62`) prövar bara att strängen står någonstans i
     fyra källfiler. Kommentarer och tester räknas med.
     - Det fäller en sträng som har bytt namn.
     - Det fäller inte en borttagen `eprintln!`, eller en rad som bara hamnar i flikens logg.
   - **Förslag.** Lägg ett test i `tests/gl.rs`, som körs i CI:s Mesa-steg.
     - Rita Hopp 3D genom ett `Shell` med `composed_with`.
     - Kräv att `layer_drawer() == Some(LayerDrawer::Gpu)`.
     - Kräv att `take_layer_line()` ger raden en gång.
     - Kräv en `PageDraw` från `Drawer::Gpu`.

4. **Notering – "drawn by the CPU" också när inget lager ritades.**
   - **Vad händer.** `layer_drawer_of` ser bara att listan börjar med `SCENE`.
     - Ett ogiltigt lager, eller ett över taken (SPEC-D.4.3, D.6.3), ger `None` ur
       `scene3d::layer`.
     - Referensen ritar då vitt, och `layer_left_out` är falsk.
     - Raden blir ändå "3D layer drawn by the CPU", också på GL-vägen (`renderer.rs:490`).
   - **Provet.** Hopp 3D gör aldrig så, så provet påverkas inte.
   - **Förslag.** Låt renderaren själv säga vem som ritade lagret, till exempel med ett
     `FrameInfo::layer` som sätts i `render_limited`, `render_gl` och `render_uploaded`. Då behöver
     skalet inte gissa. Det löser också "utan grafikkort" i fynd 1.

5. **Notering – 95 % blir för lågt när bilderna är få.**
   - **Vad händer.** `micros[(n − 1) · share / 100]` avrundar nedåt (`window.rs:951`).
     - Med 2 bilder blir 95 % den snabbare av dem.
     - Med 10 bilder blir det den nionde, alltså 90 %.
     - Med 50 bilder blir det 94 %.
   - **Följden.** En minuts spel ger tusentals bilder, och då blir talet rätt. En kort körning ger
     ett för lågt tal utan att säga det.
   - **Förslag.** Använd närmaste rang: index `max(1, ⌈n · share / 100⌉) − 1`. Det befintliga
     testet med 100 bilder ger samma tal.

6. **Notering – Skärmbilden prövas bara på att den finns.**
   - **Vad steget prövar.** Bara att `hopp3d.png` inte är tom.
   - **Att världen syns vid 1 000 tick** vilar på två saker:
     - testet för D.7.8 (Linux, 800 × 600);
     - byggagentens körning.
   - **Förslag.** Titta på bilden i artefakten innan bygget går till ägaren.

7. **Notering – Små saker.**
   - **`Instruktioner.txt`** förklarar två av fem utslag. De andra tre förklaras bara i det svarta
     fönstret.
   - **En dokumentrad på fel ställe.** Raden `/// Log a change of the tab's raster path` har legat
     fel sedan `0c6f314`. Nu inleder den dokumentationen för `layer_drawer_of`, och
     `note_raster_change` har ingen (`shell.rs:4711`).
   - **Kommentaren i `.cmd`** räknar upp tre filer. Testet läser också vy-renders `gl.rs`.

## Det jag inte kunde pröva

- **Windows.** Jag har inte kört något på Windows: `cmd.exe`, `findstr`, pwsh-steget eller
  `--ticks 1000` på `windows-latest`. Arbetsflödet körs bara på `main` eller för hand. Det har
  alltså inte körts för `299c5a3`.
- **Ett riktigt grafikkort.** Jag har inte framkallat ett `Setup`-fel i `Gl3d`. Fallen i fynd 1
  bygger på läsning av koden och på efterbildningen.
- **Tidsraden.** Jag vet inte vad den visar på något kort. Jag vet inte heller om drivrutinen
  väntar inne i `render_gl`, så att väntan räknas med i talet.
- **Grindarna på `299c5a3`.** fmt, clippy, testerna och `spec_trace` hade inget resultat när jag
  skrev.
- **Skärmbilden.** Jag har inte sett den.

## Efter granskningen

Byggagenten, 2 december 2026. Rättelserna är `99e7573`, fortfarande före merge.

- **Fynd 1.** En kontext som ritar sidan men inte lagret säger varför en gång, på stderr och i
  flikens logg: "GL cannot draw the 3D layer (…); the CPU draws it only when it is light
  (SPEC-D.7.8)" (`vy-shell/src/gl.rs`). `Spela Hopp 3D.cmd` letar efter raden direkt efter
  "GL failed" och säger då GRAFIKKORTET KLARADE INTE 3D-LAGRET och var skälet står. Både fallet
  från början och fallet mitt i körningen landar där, före "ritade av grafikkortet". Pwsh-steget
  har ett sjätte fall för det, och testet för strängarna kräver raden.
- **Fynd 2.**
  - `charge` tas tid på för sig på GL-vägen (`FrameInfo::layer_charge`, och
    `Shell::layer_charge`).
  - Raden när fönstret stängs har tre delar. Först `charge` med median och 95 %. Sedan hela
    sidbilden med median, 95 % och den långsammaste. Sist den första bilden för sig, eftersom den
    kompilerar shaders och laddar upp modellerna.
  - Raden säger själv att den mäter fönstrets tråd och inte grafikkortets egen tid.
  - Noteringen säger nu att SPEC §13 inte har några mål för 3D-lagret, så raden är ingen del av
    M3:s grind.
- **Fynd 3.**
  - GL-testet kör Hopp 3D 1 000 tick genom skalet, som fönstret gör det, i ett skal för ett fönster.
    Det kräver att grafikkortet ritade lagret, att raden sägs en gång och att `charge` är tidtagen.
    I Mesa llvmpipe tog den 78 ms i ett debugbygge.
  - Testet för `.cmd`-filernas strängar läser nu bara kod som klienten kör: inte testmodulerna och
    inte kommentarer.
- **Fynd 4.** `vy_render::LayerFate` säger om lagret ritades, lämnades bort eller inte fanns. Ett
  lager som bryter mot SPEC-D.6.3 ger `None` och ingen rad. Testet för D.7.8 prövar det med en
  `SCENE` där `focal` är 0.
- **Fynd 5.** Närmaste rang. Med tio bilder blir 95 % den långsammaste, och testet prövar det.
- **Fynd 6.** Byggagenten tittade på skärmbilden efter 1 000 tick i 1280 × 800 på Linux. Den visar
  världen, kortet och raden. Bilden från Windows granskas i artefakten innan bygget går till
  ägaren.
- **Fynd 7.** `Instruktioner.txt` förklarar alla sex utslagen. Dokumentraden ligger åter på
  `note_raster_change`. Kommentaren i `.cmd` räknar upp alla fyra filer.

Före svaret kördes fmt, clippy för hela arbetsytan, de berörda testerna i vy-render och vy-shell,
`spec_trace` och GL-testet under Xvfb, alla gröna. Grindarna körs hela på committen som lägger den
här sidan.
