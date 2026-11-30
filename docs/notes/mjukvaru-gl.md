# En GL som ritas av processorn: klienten tar sin egen mjukvaruväg

Gren `mjukvaru-gl`. Skrivet av byggagenten. Bara `crates/vy-shell` ändras: ingen mening i
`SPEC.md`, ingenting i ABI 1.0, ingen sida.

## Varför

På en dator utan grafikkort ger systemet ändå en OpenGL-kontext, ritad av processorn (Mesa
llvmpipe på Linux, WARP på Windows, SwiftShader). Klienten tog då GL-vägen, och den är där
långsammare än klientens egen mjukvaruväg, som är gjord för just den här bilden:

- Granskning 0025: Hopp nivå 3 i ett fönster om 1024 × 720 under llvmpipe gav 41 bilder/s på
  GL-vägen och 63 på processorvägen.
- Granskning 0026:2: en lista med 32 klipp i varandra kostar en mjukvaru-GL 0,4 s per bild i
  1280 × 800; processorvägen ritar den på 3,3 ms. Shaderns fyllning av polygoner gör inte
  saken bättre där.
- Mätt nu, efter v0.3.2:s ändringar (release, riktigt fönster under Xvfb, 1024 × 720, Mesa
  llvmpipe, två kärnor, sidans egen rad): Dockor nivå 4 ger **62 bilder/s (16,1 ms)** på
  processorvägen och **25 bilder/s (39,3 ms)** på GL-vägen.

## Vad som är byggt

- `gl::software_renderer(namn)` känner igen en mjukvaruritare på drivrutinens eget namn:
  `llvmpipe`, `softpipe`, `swrast`, `SwiftShader`, `Microsoft Basic Render Driver`, `GDI
  Generic`, `Software Rasterizer`, `Apple Software Renderer`. Ett namn den inte känner tas
  för ett grafikkort.
- När fönstret öppnas och kontexten är en sådan släpper klienten GL-kontexten och ritar med
  processorvägen, som när ingen GL finns. En rad på stderr säger varför:
  `vy-shell: the GL here is drawn by the CPU (llvmpipe); the CPU path, which is faster
  (VY_GL_SOFTWARE=1 keeps GL)`.
- `VY_GL_SOFTWARE=1` i miljön behåller GL-vägen ändå. Det är så GL-vägen går att pröva utan
  grafikkort. GL-testet (`tests/gl.rs`) öppnar kontexten själv och berörs inte.

Valet görs en gång, när fönstret öppnas. Det mäter ingenting: en långsam drivrutin med ett
okänt namn tar GL-vägen som förut.

## Prövat

- `a_software_gl_is_known_by_its_name`: namn så som drivrutiner skriver dem, tio mjukvaruritare,
  åtta kort (NVIDIA, Intel, AMD, Apple, ANGLE över Direct3D) och ett tomt namn, också hela
  raden ur `GlRaster::version`.
- Klienten i ett riktigt fönster under Xvfb (debug och release), Dockor: utan variabeln säger
  den raden ovan och `presentation: softbuffer`; med `VY_GL_SOFTWARE=1` säger den
  `presentation: OpenGL … polygons filled by the shader`. Bilden är densamma i de två
  skärmbilderna för ögat (dockorna rör sig, så de är inte samma bild).

## Inte prövat

- Windows (WARP) och macOS. Namnen för dem är tagna ur vad drivrutinerna brukar rapportera,
  inte avlästa på en maskin. macOS har ingen GL-väg i klienten.
- En dator med grafikkort: att ett korts namn inte tas för en mjukvaruritare är prövat på
  namnlistan i testet, inte på ett kort.
- Valet i `window.rs` har inget test; det behöver ett fönster. Det är prövat för hand under
  Xvfb, se ovan.
- Hopp i spel i fönstret (ingen tangent skickades); talen ovan är Dockors.
