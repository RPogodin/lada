//! Score dialogs share the main MIDI path, channel assignment and bend
//! range. Sample, timbre and mix comparisons still need the rack in Lada.
use super::*;

pub(super) enum Excerpt {
    Selection(Value),
    Dialog(u32),
}

pub(super) struct Instrument<'a> {
    pub editor: &'a mut engine::Editor,
    pub options: Options,
    pub excerpt: &'a mut Option<Excerpt>,
    pub tempo: f64,
}

impl PreviewOutput for Instrument<'_> {
    fn bpm(&self) -> Option<f64> {
        Some(self.tempo)
    }

    fn listen(&mut self, desk: &mut Desktop, mut p: Project, r: Region, token: u32) -> Result<()> {
        let to = r.to.unwrap_or_else(|| p.length());
        if let Some(id) = r.track {
            p.track(id)?;
            for t in &mut p.tracks {
                t.mute = t.id != id;
                t.solo = false;
            }
        }
        // Keep track order and empty slots for multi-timbral instruments.
        // Never offer a silent or partial comparison when routing runs out.
        if self.options.routing == engine::Routing::Tracks {
            for (i, t) in p.tracks.iter().enumerate() {
                if t.wave.is_none()
                    && t.external.is_none()
                    && p.audible(t)
                    && t.gain > 0.
                    && t.notes.iter().any(|n| n.start < to && n.end() > r.from)
                {
                    check_channel(self.options, i)?;
                }
            }
        }
        p.loop_on = false;
        p.validate()?;
        desk.player.silence()?;
        desk.playing = false;
        desk.audition = None;
        if !matches!(self.excerpt, Some(Excerpt::Dialog(_))) {
            desk.seek = self.editor.position();
        }
        self.editor
            .audition(&desk.doc.project, p, self.options, r.from, to)?;
        *self.excerpt = Some(Excerpt::Dialog(token));
        Ok(())
    }
}

pub(super) fn check_channel(options: Options, index: usize) -> Result<()> {
    if options.routing == engine::Routing::Tracks && index + options.first as usize > 16 {
        return Err("Для этой дорожки нет MIDI-канала. Уменьшите номер первого канала или смените режим каналов".into());
    }
    Ok(())
}
