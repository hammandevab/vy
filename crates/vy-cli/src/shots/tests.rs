//! The list, and pictures of an example page.

use super::*;

fn package(name: &str) -> Package {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let draft = std::fs::read_to_string(root.join(format!("conformance/manifests/{name}.json")));
    let draft = vy_manifest::Draft::from_json(&draft.unwrap()).unwrap();
    let wasm = std::fs::read(root.join(format!("target/wasm/{name}.wasm"))).unwrap();
    let key = vy_manifest::SigningKey::from_seed(&[0x21; 32]);
    vy_publish::build(&draft, wasm, Vec::new(), &key).unwrap()
}

#[test]
fn a_line_says_what_is_done() {
    let all = lines(
        "# all of it\n\
         menu 1280x800 until:Spela_nu   # and this\n\n\
         cave 844x390@3 place=old_cave hour=3 down:W wait90 up:w click:640,400 shot press:space\n\
         pad  800x600 pad:A+left=0,-1 pad: mouse:-30,4 hold2 free2 button3:1,2 text:Åsa_B size:400x300 shot\n",
    )
    .unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].does, [Do::Until("Spela nu".into()), Do::Shot]);
    let cave = &all[1];
    assert_eq!(cave.size, (844, 390, 3.0));
    assert_eq!(cave.said[0], ("place".into(), "old cave".into()));
    assert_eq!(
        cave.does,
        [
            Do::Key(26, Held::Down),
            Do::Wait(90),
            Do::Key(26, Held::Up),
            Do::Pointer(640.0, 400.0, 1),
            Do::Shot,
            Do::Key(0x2C, Held::Press),
            Do::Shot,
        ]
    );
    assert_eq!(
        all[2].does,
        [
            Do::Pad(vy_abi::pad::SOUTH, [0.0, -1.0, 0.0, 0.0]),
            Do::Pad(0, [0.0; 4]),
            Do::Mouse(-30.0, 4.0),
            Do::Button(2, true),
            Do::Button(2, false),
            Do::Pointer(1.0, 2.0, 3),
            Do::Text("Åsa B".into()),
            Do::Size(400, 300, 1.0),
            Do::Shot,
        ]
    );
    for wrong in [
        "menu",
        "menu 1280",
        "../menu 100x100",
        "a 100x100 jump",
        "a 100x100 down:Hyper",
        "a 100x100 click:1",
        "a 100x100 wait:9",
        "a 100x100@9",
        "a 100x100 pad:Q",
        "a 100x100\na 100x100",
    ] {
        assert!(lines(wrong).is_err(), "{wrong}");
    }
}

/// The same line gives the same bytes, and a picture in the middle is the one
/// a line that ends there gives.
#[test]
fn a_line_gives_the_same_picture_every_time() {
    let page = package("widgets");
    let all = lines(
        "whole 640x480 wait3 shot press:tab wait3 size:500x400 shot\n\
         half  640x480 wait3\n",
    )
    .unwrap();
    let whole = run(&page, &all[0]).unwrap();
    let again = run(&page, &all[0]).unwrap();
    let half = run(&page, &all[1]).unwrap();
    assert_eq!((whole.shots.len(), half.shots.len()), (2, 1));
    for (a, b) in whole.shots.iter().zip(&again.shots) {
        assert_eq!((&a.image.data, &a.says), (&b.image.data, &b.says));
    }
    assert_eq!(whole.shots[0].image.data, half.shots[0].image.data);
    assert_eq!(
        (whole.shots[1].image.width, whole.shots[1].image.height),
        (500, 400)
    );
    assert!(!half.shots[0].says.is_empty());
    // What each frame cost is there, the same every time.
    let fuel = |r: &Ran| r.frames.iter().map(|f| f.fuel).collect::<Vec<_>>();
    assert!(!fuel(&whole).is_empty() && fuel(&whole) == fuel(&again));
}

#[test]
fn what_cannot_be_done_is_told_of() {
    let page = package("widgets");
    let fails = |text: &str| {
        let line = &lines(text).unwrap()[0];
        format!("{:#}", run(&page, line).unwrap_err())
    };
    assert!(fails("a 640x480 until:Nothing_says_this").contains("nothing says"));
    assert!(fails("a 640x480 tap:Nor_this").contains("to press on"));
    // It has no place to be told in: that is what is published.
    assert!(fails("a 640x480 place=cave").contains("feature `shots`"));
}

#[test]
fn a_page_with_the_block_is_told() {
    let mut module = b"before VY-SHOTS-SAID ".to_vec();
    module.resize(7 + BLOCK, b' ');
    module.extend_from_slice(b"after");
    let said = [
        ("place".to_string(), "cave".to_string()),
        ("hour".into(), "3".into()),
    ];
    let done = told(&module, &said).unwrap();
    assert_eq!(done.len(), module.len());
    assert!(done.starts_with(b"before VY-SHOTS-SAID place=cave|hour=3  "));
    assert!(done.ends_with(b" after"));
    let long = [("a".to_string(), "b".repeat(600))];
    assert!(told(&module, &long).is_err());
}

/// The files, and what differs from those that were there before.
#[test]
fn pictures_are_written_and_compared() {
    let page = package("hello");
    let dir = std::env::temp_dir().join(format!("vy-shots-{}", std::process::id()));
    let list = lines("one 320x240\ntwo 320x240 press:enter\nbad 320x240 until:never").unwrap();
    let (said, all) = write(&page, &list, &dir, true, None).unwrap();
    assert!(
        !all && said.len() == 3 && said[2].starts_with("FAIL  bad"),
        "{said:?}"
    );
    assert!(dir.join("one.png").is_file() && dir.join("one.txt").is_file());
    let frames = std::fs::read_to_string(dir.join("one.jsonl")).unwrap();
    assert!(frames.starts_with("{\"case\":\"one\",\"frame\":1,"));
    let (said, all) = write(&page, &list[..2], &dir, false, Some(&dir)).unwrap();
    assert!(
        all && said.iter().all(|s| s.contains("differs 0.00 %")),
        "{said:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Shut and opened again it has what it had kept, and nothing else.
#[test]
fn a_page_that_is_opened_again_has_what_it_kept() {
    let page = package("skriv");
    let list = lines(
        "one 800x600 wait3 click:200,300 text:Zebra wait60 shot again wait5\n\
         two 800x600 wait3 click:200,300 wait60 again wait5\n",
    )
    .unwrap();
    let says = |r: &Ran| {
        r.shots
            .last()
            .unwrap()
            .says
            .iter()
            .any(|t| t.contains("Zebra"))
    };
    let one = run(&page, &list[0]).unwrap();
    assert_eq!(one.shots.len(), 2);
    assert!(says(&one), "{:?}", one.shots[1].says);
    assert!(!says(&run(&page, &list[1]).unwrap()));
}
