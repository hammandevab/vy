# En egen tecknare i klientens fönster

Klienten ritar sitt fönster på två sätt: med OpenGL, och med processorn när OpenGL inte går. Ett program som byggs med
klientens crates kan nu ha ett tredje sätt och lämna det till `vy_shell::window::run_with`. Klienten själv har inget
sådant och ritar som förut (`run`).

**Vad tecknaren får.** Fönstret, innan det visas, och sedan skalet vid varje bild: sidans lista, bilder och modeller
(`Shell::page_layer`), klientens egna rader (`Shell::frame`, genomskinlig där sidan syns) och vilka rader som ändrats.

**Vad den inte får.** Den bestämmer inget. Vilken sida som visas, vad sidan får göra och vad listan får kosta sägs av
skalet som förut, och sidorna körs i sina egna processer. Den får inte mer än vad GL-vägen redan har.

**När den inte går.** Kan den inte öppnas prövas klientens egna sätt som vanligt. Slutar den gå, eller får den panik,
ritar processorn resten, som när OpenGL försvinner.

**Det platta för sig.** `vy_render::render_over` ritar bara listans 2D-del, över ingenting: förmultiplicerade
bildpunkter, genomskinliga där inget ritas. Den som ritar 3D-lagret på sitt eget sätt lägger den ovanpå. Över vitt är
det samma bild som referensen ritar.

**Vad det inte säger.** En sådan klient är en Vy-klient bara om den passerar konformanssviten (SPEC §12). Hur nära
referensen ett 3D-lager ska vara (SPEC-11.3.3) gäller den också.

winit skickas med ut (`vy_shell::window::winit`), så att tecknaren talar om samma fönster som klienten.
