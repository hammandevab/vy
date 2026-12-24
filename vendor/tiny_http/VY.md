# tiny_http 0.12.0, med en rättning

Det här är `tiny_http` 0.12.0 som den ligger på crates.io (`src/`, `Cargo.toml`, licenserna och
`README.md`; utan katalogerna med tester, exempel och mätningar, men med de tester som står i
källfilerna), med ändringarna nedan. Roten på arbetsytan pekar
hit med `[patch.crates-io]`, så `vy-serve` och `vy-dev` bygger med den här kopian. Varje ändrat
ställe i koden börjar med `Vy`.

## Varför

När en begäran släpptes läste biblioteket ut det som var kvar av dess kropp, i en buffert lika stor
som det som återstod av den uppgivna `Content-Length` (`EqualReader::drop`). Två följder, båda
funna av granskning 0047 (fynd 8):

- En enda begäran som uppgav en petabyte fick processen att be om en petabyte och avbrytas, vilken
  metod och adress den än hade. Det gällde `vy-serve` sedan M3.
- En begäran som uppgav en megabyte och sedan teg höll tråden som hade svarat på den. `vy-serve`
  har fyra sådana trådar.

## Ändringen

**Det en hanterare lämnar oläst av en kropp läses inte, och anslutningen tar ingen begäran efter
den.** Regeln avgörs när begäran byggs, av det biblioteket redan vet:

- En kropp på högst 1 024 byte med uppgiven längd läser biblioteket som förut i sin helhet på
  anslutningens egen tråd, innan begäran lämnas över. För den är ingenting ändrat.
- Varje annan kropp ligger kvar på anslutningen åt hanteraren: en längre, en utan uppgiven längd,
  en som sänds först efter `Expect: 100-continue`, och hela anslutningen efter
  `Connection: upgrade`. En sådan begäran är den sista på sin anslutning, och svaret säger det
  med `Connection: close`.

I koden:

1. `src/util/equal_reader.rs`: `Drop` är borttagen. Inget läses när läsaren släpps.
2. `src/request.rs`: fältet `last_on_connection`, satt där kroppen lämnas kvar; metoden
   `Request::last_on_connection()`; svaret får `Connection: close` (`Response::closing` i
   `src/response.rs`, eftersom `add_header` inte tar emot det huvudet).
3. `src/client.rs`: en begäran som är den sista sätter `no_more_requests`, samma väg som en
   begäran med `Connection: close` redan går.
4. `src/request.rs`: en `Content-Length` som inte är ett tal avslutar anslutningen. Förut togs den
   för ingen längd alls, och kroppen för nästa begäran.
5. `src/lib.rs`: `#![allow(warnings)]`. Koden är någon annans och tre år gammal; vad en nyare
   kompilator har att säga om den är inte det här projektets sak att rätta.
6. `src/client.rs`: en första rad som säger `HTTP/2.0` eller `HTTP/3.0` får sitt `505` genom
   begärans egen skrivare, och anslutningen avslutas. Biblioteket skrev svaret genom nästa
   skrivare i kön, som väntar på begärans egen, i samma tråd: tråden stod kvar för alltid med
   anslutningens två filhandtag, för varje sådan anslutning (uppföljningen av granskning 0047,
   U3). Det felet är äldre än rättningen ovan och har inget med kroppar att göra, men kopian är
   repots nu.
7. `src/util/equal_reader.rs`: bibliotekets test `test_not_enough` är borttaget. Det höll just
   att resten av en kropp läses ut när läsaren släpps.
8. `src/request.rs` och `src/client.rs`: `Request::end_connection()`. En hanterare kan säga att
   anslutningen slutar med svaret: svaret får `Connection: close`, och en begäran som ändå kommer
   efter det på anslutningen får inget svar, inte ens det `500` som en släppt begäran annars får.
   Anslutningen läser nästa begärans huvud medan hanteraren arbetar, så flaggan delas mellan
   begäran och anslutningen och prövas både före och efter läsningen. Brevs relä i `vy-serve`
   avslutar så varje anslutning som har burit något annat än en nonce, så att ett brev aldrig går
   på en anslutning som bar en enhets bevis (granskning 0111, fynd 2). En klient som skickar nästa
   begäran innan den har läst svaret (pipelining) hinner före flaggan; det gör ingen klient som
   Vy har.
