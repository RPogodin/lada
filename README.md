# Lada by Mar Zinger

Lada is a **microtonal piano roll for macOS**. Write melodies in 2–600 equal divisions of the octave (EDO) or five unequal tunings. Play **Lada Rift** or **Lada Wave**, or [load a VST3 or Audio Unit instrument on each track](docs/EDITOR.md#track-instruments). Use the standalone editor or run **Lada Roll** as a VST3 generator in FL Studio.

[Download Lada for Mac](https://github.com/RPogodin/lada/releases/latest/download/Lada-macOS.zip) · [Rift and Wave VST3](https://github.com/RPogodin/lada/releases/latest/download/Lada-Instruments-macOS.zip) · [Lada Roll VST3](https://github.com/RPogodin/lada/releases/latest/download/LadaRoll-macOS.zip) · [Listen to the examples](https://github.com/RPogodin/lada/releases/latest/download/Lada-listen.zip)

![Lada’s 19 EDO piano roll showing a four-track melody, note names and individual velocities](docs/figures/editor.png)

## Hear a quarter tone

Open **Warm Current**, the four-track piece that loads on first launch. Press **Space**, then **⌥B** to compare it with a 12 EDO version. Switch between **A** and **B** while the music plays.

For a closer listen, start a new melody with **⌘N**. Click **19 EDO** in the toolbar, select **24 EDO** and press **One step**. You’ll hear A4, a pitch halfway to the next piano key, then A4 again.

Click **Apply**, then **Five notes** at the bottom of the window. Play a short rhythm on **Z** and **X**. Click **Base** and **Higher** to hear one pitch rise by a quarter tone while the rhythm stays the same. **Insert** puts the notes in the piano roll.

The [offline listening edition](https://github.com/RPogodin/lada/releases/latest/download/Lada-listen.zip) works in a browser with AAC support. Unzip it, open `Lada-listen.html` and try **From bar 24**. Each of the 21 pieces includes an editable score and a synchronized 12 EDO comparison.

## Draw a sound in Lada Rift

Listen to [Radio Shadow and ten playable sounds](https://github.com/RPogodin/lada/releases/latest/download/Lada-Rift.zip) or open **Radio Shadow · Rift** from the project menu. Its six parts share a 24 EDO keyboard. Solo the first track for an airy melody, then bring in the bass and the short metallic answer. A long note lets you hear the material change as the light moves across the drawing.

![Lada Rift VST3 with the path from a metal strike to a choir, sound browser and playable keyboard](docs/figures/rift-vst3.png)

On your own track press **⇧I** and double-click **Lada Rift**. Start with **Event Horizon**. Press **Play pad**, sweep from low and dark to high and bright, then release. Compare with **Hear path** before you keep it. For a different attack, choose **Attack** above the 100 presets and drop in a short WAV of your own.

**Rift and Wave also run as separate VST3 instruments.** Add either to a MIDI track in your DAW. Both include English and Russian editors, tuning controls, MIDI expression, automation and an optional local MCP connection. Play a few notes, then choose **My notes** to try another sound on the same phrase. [Install the VST3 instruments](docs/INSTRUMENTS.md#install-the-vst3-instruments).

## Find a sound in Lada Wave

Download [Warm Current for Wave](https://github.com/RPogodin/lada/releases/latest/download/Lada-Wave.zip) for the editable 19 EDO score and a 24-bit WAV recording. Choose a track and open **Instruments → Lada Wave**. Try **Carbon 808** on the bass, then **Glacial** on a sustained chord. Turn on **Latch**, press **Z**, **M** and **W** in the demo and use **↑ / ↓** to compare presets on the same chord. **Scale** keeps the keys inside the project scale. You can also listen to a selection in the mix. **Original** switches back to the saved sound for comparison. [Explore 208 presets, import a wavetable and draw an LFO](docs/EDITOR.md#lada-wave).

To hear what the tuning does inside one note, pick **Twin Pines** and open [**Interval**](docs/EDITOR.md#tune-oscillator-b). Hold **Z** and alternate between **Fixed** and **19 EDO**. The second oscillator moves from a pure 3:2 fifth to the nearest fifth on the project grid. Try **7:4** for a wider interval. Pin the interval to hear it on different factory sounds, or press **2** to copy the current sound and switch between two versions with **1** and **2**.

Drag across a wave to morph it, or drag the A, D, S and R handles to shape a note. **Shift** gives finer control. Try a new preset, then press **⌘Z** to recover your edits. Use **Save sound** to keep a copy in **My sounds**, or export a portable `.ladasynth` for the VST3 or a `.lada` file for Lada Roll. A [dedicated Wave MCP profile](docs/MCP.md#wave-mcp) lets an agent audition and propose patches. Click **Wave** beside a single-sound proposal to play it before accepting, even on a track with no notes.

![Twin Pines with a 3:2 target, the 19 EDO fifth and the playable Wave keyboard](docs/figures/wave.png)

To play **Omnisphere**, select a track and click **Instruments → Omnisphere → Connect & open**. Choose a patch in its window and match the pitch bend ranges. Start at ±2 semitones on both sides. [See the instrument panel](docs/figures/track-instrument.png) or [set up independent bends](docs/FL-STUDIO.md#connect-omnisphere). Use a compatible instrument installed on your Mac.

Select a note and open **FX** to change its EQ and dynamics. The **Track** and **Master** tabs work on larger parts of the mix. [Learn how the three processors work](docs/EDITOR.md#effects).

## Draw pitch and sound in Continuum Roll

Press **6** and draw between the rows. Choose **Parameter + → Volume** to tilt the grid into a horizontal plane. Adjust the brush radius, then lift the middle of a note. Switch to **Pan** and pull down for left or up for right. Drag with **⌘** or **Ctrl** to rotate the view. **Esc** returns to pitch and keeps both curves. [Try the brush, grids and sound controls](docs/EDITOR.md#continuum-roll).

![Continuum Roll in 24 EDO with a volume curve above each pitch line](docs/figures/continuum.png)

## Choose your setup

| If you want to… | Start here |
| --- | --- |
| Try a five-note scale or compare pitch changes in your own melody (1.3+) | [Five notes](docs/EDITOR.md#start-with-five-notes) · [Phrase variations](docs/EDITOR.md#compare-a-phrase-in-context) · [Research](docs/RESEARCH.md) |
| Write, record and export a melody | [Standalone editor guide](docs/EDITOR.md) |
| Play Rift or Wave directly in a DAW | [VST3 instruments](docs/INSTRUMENTS.md) · [Sound design via MCP](docs/INSTRUMENTS.md#invite-an-agent-into-a-vst3) |
| Use Omnisphere or another AU or VST3 in FL Studio | [Lada Roll setup and routing](docs/FL-STUDIO.md) |
| Explore 19, 24 or 31 EDO, just intonation, Slendro or Pelog | [Tuning tables and sources](docs/tunings.md) |
| Start with a complete score | [Editable examples](https://github.com/RPogodin/lada/releases/latest/download/Lada-examples.zip) |
| Let a music agent propose variations | [MCP setup for musicians](docs/AGENT.md) · [Protocol examples](docs/MCP.md) |

**Requirements** — macOS 13 or later on Intel or Apple Silicon. The app and plug-ins are Universal, locally signed ad hoc and **not notarized by Apple**. macOS may block them. [Release notes and checksums](https://github.com/RPogodin/lada/releases/latest) and [source build instructions](docs/BUILD.md) are available. There is no Windows plug-in in this release.

For the standalone editor, unzip and move `Lada.app` to Applications. Use **EN / RU** at the bottom right for English or Russian. **⌘F** opens the illustrated manual and **⌘K** finds a command or note. The editor runs offline and needs no account.

## Write between the keys

[Follow the melody across tracks](docs/EDITOR.md#edit-the-piano-roll) with the pitch previews beside the roll. Press **⌘B** for more room. Drag the window in **Overview** to pan or pull one edge to zoom in on a phrase. Double-click **Overview** to see the entire timeline again.

- **Tune the roll.** Pick among 24 EDO presets or enter your own division count. Customize labels and colored landmarks, fold unused rows and reveal nearby steps in one register.
- **Play by ear.** Pick five notes and try them on [two rows of a laptop keyboard](docs/EDITOR.md#play-a-piano-shape-on-a-laptop) or a [MIDI controller](docs/EDITOR.md#connect-a-midi-keyboard). The C to C layout preserves the octave as you change tunings.
- **Shape the performance.** Draw notes and glides, edit pitch, pressure and brightness, or record from a MIDI keyboard. Layer up to 32 melodic tracks.
- **Hear the difference.** Compare a phrase in two tunings, run a blind listening test or tune a chord against a reference note.
- **Write a response.** Select three repeated notes in 24 EDO and [insert a variation after them](docs/EDITOR.md#keep-the-original-and-insert-an-answer). Listen for a quarter-tone lift on the fifth attack.
- **Find the next note.** Press **⌥N** after selecting the last note. [Try each ending](docs/EDITOR.md#hear-the-next-note) over the same backing, then keep one or leave the score untouched.
- **Choose a timbre.** Explore 1,000 synthesized patches and [24 recorded acoustic sounds](docs/ACOUSTIC.md). Turn your own WAV recordings into multisampled instruments.
- **Finish in your DAW.** Export 24-bit WAV, aligned stems, MIDI, MPE or [tuned MIDI with TUN and Scala maps](docs/EDITOR.md#transfer-a-melody-to-a-synth). Save a portable `.lada` project to keep the notes and imported samples together.

## Play your synth in FL Studio

![Lada Roll VST3 playing adjacent 24 EDO steps with the instrument and pitch bend controls above the grid](docs/figures/roll.png)

Install `Lada Roll.vst3` and open the included `Lada 24 EDO.flp`. Use **Instruments** to choose a synth for one track. The dropdown above the grid sets a shared destination for unassigned tracks. For overlapping notes with different bends, configure independent channels in both Lada and the synth. Direct hosting is the tested route on Mac. For direct MIDI into the Rift or Wave VST3, [choose the tuning inside the instrument](docs/INSTRUMENTS.md#choose-a-tuning). See [host compatibility and pitch measurements](docs/ROLL-QA.md).

## Compose with an agent

Use [Rift MCP](docs/MCP.md#rift-mcp) to design a sound around your part. In a DAW, the [VST3 helper](docs/MCP.md#vst3-mcp) can compare two drafts on the same tuned riff and offer both in the instrument window.

The standalone app includes a local [Model Context Protocol server](docs/MCP.md). In review mode, an agent can inspect a selection, prepare a draft and offer up to four takes. Compare them on the piano roll and keep the bars you like. You can also exchange WAV files with a client that has access to ChatGPT Sound. [Audio exchange and local streaming](docs/AGENT.md#exchange-audio-with-sound) are documented separately.

## Build and contribute

The score engine, synthesizer, exports and MCP server are written in **Rust**. The app uses AppKit and WebKit. The VST3 wrapper adds Objective-C++ and the Steinberg SDK.

[Build the app](docs/BUILD.md) · [Build the plug-in](plugin/BUILD.md) · [Changelog](CHANGELOG.md) · [Report an issue](https://github.com/RPogodin/lada/issues) · [Руководство на русском](docs/ru/README.md)

Lada is available under the [MIT license](LICENSE). The acoustic recordings use [CC0](assets/acoustic/CC0.txt). See [third-party notices](docs/NOTICE.txt) for dependencies.

---

Made by **Mar Zinger** ([@RPogodin](https://github.com/RPogodin)) · [Spotify](https://open.spotify.com/artist/29KWC6TLMXqlfg3TO1T1nD) · [Yandex Music](https://music.yandex.ru/artist/25663547) · [VK Music](https://vk.com/artist/marzinger)
