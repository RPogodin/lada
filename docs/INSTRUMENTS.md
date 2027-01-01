# Lada Instruments by Mar Zinger

Start with **Lada Rift** if you can hear how a sound should move but have no name for it. Pick **Lada Wave** if you want to shape two waveforms or tune the interval between them. Each runs on a track in Lada and Lada Roll. Each also ships as its own VST3 instrument for Mac.

## Install the VST3 instruments

1. Close the host and unpack `Lada-Instruments-macOS.zip`. Copy either or both **.vst3 bundles** to `/Library/Audio/Plug-Ins/VST3/`. Keep each bundle intact. You can also use `~/Library/Audio/Plug-Ins/VST3/` with hosts that scan your user folder. The older FL Studio 20 build used for testing needed the system folder.
2. In FL Studio choose **Options → Manage plugins** and scan for new plug-ins. Add **Lada Rift** or **Lada Wave** as a generator in the Channel Rack. Draw notes in that channel’s piano roll or play your MIDI keyboard.
3. For a first check, open the tuning menu, select **24 EDO** and play two adjacent keys around A4. Each moves by 50 cents. Press **12 EDO · A4 440 Hz · ±2** to return to a standard keyboard.

Listen to **Start → Rift and Wave - 24 EDO.wav** before installing. The matching FL Studio project contains the four-bar duet. Each part also has its own project. In another DAW add a fresh instrument of each type, select **24 EDO**, press **−oct** once and put the matching MIDI files on the same downbeat.

The bundles run on Intel and Apple Silicon Macs with macOS 13 or later. They are signed ad hoc and have no Apple notarization. macOS may block them. An installation of Lada.app or Lada Roll is optional.

**Inside Lada or Lada Roll** open **Instruments** on the track, or press **⇧I**. Double-click Rift or Wave in the list. The built-in entries follow the complete project tuning and work without installing a plug-in. Click the sound name on the track to return to its editor. **Apply** commits one sound change. Closing the editor leaves the track alone. In a separate VST3 window your changes are live and the DAW saves the sound with its project.

## Lada Rift

![Event Horizon in Lada Rift with an orange attack, a blue hold point and the four sound controls](figures/rift-vst3.png)

Play **Event Horizon** twice. Tap a short note, then hold the same key for two seconds. The hit opens into a choir. Release the key and listen for the last flicker of metal. To hear several Rift sounds together, open **Radio Shadow · Rift** from the Lada project menu. The six parts use 24 EDO. Listen to the falling third over the low F♯.

The drawing is the life of one note. Every key starts at the **orange circle** and travels towards the **blue diamond**. The centre of the ribbon shows the path. Light follows each voice. A short note can end before it reaches the diamond.

- Move right for **Bright** and left for **Dark**. Lift the line towards **Air** for lighter upper partials, or pull it down towards **Weight** for more body.
- Drag any of the five points. Drag across an empty part of the drawing to replace the path. The points divide the journey into four equal spans of time.
- **Reverse** exchanges the start and end. Try it on **Ice Hammer**. For smaller changes try **Warmer**, **Shorter** or **Wider**. Each action can be undone.
- On a keyboard that sends pressure, press into a held key to give it more body. CC74, the mod wheel and VST3 brightness move the light sideways. A shared channel controller affects every note on its channel. Per-note expression can move just one voice.

### Play the surface

Select **Play pad**, then hold and drag. Start low, sweep up and right, pause, then move back towards the centre. Rift plays a private preview note while you move. Release, press **Hear path** and try the same gesture again more slowly.

**Keep path** turns a performance into five points and a travel time. Rift keeps the timing of the gesture within the 65 ms to 2.94 s range. **Esc** returns to drawing without keeping the take. The practice stroke writes no MIDI or host automation.

### Borrow an attack

