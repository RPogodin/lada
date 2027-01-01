# Lada Roll for FL Studio on Mac

Lada Roll is a **VST3 generator** with its own microtonal piano roll. Put it in the Channel Rack, load an installed Audio Unit or VST3 instrument inside it and send the resulting stereo audio to the FL Studio mixer. The synth supplies the sound and Lada schedules the notes and pitch corrections. Omnisphere is optional and sold separately.

![Lada Roll VST3 with four adjacent 24 EDO pitches above its velocity lane](figures/roll.png)

**Using the FL piano roll?** Add [Lada Rift or Lada Wave](INSTRUMENTS.md) directly as a VST3 generator and choose the tuning in that window. To play either sound from Lada Roll instead, open **Instruments** on the track and double-click its built-in entry. If you send pitch bends to a separate VST3, leave that receiver at 12 EDO and match the bend ranges.

## Install the generator

1. Download [LadaRoll-macOS.zip](https://github.com/RPogodin/lada/releases/latest/download/LadaRoll-macOS.zip) and extract it. The Universal plug-in requires macOS 13 or later. It is ad hoc signed and has no Apple notarization.
2. With the host closed, put one copy of `Lada Roll.vst3` in `/Library/Audio/Plug-Ins/VST3/`. The example uses that path. The tested FL Studio 20 build missed the user Library copy. See [Image-Line’s plug-in installation guide](https://www.image-line.com/fl-studio-learning-content/fl-studio-online-manual/html/basics_externalplugins.htm).
3. In FL Studio choose **Options → Manage plugins** and scan for new plug-ins. Open the included **Lada 24 EDO.flp** or drag **Lada Roll.fst** to the Channel Rack. For a blank instance, look under the installed VST3 generators.
4. Play in **Song** mode. The example uses an empty FL pattern to define the range. All four notes live inside Lada. For a new project, give the Playlist a length before exporting.

## Check the first two pitches

Leave **Test tone** selected and press **Test**. With no note selected, the test starts at A4 and goes up one row. At 440 Hz in 24 EDO, listen for 440.000 and 452.893 Hz. Change to 12 EDO and the second pitch becomes 466.164 Hz. If this works but the synth plays only ordinary semitones, check its bend settings.

Stop playback, release the keys and pick a simple sustained sound. Press **Test** again to restart the pair or **MIDI panic** to stop it.

![Lada Roll showing a target interval of 50 cents and a measured interval of 48.6 cents through Apple DLS.](figures/meter.png)

**Target** shows the two row frequencies and their interval. **Output** estimates what the test tone or directly hosted instrument played, before the wrapper gain control. In this example the interval was 1.4 cents smaller than requested. Hover over **Test** to read the result again.

- If the interval is far off, compare the synth's bend range with Lada's. If both frequencies are an octave off, check patch transposition.
- For an unstable result, turn off vibrato, unison and long delays. Clear the selection to test near A4. The detector works best between roughly 25 and 1,900 Hz, at sample rates of 24–192 kHz.
- **MIDI → FL channel** sends events to another channel. Place a tuner on that channel to measure its output.

The check uses two short audio windows from this instance only. It never uses the microphone, saves a recording or changes the synth settings.

## Connect Omnisphere

1. Select the track in the left column. Under its name, click **Instruments**. Enter **Omnisphere**, select **VST3** or **Audio Unit**, then click **Connect & open**. The patch browser opens inside the instrument's own window.
2. Start with one sustained patch, standard tuning and A4 at 440 Hz. Turn off pitch modulation for this check.
3. On MAIN, set **BEND UP** and **DOWN** to 2 semitones in magnitude. Set **Pitch bend ±2** in the track's instrument panel. Check the [patch bend settings](https://support.spectrasonics.net/manual/Omnisphere/main/controls/page04.html) again after loading a new sound.
4. Choose one receiving channel and play the phrase. For independent bends, load matching parts on successive channels from 1. Set the number on the track. Use **Save patch & routing** after changing the patch. For long slides, allow enough bend range for both the tuning correction and the slide.

Try **Instruments → Lada Wave** on a second track. Its [built-in synthesizer](EDITOR.md#lada-wave) follows each pitch directly. Assign another installed instrument on a third track if you like. All three play through this instance's stereo output. Open [FX](EDITOR.md#effects) for the note, track or master processor. For independent FL Studio mixer channels, use separate Lada Roll instances.

### Share one destination

The dropdown above the grid serves tracks with no individual instrument. Change **Test tone** to a hosted synth, **Open AU** or **Open VST3**, then choose the channel layout below. Only the master strip acts on a synth shared by multiple tracks. Use **Instruments** on the individual track to hear its own note and track inserts. A track with its own sound shows that instrument at the top. Click its name and choose **Use main output** to share the destination again.

![Synth and MIDI settings for host transport, routing and pitch bend](figures/routing.png)

To play the synth directly in FL Studio without routing notes through Lada Roll, [export a C to C keyboard .tun](EDITOR.md#play-a-scale-in-omnisphere). To move a completed score into FL's own piano roll, [use the tuned MIDI bundle](EDITOR.md#transfer-a-melody-to-a-synth) with its matching maps. Return the synth to 12 EDO before routing Lada Roll to it again.

## Choose a channel layout

A MIDI channel has one pitch bend at a time. Two simultaneous pitches that need different corrections must reach independent channels.

When you drag a selected chord or move it with **↑** or **↓**, the preview uses the current channel layout. Use **Channel per voice** for independent bends. On a shared channel, the notes can play together if their MIDI keys differ and their bends agree. If the full chord cannot fit, Lada Roll tries just the focused note. If that would cut a held key, it skips the preview.

If **Note cut** appears above the roll, open it to find the first affected bar and beat. For example, **2.3** means beat three of bar two. Two different bends can share a channel only if the notes do not overlap. The same MIDI key can also retrigger a held note.

Click the suggested layout to fill the routing form. Check that the synth receives each indicated channel independently. **Apply** saves the route in Lada. **Cancel** keeps your previous settings. Lada does not change the synth's parts. The check covers the written notes and their bends. Listen for conflicts from live playing and effects separately.

| Routing | Use it for | Set up the synth |
| --- | --- | --- |
| Single channel | One lead or bass line | One part on the first channel. A conflicting bend can release the previous note. |
| Channel per voice | Chords and overlapping releases | One copy of the same patch per channel, all with the same bend range |
| Channel per track | Several timbres | Assign a separate part to each track in order |

For a four-note chord in Omnisphere, set first channel 1 and voice count 4. In a Multi, give Parts 1–4 the same patch on [MIDI channels 1–4](https://support.spectrasonics.net/manual/Omnisphere2/25/en/topic/part-number-and-midi-channel). Disable Stack and Live while checking the routing. Omnisphere has eight Parts. Use the track selector for distinct plug-ins and additional instances of Lada Roll for separate FL mixer channels.

## Play with the host

**Follow FL Studio** uses host position and tempo. Set the first FL bar in Lada’s meter and check alignment after meter changes. A loop follows the range drawn on the roll’s ruler.

**While a key is held** starts the part at a MIDI note-on. Draw a long trigger note in FL Studio and release it to stop.

**Live keys only** maps consecutive incoming keys to consecutive Lada rows. Key 69 plays row 0. Move 24 keys for an octave in 24 EDO.

**Live keys · C to C** puts the root on every C. Play **C D E G A** with a five-note scale or use the white keys for a seven-note scale. In 24 EDO try **Five notes → Higher**. The first D above C plays a 350-cent third. Without a scale, 24 EDO supplies twelve ordinary semitones in this mode. Click the keyboard in **Synth and MIDI** to test a note before applying the layout.

### Enter a chord from FL's MIDI input

1. Select the track in Lada Roll. Choose either live keys mode. Stop FL's transport and Lada's local playback.
2. Click **Step input** or press **D** in Lada. When the computer keyboard panel is open use **⌥D**. Set the desired note length.
3. Play the controller routed to Lada. The keys light up while held. Release all keys to write one chord and advance by one step. If two keys play the same pitch, Lada keeps the stronger velocity. Undo removes the chord in one action.
4. Turn off **Step input** to keep playing without adding notes. Switch to **Follow FL Studio** to play the written part with the song.

Step input uses note-on and note-off events while the editor is open and both transports are stopped. FL playback, trigger notes, preview buttons and MIDI controllers such as sustain do not write steps. In **Channel per track** the armed input monitors the selected track. For different simultaneous bends, use **Channel per voice**. A host may intercept computer keys. Try the on-screen controls if shortcuts do not reach the plug-in.

Use **MIDI panic** to release notes, reset bend and clear counters. If previews stop when the transport is idle, check **Smart disable** in the [FL Studio wrapper](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/wrapper.htm).

## Route Continuum Roll to a synth

Press **6**, [draw a stroke](EDITOR.md#continuum-roll) and choose **Parameter + → Volume**. Use a sustained patch and a slide within the configured bend range. Pull down for a dip, or switch to **Pan** and pull up to move right. Hold **⌘** or **Ctrl** and drag to turn the camera. **Esc** returns to pitch. Both curves stay active.

- **Rift** and **Wave** process every note independently. The volume plane at 80 plays at unity. There is about 4 dB of headroom above it.
- **A dedicated plug-in** returns stereo audio for the track. The most recent note controls that return. Use separate tracks to isolate overlapping gestures.
- **The shared destination** has a plug button beside Volume. Choose the stereo return, MIDI CC11 or an exposed VST3 parameter. The stereo return averages active channel values. Each automatable parameter has one assignment. A MIDI receiver or parameter reaches its maximum at the neutral volume level. Higher values apply only to internal audio processing. Start quietly.

**H** opens the note curves including earlier tone controls. Existing mappings remain in saved sessions. Pressure and brightness travel as channel pressure and CC74 when routed to a synth. Check the patch's controller assignments. Controller data alone cannot apply an audio processor to a remote synth.

## Edit a phrase

Stop the host transport and select notes in Lada Roll. Click **Variations** beside **Listen**. Compare **Original** with a candidate through the current output. **In mix** includes the other Lada tracks routed through this plug-in instance. Other FL Studio channels stay stopped. Use **Apply** to keep a change or **Cancel** to return to the original.

To add a note through the same patch, stop the host, select a note in Lada Roll and press **⌥N**. If the DAW takes the shortcut, right-click **Listen** and choose **Next note**. Compare the numbered options. With a rest before another note, **Between** can play both sides of the gap. **Insert** adds one note to Lada Roll. The FL Studio pattern stays unchanged.

Click **Five notes** on an empty track, or find it with **⌘K**. The five-note choices, the scale picker and Scala previews play through the selected output. With **Channel per track**, Lada uses the channel of the current track. Stop the host when comparing patches on a single channel so another note cannot compete for the same pitch bend. Close the picker to cancel the remaining notes.

Play a rhythm on the six buttons in **Five notes**. Click each scale to replay it through your synth. **Insert** puts the notes in Lada Roll at the displayed cursor position, using the host tempo. The active FL pattern stays untouched. **Clear** lets you hear the ascending scales again.

To compare a pitch on your patch, stop the DAW, select a note and open **Move notes** with **⌘K**. In 24 EDO, set **Steps** to 1. Alternate **Before** and **Shift** to hear 50 cents on the selected output. Close the dialog to keep the original. Slide, motif, counterline and harmony previews use the same route. The DAW sets the tempo. With **Follow FL Studio** selected, starting playback brings back the original part.

Choose one of the 24 EDO buttons, enter 2–600 manually or choose an [unequal grid](tunings.md#unequal-grids). Click to add a note and drag its edges to resize it. Press **H** for pitch, pressure and brightness. **⇧Space** auditions the selection. If your DAW captures a shortcut, use the on-screen controls. Select EN or RU in the footer.

## Other instruments and MIDI output

Each instrument slot supports an AU MusicDevice or a compatible VST3 instrument with 32-bit processing, note input and main audio output. A VST3 synth must expose pitch bend via `IMidiMapping`. Pressure and CC74 support depend on the instrument and patch. Additional audio outputs are unavailable. Sample, patch, tempo map and mixer previews use Lada’s internal sound bank. Check final sound with the host playing.

For separate FL channels, select **MIDI → FL channel** and match Lada’s wrapper Output port to the synth wrapper Input port. Try **Test** before writing a song. **This path was silent in FL Studio 20.0.5.91 on the test Mac.** Direct AU and VST3 hosting worked there. See the [host test notes](ROLL-QA.md).

## Save and reopen

Save the **FL Studio project** to retain the score, route, bend range and nested synth state. Reopening requires the same plug-ins and banks. Save a separate **.lada** file for the standalone editor and MCP workflows. It includes Wave patches, the three FX scopes and the available state of dedicated track instruments. Reconnect those instruments after opening a standalone file. The shared destination and its state stay in the FL project. Sound libraries and licenses remain local.

The distribution includes a test-tone example. It contains no commercial synth patches, installers or licenses. Build instructions live in [the plug-in developer guide](../plugin/BUILD.md).
