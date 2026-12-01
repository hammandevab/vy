# tools/koncept3d

Konceptet och provet för 3D-lagret, ett förslag. Förslaget, reglerna och facit står i
`docs/3d-lager/README.md`. Inget här är en del av klienten.

| Fil | Vad den gör |
| --- | --- |
| `dump.sh`, `dump.rs` | skriver `world.json` ur en kopia av `modules/hopp` i en tillfällig mapp; Hopp rörs inte |
| `world.json` | Hopps första bana, kameran och figuren i en bild (37 steg om 16 ms efter start) |
| `modeller.py` | det en sida skulle räkna ut: modellerna, bilderna, ritningarna och värdena för en bild |
| `shaders/` | klientens fasta grafikprogram (regel 7–9); facit och provet läser samma filer |
| `rendera.py` | ritar facit med moderngl (OpenGL 4.5 i llvmpipe), `docs/3d-lager/facit/*.png` |
| `scen.py` | skriver `scen.bin`, samma scen för provet |
| `prov/` | 3D-provet i Rust (OpenGL 3.3 core): jämför med facit, mäter tiden, visar scenen |
| `windows/` | `.cmd` och instruktioner till Windows-paketet |

## Beroenden

- `rendera.py` behöver Python med NumPy, Pillow och moderngl. moderngl ger OpenGL från Python,
  så att facit ritas med samma grafikprogram som provet. Det behövs bara för att rita om facit;
  CI behöver det inte.
- `scen.py` och `modeller.py` behöver bara NumPy.
- `prov/` har en egen `Cargo.lock` och samma versioner av glow, glutin, glutin-winit, winit,
  raw-window-handle och png som vy-shell redan bygger. Det drar inte in något nytt.

## Så görs facit om

Facit är låst (CLAUDE.md, `the_3d_facit_is_pinned`), men kan göras om för att pröva att det går.
Facit ritades med Python 3.13, NumPy 2.5.3, Pillow 12.3.0, moderngl 5.13.0 och Mesa 25.2.8.

```
tools/koncept3d/dump.sh          # world.json; samma bytes som den som ligger här
python3 tools/koncept3d/rendera.py   # docs/3d-lager/facit/hopp.png och nara.png
```

## Så körs provet

```
python3 tools/koncept3d/scen.py /tmp/scen.bin
cd tools/koncept3d/prov
cargo build --release
xvfb-run -a target/release/vy-3d-prov --check --scene /tmp/scen.bin --facit ../../../docs/3d-lager/facit --out /tmp
```

Utan `--check` mäter provet också tiden per bild och visar sedan scenen tills man trycker Esc.
`--frames` och `--warmup` väljer hur många bilder som mäts och hur många som ritas först.
`--limit` väljer hur stor andel av bildpunkterna som får skilja mer än 16 av 255 från facit:
0,005 (0,5 %) om inget anges, 0,0001 i CI.
