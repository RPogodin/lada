# Lada Roll compatibility notes

The test system was an Intel Mac running macOS 26.2. The Universal bundle also contains an arm64 slice. These measurements describe the specific host, plug-ins and sounds tested. Patch modulation and the receiver’s bend implementation can change the results.

## Rift and Wave in 1.17

Lada Rift and Lada Wave are separate VST3 generators. In the native host, each played incoming notes in both 32-bit and 64-bit host buffers. The synthesizers calculate their audio internally at 32-bit floating-point precision. Tests covered note offsets, per-channel pitch bend, pressure, sustain, automation, unequal tuning, state recall and a preview key released by closing the editor. Both plug-ins passed 47 checks each with the Steinberg validator.

We also loaded each generator as a VST3 on a track inside Lada Roll. The test edited the child instrument, applied processing, reloaded a saved session in a new instance and compared both channels of its rendered output. All 97,000 stereo frames in each comparison matched. The preview keyboard stayed an octave lower after recall and the track kept its pitch. The host also queued a preview just before an offline bounce. The bounce matched a fresh playback without the preview, for the built-in and the nested VST3 versions of both instruments. The test transferred the sound between editions, cancelled a transfer, then used undo and redo after an unsaved change in the VST3. Both restores kept the most recent sound. The test used a temporary plug-in folder. See [building and testing the instruments](../plugin/BUILD.md).

**Starter projects.** An independent reader checked the two parts of the FL Studio duet against the two single-instrument projects and their MIDI files. The native host restored the embedded sound states, then played each part through its VST3 with 257-frame and 1,024-frame blocks. The two renders matched sample for sample. The included WAV is the sum of those parts with a short fade at the end. Early FL Studio attempts stopped at a startup window. In the final test FL Studio loaded both release binaries and rendered the four-bar duet to an 11.4-second stereo WAV at 44.1 kHz. We used the same project generator with temporary plug-in names to keep the test installation separate. Both parts were audible. The 48 kHz reference WAV in the archive comes from the native test host.

**FL Studio 20.0.5.91 on Intel** found the test bundles in the system VST3 folder. The same setup did not find them under an isolated user home. Four consecutive MIDI keys starting at A4 produced four consecutive steps of 24 EDO in the exported 44.1 kHz WAV. These were calibration sounds. Measurements on the stable part of each note were within 0.001 cent for Rift and 0.14 cent for Wave.

**Shutdown issue.** FL Studio crashed on exit after writing the first Rift and Wave exports. Two subsequent diagnostic runs with Rift finished normally, one with editor support and one without. Both produced the same audio. The crash logs show window teardown in FL Studio and AppKit. The cause remains unresolved. Save a copy of your project before trying this older host. These checks do not cover newer FL Studio versions or playback on Apple Silicon.

## Dedicated instruments in 1.11

With the shared destination set to MIDI, the native test host assigned one instrument to a 24 EDO track. The four runs used **Lada Wave**, **Apple DLS**, **Omnisphere VST3** and **Omnisphere Audio Unit**. Each run checked note, track and master inserts, a pan curve, a non-silent stereo render and state recall in a second instance. The dedicated parts sent no duplicate note stream to the shared destination.

In a two-instrument test, Omnisphere VST3 played on the left. Apple DLS entered on the right after 12,000 samples at 48 kHz. The host measured silence on the right before its entry, then activity on both channels. A second instance reproduced the same routing from saved state.

The standalone checks used the installed DLS, VST3 and AU instruments in isolated workspaces. They opened the instrument from a track, saved a patch and exported a stereo 48 kHz, 24-bit WAV. The archives contain no third-party plug-ins or presets.

