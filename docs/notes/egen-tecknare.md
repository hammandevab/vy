# En egen tecknare i klientens fönster

Klienten ritar sitt fönster på två sätt: med OpenGL, och med processorn när OpenGL inte går. Ett program som byggs med
klientens crates kan nu ha ett tredje sätt och lämna det till `vy_shell::window::run_with`. Klienten själv har inget
sådant och ritar som förut (`run`).

**Vad tecknaren får.** Fönstret, innan det visas, och sedan skalet vid varje bild: sidans lista, bilder och modeller
(`Shell::page_layer`), klientens egna rader (`Shell::frame`, genomskinlig där sidan syns) och vilka rader som ändrats.

**Vad den inte får.** Den ska inte bestämma något: vilken sida som visas och vad sidan får göra sägs av skalet som förut,
och sidorna körs i sina egna processer. Den får inte mer än vad GL-vägen redan har, men det är hela skalet, så att den
bara ritar är en överenskommelse.

**Vad listan får kosta** räknas av den som ritar, här som i klienten (SPEC-5.3.3). `vy_render::layer_charge` säger vad
3D-lagret kostar och var listan tar slut om det inte ryms, och `render_over` räknar resten efter det. Rapporten går till
skalet (`page_drawn`), som säger till sidan. Ett lager den inte kan rita lämnar den till klientens egen väg
(`PageLayer::raster`).

**Flikarnas processer** är samma program, startat med `--tab`. Ett sådant program svarar på det med
`vy_shell::tab::process`, före allt annat; annars öppnar det ett nytt fönster för varje flik utan slut.

**När den inte går.** Kan den inte öppnas prövas klientens egna sätt som vanligt, och flikarnas logg säger varför. Slutar
den gå, eller får den panik någonstans, ritar processorn resten, som när OpenGL försvinner. Att processorn kan ta över
ett fönster som tecknaren haft Vulkan eller Direct3D i är inte prövat på Windows.

**Det platta för sig.** `vy_render::render_over` ritar bara listans 2D-del, över ingenting: förmultiplicerade
bildpunkter, genomskinliga där inget ritas. Den som ritar 3D-lagret på sitt eget sätt lägger den ovanpå. Över vitt är
det bilden referensen ritar, så när som på avrundningen i varje genomskinligt lager.

**Vad det inte säger.** En sådan klient är en Vy-klient bara om den passerar konformanssviten (SPEC §12). Hur nära
referensen ett 3D-lager ska vara (SPEC-11.3.3) gäller den också.

winit skickas med ut (`vy_shell::window::winit`), så att tecknaren talar om samma fönster som klienten.
