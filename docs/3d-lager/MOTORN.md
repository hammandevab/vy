# Grafikmotorn: allt en 3D-scen kan ha

3D-lagret är den del av klienten som ritar en värld: modeller, ljus, skuggor, väder, vatten och det
som lyser. En sida säger i varje bild vad som finns och hur det ska se ut, och klienten ritar det med
grafikkortet. Den här sidan är registret över delarna: vad var och en gör, värden att börja med, och ett
exempel som har allt. Hur man gör ett helt spel av det står i `docs/3d-lager/SPEL.md` (i handboken: del 14), och hur man får in
modeller i `docs/SDK.md` ("Matte, platser, former och figurer").

**Manifestet.** En sida som använder allt det här skriver `"abi": "1.9"` och ber om mer minne än mallens 2 MB:
`"memory_max": 128` är 8 MB, som exempelspelen har (en enhet är 64 KB). `vy-dev build` säger till om versionen är
för låg.

**Vad som är låst.** `scene` och `mesh` finns från ABI 1.1, och `look`, `light` och `glass` från 1.5.
Resten är ABI 1.6 och 1.9, som är under arbete: ingen släppt klient har dem, men webbvisningen på en egen
sajt och provbygget för Windows har dem.

## Delarna, i den ordning de måste komma

Kommer en del för sent vägras den (`DlState`), och resten av bilden uteblir. Allt utom `scene` går att
hoppa över. Det som behöver en `look` i samma bild är `shade`, `grade`, `relief`, `toon`, `focus`, `rim`, `air`,
`matter`, `mirror`, `sheer` och `water`; de andra klarar sig utan. "En per bild" betyder en för varje bild i paketet: delen gäller alla modeller som ritas med
den bilden, så ge saker som ska bete sig olika var sin bild.

| Del | Vad den gör | Börja med | Hur många |
| --- | --- | --- | --- |
| `scene` | ögat, solen, himlens och markens ljus, dimman och den skarpa skuggkartan | se exemplet; `shadow_radius` 12–13 | en, först i listan |
| `mesh` | en modell på en plats, i sin bild och färg | himmel, mark, det en figur håller | se *Taket* nedan |
| `look` | ljus som i verkligheten: det får gå över vitt, glöder (`bloom`) och får en filmisk kurva | `exposure: 1.0`, `bloom: 0.3` från `1.1`, `haze: 0.45` | en |
| `light` | ett punktljus: eld, lyktor, ett slag. Kastar ingen skugga | färg 2–10, `reach` 4–8 | 16 |
| `shade` | mörker i vrår och under fötter, mjuka skuggor, skarp mark långt bort, solstrålar | `0.6`, `0.6`, `soft: 2`, `sharp: 8`, `shafts: 0.4` | en |
| `grade` | bildens färg sist av allt: mättnad, kontrast, värme, mörka hörn, skärpa | `1.05`, `1.04`, `0.05`, `0.25`, `0.15` | en |
| `relief` | bildens alfa blir höjd: fogar, sprickor och bark fångar ljuset | `depth: 0.03` | 64, en per bild |
| `toon` | tecknat: ljuset i toner, skuggan i en egen färg, tuschlinjer | `bands: 2`, `ink: 1.4`; `bands: 0`, `ink: 0.0` för målat utan linjer | en |
| `focus` | skarpt på ett avstånd och mjukt både framför och bakom, som genom en kamera | figurerna skarpa, `blur: 0.6` | en |
| `rim` | en ljus kant mot solen på det som är nära och viktigt | `strength: 0.4`, `width: 0.4`, bara figurer | 64, en per bild |
| `air` | dimman ligger lågt och tunnar ut uppåt | `falloff: 14.0` | en |
| `matter` | en andra bild som säger var ytan blänker (rött), är metall (grönt) och lyser (blått) | `glow: 5.0` för lyktglas | 64, en per bild |
| `cut` | hål där bildens alfa är låg: blad, nät, hår, trasiga segel | `edge: 0.4` | 64, en per bild |
| `mirror` | vattnet speglar det som står över det | `height` vattnets höjd, `ripple: 10.0` | en |
| `far` | en större och grövre skuggkarta, för hus och träd långt bort | `radius` 45–60 | en |
| `sheer` | solen lyser genom: löv, segel, öron | `amount: 0.8` | 64, en per bild |
| `wind` | gräs, löv och flaggor svajar, mer ju högre de når; en figur med skelett gör det inte | gräs `x: 0.4`, löv `x: 0.02`; vrid `phase` med tiden | 64, en per bild |
| `clouds` | molnens skuggor drar över marken: där bilden är mörk är det skugga | `scale: 44.0`, `strength: 0.4` | en |
| `bend` | en figur med skelett, böjd av sina leder | använd `Figure::bends` | 1 024, med 65 536 leder tillsammans |
| `many` | en modell på många platser med ett anrop | allt som det finns fler än ett av; `lined: false` för gräs och löv | 1–4 096 platser i ett anrop, 65 536 i en bild |
| `water` | en yta med vågor som speglar himlen och glittrar i solen | fyra vågor, se exemplet | 16 |
| `glass` | det som syns igenom, eller lägger till sitt ljus (`additive`) | rita det som är längst bort först | se *Taket* nedan |
| `sparks` | små rutor vända mot ögat: gnistor, rök, snö, damm | `Sparks::glowing` | 1–16 384 i ett anrop, 65 536 i en bild |
| `trail` | ett band genom punkter: spåret efter ett svärd | 8–20 punkter | 2–256 punkter i ett |

