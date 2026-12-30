//! The original 48 × 4 sounds keep their IDs. New banks append to the list.
//! Each score embeds a complete patch and needs no matching bank revision.
use super::{Patch, Result};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Item {
    pub id: u16,
    pub group: &'static str,
    pub name: String,
    pub patch: Patch,
}
const GROUPS: [&str; 8] = [
    "keys", "bass", "lead", "pad", "pluck", "bell", "motion", "air",
];
pub const COUNT: u16 = TRIM.len() as u16 + super::intervals::COUNT;
#[derive(Clone, Copy)]
struct Design {
    name: &'static str,
    a: u8,
    b: u8,
    mix: f32,
    tune: f32,
    voices: u8,
    spread: f32,
    adsr: [f32; 4],
    filter: [f32; 4],
    color: [f32; 4],
    motion: [f32; 3],
}
// A/B, blend, tuning in cents, voices, detune in cents.
// Amp ADSR. Cutoff, resonance, sweep, fall. Sub, FM, drive, noise.
// LFO Hz, filter amount, scan amount. Durations in milliseconds.
macro_rules! sound {
    ($name:literal,$a:expr,$b:expr,$mix:expr,$tune:expr,$voices:expr,$spread:expr,
    [$($amp:expr),+],[$($filter:expr),+],[$($color:expr),+],[$($motion:expr),+])=>{
        Design{name:$name,a:$a,b:$b,mix:$mix as f32,tune:$tune as f32,voices:$voices,spread:$spread as f32,
            adsr:[$($amp as f32),+],filter:[$($filter as f32),+],color:[$($color as f32),+],motion:[$($motion as f32),+]}
    }
}
#[rustfmt::skip]
const BANK:[Design;48]=[
    sound!("Felt Current",6,7,23,1201,3,4,[6,1570,32,940],[1620,16,2.4,440],[6,9,15,2],[0.39,0.3,12]),
    sound!("Mercury Tines",0,11,16,1902,1,0,[2,2370,18,780],[2700,19,2,620],[0,38,10,1],[4.3,0.09,3]),
    sound!("Worn Tape",1,5,21,-4,3,5,[18,1830,38,650],[1120,13,1.7,870],[12,3,23,5],[0.81,0.42,25]),
    sound!("Choir Organ",8,0,26,1200,1,0,[9,800,88,360],[2950,21,0.4,270],[22,0,21,1],[5,0.19,7]),
    sound!("Velvet Clav",12,4,36,1200,1,0,[1,730,12,250],[920,42,3.8,310],[12,7,25,4],[0.19,0.29,6]),
    sound!("Paper Hammer",1,8,35,702,3,2,[4,1290,15,620],[1470,14,2.8,330],[4,12,9,11],[0.43,0.23,9]),
    sound!("Sub Rosa",0,1,27,1200,1,0,[4,2500,70,430],[320,2,1.3,180],[5,6,36,0],[0.1,0,0]),
    sound!("Carbon 808",0,0,19,1200,1,0,[1,2380,20,600],[480,7,3.8,96],[7,52,54,1],[0.1,0,0]),
    sound!("Double Reed",2,4,38,-8,3,7,[7,1270,78,230],[760,21,1.1,930],[49,2,33,1],[0.42,0.51,19]),
    sound!("Alloy",13,9,16,1902,1,0,[2,780,58,140],[510,38,3,370],[31,22,32,1],[0.44,0.46,7]),
    sound!("Moire",3,2,37,8,3,12,[15,1330,73,340],[1260,19,0.7,450],[45,3,29,1],[0.79,0.91,22]),
    sound!("Downstroke",6,4,28,1197,1,0,[3,830,27,200],[430,45,2.9,360],[21,8,19,6],[1.3,0.32,12]),
    sound!("Scarlet",2,2,31,1202,5,12,[7,1210,73,410],[3240,28,1.8,510],[9,0,24,1],[4.8,0.16,4]),
    sound!("Oxbow",1,12,31,-5,3,5,[26,1480,82,380],[2050,22,1.3,870],[0,4,23,1],[5.3,0.24,17]),
    sound!("Porcelain",0,5,29,1902,1,0,[12,1740,67,520],[5100,8,-1.7,300],[0,16,17,3],[5.8,0.14,9]),
    sound!("Outrunner",3,4,28,1200,5,8,[3,1570,65,330],[2620,36,1.5,780],[6,7,23,1],[4.4,0.22,5]),
    sound!("Heat Haze",10,8,16,1206,3,7,[33,1250,66,680],[3700,25,-1.4,730],[11,4,14,4],[5.2,0.37,30]),
    sound!("Thorn",14,13,24,-3,3,6,[2,1180,71,200],[2910,23,1.9,360],[12,14,29,2],[5.5,0.11,18]),
    sound!("Glacial",6,7,29,1203,7,10,[410,2370,82,2580],[930,26,2,3380],[14,2,10,5],[0.14,0.93,34]),
    sound!("Evening Ferry",2,5,31,-6,5,9,[280,3650,69,2190],[750,22,1.6,2670],[20,1,17,4],[0.22,0.71,18]),
    sound!("Oyster",10,1,39,1200,5,5,[770,4150,73,2890],[1870,29,-1.7,3590],[12,4,13,6],[0.12,1.1,42]),
    sound!("Saffron",8,12,26,702,3,6,[530,3900,75,2400],[1520,17,1.8,4200],[18,2,17,6],[0.16,0.7,26]),
    sound!("Blue Hour",1,0,31,1197,5,7,[215,2990,74,2100],[1280,32,1,2300],[14,11,12,3],[0.31,0.92,36]),
    sound!("Polarlight",4,9,22,1204,7,15,[620,4120,69,2870],[820,19,2,2700],[17,0,18,7],[0.23,0.85,21]),
    sound!("Sea Salt",6,2,30,1202,3,6,[3,670,8,530],[920,31,3.1,240],[3,5,12,6],[0.44,0.31,9]),
    sound!("Tack",4,8,26,-2,1,0,[1,320,4,170],[760,26,3.3,170],[5,6,28,13],[1.2,0.23,8]),
    sound!("Silken",1,11,17,1200,3,4,[5,910,16,640],[1510,15,2.2,460],[9,11,8,3],[0.26,0.14,8]),
    sound!("Amber Pick",12,5,36,702,1,0,[2,750,13,350],[1420,28,2.3,290],[12,4,18,11],[0.33,0.3,11]),
    sound!("Circuit",2,3,47,1200,3,8,[2,510,9,300],[890,53,3.3,310],[13,3,15,3],[0.4,0.2,12]),
    sound!("Marble",0,8,25,1902,1,0,[3,470,5,380],[2450,10,1.5,260],[0,35,14,8],[0.68,0.2,0]),
    sound!("Opaline",0,11,18,1211,1,0,[4,3200,6,2140],[4300,15,0.7,630],[0,23,9,2],[0.22,0.2,4]),
    sound!("Long Arc",7,0,26,1933,3,3,[22,4430,12,2690],[3840,13,0.8,2090],[0,11,4,2],[0.31,0.18,7]),
    sound!("Bronze Bowl",1,11,22,1678,1,0,[12,3750,9,2570],[3120,9,1.9,1390],[19,24,7,3],[0.25,0.3,8]),
    sound!("Tiny Mirrors",11,7,29,1200,3,7,[2,1890,4,1250],[3160,13,1.6,410],[0,7,5,1],[0.22,0.3,12]),
    sound!("Porch Light",0,6,16,2370,1,0,[2,2830,10,1930],[4910,8,1,420],[4,41,11,7],[0.19,0.13,3]),
    sound!("Quartz",7,12,24,2397,3,5,[9,2030,7,1700],[3630,22,1.3,730],[7,14,9,3],[0.46,0.34,13]),
    sound!("Breakwater",2,5,29,1200,3,9,[18,930,81,840],[960,45,0.7,770],[21,3,18,4],[2,2.4,30]),
    sound!("Hinge",10,14,38,702,3,5,[33,1290,69,700],[1620,41,1.2,270],[12,7,21,2],[3,1.4,52]),
    sound!("Chaser",3,2,38,1200,5,12,[8,1680,78,550],[760,52,1,280],[17,2,25,4],[2,2.1,30]),
    sound!("Diffraction",7,11,31,1902,3,6,[80,2700,59,1320],[2200,20,-1.2,800],[8,11,11,2],[0.91,1.3,65]),
    sound!("Spin Glass",9,4,35,-7,3,8,[11,1610,67,750],[1230,37,0.8,510],[13,4,15,3],[1.6,1.9,43]),
    sound!("Sand Clock",13,12,27,1198,5,10,[25,2950,71,1280],[1530,48,-0.9,1110],[14,8,19,5],[0.53,1.8,54]),
    sound!("Breath",0,12,22,1200,1,0,[64,1280,66,630],[3640,12,0.8,530],[0,3,7,23],[4.7,0.17,8]),
    sound!("Vellum",5,6,33,3,3,4,[112,2060,71,780],[1860,15,-1.2,760],[3,5,13,20],[0.78,0.39,22]),
    sound!("Far Shore",10,0,23,1200,5,6,[213,3420,62,1770],[2980,21,-1.6,1710],[2,2,5,24],[0.31,0.8,26]),
    sound!("Cane",12,4,21,1201,1,0,[42,2560,76,410],[2790,28,1.3,490],[7,4,17,17],[5.1,0.22,11]),
    sound!("Alabaster",1,7,23,1898,3,5,[96,1800,54,1140],[1980,23,1.8,1490],[6,6,9,19],[0.48,0.7,31]),
    sound!("Linen",6,8,24,-4,5,9,[266,2750,73,1830],[1260,17,1.6,2370],[9,3,11,16],[0.28,0.56,20]),
];
// Measured at velocity 112, A4 (bass A1), 375 ms. Correct a fraction of
// the RMS difference so an attack and a held pad keep their own dynamics.
#[rustfmt::skip]
const TRIM:[f32;192]=[
    2.0,1.5,1.5,1.0,3.7,2.8,1.5,0.8,0.1,3.4,0.5,3.8,
    1.8,1.8,1.3,1.6,1.7,1.5,3.9,2.2,3.9,2.9,1.8,4.5,
    4.5,6.0,2.9,3.8,5.4,5.2,1.6,1.5,1.3,3.2,1.4,2.3,
    1.8,1.8,2.0,2.4,2.8,2.6,1.5,0.8,2.4,0.7,2.0,3.1,
    1.5,1.3,0.9,0.3,3.8,2.7,1.9,2.0,2.0,4.0,2.0,3.9,
    0.8,0.1,1.0,1.0,0.8,1.1,1.4,0.8,3.2,1.9,0.9,2.6,
    3.8,5.7,2.7,3.8,4.4,5.0,1.0,0.9,1.2,2.0,1.2,1.7,
    1.2,1.2,1.5,0.9,0.8,1.5,1.0,0.6,1.1,0.6,1.3,0.9,
    2.7,2.2,2.6,1.8,2.5,3.0,2.5,2.2,2.3,4.4,1.9,4.8,
    1.9,2.1,2.1,2.1,1.9,2.0,3.2,2.4,5.2,4.2,2.1,4.3,
    3.1,3.2,3.2,3.0,2.8,3.3,1.9,2.8,2.1,2.7,1.8,2.6,
    1.8,2.1,1.5,2.6,2.5,2.7,2.5,2.4,3.8,2.5,3.1,3.1,
    3.7,3.5,3.2,4.8,4.3,4.1,3.2,2.4,3.2,5.5,3.5,5.1,
    4.1,3.6,3.7,3.4,4.2,4.5,2.8,2.5,2.3,2.5,2.3,2.8,
    5.0,4.9,4.7,4.6,5.0,5.1,3.2,3.2,3.2,4.0,3.1,3.7,
    4.7,4.0,3.7,3.3,4.1,3.7,4.3,3.4,3.2,2.9,3.6,3.2,
];
pub fn preset(id: u16) -> Result<Item> {
    if !(1..=COUNT).contains(&id) {
        return Err("Нет такого пресета Lada Wave".into());
    }
    if id as usize > TRIM.len() {
        return Ok(super::intervals::preset(id, id as usize - TRIM.len() - 1));
    }
    let i = (id as usize - 1) % BANK.len();
    let group = GROUPS[i / 6];
    let design = BANK[i];
    let [attack, decay, sustain, release] = design.adsr;
    let [cutoff, res, sweep, fall] = design.filter;
    let [sub, fm, drive, noise] = design.color;
    let [speed, movement, scan] = design.motion;
    let mut p = Patch {
        a: design.a,
        b: design.b,
        mix: design.mix,
        tune: design.tune,
        unison: design.voices,
        detune: design.spread,
        attack,
        decay,
        sustain,
        release,
        cutoff,
        res,
        sweep,
        fall,
        sub,
        fm,
        drive,
        noise,
        speed,
        movement,
        scan,
        rise: if group == "pad" { attack * 1.6 } else { 0. },
        morph_a: if group == "motion" { 37. } else { 0. },
        morph_b: if group == "air" { 15. } else { 0. },
        phase: if group == "bass" { 0. } else { 45. },
        drift: if group == "bass" { 0. } else { 0.9 },
        vibrato: if group == "lead" {
            3.3
        } else if group == "air" {
            1.8
        } else {
            0.
        },
        spread: if group == "bass" { 32. } else { 78. },
        output: if group == "pad" {
            1.
        } else if group == "bass" {
            -2.
        } else {
            0.
        },
        key: if group == "bass" { 29. } else { 44. },
        punch: if design.name == "Carbon 808" {
            900.
        } else {
            0.
        },
        punch_ms: if group == "bass" { 38. } else { 52. },
        lfo: if group == "motion" {
            [0, 1, 4, 0, 2, 3][i % 6]
        } else {
            0
        },
        tremolo: if group == "motion" {
            [14., 28., 37., 13., 23., 24.][i % 6]
        } else {
            0.
        },
        auto_pan: if group == "air" {
            26.
        } else if group == "motion" {
            13.
        } else {
            0.
        },
        tail: [48., 29., 48., 73., 38., 53., 38., 70.][i / 6],
        sync: if group == "motion" {
            [2, 3, 1, 4, 2, 5][i % 6]
        } else {
            0
        },
        chorus: [13., 0., 16., 34., 9., 8., 19., 25.][i / 6],
        room: [19., 0., 14., 33., 16., 27., 20., 28.][i / 6],
        delay: [7., 0., 12., 6., 14., 11., 18., 8.][i / 6],
        ..Patch::default()
    };
    let flavor = (id as usize - 1) / BANK.len();
    let suffix = match flavor {
        1 => {
            // A stable center, no drift, tuned partials of the fundamental.
            p.tune = if design.tune < 500. {
                0.
            } else if design.tune < 1500. {
                1200.
            } else {
                1901.955
            };
            p.unison = 1;
            p.detune = 0.;
            p.punch = 0.;
            p.tremolo = 0.;
            p.auto_pan = 0.;
            p.vibrato = 0.;
            p.drift = 0.;
            p.phase = 0.;
            p.sub = 0.;
            p.chorus = 0.;
            p.delay = 0.;
            p.room = 0.;
            p.mix *= 0.62;
            p.drive *= 0.4;
            p.noise *= 0.35;
            p.fm *= 0.36;
            p.cutoff *= 0.86;
            " · Focus"
        }
        2 => {
            // Held, broad stereo form with a slow opposing spectral sweep.
            p.attack = (attack * 1.4 + 84.).min(930.);
            p.release = (release * 1.52 + 720.).min(3000.);
            p.sustain = sustain.max(59.);
            p.unison = if i % 2 == 0 { 5 } else { 7 };
            p.detune = (p.detune + 5.).min(17.);
            p.chorus = 34.;
            p.room = 38.;
            p.spread = 94.;
            p.phase = 83.;
            p.sync = 0;
            p.speed = 0.13 + (i % 6) as f32 * 0.042;
            p.scan = 36.;
            p.morph_a = 28.;
            p.morph_b = 25.;
            p.rise = p.attack * 1.7;
            p.sweep *= 0.68;
            p.sub *= 0.63;
            p.output += 1.;
            p.movement = 0.76;
            " · Wide"
        }
        3 => {
            p.chorus *= 0.4;
            p.room *= 0.72;
            p.delay *= 1.24;
            p.attack = (attack * 0.09).clamp(1., 11.);
            p.release = (release * 0.32).clamp(125., 710.);
            p.decay = (p.decay * 0.47).clamp(380., 1300.);
            p.sustain = 13.;
            p.b = [4, 6, 8, 11, 13, 14][i % 6];
            p.tune = 1200.;
            p.mix = 32.;
            p.cutoff *= 0.77;
            p.sweep = 3.3;
            p.rise = 1.;
            p.fall = 230. + (i % 6) as f32 * 43.;
            p.res = 38.;
            p.noise = p.noise.max(5.);
            p.fm = (fm + 7.).min(39.);
            p.drive += 12.;
            p.output -= 1.5;
            " · Strike"
        }
        _ => "",
    };
    p.output += TRIM[id as usize - 1];
    Ok(Item {
        id,
        group,
        name: format!("{}{suffix}", design.name),
        patch: p,
    })
}
pub fn catalog() -> Vec<Item> {
    (1..=COUNT)
        .map(|id| preset(id).expect("factory preset"))
        .collect()
}
