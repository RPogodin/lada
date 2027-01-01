use super::{FAMILIES, Patch};
use crate::Result;
use serde::Serialize;

#[derive(Clone, Copy, Serialize, Debug)]
pub struct Scene {
    pub id: u16,
    pub name: &'static str,
    pub tags: &'static str,
    /// Suggested MIDI key for a one-note preview. Never transposes input.
    pub key: u8,
    pub patch: Patch,
}

type Recipe = (&'static str, &'static str, u8, [u8; 10], [u8; 4]);

// Stable ids. Keep each trajectory explicit so that adjustments to one
// sound can never change the other sounds in a session or in a search.
#[rustfmt::skip]
const SCENES: [Recipe; 96] = [
    // Strike. A short flurry of upper modes, then a different sustaining core.
    ("Event Horizon", "sci-fi metal deep wide blast", 45, [94,68, 70,14, 28,21, 43,49, 56,80], [89,56,48,66]),
    ("Bolt Catch", "dry hard staccato blast", 48, [91,42, 71,18, 45,12, 21,14,  8,30], [99,14,12,12]),
    ("Ice Hammer", "bright bell metallic", 57, [98,92, 83,70, 56,46, 70,57, 34,78], [94,43,17,50]),
    ("Keel", "dark weight impact", 38, [61,24, 50, 5, 23, 8, 19,25, 30,30], [84,70,28,34]),
    ("Signal Return", "pulsing space metallic", 50, [75,30, 18,34, 72,77, 54,40, 62,62], [75,48,92,79]),
    ("Black Powder", "short bass punch blast", 40, [70,12, 35,10, 10, 8, 15,21, 16,13], [96,21,35, 7]),
    ("Loose Shards", "bright air sparkling", 62, [90,75, 58,32, 63,73, 28,49, 73,96], [80,61,72,86]),
    ("Aftershock", "soft reverse swell", 48, [18,13, 27,42, 65,47, 94,69, 49,86], [19,78,58,70]),
    // Glass
    ("Liquid Lens", "chime clean cinematic", 69, [79,52, 48,29, 42,46, 64,72, 39,87], [58,59,25,54]),
    ("Cut Crystal", "bright clean dry", 72, [98,74, 73,52, 64,61, 43,37, 32,37], [92,24, 7,14]),
    ("Suspension", "wide floating keys weightless", 64, [37,65, 77,84, 36,56, 55,83, 73,90], [33,86,52,90]),
    ("Rain Bottle", "soft pluck warm", 67, [40,35, 26,20,  9,17, 24,43, 13,29], [43,27,19,37]),
    ("Refraction", "pulsing high sparkle", 76, [89,88, 63,49, 39,79, 84,62, 69,91], [73,41,97,62]),
    ("Vitreous", "dark gong mallet", 48, [68,17, 49,11, 38,17, 26,39, 38,56], [81,69,26,45]),
    ("Night Light", "velvet dreamy keys weightless", 60, [28,27, 38,42, 25,53, 18,67, 39,63], [21,62,39,78]),
    ("Thaw", "slow rising bell", 65, [ 5,15, 20,26, 34,45, 70,49, 95,77], [ 8,92,66,59]),
    // Pluck
    ("Copper Thread", "picked warm acoustic", 57, [80,30, 43,13, 33,26, 20,31, 16,44], [82,34,17,28]),
    ("Thumbprint", "soft muted intimate", 52, [35,32, 15,21, 20,33,  5,11,  8, 7], [47, 9,10, 5]),
    ("Matchstick", "sharp dry funk", 64, [97,47, 74,16, 49,20, 26,16, 50,26], [93,16,13, 9]),
    ("Late Ferry", "keys echo rhythm", 60, [59,53, 32,24, 54,48, 30,50, 42,67], [59,46,76,80]),
    ("Porcelain", "harp high clean", 76, [83,81, 51,53, 48,65, 27,51, 35,83], [73,58,31,56]),
    ("Close Mic", "wood round dry", 48, [53,22, 38,17, 30,15, 23,27, 20,24], [67,43, 2, 0]),
    ("Silver Wire", "string bright tremolo", 57, [98,41, 58,24, 84,50, 59,59, 67,75], [79,66,84,59]),
    ("Ink Well", "dreamy long dark", 53, [26,16, 19, 8, 35,45, 52,73, 24,89], [29,83,46,87]),
    // Brass
    ("Heat Shield", "epic wide saw", 45, [23,15, 93,35, 78,21, 56,30, 70,46], [66,50,47,48]),
    ("High Noon", "brass pop tight", 60, [77,34, 81,54, 35,18, 46,26, 41,25], [86,21,17,24]),
    ("Foghorn", "deep ominous dark", 40, [ 6, 8, 21,13, 36,23, 29,24, 22,40], [12,83,40,73]),
    ("Redline", "hard loud cutting", 50, [96,26, 83,19, 76,28, 91,38, 84,42], [97,39,58,18]),
    ("Grandstand", "strings anthem swelling", 55, [15,43, 24,51, 85,79, 73,86, 62,70], [22,67,49,81]),
    ("Flashover", "stabs pulse club", 48, [77,56, 72, 7, 46,18, 62,33, 76,45], [72,25,96,34]),
    ("Distant Gold", "mellow horn soft", 57, [28,24, 39,31, 27,41, 38,56, 42,65], [40,60,21,61]),
    ("Updraft", "cinematic rising bright", 50, [ 3, 5, 25,18, 45,27, 72,40, 96,71], [18,98,68,59]),
    // Choir
    ("Open Mouth", "vowel airy vocal", 57, [26,49, 76,54, 45,44, 50,68, 69,75], [38,62,39,70]),
    ("Low Hymn", "rich formant dark", 45, [ 8, 6, 18,15, 39,19, 32,24, 26,32], [14,77,30,61]),
    ("Vapor Trail", "airy whisper wide weightless", 67, [81,88, 60,79, 35,53, 51,89, 46,97], [26,86,62,91]),
    ("Speechless", "short vocal chop", 60, [83,52, 59,24, 10,33, 42,56, 26,33], [87,16,36,23]),
    ("White Room", "clean vocal intimate", 64, [36,26, 46,30, 53,44, 46,35, 37,43], [48,42,12, 6]),
    ("Coded Call", "robot pulse formant", 57, [58,21, 12,63, 84,42, 33,18, 75,54], [72,29,97,39]),
    ("First Snow", "light cinematic soft weightless", 72, [20,84, 49,92, 35,72, 57,83, 74,80], [ 9,71,26,79]),
    ("Amber Choir", "warm vintage tape", 53, [47,33, 27,21, 49,48, 24,50, 37,56], [24,94,58,47]),
    // Pad
    ("Blue Hour", "wide lush slow weightless", 60, [17,22, 33,42, 66,76, 43,67, 55,83], [26,70,51,76]),
    ("Duvet", "mellow intimate warm", 57, [14,11, 35,32, 28,29, 19,39, 30,44], [20,48,21,32]),
    ("Ice Shelf", "high bright strings", 65, [65,77, 86,89, 52,72, 62,80, 68,91], [44,81,44,88]),
    ("Pressure Drop", "swell dark bass", 45, [85,58, 60,25, 22,13,  7, 5, 15,23], [54,92,55,48]),
    ("Silk Screen", "soft clean keys", 64, [41,58, 26,23, 15,40, 41,57, 33,50], [70,33,17,23]),
    ("Elevator", "slow cinematic rising", 53, [ 3, 7, 14,17, 38,46, 62,58, 82,90], [ 4,99,36,81]),
    ("Doppler", "pulsing wide rhythm", 60, [27,18, 73,38, 34,64, 82,58, 56,74], [65,57,93,65]),
    ("Cloud Line", "light still ambient weightless", 69, [22,74, 38,89, 28,82, 45,91, 33,96], [ 9,85, 6,94]),
    // Bass
    ("Underpass", "808 deep sub", 33, [55,12, 25, 5, 11, 3,  8, 7, 12,10], [81,61, 7, 0]),
    ("Knock", "tight bass pluck", 36, [89,21, 59, 6, 27,11, 13, 5,  4,10], [99,16,21, 3]),
    ("Velour", "pure warm sub", 33, [15, 5,  9, 3,  8, 5,  4, 7,  7, 8], [28,75, 0, 0]),
    ("Rubber", "funk bouncy", 40, [38,10, 85,25, 44,13, 24,30, 27,16], [68,36,39,10]),
    ("Diesel", "grit heavy mid", 38, [94,36, 76,18, 57,14, 73,19, 63,25], [83,47,46, 6]),
    ("Tunnel Vision", "wide reese dark", 36, [50,65, 40,47, 70,71, 35,49, 57,68], [48,79,69,35]),
    ("Electrical", "fast pulsing rhythmic", 36, [77,23, 38,18, 47,10, 35,17, 66,39], [76,26,98, 9]),
    ("Undertow", "cinematic rising sub", 33, [ 6, 7, 17,10, 38,17, 60,35, 84,55], [21,95,52,21]),
    // Lead
    ("Ion Drive", "bright soaring synth", 64, [92,65, 58,24, 64,36, 45,53, 66,68], [78,44,46,50]),
    ("Round Trip", "soft clean flute", 69, [31,39, 15,24, 17,36, 31,53, 24,48], [45,42,26,37]),
    ("Fibre Optic", "high laser hard blast", 76, [98,76, 53,48, 75,64, 82,60, 85,73], [91,18,59,33]),
    ("Graphite", "dry mono dark", 57, [55,21, 31,17, 25,11, 35,17, 40,14], [66,25, 4, 0]),
    ("Tailwind", "wide anthem saw", 62, [37,62, 81,86, 74,85, 59,63, 79,88], [52,59,68,64]),
    ("Satellite", "high echo pulse", 72, [63,55, 39,29, 62,48, 35,59, 77,79], [61,37,88,83]),
    ("Resin", "warm expressive reed", 60, [24,15, 69,41, 42,34, 32,29, 53,46], [41,65,33,26]),
    ("Northbound", "slow bright crescendo", 64, [ 8,15, 19,29, 47,42, 81,67, 91,83], [29,88,48,72]),
    // Prism. Clouds of pitch-related grains orbit a stable core.
    ("Star Chart", "space bright particles crystalline weightless", 57, [40,35, 91,87, 30,55, 53,94, 72,80], [44,66,79,79]),
    ("Afterimage", "soft dark particles pad", 60, [73,85, 28,21, 14,48, 53,77, 41,48], [16,97,36,74]),
    ("Glass Reef", "echo pluck water crystalline weightless", 65, [95,81, 77,67, 25,19, 57,48, 22,90], [93,34,41,52]),
    ("Dew Point", "soft close keys intimate", 69, [26,35, 60,61, 58,39, 20,46, 26,13], [54,41,13,16]),
    ("Transmission", "sci-fi rhythmic space pulse", 52, [76,19, 51,71, 84,97, 40,80, 65,48], [82,79,98,57]),
    ("Ion Rain", "deep wide noise particles", 48, [92,72, 81,54, 37,15, 69,88, 56,93], [79,83,81,86]),
    ("Whisper Field", "soft ethereal vocal air weightless", 62, [ 5,60, 53,96, 21,59, 33,41, 58,84], [11,84,66,74]),
    ("North Star", "slow keys bright cinematic", 55, [17,21, 44,31, 77,90, 69,75, 58,95], [25,94,51,96]),
    // Flux. A pressure wave opens and closes resonant bands.
    ("Reactor", "sci-fi weight impact sub bass blast", 38, [95,73, 60,16, 19,11, 72,62, 33,26], [93,63,59,56]),
    ("Valves", "dry deep bass staccato", 36, [73,44, 80,36,  8, 8, 23,16, 11, 7], [86,24,16, 8]),
    ("Dark Matter", "deep soft moving cinematic", 40, [ 6, 8, 19,12, 48,19, 32,40, 56,21], [13,94,36,68]),
    ("Dart", "laser pitched short tight blast", 55, [96,94, 69,71, 61,24, 28,26, 15,21], [99,21,79,36]),
    ("Magnet", "resonant bass funk rising", 40, [24,14, 71,47, 31,21, 87,16, 34,29], [84,49,82,29]),
    ("Wake", "sci-fi noisy hit floating", 48, [92,21, 58,17, 47,57, 78,94, 60,82], [91,53,71,84]),
    ("Launch", "swell epic brass crescendo", 48, [ 3, 5, 23,12, 29,32, 54,43, 82,76], [ 8,95,67,70]),
    ("Locked Orbit", "hard rhythmic techno pulse", 45, [93,41, 12, 8, 81,62, 14,14, 72,47], [87,72,97,26]),
    // Arc. A fast dispersive attack, then a resonant rebound.
    ("Thunderhead", "cinematic sci-fi lightning impact deep blast", 43, [98,55, 37, 7, 17,22, 79,86, 44,65], [95,73,53,78]),
    ("Rail Light", "metal staccato dry close blast", 47, [83,30, 75,17, 26, 7, 47,17, 19,25], [98,23,30,20]),
    ("Vacuum", "space sci-fi dark weight", 38, [28,12, 99,45, 70,16, 29, 5,  7,17], [88,57,38,61]),
    ("Foil", "glassy sharp crystalline blast", 65, [95,88, 31,44, 49,49, 73,63, 54,80], [75,52,15,62]),
    ("Flash Point", "swell laser resonant turn", 40, [ 5, 7, 24,12, 94,51, 26,20,  8, 8], [11,84,55,33]),
    ("Power Cut", "tight bass punch gritty blast", 36, [99,15, 50, 5, 29,16, 35,23, 12, 6], [99,30,46, 9]),
    ("Red Shift", "wide space moving vocal", 45, [88,43, 26,11, 64,59, 31,89, 49,68], [88,79,69,76]),
    ("Switchyard", "hard rhythmic techno pulse blast", 48, [93,71, 34,16, 87,35, 29,14, 53,35], [95,45,98,37]),
    // Tide. Two ripples overlap in the high partials.
    ("Solar Wind", "floating deep space slow weightless", 53, [ 9,38, 63,57, 34,74, 69,94, 40,87], [12,87,74,81]),
    ("Frost Line", "soft close keys piano", 64, [75,41, 28,24, 46,36, 23,18, 19,38], [71,29,25,24]),
    ("Folded Sky", "bright angel choir wide", 60, [28,65, 87,56, 61,77, 93,92, 63,80], [27,64,43,90]),
    ("Oil Slick", "dark bass drone wide", 36, [ 9, 6, 48,36, 23,37, 37,68, 26,37], [38,83,61,41]),
    ("Floodlight", "bright rising anthem cinematic", 56, [19,26, 91,53, 65,24, 35,55, 87,63], [86,67,85,68]),
    ("Blue Coral", "sparkle water dreamy", 62, [90,59, 53,77, 77,39, 38,55, 72,90], [68,57,67,78]),
    ("Afterglow", "velvet warm ambient weightless", 57, [69,23, 19,50, 46,31, 31,65, 21,71], [42,75,31,63]),
    ("Exit Music", "ethereal epic strings swell", 48, [ 8, 9, 21,44, 54,52, 94,83, 61,61], [ 8,99,68,86]),
];