1. Choose **Whole**, switch **All sounds** to **Weightless** and load **Star Chart**. Hold a note to hear the moving high tones.
2. Select **Attack**, switch the filter to **Blast** and click **Reactor**. The start, Punch and Charge come from Reactor. The rest of the path, its timing and its space stay with Star Chart.
3. Select **Hold**, return to **Weightless** and try **Vapor Trail**. Return to **Whole** before browsing complete sounds.

The two menus above the drawing change the material at each end while keeping the shape. Choose **As attack** if you want one material for the entire note.

### Find a related sound

When a sound is close, click **Similar sounds**. Its name stays above the list. Rift fixes the preview key and compares variants to that first sound as you browse. Choose **Attack** to try hits that have a similar edge or **Hold** to look for a similar sustain. Try this with a line you drew yourself.

Click the pinned name to hear the original again. Click **×** to leave the search with the current choice.

### Use the colour of a recording

Drop a WAV on Rift or choose **Sound from WAV…**. Record one clear sound, such as a key tapping a glass. Choose **Attack** first to borrow only the tap. Use **Whole** to let the recording suggest both materials and the gesture.

Rift analyses up to 2.9 seconds from the detected onset. It stores the broad colour and noise of the attack and sustain, along with the relative pitch, strength and decay of up to four ringing tones in each. The notes you play still set the pitch. You can move the sound to another computer without the recording. The small orange and blue lines show the two profiles. Click **×** beside them to remove the colour and keep the path.

Try **Objects** in the sound browser. **Key Orbit**, **Tension Wire**, **Crystal Rim** and **Airlock** use profiles of four original effects generated with Sound. Load **Underpass** first. Then switch to **Attack**, pick **Objects** and click **Crystal Rim**. You should hear a glass edge followed by the same bass. The **Objects** folder in the Radio Shadow pack plays the same riff with all four sounds.

The file chooser accepts WAV files up to 80 MiB and three minutes. Drag and drop and the MCP argument `imprint_wav` accept up to 4 MiB of WAV data. Analysis runs locally. Supplying a file through an agent also means sharing it with that client.

### Match the part

If you have the notes but no sound yet, choose **All sounds → For this part**. Rift suggests eight sounds for your selection or track and fits each to the phrase. In the VST3 play and release a few MIDI notes first. The list stays still as you try each sound. Switch back to **All sounds** and select **For this part** again to refresh it. In **Whole** mode use **Before fit** to hear the untouched preset.

If you already like a sound, press **Fit to part** or **Fit selection**. Rift considers register, duration, spacing and overlap. The VST3 summarises up to 32 completed notes. **Before fit** lets you hear what changed. The notes and tuning stay put.

| Control | Try this |
| --- | --- |
| Punch | Raise it for a defined first hit. Lower it to let notes enter softly. |
| Bloom | Shorten the journey for fast notes. Lengthen it for a gradual change and a longer release. |
| Motion | Add a little movement to a chord. Near the upper end it pulses with the tempo. |
| Space | Turn down for a close, dry line. Turn up for a wider room where recent pitches can ring in response to new ones. |

To hear **Charge**, select **Event Horizon** and choose **Burst** beside Play. It repeats one key at the same velocity. The short notes bring out a rising band of harmonics and leave less tail. After a pause the same key sounds cool again. Turn Charge off and listen a second time. Chord tones struck within 35 ms count as one attack.

In either VST3 play a short phrase, release the keys and choose **My notes** beside **Preview**. Turn on **Auto preview** to compare sounds on that phrase. The instrument keeps up to eight seconds and 32 released notes, including velocity and a sketch of pitch, pressure and slide. A pause of about 1.7 seconds separates phrases. Playing a new key stops the preview. The phrase lives only in this instance. It stays out of project files and MCP. In Lada use **Selection** or **Phrase** to preview the actual score.

Compare with **Riff** or **Chords** beside Play. Both examples follow the active tuning. In 24 EDO the riff includes a quarter-tone turn. In 12 EDO those two pitches land on one key. Incoming MIDI takes over from the example. For a real-time recording, stop previews before recording. Offline VST3 renders exclude the monitor keys and examples.

