# Build Lada Roll

Start from the [desktop build setup](../docs/BUILD.md) with the PCM bank in place. Use macOS 13+, Apple Clang and a macOS SDK, CMake, Ninja, Bash, Python 3 and both Rust targets.

## Get the VST3 SDK

The release uses the MIT-licensed [Steinberg SDK v3.8.1 build 84](https://github.com/steinbergmedia/vst3sdk/tree/v3.8.1_build_84). Only four submodules are required. The checkout stays outside Git’s tracked files.

```sh
git clone --branch v3.8.1_build_84 --depth 1 https://github.com/steinbergmedia/vst3sdk.git .research/vst3sdk
git -C .research/vst3sdk submodule update --init --depth 1 base cmake pluginterfaces public.sdk
source scripts/env.sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
scripts/build-roll.sh
```

Set `VST3_SDK` to an absolute path for an existing SDK. The result is `target/roll/Lada Roll.vst3`. For local iteration, `NATIVE_ONLY=1` builds the host architecture. Changes to Rust, embedded HTML, JavaScript, the guide or screenshots require rebuilding the Rust library.

## Test and package

```sh
scripts/test-roll-host.sh headless
LADA_LANG=en LADA_ROLL_VISIBLE=1 scripts/test-roll-host.sh ui
scripts/test-roll-host.sh dls
scripts/test-roll-host.sh track-wave
scripts/test-roll-host.sh track-dls
python3 plugin/tests/pitch.py shift-dls
scripts/test-roll-host.sh meter-dls
python3 plugin/tests/pitch.py meter-tone meter-dls
REUSE_ROLL=1 scripts/package-roll.sh
```

The headless test checks two independent component states, transport, test audio and outgoing MIDI. The UI test drives the actual WKWebView and records the roll, tuning dialog and routing controls under `target/roll-test`. The DLS test uses the system instrument. Optional `omni` and `omni-vst` modes require your own installed Omnisphere AU and VST3. Keep third-party states local.

The `meter-dls` mode presses **Test** on the control tone, checks the MIDI-only message and reads the two pitches returned by the hosted instrument. Use `LADA_LANG=ru` or `LADA_LANG=en` to check a particular translation. The optional `meter-omni` and `meter-omni-vst` modes run the same check on locally installed instruments. The host writes test screenshots and a separate audio file for each channel into `target/roll-test`. The plug-in itself keeps test audio in memory only.

The package script runs Steinberg’s validator, checks both CPU slices and the signature, then creates the FL Studio generator preset and the test-tone project from Lada’s own state. The resulting archive is `dist/LadaRoll-macOS.zip`. The [musician’s guide](../docs/FL-STUDIO.md) covers installation and routing.

The dedicated slot checks start on MIDI output, assign a track instrument, change all three FX scopes, check that its MIDI stays local and reload the saved state. To test an installed copy of Omnisphere, use `track-omni-vst` or `track-omni`. The latter selects Audio Unit. Run `scripts/test-roll-host.sh track-duet` to play Omnisphere VST3 on the left and Apple DLS on the right, verify their onset times after restoring the session, then duplicate the DLS track.

## Components

- `src/desktop/plugin.rs` manages one isolated score per plug-in instance.
- `src/desktop/plugin/engine.rs` plans pitch bends, expressive events and channel allocation outside the audio callback.
- `plugin/Roll.mm` implements the VST3 instrument class. `Instrument.hpp` hosts AU and `VSTInstrument.mm` hosts VST3 instruments.
- `ui/` is shared with the app. `plugin/roll.js` and `plugin/roll.css` add the synth and routing strip.
- The bundle includes `Steinberg-MIT.txt`, the project license, Rust notices and acoustic sample credits.
