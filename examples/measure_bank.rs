//! Regenerate the search index after changing the renderer, bank or samples.
//! cargo run --release --example measure_bank -- assets/timbres.json
use edo::{Result, bank, music::Track, synth::Cache, timbres::measure};
use std::{io::Write, path::PathBuf};

fn main() -> Result<()> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("Expected output file")?);
    let mut cache = Cache::default();
    let mut indexed = Vec::new();
    for id in 1..=bank::SIZE as u16 {
        let t = Track::new(1, String::new(), id);
        let profile = measure(&t, &mut cache, &|_| unreachable!())?;
        if profile.iter().any(|v| *v == Default::default()) {
            return Err(format!("Silent factory instrument: {id}"));
        }
        indexed.push(profile);
        if id % 128 == 0 {
            eprintln!("{id} / {}", bank::SIZE);
        }
    }
    let mut output = Vec::new();
    output.extend_from_slice(b"[\n");
    for (i, profile) in indexed.iter().enumerate() {
        if i != 0 {
            output.extend_from_slice(b",\n");
        }
        serde_json::to_writer(&mut output, profile).map_err(|e| e.to_string())?;
    }
    output.extend_from_slice(b"\n]\n");
    let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    file.write_all(&output).map_err(|e| e.to_string())
}