**Taket** är gemensamt för allt som ritas: `mesh`, `bend`, `many`, `water`, `glass`, `sparks` och `trail` är
tillsammans högst 4 096 anrop, en miljon trianglar och en miljon hörn i en bild.

**En tom lista är ett fel.** `sparks` och `many` med noll saker, och `trail` med färre än två punkter, vägras
(`Arg`), och då uteblir allt som skulle ha ritats efter. En eld som inte har några gnistor just nu ska inte anropa
`sparks` alls: `if !gnistor.is_empty() { … }`.

Delarna `bend` och `many` får komma om varandra, och `glass`, `sparks` och `trail` också. Efter lagret
kommer det platta: text, bilder och knappar, som ligger ovanpå världen.

## Ett exempel med allt

Koden är provad: den står i `crates/vy-sdk/tests/motorn.rs`, och ett test ger den till SDK:ts låtsasvärd, som
vägrar det klienten vägrar, och kontrollerar att den är densamma här. I en sida för klienten läggs `use alloc::vec::Vec;` till.

```rust
use vy_sdk::m3::{
    Air, Clouds, Cut, Far, Focus, Glass, Grade, Instance, Light, Look, Many, Matter, Mesh, Mirror,
    ModelId, Relief, Rim, Scene, Shade, Sheer, Spark, Sparks, Toon, Trail, TrailPoint, Water, Wind,
};
use vy_sdk::prelude::*;
use vy_sdk::space::{look, place, V3};
```

