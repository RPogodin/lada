//! A short keyboard pattern becomes ordinary phrase edits in the chosen
//! tuning. Hosts can audition the returned edits without switching scale.
use super::*;

const KEYS: &str = "ZXCVBN";
const INVALID: &str = "Используйте Z X C V B N через пробел и точку для паузы";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Pattern {
    track: u32,
    at: u32,
    unit: u32,
    keys: String,
}

impl Pattern {
    fn cell(word: &str, pitches: &[i32; 6]) -> Result<String> {
        let (head, suffix) = word.split_at(word.find([':', '@']).unwrap_or(word.len()));
        if head == "." {
            return Ok(word.to_owned());
        }
        let mut notes = Vec::new();
        for key in head.split(',') {
            let letter = key
                .chars()
                .next()
                .filter(|_| key.len() == 1)
                .ok_or(INVALID)?;
            let slot = KEYS.find(letter.to_ascii_uppercase()).ok_or(INVALID)?;
            notes.push(pitches[slot].to_string());
        }
        Ok(notes.join(",") + suffix)
    }

    pub(super) fn attach(
        &self,
        p: &Project,
        set: &crate::five::FiveNotes,
        result: &mut Value,
    ) -> Result<()> {
        if self.keys.len() > 1024 {
            return Err("Сократите рисунок клавиш до 1024 байт".into());
        }
        if set.choices.is_empty() {
            return Err("Проверьте лад и тонику".into());
        }
        p.track(self.track)?;
        for (i, choice) in set.choices.iter().enumerate() {
            let words = self
                .keys
                .split(|c: char| c.is_whitespace() || c == '|')
                .filter(|s| !s.is_empty())
                .map(|w| Self::cell(w, &choice.keys))
                .collect::<Result<Vec<_>>>()?;
            let edits = json!([{"op":"phrase","steps":words.join(" "), "velocity":104,
                "track":self.track,"at":self.at,"unit":self.unit}]);
            // Reuse the text phrase parser for durations, accents, chords and
            // rests. Validate each alternative against the exact parent draft.
            crate::edit::edited(p, args(edits.clone())?)?;
            result["choices"][i]["edits"] = edits;
        }
        Ok(())
    }
}
