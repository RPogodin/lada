//! The app and the standalone guide use the same local Markdown and reader.
//! No filesystem path comes from the reader. A screenshot is loaded only
//! when needed in the app, while the portable HTML embeds every resource.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

const FIGURES: &[(&str, &[u8])] = &[
    ("editor", include_bytes!("../docs/figures/editor.png")),
    ("wave", include_bytes!("../docs/figures/wave.png")),
    ("wave-ru", include_bytes!("../docs/figures/wave-ru.png")),
    ("rift-vst3", include_bytes!("../docs/figures/rift-vst3.png")),
    (
        "rift-vst3-ru",
        include_bytes!("../docs/figures/rift-vst3-ru.png"),
    ),
    ("wave-vst3", include_bytes!("../docs/figures/wave-vst3.png")),
    (
        "wave-vst3-ru",
        include_bytes!("../docs/figures/wave-vst3-ru.png"),
    ),
    ("effects", include_bytes!("../docs/figures/effects.png")),
    (
        "effects-ru",
        include_bytes!("../docs/figures/effects-ru.png"),
    ),
    ("continuum", include_bytes!("../docs/figures/continuum.png")),
    (
        "continuum-ru",
        include_bytes!("../docs/figures/continuum-ru.png"),
    ),
    ("five", include_bytes!("../docs/figures/five.png")),
    ("five-ru", include_bytes!("../docs/figures/five-ru.png")),
    (
        "variations",
        include_bytes!("../docs/figures/variations.png"),
    ),
    (
        "variations-ru",
        include_bytes!("../docs/figures/variations-ru.png"),
    ),
    (
        "insert-after",
        include_bytes!("../docs/figures/insert-after.png"),
    ),
    (
        "insert-after-ru",
        include_bytes!("../docs/figures/insert-after-ru.png"),
    ),
    ("next-note", include_bytes!("../docs/figures/next-note.png")),
    (
        "next-note-ru",
        include_bytes!("../docs/figures/next-note-ru.png"),
    ),
    ("tuning", include_bytes!("../docs/figures/tuning.png")),
    ("roll", include_bytes!("../docs/figures/roll.png")),
    ("meter", include_bytes!("../docs/figures/meter.png")),
    ("meter-ru", include_bytes!("../docs/figures/meter-ru.png")),
    ("routing", include_bytes!("../docs/figures/routing.png")),
    ("commands", include_bytes!("../docs/figures/commands.png")),
    ("listening", include_bytes!("../docs/figures/listening.png")),
    ("typing", include_bytes!("../docs/figures/typing.png")),
    ("contour", include_bytes!("../docs/figures/contour.png")),
    ("balance", include_bytes!("../docs/figures/balance.png")),
    ("glide", include_bytes!("../docs/figures/glide.png")),
    ("intervals", include_bytes!("../docs/figures/intervals.png")),
    ("keyboard", include_bytes!("../docs/figures/keyboard.png")),
    ("octave", include_bytes!("../docs/figures/octave.png")),
    ("octave-ru", include_bytes!("../docs/figures/octave-ru.png")),
    ("qwerty", include_bytes!("../docs/figures/qwerty.png")),
    ("qwerty-ru", include_bytes!("../docs/figures/qwerty-ru.png")),
    ("tun", include_bytes!("../docs/figures/tun.png")),
    ("tun-ru", include_bytes!("../docs/figures/tun-ru.png")),
    (
        "modulation",
        include_bytes!("../docs/figures/modulation.png"),
    ),
    ("mixer", include_bytes!("../docs/figures/mixer.png")),
    ("master", include_bytes!("../docs/figures/master.png")),
    ("bank", include_bytes!("../docs/figures/acoustic.png")),
    (
        "presets",
        include_bytes!("../docs/figures/my-instruments.png"),
    ),
    ("partials", include_bytes!("../docs/figures/tone-grid.png")),
    ("assembly", include_bytes!("../docs/figures/assembly.png")),
    (
        "registers",
        include_bytes!("../docs/figures/register-sheet.png"),
    ),
    ("daw", include_bytes!("../docs/figures/daw.png")),
    ("tempo", include_bytes!("../docs/figures/tempo.png")),
    ("etudes", include_bytes!("../docs/figures/etudes.png")),
];
pub fn illustration(id: &str) -> Option<String> {
    let (_, bytes) = FIGURES.iter().find(|(label, _)| *label == id)?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}