```rust
const MARK: ResourceId = ResourceId(1);
const FIGUR: ResourceId = ResourceId(2);
const LYKTA: ResourceId = ResourceId(3);
const LYKTA_KARTA: ResourceId = ResourceId(4);
const LOV: ResourceId = ResourceId(5);
const MOLN: ResourceId = ResourceId(6);

/// Modellerna, uppladdade en gång: `shapes::…` eller `vy-dev import`, och `m3::upload`.
struct Modeller {
    mark: ModelId,
    lykta: ModelId,
    trad: ModelId,
    vatten: ModelId,
    ruta: ModelId,
}

/// En kväll vid vattnet. `t` är sidans egen tid i sekunder, `(w, h)` fönstret.
fn lager(f: &mut Frame, m: &Modeller, t: f32, (w, h): (f32, f32)) -> Result<(), VyError> {
    let hjalte: V3 = [0.0, 0.0, 0.0];
    let oga: V3 = [0.0, 2.6, -7.0];
    f.scene(&Scene {
        view: look(oga, [0.0, 1.2, 0.0]),
        focal: 0.95 * h,
        centre: [w / 2.0, h / 2.0],
        near: 0.2,
        far: 600.0,
        sun_dir: [-0.62, 0.42, 0.66],
        sun: [1.6, 1.3, 0.95],
        sky: [0.42, 0.5, 0.7],
        ground: [0.3, 0.27, 0.22],
        fog: [0.72, 0.62, 0.6],
        fog_start: 25.0,
        fog_full: 220.0,
        fog_most: 0.5,
        shadow_centre: hjalte,
        shadow_radius: 12.0,
        shadow_reach: 60.0,
        clear: [0.72, 0.62, 0.6],
    })?;
    // 1. Det som står stilla och är ensamt i sitt slag.
    let mut mark = Mesh::new(place([0.0; 3], 0.0));
    mark.image = Some(MARK);
    f.mesh(m.mark, &mark)?;

    // 2. Ljuset och bilden.
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.3,
        bloom_from: 1.1,
        haze: 0.45,
    })?;
    f.light(&Light {
        at: [2.0, 2.4, 1.0],
        color: [9.0, 5.2, 2.2],
        reach: 7.0,
    })?;
    f.shade(&Shade {
        ao_radius: 0.6,
        ao_strength: 0.6,
        soft: 2,
        sharp: 8,
        shafts: 0.4,
    })?;
    f.grade(&Grade {
        saturation: 1.05,
        contrast: 1.04,
        warmth: 0.05,
        vignette: 0.25,
        sharpen: 0.15,
    })?;

    // 3. Vad bilderna är för material.
    f.relief(&Relief {
        image: MARK,
        depth: 0.03,
    })?;
    f.toon(&Toon {
        bands: 2,
        soft: 0.05,
        shadow: [0.62, 0.55, 0.85],
        flat: 0.66,
        ink: 1.4,
        ink_rgb: [0.03, 0.02, 0.03],
        edge: 0.015,
        crease: 55.0,
    })?;
    f.focus(&Focus {
        distance: 7.0,
        sharp: 9.0,
        range: 60.0,
        blur: 0.6,
        size: 2,
    })?;
    f.rim(&Rim {
        image: FIGUR,
        strength: 0.4,
        width: 0.4,
    })?;
    f.air(&Air {
        base: 1.0,
        falloff: 14.0,
    })?;
    f.matter(&Matter {
        image: LYKTA,
        map: LYKTA_KARTA,
        glow: 5.0,
    })?;
    f.cut(&Cut {
        image: LOV,
        edge: 0.4,
    })?;
    f.mirror(&Mirror {
        height: -0.4,
        ripple: 10.0,
    })?;
    f.far(&Far {
        centre: hjalte,
        radius: 60.0,
        reach: 120.0,
    })?;
    f.sheer(&Sheer {
        image: LOV,
        amount: 0.8,
    })?;
    f.wind(&Wind {
        image: LOV,
        x: 0.02,
        z: 0.01,
        phase: (0.9 * t) % core::f32::consts::TAU,
    })?;
    f.clouds(&Clouds {
        image: MOLN,
        scale: 44.0,
        x: (0.008 * t) % 1.0,
        z: (0.011 * t) % 1.0,
        strength: 0.4,
    })?;

    // 4. Figurerna (`Figure::bends`, `Crowd::draw`) och det som är många.
    let lyktor = [-6.0, 2.0, 10.0].map(|x| Instance {
        matrix: place([x, 0.0, 1.0], 0.0),
        tint: [1.0; 3],
    });
    let tradet = [Instance {
        matrix: place([5.0, 0.0, 6.0], 0.7),
        tint: [1.0, 0.95, 0.85],
    }];
    for (modell, bild, lined, instances) in [
        (m.lykta, LYKTA, true, &lyktor[..]),
        (m.trad, LOV, false, &tradet[..]),
    ] {
        f.many(
            modell,
            &Many {
                image: Some(bild),
                gloss: 0.1,
                unlit: false,
                casts: true,
                receives: true,
                lined,
                instances,
            },
        )?;
    }

    // 5. Vattnet, och sist det genomskinliga: glas, gnistor och band.
    f.water(
        m.vatten,
        &Water {
            matrix: place([0.0, -0.4, 14.0], 0.0),
            colour: [0.05, 0.12, 0.15],
            time: t,
            waves: [
                [0.3, 5.0, 0.05, 0.8],
                [1.4, 2.6, 0.03, 1.1],
                [2.5, 1.3, 0.015, 1.5],
                [0.0, 1.0, 0.0, 0.0],
            ],
        },
    )?;
    let mut ruta = Glass::new(place([2.0, 2.4, 1.0], 0.0), 0.35);
    ruta.tint = [1.0, 0.8, 0.5];
    f.glass(m.ruta, &ruta)?;
    let gnistor: Vec<Spark> = (0..12)
        .map(|k| {
            let k = k as f32;
            let upp = (0.7 * t + 0.13 * k) % 1.0;
            Spark {
                at: [2.0 + 0.04 * (k - 6.0), 2.6 + upp, 1.0],
                size: 0.05,
                rgba: [255, 190, 90, (255.0 * (1.0 - upp)) as u8],
                cell: 0,
                turn: 0,
            }
        })
        .collect();
    f.sparks(&Sparks::glowing([3.0, 2.0, 1.0]), &gnistor)?;
    f.trail(
        &Trail {
            image: None,
            tint: [2.0, 2.0, 2.4],
            additive: true,
        },
        &[
            TrailPoint {
                at: [-0.6, 1.0, 0.6],
                width: 0.02,
                rgba: [255, 255, 255, 0],
            },
            TrailPoint {
                at: [0.7, 1.5, 0.8],
                width: 0.3,
                rgba: [255, 255, 255, 200],
            },
        ],
    )?;
    Ok(())
}
```