## Lada Wave VST3

![Lada Wave in its own VST3 window with the two waveform displays and playable keyboard](figures/wave-vst3.png)

Try **Felt Current** for soft keys, **Carbon 808** for bass or **Twin Pines** for a pair of pitches. Drag across a waveform to hear it move. **Interval** lets you switch between an exact ratio and its nearest step in the current tuning. The bank contains 208 presets.

In either synth, use **1** and **2** at the top to compare two versions. Each keeps its own undo history while the editor is open. **Latch** holds a chord so both hands are free. Press the same keys again or turn Latch off to release them.

## Tune the VST3 keyboard

Click the tuning name at the top of the VST3 window. Select a keyboard from the list or choose **Custom EDO** and enter 2–600 keys per octave. Just major, Pythagorean, quarter-comma meantone, Slendro and Pelog use unequal steps. By default MIDI key 69 plays A4. Adjacent MIDI numbers play adjacent scale steps. The Slendro and Pelog examples come from one measured Javanese gamelan, with its period scaled to an octave.

For a bass line in 24 EDO, click **−oct** once. With A4 at 440 Hz, MIDI key 69 now plays 220 Hz. Type a **Shift in steps** to move by a single scale step or reach a different part of a large EDO. The DAW remembers the shift. Watch the pitch beside MIDI 69 as you move.

**When the VST3 is on a track inside Lada** the tuning button reads **Roll**. Lada sets the incoming pitch and bend range. The tuning menu still sets the preview keyboard and Wave’s scale-based intervals. To check the routing, open **Instruments → MIDI routing**.

**When a separate sequencer sends pre-tuned MIDI** to the plug-in, reset the receiver to **12 EDO, A4 440 Hz** with zero shift and match its bend range to the sender. Start at ±2 semitones. This lets the sequencer own the tuning. Use separate MIDI channels for simultaneous independent bends. A host that merges those channels loses that independence.

## Move a sound between projects

On the same track, press **⇧I** and select the VST3 version of the built-in instrument. It opens with your sound and the project tuning on its keyboard. To bring a sound back from a connected Rift or Wave VST3, open the matching built-in instrument. Preview the latest sound, then choose **Apply**. The VST3 master level, bypass and keyboard shift stay with the plug-in.

To move between projects, choose **Save sound → VST3…** in Lada to write a `.ladasynth` file. Drag the file onto the matching editor or use the folder and disk icons in the VST3. In Rift, choose **Whole**, **Attack** or **Hold** before dropping the file. Open one in the matching instrument in Lada from **My sounds**, or **Session** in Lada Roll. Sound files preserve the receiving instrument’s tuning, master level and bypass. Save the DAW project to recall those settings too.

## Invite an agent into a VST3

1. Open **MCP → Set up a client** in either plug-in. Copy the Codex command or MCP JSON to your local stdio client. The helper is included in each plug-in. Configure it once for both. If you move that bundle, copy the new path.
2. Click **Share this window** only in the instrument you want to work on. Leave its editor open. Use the displayed code to identify it if more than one window is shared.
3. Ask the agent to *compare a short, close version with a wider one over the same riff and send both to this window*. Open **MCP**, alternate between **Original**, **A** and **B**, and play the keyboard or the DAW arrangement. Choose **Use sound** to keep one. Closing the menu returns to the original. **Dismiss** clears the proposals.
4. Choose **Stop sharing** or close the instrument window to disconnect. Drafts already captured by a client can remain in its session.

A local client running as your user can see a shared instance, its sound, tempo and tuning. Rift also provides a note summary. The seven `vst_*` tools can render their own audio and offer sounds. They cannot play the DAW, read its project or accept an offer on your behalf. A local helper does not control what your chosen agent sends to its model provider.