pub fn books(english: bool) -> Value {
    if english {
        return json!([
            ["Editor", "EDITOR.md", include_str!("../docs/EDITOR.md")],
            [
                "Rift & Wave",
                "INSTRUMENTS.md",
                include_str!("../docs/INSTRUMENTS.md")
            ],
            ["Tunings", "tunings.md", include_str!("../docs/tunings.md")],
            [
                "Instruments",
                "ACOUSTIC.md",
                include_str!("../docs/ACOUSTIC.md")
            ],
            [
                "Lada Roll",
                "FL-STUDIO.md",
                include_str!("../docs/FL-STUDIO.md")
            ],
            ["Agents", "AGENT.md", include_str!("../docs/AGENT.md")],
            ["MCP reference", "MCP.md", include_str!("../docs/MCP.md")],
            ["Build", "BUILD.md", include_str!("../docs/BUILD.md")]
        ]);
    }
    json!([
        [
            "Редактор",
            "README.md",
            include_str!("../docs/ru/README.md")
        ],
        [
            "Rift и Wave",
            "INSTRUMENTS.md",
            include_str!("../docs/ru/INSTRUMENTS.md")
        ],
        ["Строи", "tunings.md", include_str!("../docs/ru/tunings.md")],
        [
            "Инструменты",
            "ACOUSTIC.md",
            include_str!("../docs/ru/ACOUSTIC.md")
        ],
        [
            "Lada Roll",
            "FL-STUDIO.md",
            include_str!("../docs/ru/FL-STUDIO.md")
        ],
        ["С агентом", "AGENT.md", include_str!("../docs/ru/AGENT.md")],
        [
            "Справочник MCP",
            "MCP.md",
            include_str!("../docs/ru/MCP.md")
        ],
        [
            "Разработчику",
            "BUILD.md",
            include_str!("../docs/ru/BUILD.md")
        ]
    ])
}

// Keep only the selected locale’s search hints and picture map in the
// portable file. The app receives the same data over the local bridge.
pub(crate) fn reader(english: bool) -> Value {
    let mut index: Value =
        serde_json::from_str(include_str!("../ui/manual-index.json")).expect("guide index");
    let shortcuts = index[if english { "en" } else { "ru" }].take();
    json!({"books": books(english), "shortcuts": shortcuts})
}

pub fn standalone() -> String {
    standalone_for(crate::language::english())
}
// An offline guide cannot switch languages. Embed only one image per
// article, using the common illustration when there is no Russian version.
fn offline_figures(english: bool) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    FIGURES.iter().copied().filter(move |(id, _)| {
        if id.ends_with("-ru") {
            return !english;
        }
        english
            || !FIGURES
                .iter()
                .any(|(name, _)| name.strip_suffix("-ru") == Some(*id))
    })
}
fn standalone_for(english: bool) -> String {
    let script = include_str!("../ui/manual.js");
    let (language, title, labels) = if english {
        (
            "en",
            "Lada by Mar Zinger · User guide",
            crate::language::reader_script(script),
        )
    } else {
        (
            "ru",
            "Руководство Lada",
            include_str!("../ui/language.js").to_owned(),
        )
    };
    let pictures: serde_json::Map<String, Value> = offline_figures(english)
        .map(|(id, _)| (id.into(), json!(illustration(id))))
        .collect();
    let mut data = reader(english);
    data["pictures"] = Value::Object(pictures);
    let data = data
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    format!(
        r#"<!doctype html>
<html lang="{language}"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:">
<title>{title}</title>
<style>{}</style></head>
<body class="manualPage"><main id="ladaGuide" aria-label="{title}"></main>
<script type="application/json" id="guideData">{data}</script>
<script>
window.LADA_LANG='{language}';
{labels}
{}
const guideData=JSON.parse(document.getElementById('guideData').textContent);
ladaReader(document.getElementById('ladaGuide'),guideData.books,{{
    shortcuts: guideData.shortcuts,
    picture: async name=>guideData.pictures[name],
    copy: text=>navigator.clipboard.writeText(text),
}});
</script></body></html>"#,
        include_str!("../ui/manual.css"),
        script
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_reader_contains_only_fixed_local_assets() {
        for english in [false, true] {
            let html = standalone_for(english);
            assert_eq!(html.matches("</script>").count(), 2);
            assert_eq!(
                html.matches("data:image/png;base64,iVBOR").count(),
                offline_figures(english).count()
            );
            for name in [
                "continuum",
                "wave",
                "rift-vst3",
                "wave-vst3",
                "effects",
                "five",
                "variations",
                "insert-after",
                "next-note",
                "octave",
                "qwerty",
                "tun",
                "meter",
            ] {
                assert_eq!(
                    html.contains(&format!("\"{name}-ru\":\"data:image")),
                    !english
                );
                assert_eq!(html.contains(&format!("\"{name}\":\"data:image")), english);
            }
            assert!(html.contains(if english {
                "Lada by Mar Zinger · User guide"
            } else {
                "Руководство Lada"
            }));
            assert!(illustration("../../active.json").is_none());
            // Budget separately for reader/text and each full-size screenshot.
            // The offline file contains the PNGs as base64. The app loads only
            // the one being viewed.
            let images = offline_figures(english)
                .map(|(name, png)| {
                    // The projection has a full canvas of translucent gradients.
                    // The taller plug-in routing sheet includes the host strip.
                    let budget = match name {
                        "continuum" | "continuum-ru" => 448,
                        "rift-vst3" | "rift-vst3-ru" => 320,
                        "routing" => 300,
                        _ => 256,
                    };
                    assert!(png.len() < budget * 1024, "{name}");
                    png.len().div_ceil(3) * 4
                })
                .sum::<usize>();
            let text = html.len() - images;
            assert!(text < 512 * 1024, "guide text and reader {text} bytes");
            assert!(html.contains("\"shortcuts\":{"));
            assert!(!html.contains(if english {
                "плагин VST3"
            } else {
                "synth oscillators presets"
            }));
            // Both synth editors now have their own VST3 illustrations.
            assert!(html.len() < 8 * 1024 * 1024, "guide bytes {}", html.len());
        }
    }
}