9. `src/util/task_pool.rs`: en ny anslutning får en ny tråd när de lediga trådarna är högst så många
   som de uppgifter som redan ligger i kön. Förut räckte det att någon tråd räknades som ledig, och
   två anslutningar tätt på varandra kunde få samma: den andra väntade då tills någon annan
   anslutning tog slut (granskning 0151, fynd 1; felet är bibliotekets eget och äldre).

Vad det kostar: en klient som sänder en kropp över 1 024 byte får öppna en ny anslutning till
nästa begäran. Och en klient som ännu sänder när servern har svarat och stängt kan få ett
avbrott i stället för svaret (granskaren såg det med klientens eget bibliotek från ett par
hundra kilobyte). I `vy-serve` har ingen giltig begäran en så lång kropp. I `vy-dev` gäller det
ett långt uppdrag till agenten, på den egna datorn; `vy-dev` läser därför själv ut resten av en
för lång kropp, upp till fyra megabyte, innan den svarar.

## Test

`vy-serve`, `room_tests.rs`: `a_request_that_declares_a_petabyte_does_not_stop_the_server` (med den
gamla `Drop` tillbaka avbryts testprocessen), `a_body_that_never_comes_holds_no_worker` (med den
gamla hänger servern, och likaså utan märkningen av `Connection: upgrade`),
`a_room_body_is_one_that_was_read_ahead` och
`a_first_line_in_a_version_the_server_does_not_speak_is_answered_and_let_go` (med bibliotekets
gamla väg kommer inget svar). `brev_tests.rs`:
`brev_relay_ends_a_connection_after_every_answer_but_a_nonce` (utan flaggan i `src/client.rs` får
ett brev efter slutet sitt svar).

## Vad som inte är rättat

Biblioteket har inga tidsgränser. En anslutning som tiger kostar en tråd tills den stängs av den
andra sidan, och en klient som inte läser sitt svar håller tråden som skriver det. Av två
`Content-Length` tas den första, och `+5` läses som 5; en mellanserver framför ska avvisa båda.
Det står i `docs/reviews/hotanalys-rum.md`.

## När kopian kan tas bort

När `vy-serve` har ett eget HTTP-lager (kanalen i ABI 1.2 kräver anslutningar som lever länge och
tidsgränser som `tiny_http` inte har), eller när en version av `tiny_http` utan felen finns.
9. `src/request.rs`, `src/client.rs`, `src/connection.rs` och `src/util/refined_tcp_stream.rs`:
   `Request::set_read_timeout`. Biblioteket har ingen tidsgräns för en läsning, så en hanterare
   som läser en kropp väntade förut så länge klienten teg. Anslutningens läsande halva delar nu
   sitt handtag till socketen (`Arc<Connection>`, som läses och skrivs genom `&Connection`), och
   en begäran kan genom det sätta hur länge en läsning får vänta på data; läsningen ger då ett
   fel. Det är läsningens eget handtag och inte en kopia (`try_clone`): en gräns satt genom en
   kopia nådde på Windows i CI inte läsningen, och ett test där ingenting kom hängde (PR 106),
   fast Microsoft skriver att alla handtag till en socket delar dess inställningar. Med läsningens
   eget handtag finns ingen sådan fråga. Inställningen är anslutningens och gäller också det som
   läses av den efter begäran. En HTTPS-anslutning har inget sådant handtag, och anropet ger ett fel.
   `vy-serve` sätter den för uppladdningar av användares sidor, vars huvud ska komma inom tio
   sekunder (granskning 0147, fynd 4).