// Short sound effects generated for this project with Sound. Each source
// was analysed by Rift. We keep only relative resonances and coarse colour
// envelopes. The gesture, materials and macro settings were written by ear.
// These are the last entries because factory IDs travel in MCP messages.
struct Object {
    recipe: Recipe,
    first: super::Family,
    last: super::Family,
    colour: [[i8; 32]; 2],
    ringing: super::Ringing,
}

#[rustfmt::skip]
const OBJECTS:[Object;4] = [
    Object {
        recipe: ("Key Orbit", "object metal keys jingle sparkling sci-fi weightless", 58, [87, 91, 60, 34, 68, 72, 29, 53, 52, 77], [82, 64, 69, 72]),
        first: super::Family::Prism, last: super::Family::Choir,
        colour: [
            [-99, -98, -97, -94, -83, -22, 48, 86, 97, 87, 83, 92, 10, 41, 7, 27, 7, 23, 7, 23, 7, 27, 7, 35, 7, 32, 8, 37, 18, 78, 20, 79],
            [-100, -95, -83, -76, -71, -32, 33, 76, 91, 86, 83, 89, 19, 78, 20, 79, 14, 80, 19, 126, 13, 83, 11, 67, 12, 50, 11, 29, 14, 22, 15, 11],
        ],
        ringing: [
            [[3600, 100, 45], [5016, 81, 45], [0, 0, 0], [0, 0, 0]],
            [[3600, 100, 45], [5017, 84, 45], [0, 0, 0], [0, 0, 0]],
        ],
    },
    Object {
        recipe: ("Tension Wire", "object cable string elastic deep sub bass", 38, [88, 36, 23, 15, 12, 33, 45, 18, 18, 8], [98, 45, 41, 33]),
        first: super::Family::Flux, last: super::Family::Bass,
        colour: [
            [48, 43, 22, 4, 16, 12, -18, -37, -21, -13, -18, -38, 97, 74, 77, 40, 39, 11, 27, 5, 28, 3, 33, 4, 31, 3, 23, 1, 25, 1, 14, 1],
            [126, 126, 90, 30, -38, -53, -59, -60, -60, -60, -60, -60, 12, 0, 3, 0, 2, 0, 6, 0, 2, 0, 5, 0, 2, 0, 2, 0, 1, 0, 2, 0],
        ],
        ringing: [
            [[2176, 27, 77], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
            [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
        ],
    },
    Object {
        recipe: ("Crystal Rim", "object crystal glass bell shimmering floating", 65, [74, 71, 61, 37, 44, 55, 26, 60, 37, 79], [51, 73, 37, 67]),
        first: super::Family::Glass, last: super::Family::Tide,
        colour: [
            [-112, -113, -111, -107, -2, 30, 58, 75, 68, 61, 72, 81, 15, 104, 28, 112, 23, 60, 20, 39, 22, 33, 21, 23, 16, 12, 9, 5, 5, 2, 7, 3],
            [-67, -66, -66, -65, 126, 126, 126, 80, -48, -65, -67, -67, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ],
        ringing: [
            [[2400, 100, 549], [3902, 97, 39], [5493, 39, 45], [4894, 29, 34]],
            [[2401, 100, 422], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
        ],
    },
    Object {
        recipe: ("Airlock", "object latch sci-fi heavy low impact blast", 41, [97, 43, 83, 14, 14, 10, 57, 31, 25, 48], [99, 50, 44, 69]),
        first: super::Family::Arc, last: super::Family::Lead,
        colour: [
            [60, 52, 42, 23, -7, -20, -25, -33, -17, -4, -17, -53, 21, 5, 18, 4, 12, 3, 51, 55, 84, 61, 72, 24, 44, 6, 48, 5, 31, 3, 11, 1],
            [126, 126, 65, 19, -24, -46, -54, -58, -55, -52, -56, -62, 6, 0, 4, 0, 5, 0, 9, 0, 9, 0, 8, 0, 5, 0, 2, 0, 2, 0, 2, 0],
        ],
        ringing: [
            [[701, 100, 45], [3049, 36, 45], [0, 0, 0], [0, 0, 0]],
            [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
        ],
    },
];

pub const COUNT: u16 = (SCENES.len() + OBJECTS.len()) as u16;
fn scene(i: usize) -> Scene {
    let object = i.checked_sub(SCENES.len()).map(|pos| &OBJECTS[pos]);
    let (name, tags, key, xy, [punch, bloom, motion, space]) =
        object.map_or_else(|| SCENES[i], |o| o.recipe);
    Scene {
        id: i as u16 + 1,
        name,
        tags,
        key,
        patch: Patch {
            imprint: object.map(|o| o.colour),
            ringing: object.map(|o| o.ringing),
            charge: matches!(
                i + 1,
                1 | 2
                    | 5
                    | 7
                    | 9
                    | 16
                    | 18
                    | 23
                    | 31
                    | 37
                    | 49
                    | 50
                    | 59
                    | 71
                    | 73
                    | 80
                    | 81
                    | 82
                    | 84
                    | 88
                    | 91
                    | 97
                    | 98
                    | 100
            ),
            family: object.map_or_else(|| FAMILIES[i / 8], |o| o.first),
            arrival: match i + 1 {
                1 | 11 | 24 | 29 | 43 | 58 => Some(super::Family::Choir),
                3 | 21 | 35 | 62 => Some(super::Family::Glass),
                4 | 6 | 14 | 44 => Some(super::Family::Bass),
                5 | 30 | 38 | 47 | 55 => Some(super::Family::Lead),
                7 | 8 | 13 | 16 | 20 | 32 | 39 | 61 => Some(super::Family::Pad),
                46 | 53 | 64 => Some(super::Family::Brass),
                36 | 45 | 50 => Some(super::Family::Pluck),
                66 => Some(super::Family::Pad),
                67 => Some(super::Family::Glass),
                71 => Some(super::Family::Choir),
                74 => Some(super::Family::Bass),
                78 => Some(super::Family::Prism),
                79 => Some(super::Family::Brass),
                23 | 81 => Some(super::Family::Tide),
                83 | 86 => Some(super::Family::Bass),
                84 => Some(super::Family::Glass),
                87 | 91 => Some(super::Family::Choir),
                90 => Some(super::Family::Pluck),
                93 => Some(super::Family::Lead),
                94 => Some(super::Family::Prism),
                _ => object.map(|o| o.last),
            },
            path: std::array::from_fn(|j| [xy[j * 2] as f32, xy[j * 2 + 1] as f32]),
            punch: punch as f32,
            bloom: bloom as f32,
            motion: motion as f32,
            space: space as f32,
        },
    }
}
pub(super) fn first() -> Patch {
    scene(0).patch
}
pub fn preset(id: u16) -> Result<Scene> {
    if !(1..=COUNT).contains(&id) {
        return Err("Нет такой сцены Lada Rift".into());
    }
    Ok(scene(id as usize - 1))
}
pub fn catalog() -> Vec<Scene> {
    (0..usize::from(COUNT)).map(scene).collect()
}