Use the [host test modes](../plugin/BUILD.md#test-and-package) and [standalone test](BUILD.md#include-per-track-vst3-and-au-hosting) to repeat these cases. The native test host exercises the actual VST3 binary. The FL Studio 20 observations below apply to earlier versions.

## Continuum Roll in the 1.10 test host

The native VST3 test host loaded Lada Roll with Apple DLS, Omnisphere VST3 and Omnisphere Audio Unit. For each receiver it opened the compact editor, changed a sound curve, rendered audio, saved state and reloaded the instance. The restored state produced a finite, non-silent signal in each case.

This installation of Omnisphere VST3 exposed eight eligible controls. The test assigned one, checked that duplicate assignments were refused and switched back to stereo processing. It does not establish how any individual patch responds. The Audio Unit path offers controller and stereo processing only.

Reproduce with `scripts/test-roll-host.sh continuum-dls`, `continuum-omni-vst` and `continuum-omni` as separate runs on a Mac with those instruments installed. The native host tests do not exercise FL Studio's window management or shortcut handling.

## Continuum in FL Studio 20

On 30 December 2026 we tested the packaged 1.10.0 generator in FL Studio 20.0.5.91 on the Intel Mac. We checked which executable FL loaded. An MCP edit placed one sustained note on a 24 EDO track at 120 BPM. The note had three pitch plateaus and a short dip to zero volume on Z.

```json
[
  {"op":"stroke","track":1,"velocity":106,"tolerance":0,"points":[[0,0],[720,0],[1720,50],[2600,50],[2840,24.25],[3760,24.25]]},
  {"op":"depth","track":1,"axis":"level","points":[[0,127],[720,127],[960,0],[1590,0],[1840,127],[3760,127]]}
]
```

Use these operations on an empty track with A4 set to 440 Hz, single-channel output and a matched ±2-semitone bend range. For Omnisphere VST3 keep Volume on the stereo return. We measured the left channel of the 48 kHz, 24-bit stereo WAVs in frames 5,400–15,799, 47,400–62,099 and 74,200–88,099. The table covers two test-tone renders and three Omnisphere renders of the same gesture.

| Offset from A4 | Target Hz | Test tone Hz | Omnisphere VST3 Hz | Largest absolute error on this patch |
| --- | ---: | ---: | ---: | ---: |
| 0 cents | 440.000 | 440.000 | 439.634–440.423 | 1.664 cents |
| +50 cents | 452.893 | 452.893 | 452.705–453.516 | 2.380 cents |
| +24.25 cents | 446.207 | 446.207 | 445.971–446.772 | 2.191 cents |

The level was zero in every sample measured from frame 27,100 through 36,999. All three pitched sections remained audible in each file. A different patch or receiver may respond differently.

**Host exit issue.** FL Studio 20 intermittently crashed while closing a window after writing the WAV. The same stack overflow occurred with the previous 1.9.0 plug-in and with the stock Minimal/Empty template without Lada loaded. We reproduced the crash both by executing the host directly and on a repeat using macOS Launch Services with [Image-Line's folder export option](https://www.image-line.com/fl-studio-learning-content/fl-studio-online-manual/html/fformats_save_export.htm). A successful audio measurement does not establish a clean host exit. When testing batch export, check that the host closed normally as well as verifying the WAV. This test did not cover interactive editing inside FL Studio.

## FL Studio 20 with the 1.7 changes

FL Studio 20.0.5.91 rendered four adjacent 24 EDO pitches from the internal score. The projects use saved Lada Roll states from the earlier compatibility run. We checked which executable FL loaded on each pass. The Intel test build had a temporary name in the system VST3 folder, leaving the installed release untouched.

| Signal path | Step 0, Hz | Step 1, Hz | Step 2, Hz | Step 3, Hz | Max error |
| --- | ---: | ---: | ---: | ---: | ---: |
| 24 EDO target | 440.000 | 452.893 | 466.164 | 479.823 | — |
| Test tone | 440.000 | 452.893 | 466.164 | 479.823 | < 0.1 ¢ |
| Omnisphere AU | 439.985 | 453.990 | 466.218 | 479.824 | 4.19 ¢ |
| Omnisphere VST3 | 439.945 | 454.159 | 465.681 | 480.826 | 4.83 ¢ |
| DLSMusicDevice | 439.987 | 452.548 | 466.256 | 479.822 | 1.32 ¢ |

The readings come from the left channel of 48 kHz, 24-bit stereo WAV files. Each measurement used 16,000 samples beginning 2,500 samples after the attack. Omnisphere ran **inside Lada Roll**. These measurements cover a single render per instrument and can vary with the patch. See the [routing caveat](#routing-caveat) for separate FL wrappers.

## FL Studio rendering baseline

These measurements come from **Lada Roll 1.1** in FL Studio 20.0.5.91, before the 1.2 localization update. The test rendered four adjacent 24 EDO steps from A4 at 120 BPM to 48 kHz stereo PCM24. The Omnisphere version was 2.8.5f. The largest error is the absolute pitch difference from the grid over the four sustained notes.

| Signal path | Step 0, Hz | Step 1, Hz | Step 2, Hz | Step 3, Hz | Max error |
| --- | ---: | ---: | ---: | ---: | ---: |
| 24 EDO target | 440.000 | 452.893 | 466.164 | 479.823 | — |
| FL input to test tone | 440.000 | 452.893 | 466.164 | 479.823 | < 0.1 ¢ |
| Internal score to test tone | 440.000 | 452.893 | 466.164 | 479.823 | < 0.1 ¢ |
| Omnisphere AU | 439.655 | 453.453 | 467.259 | 481.173 | 4.86 ¢ |
| Omnisphere VST3 | 440.145 | 453.948 | 465.684 | 479.143 | 4.03 ¢ |
| DLSMusicDevice | 440.015 | 452.553 | 466.234 | 479.823 | 1.30 ¢ |

The test-tone sweep across 11 projects passed 44 pitch measurements with a 0.1-cent tolerance. It included 5, 7, 9, 12 and 600 EDO, all five unequal grids and simultaneous voices.

## Lada Roll 1.3.0 in the isolated host

The test host loaded the packaged Intel slice and each Omnisphere 2.8.5f instrument, opened its editor, then transferred a fresh session to a second instance. The figures below come from one render after recall. The pitch check used the same four targets as the FL baseline. Patch variation can affect the measurements.

| Signal path | Step 0, Hz | Step 1, Hz | Step 2, Hz | Step 3, Hz | Max error |
| --- | ---: | ---: | ---: | ---: | ---: |
| Omnisphere AU | 440.045 | 453.783 | 465.619 | 481.198 | 4.95 ¢ |
| Omnisphere VST3 | 440.790 | 452.093 | 465.569 | 478.923 | 3.25 ¢ |

This run tested the embedded instruments with standard tuning and pitch bend. It did not exercise FL Studio, Apple Silicon hardware or custom tuning file import.

## Lada Roll 1.4.0 in the isolated host

The same recall procedure on the Intel slice gave these readings. The controller checks also exercised two keys mapped to one pitch, independent releases, a 350-cent interval and chord entry while the transport was stopped.

| Signal path | Step 0, Hz | Step 1, Hz | Step 2, Hz | Step 3, Hz | Max error |
| --- | ---: | ---: | ---: | ---: | ---: |
| Omnisphere AU | 438.960 | 452.748 | 465.399 | 478.858 | 4.10 ¢ |
| Omnisphere VST3 | 440.960 | 452.708 | 465.934 | 478.923 | 3.77 ¢ |

These are pitch-bend measurements through the plug-in. See [the file tests](BUILD.md#check-external-tuning-formats) for the separate AnaMark and Scala checks.

## Lada Roll 1.5 timing checks

The isolated host runs the actual VST3 editor with 257-frame blocks at 48 kHz. The following measurements are MIDI events at the plug-in output. A receiving synth may smooth its response or add latency.

| Action | Expected | Observed |
| --- | --- | --- |
| Test pair in 24 EDO | A4 then 50 cents higher | Starts at frames 0 and 21,600. Releases at 17,280 and 55,200. |
| MIDI panic before the first block | No notes | No note-ons or note-offs |
| Repeat an 800-tick pitch approach at 120 BPM | New onset every 20,000 frames | Four onsets exactly 20,000 frames apart, four releases after pressing 0 during the last pass |
| Reach the target pitch during those repeats | 4,800 frames after each onset | 4,800, 4,816, 4,784 and 4,800 frames |
| Reopen at 180 BPM with 140 BPM in the document | 3,333⅓ frames after onset | 3,328 frames |

Both language modes passed. The test allows one millisecond for the final pitch update and checks that the note holds its target until release. It also checks that closing the comparison leaves the stored note and original tuning intact.

## Auditioning one step before applying a tuning

The isolated host clicked **One step** twice on a 24 EDO project, once with 24 EDO selected and once with Pelog. At 48 kHz, the reference, upper note and reference started at frames 0, 21,600 and 43,200. With a ±2 semitone pitch bend range the upper note measured 50.0000 cents in 24 EDO and 137.8906 cents for the 137.8973-cent target in Pelog. Both language modes returned to the original project after Cancel. These are MIDI measurements before synthesis.

## Replaying a phrase on a different scale

In both languages the isolated host opened **Five notes** in 24 EDO and pressed **X** with **Higher** selected. The MIDI pitch was 72.5. Switching to **Base** while holding the key released the note. Clicking **Lower** replayed the same key at 71.5. Each pass produced one note-on, one note-off and a pitch bend. These values include the bend for a receiver set to ±2 semitones.

## Comparing one note on a hosted synth

The isolated host selected the first A4 in the four-note test, opened **Move notes**, clicked **Shift** and cancelled without applying. In 24 EDO the target was 452.893 Hz. The MIDI route sent one note and one release with a 50-cent offset from A4. Its own audio output stayed silent.

| Direct output | Measured frequency | Difference from target |
| --- | ---: | ---: |
| Apple DLSMusicDevice | 452.616 Hz | −1.06 ¢ |
| Omnisphere AU | 452.574 Hz | −1.22 ¢ |
| Omnisphere VST3 | 453.719 Hz | +3.15 ¢ |

Each row reports one render. The patch can vary on the next pass. After the corresponding host run, use `python3 plugin/tests/pitch.py shift-dls`, `shift-omni` or `shift-omni-vst` to check the sustained portion of the note. Separate tests route a slide, a motif, a counterline and other edits through the audio loop and check that switching back restores the original score and cursor.

## Step input while audio is suspended

The test host sends four physical keys, two of which share a pitch in the five-note layout. It checks three written notes, a common start, the grid duration and the incoming velocity. The host then suspends processing and asks the editor for the cursor three times. The next step stays selected. Undo removes the chord in one transaction. With the transport running, the same keys play without entering notes.

## Moving a chord in the piano roll

The host selects three simultaneous notes and a later note, then moves the selection up one step in 24 EDO. With three voice channels, the MIDI preview sends exactly three attacks at frame 0 and three releases at frame 18,000 (48 kHz). The measured MIDI pitches are 69.5, 72.945068 and 76.5. The second includes a −5.5 cent fine offset. The later note stays out of the preview. Engine tests also cover compatible bends on shared channels, insufficient free channels and a held MIDI key.

## One neighbour tone in a repeated phrase

At 120 BPM and 48 kHz, the test host selects three consecutive A4s in 24 EDO and auditions **Neighbor tone** on MIDI output. The three attacks stay at frames 0, 12,000 and 24,000. Each gate lasts 10,500 frames. MIDI note numbers plus channel pitch bend give 69, 69.5 and 69. Cancelling leaves all three notes at 69. The check runs with the transport stopped in both interface languages.

## Alternating a pitch approach with the original

The host test plays an 800-tick note at 120 BPM. At 48 kHz, the four attacks fall on frames 0, 20,000, 40,000 and 60,000 even with 257-frame buffers. A starts at MIDI pitch 72. B starts at 71.5 and reaches 72 after 100 ms, within one MIDI control interval. The test checks the letter in the plug-in, sends **0** during the second B pass and counts four releases. It runs with the transport stopped.

## Following a moving bass

The plug-in host opened **Phrase variations** and selected the second track as the bass reference. In 24 EDO the four pairs started an octave and 300 cents apart. **300 → 350 ¢** raised every upper note by one step while leaving the bass in place. The test read the MIDI key and pitch bend on each channel at every attack.

| Frame at 48 kHz | Melody, channel 1 | Bass, channel 2 | Distance |
| ---: | ---: | ---: | ---: |
| 0 | 69.5 | 54.0 | 1,550 ¢ |
| 24,000 | 70.0 | 54.5 | 1,550 ¢ |
| 48,000 | 70.5 | 55.0 | 1,550 ¢ |
| 72,000 | 71.0 | 55.5 | 1,550 ¢ |

The host received eight attacks and eight releases. Closing the dialog left both original parts intact. This check covers the MIDI output. A synth must accept both channels and handle their bends independently to reproduce the interval.

## Checking the instrument return

The **Test** button played A4 and the next step up in 24 EDO, 50 cents apart. These readings came from the isolated Intel host with both transports stopped. The first three numbers in each row are the values displayed by Lada. An independent spectral search measured the interval in each channel of the same two notes. The channel mean agreed with the display to the nearest tenth of a cent in these runs.

| Output | First, Hz | Second, Hz | Display, ¢ | Left, ¢ | Right, ¢ | Mean, ¢ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control tone | 440.00 | 452.89 | 50.0 | 50.000 | 50.000 | 50.000 |
| Apple DLSMusicDevice | 440.07 | 452.59 | 48.6 | 47.990 | 49.151 | 48.570 |
| Omnisphere AU | 438.96 | 453.59 | 56.8 | 56.763 | 56.763 | 56.763 |
| Omnisphere VST3 | 439.58 | 451.98 | 48.2 | 48.179 | 48.179 | 48.179 |

These are estimates of what the synth played. A value near 50 cents means the interval survived the signal path. Patches can vary between runs. For a sustained tone with a larger difference, check the patch's pitch bend range and modulation. For separate MIDI destinations, measure the output on the receiving track.

The test host writes each channel as raw float32 at 48 kHz. Run `python3 plugin/tests/pitch.py meter-tone meter-dls` after the `meter-dls` check to compare the two channels. The script inspects 240 ms starting at 80 ms and 530 ms to skip the attacks. See [the build guide](../plugin/BUILD.md) for the other test modes.

## Routing caveat

Connecting two separate FL Studio wrappers through port 37 produced silence on the receiving channel in this FL Studio version. The isolated VST3 host received four note-ons, four note-offs and four pitch bends, two of them nonzero. Use [direct hosting](FL-STUDIO.md#connect-omnisphere) for this configuration.

## Reproduce a check

The package includes the control-tone project and preset. Start with **Test tone**, leave A4 at 440 Hz, render one bar and compare the four stable regions with the target above. Load your synth and repeat after matching the pitch bend range. For overlapping notes, check channel assignments first.

The [plug-in build guide](../plugin/BUILD.md) describes the validator and isolated host. The host checks independent instance state, timing, note events and the actual plug-in WebKit interface. A passing validator run cannot guarantee compatibility with every DAW or instrument.
