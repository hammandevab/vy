//! Courses 6 to 15: places where someone lives.

use super::*;

/// Hedges along both sides of a course `half` wide from `from` to `to`,
/// and trees beyond them.
fn hedged(c: &mut Course, half: f32, from: f32, to: f32) {
    c.block(Skin::Hedge, (-half - 1.6, -half), (from, to), (-1.0, 5.0));
    c.block(Skin::Hedge, (half, half + 1.6), (from, to), (-1.0, 5.0));
    let mut z = from + 6.0;
    let mut n = 0;
    while z < to {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        c.prop(
            PropKind::Tree,
            side * (half + 4.4),
            0.0,
            z,
            2.4 + 0.3 * (n % 3) as f32,
        );
        z += 7.0;
        n += 1;
    }
}

/// 6, a park: hedgehogs on the lawn; two asleep on the buttons of the
/// bridge over the pond, each one dog's own; more of them in the meadow
/// where the button of the seesaw lies, and the seesaw up to the tree
/// house.
pub(super) fn park() -> Course {
    let pond = Under {
        y: -0.5,
        colour: [0x4A, 0xA6, 0xC8],
        gloss: 0.5,
    };
    let mut c = Course::new(6, "Parken", Sky::Day, pond, -1.3);
    c.critter[0] = [0xB0, 0x80, 0x56];
    let wide = (-10.0, 10.0);
    c.ground(Skin::Grass, wide, (-12.0, 1.0), 0.0);
    c.ground(Skin::Grass, wide, (1.0, 14.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.mob(MobKind::Walker, (-4.0, 8.0), (4.0, 8.0), 0.0, 1.6);
    c.mob(MobKind::Walker, (4.0, 11.0), (-4.0, 11.0), 0.0, 2.0);
    c.bone(0.0, 9.5, 0.0);
    c.hint(
        -99.0,
        13.0,
        "Igelkottar! Hoppa ner på dem uppifrån, så försvinner de. Den som nuddar en från sidan börjar om.",
    );
    // The stream, and the lawn before the pond.
    c.ground(Skin::Grass, wide, (16.6, 26.0), 0.0);
    c.plate(YELLOW, -2.6, 23.0, 0.0);
    c.mob(MobKind::Walker, (-2.6, 23.0), (-2.6, 23.0), 0.0, 0.0);
    c.scarf(Who::Lakrits);
    c.bone(2.6, 21.0, 0.0);
    c.hint(
        13.0,
        26.5,
        "En igelkott sover på den gula knappen. Den har blå hatt: bara Lakrits kan väcka den. Sedan håller knappen ut bron över dammen.",
    );
    c.bridge(
        Drive::Hold(YELLOW),
        (-1.2, 1.2),
        (26.0, 33.0),
        0.0,
        [0.0, 0.0, -7.0],
    );
    c.ground(Skin::Grass, wide, (33.0, 47.0), 0.0);
    c.plate(YELLOW, 2.6, 34.8, 0.0);
    c.mob(MobKind::Walker, (2.6, 34.8), (2.6, 34.8), 0.0, 0.0);
    c.scarf(Who::Kex);
    c.spot(0.0, 37.0, 0.0);
    c.hint(
        26.5,
        38.5,
        "På den här sidan sover en med orange hatt: den är Kex sak. Håll sedan ut bron åt kompisen.",
    );
    // The meadow, and the seesaw up to the tree house.
    c.mob(MobKind::Walker, (-6.0, 40.5), (6.0, 40.5), 0.0, 2.4);
    c.mob(MobKind::Walker, (6.0, 42.6), (-6.0, 42.6), 0.0, 2.4);
    c.bone(-3.0, 41.5, 0.0);
    c.bone(3.0, 41.5, 0.0);
    c.thrower(CYAN, (-1.0, 1.0), (44.9, 46.9), 0.0, 2.2);
    c.plate(CYAN, 2.8, 42.0, 0.0);
    c.hint(
        38.5,
        47.0,
        "Gungbrädan skjuter upp den som står på den när kompisen trampar på den turkosa knappen. Ta igelkottarna på ängen först!",
    );
    c.ground(Skin::Wood, (-6.0, 6.0), (47.0, 62.0), 4.2);
    c.plate(CYAN, -2.8, 49.5, 4.2);
    c.bone(0.0, 46.2, 3.9);
    c.goal = [0.0, 4.2, 55.0];
    c.hint(
        47.0,
        999.0,
        "Trädkojan! Skjut upp kompisen från knappen här uppe, och ställ er sedan båda på mattan.",
    );
    c.block(Skin::Hedge, wide, (-6.4, -5.2), (-1.0, 2.0));
    hedged(&mut c, 10.0, -12.0, 64.0);
    c.prop(PropKind::Tree, -8.5, -0.5, 55.0, 4.4);
    c.prop(PropKind::Tree, 8.5, -0.5, 58.0, 4.0);
    c.prop(PropKind::Lamp, -9.2, 0.0, 18.0, 1.0);
    c.prop(PropKind::Lamp, 9.2, 0.0, 36.0, 1.0);
    c
}
/// 7, a beach: a crab on the sand; an air mattress that carries only
/// Kex, and a crab where it lands for the one who rides to jump down
/// on; a rock too high for one, with a crab on top; a gull that will not
/// leave alone the one who holds the raft's button; and the raft, to a
/// button where a crab in a blue hat sleeps.
pub(super) fn beach() -> Course {
    let sea = Under {
        y: -0.6,
        colour: [0x3C, 0xB4, 0xD6],
        gloss: 0.6,
    };
    let mut c = Course::new(7, "Stranden", Sky::Day, sea, -1.6);
    c.critter = [[0xEC, 0x62, 0x4C], [0xF6, 0xF6, 0xF0], [0xEC, 0x62, 0x4C]];
    let wide = (-9.0, 9.0);
    let pier = (-4.0, 4.0);
    c.ground(Skin::Sand, wide, (-12.0, 10.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.mob(MobKind::Walker, (-5.0, 6.5), (5.0, 6.5), 0.0, 2.2);
    c.bone(0.0, 8.2, 0.0);
    c.hint(
        -99.0,
        9.5,
        "Krabbor går i sidled. Hoppa ner på dem uppifrån, eller hoppa över dem.",
    );
    // The air mattress, and the crab that waits where it lands.
    c.block(Skin::Only(Who::Kex), (-1.2, 1.2), (10.0, 17.0), (-0.3, 0.0));
    c.bone(0.0, 13.5, 0.0);
    c.ground(Skin::Sand, wide, (17.0, 30.0), 0.0);
    c.mob(MobKind::Walker, (-3.0, 18.8), (3.0, 18.8), 0.0, 1.4);
    c.hint(
        9.5,
        19.5,
        "Den orange luftmadrassen bär bara Kex. Lakrits åker på Kex huvud, och hoppar därifrån ner på krabban som väntar på andra sidan.",
    );
    c.spot(0.0, 22.5, 0.0);
    // The rock: up by the other's head, a crab on top, and a step for
    // the one left below.
    c.ground(Skin::Stone, wide, (30.0, 41.0), 2.3);
    c.bridge(
        Drive::Latch(CYAN),
        (1.0, 3.4),
        (27.8, 30.0),
        1.15,
        [0.0, 0.0, 2.2],
    );
    c.mob(MobKind::Walker, (-5.0, 33.6), (5.0, 33.6), 2.3, 2.0);
    c.plate(CYAN, -3.5, 36.5, 2.3);
    c.bone(2.2, 28.9, 1.45);
    c.hint(
        19.5,
        37.5,
        "Klippan är för hög för en. Upp via kompisens huvud, men där uppe går en krabba. Den turkosa knappen skjuter ut ett trappsteg.",
    );
    c.spot(0.0, 38.5, 2.3);
    // Down onto the jetty: the gull, and the raft.
    c.ground(Skin::Wood, pier, (41.0, 49.0), 0.0);
    c.mob(MobKind::Chaser, (-3.4, 44.2), (3.4, 48.4), 0.0, 3.0);
    c.plate(LIME, 2.8, 46.4, 0.0);
    c.ferry(Drive::Hold(LIME), 49.3, 54.7, 0.0, 6.0);
    c.bone(0.0, 52.0, 0.0);
    c.hint(
        37.5,
        56.0,
        "Måsen jagar den som kommer nära, och den som står på den gröna knappen kan inte springa undan. Ta måsen först. På knappen på andra sidan sover en krabba med blå hatt, så Lakrits får åka flotten först.",
    );
    c.ground(Skin::Wood, pier, (58.0, 72.0), 0.0);
    c.plate(LIME, -2.8, 60.5, 0.0);
    c.mob(MobKind::Walker, (-2.8, 60.5), (-2.8, 60.5), 0.0, 0.0);
    c.scarf(Who::Lakrits);
    c.hint(
        56.0,
        62.0,
        "Väck krabban med blå hatt, Lakrits, och skicka sedan över flotten till Kex från knappen den sov på.",
    );
    c.goal = [0.0, 0.0, 66.0];
    c.hint(62.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for (x, z, size) in [
        (-6.5, -3.0, 2.6),
        (6.0, 4.0, 2.2),
        (-7.0, 24.0, 2.4),
        (7.2, 21.0, 2.8),
    ] {
        c.prop(PropKind::Tent, x, 0.0, z, size);
    }
    c.prop(PropKind::Boat, -11.0, -0.6, 50.0, 1.0);
    c.prop(PropKind::Boat, 12.0, -0.6, 62.0, 1.2);
    c.prop(PropKind::Lighthouse, -16.0, -0.6, 84.0, 1.0);
    c
}

/// 8, a farm in the evening: a goose by the button of the bridge over
/// the ditch, and on the far side one in a blue hat, so that Lakrits
/// goes first; a scarecrow between the bales, too tall but from the
/// other's head; the wagon over the second ditch, and a hen where it
/// stops; and two buttons, one of them up on the hay.
pub(super) fn farm() -> Course {
    let mud = Under {
        y: -0.6,
        colour: [0x8A, 0x62, 0x3E],
        gloss: 0.35,
    };
    let mut c = Course::new(8, "Bondgården", Sky::Evening, mud, -1.6);
    c.critter = [[0xC8, 0x7A, 0x4A], [0xF4, 0xF0, 0xE6], [0xE8, 0xC0, 0x58]];
    let wide = (-9.0, 9.0);
    c.ground(Skin::Dirt, wide, (-12.0, 12.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.mob(MobKind::Chaser, (-6.0, 6.0), (0.4, 10.8), 0.0, 3.0);
    c.plate(YELLOW, -2.8, 8.5, 0.0);
    c.bone(3.5, 8.0, 0.0);
    c.hint(
        -99.0,
        10.9,
        "Gåsen vaktar den gula knappen och jagar den som kommer nära. Hoppa ner på den! Knappen håller sedan ut bron över diket.",
    );
    c.bridge(
        Drive::Hold(YELLOW),
        (-1.2, 1.2),
        (12.0, 19.0),
        0.0,
        [0.0, 0.0, -7.0],
    );
    c.ground(Skin::Dirt, wide, (19.0, 33.0), 0.0);
    c.mob(MobKind::Chaser, (0.4, 21.6), (6.0, 26.4), 0.0, 3.0);
    c.scarf(Who::Lakrits);
    c.plate(YELLOW, 2.8, 24.0, 0.0);
    c.hint(
        10.9,
        28.0,
        "Gåsen på andra sidan har blå hatt: bara Lakrits kan ta den. Lakrits går över bron först.",
    );
    c.spot(0.0, 30.0, 0.0);
    // Between the bales stands the scarecrow.
    c.ground(Skin::Dirt, wide, (33.0, 47.0), 0.0);
    c.block(Skin::Hay, (-9.0, -1.2), (34.0, 40.0), (0.0, 2.3));
    c.block(Skin::Hay, (1.2, 9.0), (34.0, 40.0), (0.0, 2.3));
    c.mob(MobKind::Tall, (0.0, 37.0), (0.0, 37.0), 0.0, 0.0);
    c.bone(0.0, 39.2, 0.0);
    c.hint(
        28.0,
        41.0,
        "Fågelskrämman är för hög att hoppa på från marken. Ställ er på varandra: den som står överst når upp, och hoppar ner på den.",
    );
    c.spot(0.0, 43.5, 0.0);
    // The wagon over the second ditch goes by itself.
    c.ferry(Drive::Loop { rest_ms: 1_600 }, 47.3, 54.7, 0.0, 2.6);
    c.bone(0.0, 51.0, 0.0);
    c.ground(Skin::Dirt, wide, (58.0, 72.0), 0.0);
    c.mob(MobKind::Walker, (-3.0, 59.8), (3.0, 59.8), 0.0, 1.6);
    c.hint(
        41.0,
        60.5,
        "Vagnen går av sig själv. Kliv på tillsammans. En höna går där den stannar: hoppa på den från vagnen.",
    );
    c.spot(0.0, 62.5, 0.0);
    // Two buttons: one on the ground, one up on the hay.
    c.block(Skin::Hay, (2.0, 6.0), (64.6, 68.6), (0.0, 2.3));
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, 4.0, 66.6, 2.3);
    c.plate(PINK, -4.0, 66.6, 0.0);
    c.hint(
        60.5,
        72.5,
        "De rosa knapparna vill ha en hund var. Den ena ligger uppe på höet: dit kommer man från kompisens huvud.",
    );
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (72.0, 78.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.ground(Skin::Dirt, wide, (78.0, 92.0), 0.0);
    c.goal = [0.0, 0.0, 83.5];
    c.hint(72.5, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    c.block(Skin::Wood, (-10.2, -9.0), (-12.0, 12.0), (-1.0, 1.1));
    c.block(Skin::Wood, (9.0, 10.2), (-12.0, 12.0), (-1.0, 1.1));
    c.block(Skin::Wood, wide, (-6.4, -5.6), (-1.0, 1.1));
    c.prop(PropKind::House, -15.0, 0.0, 30.0, 5.0);
    c.prop(PropKind::House, 0.0, 0.0, 99.0, 6.0);
    for (x, z) in [
        (15.0, 6.0),
        (-14.0, 54.0),
        (14.5, 44.0),
        (13.0, 80.0),
        (-13.5, 76.0),
    ] {
        c.prop(PropKind::Tree, x, 0.0, z, 2.8);
    }
    c
}
/// 9, a fairground by the canal at night: the bumper cars, which stop
/// for nobody; a bridge of light for each dog with an island between,
/// where someone in the other's hat walks, for the one who rides to jump
/// down on; and the cannon up to the stage.
pub(super) fn fair() -> Course {
    let canal = Under {
        y: -0.8,
        colour: [0x1E, 0x2A, 0x5A],
        gloss: 0.5,
    };
    let mut c = Course::new(9, "Tivolit", Sky::Night, canal, -1.8);
    c.critter[0] = [0xD8, 0x9A, 0xE8];
    let wide = (-8.0, 8.0);
    c.ground(Skin::Stone, wide, (-12.0, 3.0), 0.0);
    c.ground(Skin::Stone, wide, (3.0, 18.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    for z in [8.5, 12.0] {
        c.robot(
            Drive::Loop { rest_ms: 400 },
            [-6.0, 0.0, z],
            [6.0, 0.0, z],
            3.4,
        );
    }
    c.bone(0.0, 10.2, 0.0);
    c.hint(
        -99.0,
        14.5,
        "Radiobilarna stannar inte för någon. Vänta tills de är på väg bort, och spring över bakom dem.",
    );
    c.spot(0.0, 15.6, 0.0);
    // A bridge each, and the island between them.
    c.block(Skin::Only(Who::Kex), (-1.2, 1.2), (18.0, 24.0), (-0.3, 0.0));
    c.ground(Skin::Stone, (-4.0, 4.0), (24.0, 28.0), 0.0);
    c.mob(MobKind::Walker, (-3.0, 26.0), (3.0, 26.0), 0.0, 1.4);
    c.scarf(Who::Lakrits);
    c.block(
        Skin::Only(Who::Lakrits),
        (-1.2, 1.2),
        (28.0, 34.0),
        (-0.3, 0.0),
    );
    c.bone(0.0, 21.0, 0.0);
    c.bone(0.0, 31.0, 0.0);
    c.hint(
        14.5,
        28.0,
        "Den orange bron bär bara Kex. På ön går en med blå hatt: Lakrits åker på Kex huvud och hoppar ner på den därifrån.",
    );
    c.ground(Skin::Stone, wide, (34.0, 50.0), 0.0);
    c.mob(MobKind::Walker, (-3.0, 36.0), (3.0, 36.0), 0.0, 1.4);
    c.scarf(Who::Kex);
    c.hint(
        28.0,
        37.5,
        "Nu tvärtom: den blå bron bär bara Lakrits, och den som väntar på andra sidan har orange hatt.",
    );
    c.spot(0.0, 39.5, 0.0);
    // The cannon up to the stage.
    c.thrower(CYAN, (-1.0, 1.0), (47.9, 49.9), 0.0, 2.2);
    c.plate(CYAN, 2.8, 45.0, 0.0);
    c.bone(0.0, 49.2, 3.9);
    c.hint(
        37.5,
        50.0,
        "Kanonen skjuter upp den som står på den när kompisen trampar på den turkosa knappen. Håll framåt i luften!",
    );
    c.ground(Skin::Wood, (-6.0, 6.0), (50.0, 66.0), 4.2);
    c.plate(CYAN, -2.8, 52.5, 4.2);
    c.goal = [0.0, 4.2, 59.0];
    c.hint(
        50.0,
        999.0,
        "Scenen! Skjut upp kompisen från knappen här uppe, och ställ er sedan båda på mattan.",
    );
    for (x, z, size) in [
        (-6.0, -3.0, 3.4),
        (6.2, 0.5, 3.0),
        (-6.4, 41.0, 3.0),
        (6.4, 43.0, 3.4),
    ] {
        c.prop(PropKind::Tent, x, 0.0, z, size);
    }
    for (x, top, z, size) in [
        (-17.0, 7.0, 10.0, 7.0),
        (16.0, 5.0, 26.0, 6.0),
        (-15.0, 9.0, 44.0, 8.0),
        (17.0, 11.0, 62.0, 8.0),
        (-3.0, 12.0, 84.0, 10.0),
    ] {
        c.prop(PropKind::Tower, x, top, z, size);
    }
    for z in [5.0, 16.5, 36.0, 48.0] {
        c.prop(PropKind::Lamp, -7.4, 0.0, z, 1.0);
        c.prop(PropKind::Lamp, 7.4, 0.0, z, 1.0);
    }
    c
}

/// 10, a forest at dusk: a log for each dog over the brook, to a
/// clearing each, where someone in the other's hat sleeps on the button;
/// from each clearing a bridge that the other's button holds out; and a
/// glade where two foxes keep the last two buttons.
pub(super) fn forest() -> Course {
    let brook = Under {
        y: -0.6,
        colour: [0x3A, 0x7E, 0x86],
        gloss: 0.5,
    };
    let mut c = Course::new(10, "Skogen", Sky::Dusk, brook, -1.6);
    c.critter = [[0x9E, 0x8A, 0x7C], [0xE0, 0x7A, 0x34], [0x9E, 0x8A, 0x7C]];
    let wide = (-9.0, 9.0);
    c.ground(Skin::Dirt, wide, (-12.0, 10.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.block(
        Skin::Only(Who::Kex),
        (-6.5, -4.5),
        (10.0, 17.0),
        (-0.3, 0.0),
    );
    c.block(
        Skin::Only(Who::Lakrits),
        (4.5, 6.5),
        (10.0, 17.0),
        (-0.3, 0.0),
    );
    // The clearings are further apart than a dog jumps.
    c.ground(Skin::Grass, (-8.0, -3.0), (17.0, 26.0), 0.0);
    c.ground(Skin::Grass, (3.0, 8.0), (17.0, 26.0), 0.0);
    c.plate(CYAN, -5.5, 23.0, 0.0);
    c.mob(MobKind::Walker, (-5.5, 23.0), (-5.5, 23.0), 0.0, 0.0);
    c.scarf(Who::Lakrits);
    c.plate(YELLOW, 5.5, 23.0, 0.0);
    c.mob(MobKind::Walker, (5.5, 23.0), (5.5, 23.0), 0.0, 0.0);
    c.scarf(Who::Kex);
    c.bone(-5.5, 13.5, 0.0);
    c.bone(5.5, 13.5, 0.0);
    c.hint(
        -99.0,
        26.5,
        "En stock var över bäcken, till en glänta var. Men på Kex knapp sover en med blå hatt, och på Lakrits knapp en med orange. Bär varandra över och hjälp till!",
    );
    // From each clearing a bridge that the other's button holds out.
    c.bridge(
        Drive::Hold(YELLOW),
        (-6.7, -4.3),
        (26.0, 32.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.bridge(
        Drive::Hold(CYAN),
        (4.3, 6.7),
        (26.0, 32.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.ground(Skin::Grass, wide, (32.0, 50.0), 0.0);
    c.plate(YELLOW, -5.5, 33.6, 0.0);
    c.plate(CYAN, 5.5, 33.6, 0.0);
    c.hint(
        26.5,
        38.5,
        "Knappen i din glänta håller ut kompisens bro. Den som kommer över först håller sedan ut den andra härifrån.",
    );
    c.spot(0.0, 37.5, 0.0);
    // The glade: two foxes, and a button each.
    c.mob(MobKind::Chaser, (-6.4, 41.2), (-1.6, 46.8), 0.0, 3.2);
    c.mob(MobKind::Chaser, (1.6, 41.2), (6.4, 46.8), 0.0, 3.2);
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -4.0, 44.0, 0.0);
    c.plate(PINK, 4.0, 44.0, 0.0);
    c.hint(
        38.5,
        50.0,
        "Rävarna vaktar de rosa knapparna. Ta en var, och ställ er sedan på en knapp var.",
    );
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (50.0, 56.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.ground(Skin::Grass, wide, (56.0, 70.0), 0.0);
    c.goal = [0.0, 0.0, 61.5];
    c.hint(50.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for (n, z) in [-6.0f32, 4.0, 14.0, 24.0, 34.0, 44.0, 54.0, 64.0]
        .into_iter()
        .enumerate()
    {
        let far = 11.5 + (n % 3) as f32 * 1.4;
        c.prop(PropKind::Pine, -far, -0.6, z, 2.8 + 0.4 * (n % 2) as f32);
        c.prop(PropKind::Pine, far + 0.8, -0.6, z + 3.5, 3.0);
    }
    c.prop(PropKind::Tree, 0.0, -0.6, 21.5, 3.6);
    c.prop(PropKind::Pine, -5.0, 0.0, 67.0, 2.6);
    c.prop(PropKind::Pine, 5.5, 0.0, 68.0, 3.0);
    c
}

/// 11, a mine: a mole in the gallery; the lift up, a button below and
/// one above; the cart over the molten rock, and where it stops a stone
/// troll in the mouth of the tunnel, for the one who rides on the other
/// to jump down on from the cart; and two buttons that the moles walk
/// over.
pub(super) fn mine() -> Course {
    let deep = Under {
        y: -8.0,
        colour: [0x16, 0x12, 0x16],
        gloss: 0.0,
    };
    let mut c = Course::new(11, "Gruvan", Sky::Cave, deep, -6.0);
    c.critter = [[0x92, 0x7C, 0x88], [0x92, 0x7C, 0x88], [0xA2, 0x9E, 0xAC]];
    let wide = (-6.0, 6.0);
    c.ground(Skin::Rock, wide, (-12.0, 12.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.mob(MobKind::Walker, (-4.0, 6.0), (4.0, 6.0), 0.0, 2.0);
    c.lift(Drive::Hold(CYAN), (1.4, 3.4), (9.9, 11.9), 0.0, 4.2);
    c.plate(CYAN, -2.6, 8.8, 0.0);
    c.hint(
        -99.0,
        12.5,
        "En mullvad i gången. Sedan hissen: den går upp medan någon står på den turkosa knappen.",
    );
    c.ground(Skin::Rock, wide, (12.0, 26.0), 4.2);
    c.plate(CYAN, -2.4, 14.2, 4.2);
    c.bone(0.0, 15.5, 4.2);
    c.hint(
        12.5,
        19.0,
        "Det finns en turkos knapp här uppe också. Släpp ner hissen till kompisen och kör upp den igen.",
    );
    c.spot(0.0, 17.5, 4.2);
    // The cart over the molten rock, and the troll where it stops.
    c.ground(Skin::Rock, wide, (26.0, 38.0), 3.0);
    c.zone(Harm::Lava, wide, (26.0, 38.0), (3.0, 3.4));
    c.ferry(Drive::Loop { rest_ms: 2_600 }, 26.3, 35.0, 4.2, 2.6);
    c.bone(0.0, 31.0, 4.2);
    c.ground(Skin::Rock, wide, (38.0, 56.0), 4.2);
    c.block(Skin::Rock, (-6.0, -1.2), (38.0, 44.0), (4.2, 6.5));
    c.block(Skin::Rock, (1.2, 6.0), (38.0, 44.0), (4.2, 6.5));
    c.mob(MobKind::Tall, (0.0, 40.2), (0.0, 40.2), 4.2, 0.0);
    c.hint(
        19.0,
        44.5,
        "Vagnen går av sig själv över det som glöder. Där den stannar står ett stentroll i gången: ställ er på varandra redan innan ni kliver på, så når den översta upp.",
    );
    c.spot(0.0, 46.5, 4.2);
    // Two buttons that the moles walk over.
    c.mob(MobKind::Walker, (-5.0, 51.5), (5.0, 51.5), 4.2, 2.2);
    c.mob(MobKind::Walker, (5.0, 52.6), (-5.0, 52.6), 4.2, 2.2);
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.5, 52.0, 4.2);
    c.plate(PINK, 3.5, 52.0, 4.2);
    c.hint(
        44.5,
        56.5,
        "Mullvadarna går rakt över de rosa knapparna. Ta dem först, och ställ er sedan på en knapp var.",
    );
    c.ground(Skin::Rock, wide, (56.0, 62.0), 3.0);
    c.zone(Harm::Lava, wide, (56.0, 62.0), (3.0, 3.4));
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (56.0, 62.0),
        4.2,
        [0.0, 0.0, -6.0],
    );
    c.ground(Skin::Rock, wide, (62.0, 76.0), 4.2);
    c.goal = [0.0, 4.2, 67.0];
    c.hint(56.5, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    // The rock on both sides, and lamps along the galleries.
    c.block(Skin::Rock, (-7.6, -6.0), (-12.0, 33.0), (-9.5, 9.5));
    c.block(Skin::Rock, (-7.6, -6.0), (33.0, 78.0), (-9.5, 9.5));
    c.block(Skin::Rock, (6.0, 7.6), (-12.0, 33.0), (-9.5, 9.5));
    c.block(Skin::Rock, (6.0, 7.6), (33.0, 78.0), (-9.5, 9.5));
    c.block(Skin::Rock, (-7.6, 7.6), (76.0, 77.6), (4.2, 9.5));
    for (y, z) in [
        (0.0, 1.0),
        (4.2, 20.0),
        (4.2, 47.0),
        (4.2, 58.0),
        (4.2, 70.0),
    ] {
        c.prop(PropKind::Lamp, -5.5, y, z, 1.0);
        c.prop(PropKind::Lamp, 5.5, y, z + 2.0, 1.0);
    }
    c
}
/// 12, a bay in winter: seal pups on the shore; a floe that goes over
/// by itself; a snowman on the narrow ice, too tall but from the other's
/// head; and two buttons where pups sleep, each in a hat.
pub(super) fn bay() -> Course {
    let water = Under {
        y: -0.6,
        colour: [0x58, 0x9C, 0xC8],
        gloss: 0.6,
    };
    let mut c = Course::new(12, "Vinterviken", Sky::Snow, water, -1.6);
    c.critter = [[0xDC, 0xE2, 0xF0], [0xDC, 0xE2, 0xF0], [0xFA, 0xFC, 0xFF]];
    let wide = (-8.0, 8.0);
    c.ground(Skin::Snow, wide, (-12.0, 10.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.mob(MobKind::Walker, (-4.0, 6.0), (4.0, 6.0), 0.0, 1.8);
    c.mob(MobKind::Walker, (4.0, 8.4), (-4.0, 8.4), 0.0, 1.8);
    c.hint(
        -99.0,
        9.5,
        "Sälungar på stranden. Hoppa ner på dem uppifrån, eller över dem.",
    );
    c.ferry(Drive::Loop { rest_ms: 1_600 }, 10.3, 18.7, 0.0, 2.6);
    c.bone(0.0, 14.0, 0.0);
    c.bone(0.0, 20.0, 0.0);
    c.hint(
        9.5,
        26.0,
        "Isflaket går över av sig själv. Kliv på tillsammans när det ligger vid kanten.",
    );
    c.ground(Skin::Ice, (-4.0, 4.0), (22.0, 30.0), 0.0);
    c.spot(0.0, 25.5, 0.0);
    // The narrow ice, and the snowman in a gate of ice on it. The gate
    // is as wide as the snowman, higher than a dog gets up alone, and
    // further round (1 out, 4 along, 1 back) than a dog jumps.
    c.ground(Skin::Ice, (-1.2, 1.2), (30.0, 40.0), 0.0);
    c.block(Skin::Ice, (-2.2, -0.6), (32.0, 36.0), (-0.6, 2.3));
    c.block(Skin::Ice, (0.6, 2.2), (32.0, 36.0), (-0.6, 2.3));
    c.mob(MobKind::Tall, (0.0, 34.0), (0.0, 34.0), 0.0, 0.0);
    c.bone(0.0, 37.0, 0.0);
    c.hint(
        26.0,
        40.5,
        "Snögubben står i porten mellan isblocken, och den är för hög att hoppa på från isen. Ställ er på varandra: den översta når upp.",
    );
    c.ground(Skin::Snow, wide, (40.0, 58.0), 0.0);
    c.spot(0.0, 43.5, 0.0);
    // Two buttons, and a pup asleep on each.
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.5, 50.0, 0.0);
    c.mob(MobKind::Walker, (-3.5, 50.0), (-3.5, 50.0), 0.0, 0.0);
    c.scarf(Who::Lakrits);
    c.plate(PINK, 3.5, 50.0, 0.0);
    c.mob(MobKind::Walker, (3.5, 50.0), (3.5, 50.0), 0.0, 0.0);
    c.scarf(Who::Kex);
    c.hint(
        40.5,
        58.5,
        "En sälunge sover på var rosa knapp. Blå hatt är Lakrits sak, orange är Kex. Sedan en hund på var knapp.",
    );
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (58.0, 64.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.ground(Skin::Snow, wide, (64.0, 78.0), 0.0);
    c.goal = [0.0, 0.0, 69.5];
    c.hint(58.5, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for (n, z) in [-6.0f32, 6.0, 44.0, 54.0, 66.0, 76.0]
        .into_iter()
        .enumerate()
    {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        c.prop(
            PropKind::Pine,
            side * 6.6,
            0.0,
            z,
            2.2 + 0.3 * (n % 3) as f32,
        );
    }
    c.prop(PropKind::Peak, -40.0, -0.6, 110.0, 30.0);
    c.prop(PropKind::Peak, 36.0, -0.6, 130.0, 34.0);
    c.prop(PropKind::Boat, 10.0, -0.6, 30.0, 1.1);
    c
}

/// 13, a railway station at night: a train that goes back and forth,
/// to get past behind; goods wagons across the next track, which roll
/// apart while their signal is held, one button on each platform; and
/// wagons once more, whose signal the station cat keeps and which stay
/// apart a moment after it is let go.
pub(super) fn station() -> Course {
    let ballast = Under {
        y: -0.6,
        colour: [0x2A, 0x28, 0x32],
        gloss: 0.0,
    };
    let mut c = Course::new(13, "Stationen", Sky::Night, ballast, -3.0);
    c.critter[1] = [0x74, 0x78, 0x8C];
    let wide = (-9.0, 9.0);
    c.ground(Skin::Stone, wide, (-12.0, 7.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.ground(Skin::Track, wide, (7.0, 10.0), -0.25);
    for n in 0..3 {
        let from = -7.5 + 1.6 * n as f32;
        c.robot(
            Drive::Loop { rest_ms: 600 },
            [from, -0.25, 8.5],
            [from + 10.8, -0.25, 8.5],
            4.0,
        );
    }
    c.hint(
        -99.0,
        10.5,
        "Trallorna går fram och tillbaka och stannar inte. Vänta tills de är på väg bort, och spring över spåret bakom dem.",
    );
    c.ground(Skin::Stone, wide, (10.0, 14.0), 0.0);
    c.bone(5.0, 12.0, 0.0);
    // Goods wagons across the track, 2 out past the platform's edges
    // (further than a jump goes out and in again): they roll apart
    // while a yellow button is held, one on each platform.
    c.ground(Skin::Track, wide, (14.0, 17.0), -0.25);
    c.wagon(YELLOW, (-11.0, 0.0), (14.6, 16.4), -0.25, -3.0);
    c.wagon(YELLOW, (0.0, 11.0), (14.6, 16.4), -0.25, 3.0);
    // The buttons are so far out that the one who held one does not
    // get through before the wagons have closed.
    c.plate(YELLOW, -6.0, 12.0, 0.0);
    c.plate(YELLOW, 6.0, 19.0, 0.0);
    c.hint(
        10.5,
        18.0,
        "Godsvagnarna står i vägen. De rullar isär medan någon står på en gul knapp, och ihop igen när den släpps. Det finns en knapp på var perrong.",
    );
    c.ground(Skin::Stone, wide, (17.0, 30.0), 0.0);
    c.spot(0.0, 22.5, 0.0);
    // Once more: the station cat by the signal, and the wagons stay
    // apart a moment after it is let go.
    c.mob(MobKind::Chaser, (-6.0, 24.9), (0.0, 29.4), 0.0, 3.2);
    c.wires[usize::from(CYAN)].linger_ms = 2_600;
    c.plate(CYAN, -3.0, 27.2, 0.0);
    c.bone(4.0, 26.0, 0.0);
    c.ground(Skin::Track, wide, (30.0, 33.0), -0.25);
    c.wagon(CYAN, (-11.0, 0.0), (30.6, 32.4), -0.25, -3.0);
    c.wagon(CYAN, (0.0, 11.0), (30.6, 32.4), -0.25, 3.0);
    c.hint(
        18.0,
        33.5,
        "Stationskatten vaktar den turkosa knappen. Ta den först. De här vagnarna står isär en liten stund efter att knappen släppts: den som höll den får springa!",
    );
    c.ground(Skin::Stone, wide, (33.0, 50.0), 0.0);
    c.goal = [0.0, 0.0, 40.5];
    c.hint(33.5, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for z in [-3.0, 12.0, 24.0, 44.0] {
        c.prop(PropKind::Lamp, -8.4, 0.0, z, 1.0);
        c.prop(PropKind::Lamp, 8.4, 0.0, z + 1.0, 1.0);
    }
    for (x, top, z, size) in [
        (-18.0, 6.0, 4.0, 8.0),
        (17.0, 8.0, 22.0, 7.0),
        (-17.0, 10.0, 40.0, 8.0),
        (0.0, 7.0, 64.0, 12.0),
    ] {
        c.prop(PropKind::Tower, x, top, z, size);
    }
    c
}

/// A room of a factory `half` wide from `from` to `to`: its two walls.
fn walled(c: &mut Course, half: f32, from: f32, to: f32) {
    let mid = 0.5 * (from + to);
    for (a, b) in [(from, mid), (mid, to)] {
        c.block(Skin::Plaster, (-half - 1.0, -half), (a, b), (0.0, 4.8));
        c.block(Skin::Plaster, (half, half + 1.0), (a, b), (0.0, 4.8));
    }
}

/// 14, a factory: a belt that runs the wrong way until a button stops
/// it, and beyond it a sorter in an orange hat, so that Kex goes first;
/// two belts that run sideways; and two that run under a button each,
/// which is held only by the one who keeps running on it.
pub(super) fn factory() -> Course {
    let pit = Under {
        y: -2.5,
        colour: [0x1E, 0x20, 0x2A],
        gloss: 0.0,
    };
    let mut c = Course::new(14, "Fabriken", Sky::Indoor, pit, -4.0);
    c.critter = [[0xC4, 0xCC, 0xDC]; 3];
    let wide = (-8.0, 8.0);
    let floor = (-1.0, 0.0);
    c.block(Skin::Metal, wide, (-12.0, 8.0), floor);
    c.spot(0.0, 2.5, 0.0);
    c.plate(YELLOW, -3.5, 5.5, 0.0);
    c.block(Skin::Belt, (-2.0, 2.0), (8.0, 18.0), floor);
    c.belt([0.0, -6.5], Some(YELLOW));
    c.hint(
        -99.0,
        18.0,
        "Bandet går åt fel håll, fortare än en hund springer. Det står still medan någon står på den gula knappen. På andra sidan väntar en sorterare med orange hatt, som bara Kex kan ta: Kex går först.",
    );
    c.block(Skin::Metal, wide, (18.0, 32.0), floor);
    c.plate(YELLOW, 3.5, 20.8, 0.0);
    c.mob(MobKind::Chaser, (0.8, 19.8), (6.2, 24.6), 0.0, 3.0);
    c.scarf(Who::Kex);
    c.bone(-4.0, 22.0, 0.0);
    c.hint(
        18.0,
        28.5,
        "Ta sorteraren med orange hatt, Kex, och ställ dig sedan på den gula knappen här, så står bandet still för Lakrits.",
    );
    c.spot(0.0, 27.5, 0.0);
    // Two belts that run sideways, towards the edge.
    c.block(Skin::Belt, (-6.0, 6.0), (32.0, 35.0), floor);
    c.belt([4.0, 0.0], None);
    c.block(Skin::Belt, (-6.0, 6.0), (35.0, 38.0), floor);
    c.belt([-4.0, 0.0], None);
    c.hint(
        28.5,
        38.5,
        "De här banden går i sidled och stannar inte. Håll emot, så att du inte åker av kanten.",
    );
    c.block(Skin::Metal, wide, (38.0, 42.0), floor);
    c.spot(0.0, 40.2, 0.0);
    // Two belts under a button each.
    c.block(Skin::Metal, (-8.0, -5.0), (42.0, 48.0), floor);
    c.block(Skin::Metal, (-2.0, 2.0), (42.0, 48.0), floor);
    c.block(Skin::Metal, (5.0, 8.0), (42.0, 48.0), floor);
    c.block(Skin::Metal, wide, (48.0, 50.0), floor);
    c.block(Skin::Belt, (-5.0, -2.0), (42.0, 48.0), floor);
    c.belt([0.0, -5.0], None);
    c.block(Skin::Belt, (2.0, 5.0), (42.0, 48.0), floor);
    c.belt([0.0, -5.0], None);
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.5, 45.0, 0.0);
    c.plate(PINK, 3.5, 45.0, 0.0);
    c.hint(
        38.5,
        50.5,
        "De rosa knapparna ligger på var sitt band. Spring på stället, båda två på samma gång, så hålls de nere.",
    );
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (50.0, 56.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.block(Skin::Metal, wide, (56.0, 70.0), floor);
    c.goal = [0.0, 0.0, 61.5];
    c.hint(50.5, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    walled(&mut c, 8.0, -12.0, 71.0);
    c.block(Skin::Plaster, (-9.0, 9.0), (70.0, 71.0), (0.0, 6.2));
    c.block(Skin::Crate, (-8.0, -5.6), (-9.0, -4.0), (0.0, 2.0));
    c.block(Skin::Crate, (5.4, 8.0), (-2.0, 1.5), (0.0, 2.2));
    c.block(Skin::Crate, (-8.0, -6.0), (27.0, 31.0), (0.0, 2.0));
    c.block(Skin::Crate, (5.6, 8.0), (64.0, 69.0), (0.0, 2.2));
    for (x, z) in [
        (-8.0, 2.0),
        (8.0, 14.0),
        (-8.0, 24.0),
        (8.0, 36.0),
        (-8.0, 46.0),
        (8.0, 60.0),
    ] {
        c.prop(PropKind::Window, x, 2.4, z, 2.4);
    }
    c
}

/// 15, the workshop of the largest robot (`Boss`): a balcony, ledges
/// along the walls where it does not go, its floor with a barrier on
/// each side, and behind it the way to the kennel, which it holds shut.
pub(super) fn workshop() -> Course {
    let pit = Under {
        y: -2.5,
        colour: [0x1E, 0x20, 0x2A],
        gloss: 0.0,
    };
    let mut c = Course::new(15, "Verkstaden", Sky::Indoor, pit, -4.0);
    c.critter = [[0xC4, 0xCC, 0xDC]; 3];
    let low = -1.0;
    c.block(Skin::Metal, (-10.0, 10.0), (12.0, 30.0), (low, 0.3));
    c.spot(0.0, 18.0, 0.3);
    c.block(Skin::Metal, (-7.0, 7.0), (30.0, 54.0), (low, 0.0));
    c.block(Skin::Metal, (-10.0, -7.0), (30.0, 54.0), (low, 0.3));
    c.block(Skin::Metal, (7.0, 10.0), (30.0, 54.0), (low, 0.3));
    let left = c.barrier(YELLOW, (-5.5, -2.5), (37.6, 38.4), 0.0, 2.2);
    let right = c.barrier(CYAN, (2.5, 5.5), (37.6, 38.4), 0.0, 2.2);
    c.plate(YELLOW, -8.5, 36.0, 0.3);
    c.plate(CYAN, 8.5, 36.0, 0.3);
    c.wires[usize::from(PINK)].all = true;
    c.wires[usize::from(PINK)].linger_ms = 12_000;
    c.plate(PINK, -8.5, 47.0, 0.3);
    c.plate(PINK, 8.5, 47.0, 0.3);
    c.mob(MobKind::Walker, (-5.0, 31.2), (5.0, 31.2), 0.0, 2.2);
    c.wakes(1);
    c.mob(MobKind::Walker, (0.0, 33.5), (0.0, 44.0), 0.0, 1.8);
    c.wakes(1);
    c.boss = Some(Boss {
        home: [0.0, 0.0, 49.0],
        yard: Aabb {
            min: [-7.0, low, 30.0],
            max: [7.0, 5.0, 54.0],
        },
        traps: [left, right],
        cut: PINK,
        done: WHITE,
    });
    c.hint(
        -99.0,
        25.0,
        "Verkstaden. Här bor Storsugaren, dammsugarnas storebror. På balkongen och längs väggarna når den er inte.",
    );
    // The way out, which the boss holds shut, and the kennel.
    c.bridge(
        Drive::Latch(WHITE),
        (-1.5, 1.5),
        (54.0, 60.0),
        0.0,
        [0.0, 0.0, 6.0],
    );
    c.block(Skin::Metal, (-6.0, 6.0), (60.0, 72.0), (low, 0.0));
    c.goal = [0.0, 0.0, 65.0];
    for (a, b) in [(12.0, 42.0), (42.0, 73.0)] {
        c.block(Skin::Plaster, (-11.0, -10.0), (a, b), (0.0, 5.0));
        c.block(Skin::Plaster, (10.0, 11.0), (a, b), (0.0, 5.0));
    }
    c.block(Skin::Crate, (-10.0, -7.6), (13.0, 16.0), (0.3, 2.3));
    c.block(Skin::Crate, (7.4, 10.0), (20.0, 24.0), (0.3, 2.5));
    for (x, z) in [
        (-10.0, 22.0),
        (10.0, 34.0),
        (-10.0, 42.0),
        (10.0, 50.0),
        (-10.0, 62.0),
    ] {
        c.prop(PropKind::Window, x, 2.6, z, 2.4);
    }
    c
}