## Bilderna

En bild på en modell är kvadratisk, med en sida som är en tvåpotens och högst 1 024 pixlar. WebP är
minst. Alfan betyder olika saker beroende på vilken del bilden används i: höjd för `relief`, hål för
`cut`, genomskinlighet för `glass` och `sparks`. Ge därför varje sak sin egen bild när de ska bete sig olika.

## Vad det kostar

- **Sidans egen tid.** En bild får kosta 8 miljoner enheter bränsle, och två i rad över det stoppar sidan.
  En triangel kostar 8 varje gång den ritas, vare sig den syns eller inte. Därför är `sight::Sight` och
  `Things::draw_seen` nästan alltid värda sin plats, och en grövre modell långt bort också
  (`vy-dev import … --triangles 2000`).
- **Bildens budget i pixlar** (SPEC-9.3.3) är en egen räkning bredvid bränslet, och två bilder i rad över den
  stoppar också sidan. Varje triangel kostar rutan den täcker, en gång till i skuggkartan om den kastar skugga, och varje ljus som når
  den gör den dyrare. En ruta
  över hela skärmen, som en himmel, ett hav eller en stor `glass`, kostar alltså mest: ha få sådana ovanpå
  varandra. `vy-cli conformance --stats` och `vy-cli render` skriver vad en bild kostar.
- **Grafikkortet.** `look`, `shade`, `toon`, `focus`, `far` och `mirror` kostar per pixel eller ritar
  scenen en gång till. Ge spelaren ett val: utan `focus`, `mirror`, `far` och `shafts` ser scenen
  fortfarande ut som sig själv på en svag dator.
- **Utan grafikkort** ritas inget lager som har `look`: ytan fylls med `clear`, och klienten säger varför.
- **Laddningen.** En modell laddas upp en gång, en del per bild (`upload_next`). En stor sida läser sina
  modeller ur paketets filer (`res::File`) i stället för att ha dem i koden.

## Titta på det

`vy-cli render <modul.wasm> --out bild.png --size 1280x720 --resource <fil> …` ritar samma bild på en dator
utan grafikkort, bara långsammare. Kör det efter varje ändring av utseendet, och läs vad sidan loggade: ett
fel mitt i lagret ger en bild som ser hel ut men saknar allt som skulle ha kommit efter.
