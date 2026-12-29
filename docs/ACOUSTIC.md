# The instrument library

The standalone editor ships with **1,024 melodic sounds**. IDs 1–1,000 are synthesized patches built from 20 families, 10 recipes and 5 articulations. IDs 1,001–1,024 are multisampled acoustic instruments and articulations. A project stores each factory ID so collaborators can use either interface language.

## Audition and adapt a sound

Press **⇧I**, search for a family and use the arrow keys to compare sounds with the same notes. Switch between solo and mix to hear what the accompaniment masks. **⇧T** adjusts attack, release, width, brightness and vibrato. The partial tuning control works on synthesized sounds. For your own WAV recordings, follow [Build an instrument from WAV](EDITOR.md#build-an-instrument-from-wav).

Each recorded instrument has one dynamic layer. Velocity changes level. The player chooses a nearby recording by measured root pitch and resamples it for the requested note. Looped recordings sustain from a section of the original sound. The table gives measured sample ranges. Notes outside them require more pitch shifting.

## Recorded instruments

The 24 entries below use 224 isolated recordings. The same bank is bundled with both downloads. Lada Roll also uses this bank for internal previews. Its main synth output depends on your chosen route.

| ID | Instrument | Zones | Source range in Hz | Sustain |
| ---: | --- | ---: | ---: | --- |
| 1001 | Upright Piano No. 1 | 14 | 33–3136 | Decay |
| 1002 | Player Piano | 12 | 28–4311 | Decay |
| 1003 | Organ · Quiet | 11 | 65–2091 | Loop |
| 1004 | Organ · Full | 11 | 33–1043 | Loop |
| 1005 | Concert Harp | 12 | 41–2747 | Decay |
| 1006 | Double Bass · Arco | 9 | 41–246 | Loop |
| 1007 | Double Bass · Pizzicato | 9 | 41–244 | Decay |
| 1008 | Cellos · Arco | 9 | 65–698 | Loop |
| 1009 | Cellos · Pizzicato | 9 | 65–697 | Decay |
| 1010 | Viola Section | 9 | 131–1174 | Loop |
| 1011 | Solo Violin | 11 | 196–2095 | Loop |
| 1012 | Violin Section | 9 | 196–1175 | Loop |
| 1013 | French Horn | 9 | 55–699 | Loop |
| 1014 | Muted French Horn | 8 | 117–698 | Loop |
| 1015 | Tenor Trombone | 9 | 58–349 | Loop |
| 1016 | Trumpet | 8 | 174–1045 | Loop |
| 1017 | Trumpet · Harmon | 8 | 233–881 | Loop |
| 1018 | Trumpet · Straight Mute | 8 | 233–880 | Loop |
| 1019 | Tuba | 8 | 43–293 | Loop |
| 1020 | Bassoon | 9 | 58–622 | Loop |
| 1021 | Clarinet | 9 | 147–1396 | Loop |
| 1022 | Flute | 9 | 261–2093 | Loop |
| 1023 | Oboe | 9 | 233–1397 | Loop |
| 1024 | Piccolo | 5 | 784–3134 | Loop |

## Credits and reproducibility

Recordings come from [VS Chamber Orchestra 2 Community Edition](https://versilian-studios.com/vsco-community/). Sam Gossner of Versilian Studios and Simon Dalzell of Ivy Audio recorded the notes. Elan Hickler of Soundemote edited the samples. The recordings are distributed under [CC0 1.0](../assets/acoustic/CC0.txt).

The [source manifest](../assets/acoustic/sources.json) records paths, sizes and Git object IDs from [the pinned VSCO 2 CE revision](https://github.com/sgossner/VSCO-2-CE/tree/52ceb8232052f43e60090dbdccc6eff7d0252ac2). The [zone catalog](../assets/acoustic/catalog.json) records frequencies, offsets, frame counts and processing metadata. The bank is a release asset. Use `scripts/get-acoustic.sh` in a source checkout to download and verify it.

To rebuild from individual recordings, use a separate checkout with Python 3 and Rust. The download caches about 431 MB in `.research/vsco-cache`. The probe checks the source notes before the next command writes the bank and catalog.

```sh
python3 -I scripts/fetch-acoustic.py
cargo run --locked --release --example prepare_acoustic -- --probe
cargo run --locked --release --example prepare_acoustic
cargo test --locked --release --test acoustic
(cd assets/acoustic && shasum -a 256 -c SHA256SUMS)
```

The converter folds channels to mono, filters during resampling, removes DC offset and trims leading silence. It estimates pitch from periodicity close to the expected note. See [Build instructions](BUILD.md) and [third-party notices](NOTICE.txt).
