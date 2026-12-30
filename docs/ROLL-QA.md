# Lada Roll compatibility notes

The test system was an Intel Mac running macOS 26.2. The Universal bundle also contains an arm64 slice. These measurements describe the specific host, plug-ins and sounds tested. Patch modulation and the receiver’s bend implementation can change the results.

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

## Routing caveat

Connecting two separate FL Studio wrappers through port 37 produced silence on the receiving channel in this FL Studio version. The isolated VST3 host received four note-ons, four note-offs and four pitch bends, two of them nonzero. Use [direct hosting](FL-STUDIO.md#connect-omnisphere) for this configuration.

## Reproduce a check

The package includes the control-tone project and preset. Start with **Test tone**, leave A4 at 440 Hz, render one bar and compare the four stable regions with the target above. Load your synth and repeat after matching the pitch bend range. For overlapping notes, check channel assignments first.

The [plug-in build guide](../plugin/BUILD.md) describes the validator and isolated host. The host checks independent instance state, timing, note events and the actual plug-in WebKit interface. A passing validator run cannot guarantee compatibility with every DAW or instrument.
