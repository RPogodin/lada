# Make your first melody

Lada opens **Warm Current**, an eight-bar piece in 19 EDO. Press **Space** and solo the Melody track with **S** on its track strip. Select a note and press **⌥↑**. It moves one row, about 63 cents. Press **⇧Space** to hear the selection or **⌥⇧Space** to hear that passage in the mix. **⌘Z** undoes the change.

![Warm Current in Lada with a four-track 19 EDO piano roll and a velocity lane](figures/editor.png)

1. Choose **New melody** from the project title. Set the number of bars and the time signature in **Project settings**.
2. Click the tuning button above the roll. Pick **24 EDO**. The next row above A4 is now 50 cents higher. Choose a scale and tonic beside the tuning button.
3. Press **1** for the pencil. Click an empty cell to add a note. Drag either edge to resize it. Double-click for exact values. Drag the bars below the roll to change velocity.
4. Click **+** beside Tracks to add a response. **G** shows the other parts behind your notes. Use **⇧I** to try another instrument.
5. Drag across the ruler and press **L** to loop those bars. **Enter** stops and returns to the start.
6. Save a portable copy with **⌘S**. To share the sound, [export audio](#export-audio).

Lada follows your Mac’s preferred language on first launch. Choose **EN** or **RU** at the bottom right to change the interface and guide. Existing project titles, track names and markers stay as written. Finish a recording, audio transfer or export before switching languages.

## Lada Wave

Use **Warm Current · Wave** in the project menu to open the first-launch arrangement. Select a track and open **Instruments → Lada Wave**. Try **Felt Current** for a soft attack, **Carbon 808** for bass, or **Glacial** to carry a slow bend. Play a few keys below the controls. Adjacent keys use the actual project tuning, including unequal scales. The **−** and **+** buttons move by a whole octave.

![Lada Wave with the preset browser, two oscillator displays and a row of playable pitches](figures/wave.png)

Choose **One note**, **Riff**, **Chords**, **Phrase** or **In the mix** beside **Play**. When notes are selected, **Selection** uses the time between the first attack and the last release. **Original** replays the same interval with the saved sound. Turn off **Auto play** to browse silently. **Apply** writes the patch to the track in a single undo step. Closing the window discards the draft.

### Save and reuse a sound

Click **Save sound** and name your patch. In the standalone app, **⌘S** opens this dialog from Wave. Add optional library tags such as `glass, soft, bass`. **Save copy** adds a new entry to **My sounds** and **My Instruments**. Saving the same name twice keeps both versions. **Apply** is the separate action that changes the track.

- Choose **My sounds** and search by name, tags or oscillator. Click a sound to load it into the editor. **⌘Z** restores your previous draft. The archive icon on a row hides the copy. Open the archive beside **Open .lada…** and click a hidden entry to restore it. The draft stays intact.
- To take a sound to another computer or a DAW, choose **Save sound → Export .lada…**. The file carries the patch, including imported tables, and the project tuning. It contains no notes, track processing or mixer settings.
- In the destination project, open **Wave → My sounds → Open .lada…**. A single patch opens immediately. If you choose a complete project with several Wave tracks, click one sound in the list. The open score keeps its own tuning and notes.
- In Lada Roll, the **Session** tab replaces **My sounds**. Copies kept there last only for this plug-in instance. Export a file to keep a standalone copy. A sound applied to a track is saved with the DAW project as usual.

### Play a draft

Hold a key for a long note, drag across the keyboard for a run or play several notes together. Use the two physical rows **Z–/** and **Q–P**. Holding **Shift** while striking a computer key gives a softer attack. Field editing keeps the typing keys. The readout shows the last note you played.

- Press **H** for **Latch**. In the 19 EDO demo, play **Z**, **M** and **W**. Keep **Auto play** on and press **↑ / ↓** or change a control. Wave strikes the chord again with each new sound. With **Auto play** off, changes take effect on the next key press.
- Press a held pitch again to remove it. Switch **Latch** off to release the chord. **Esc** clears sounding keys before closing the editor. Switching windows also releases them. Each key has a 30-second safety limit. A ninth voice replaces the oldest.
- If the project has a scale, press **S** for **Scale**. The typing rows and on-screen keys now follow its steps. Incoming MIDI notes snap to the nearest scale pitch. This changes audition only. Switching the layout releases sounding keys.

In the standalone app, connect your MIDI keyboard before opening Wave. Draft sounds follow velocity, sustain (CC64), pitch bend, channel pressure and brightness (CC74). Bend range and channel assignments come from the MIDI input settings. The live bend is limited to one octave either way. Lada Roll sends the on-screen and typing keys to its audio output. These keys never trigger a second part on the DAW's MIDI output. A host may reserve typing shortcuts. Host MIDI keeps its normal routing.

With **Auto play** on, hold down a key while dragging **Cutoff**, **B blend**, **Morph A** or **Output**. The sound changes as you drag. Let go of the control and the held note continues. With **Latch** latched, the chord plays again at the end of the drag so you can also judge the attack of a short sound.

### Find a sound

Wave includes 208 presets. The first 192 cover 48 designs across eight families. The 16 sounds in **Intervals** pair two pitches. Try searching for `3:2` or `7:4`. Filter by family or search by name, preset number or oscillator shape. Try `glass keys`. Use **↑ / ↓** to step through the results. Click the star beside a preset, or press **F** on the focused row, to keep it in Favorites. Use the star beside the family menu to show just those sounds. The standalone app keeps favorites in the workspace. Lada Roll keeps them for the current plug-in session.

The keyboard shows step numbers from the reference, or note names in 12 EDO. With a key focused, **← / →** walks the grid one step at a time. Read the frequency and the offset from the nearest 12 EDO note at the right. The first eight families offer four versions of each design.

| Version | What to listen for |
| --- | --- |
| Original name | The sound as designed |
| Focus | A single central voice with no detune, pitch drift, vibrato or time effects. Useful for hearing small tuning differences |
| Wide | Slow stereo motion and a longer release |
| Strike | Short attack, changed overtones and a faster decay |

### Tune oscillator B

Click **Interval** or the blue **B tuning** label in **Voice**. Try **Twin Pines** with the 19 EDO demo. Hold one key and listen to both versions of **3:2**.

- **Fixed** keeps B a pure fifth above A, about 701.96 cents. **19 EDO** puts B 11 steps higher, about 694.74 cents. The difference **Δ** is the grid interval minus the fixed target, about −7.22 cents here.
- Choose one of 16 ratios or type `13:8` in **B / A** and press **Enter**. A slash works too. Targets range from 1:4 to 4:1. **B target** adjusts cents directly. **− / +** moves to an adjacent grid interval and turns on grid tracking.
- With tracking on, Wave chooses the nearest interval for **each** note. In an unequal tuning, try the same pair on two different keys. Fine offsets and bends move A and B together after the attack. The Hz values describe the nominal pitches on the selected key, before effects such as vibrato and unison.
- **B blend** controls how much B you hear directly. When starting from **Init**, bring it up from zero. The preset stores the target and tracking choice. Opening a tracked sound in another project uses that project's grid.
- Click the pin beside **B / A** to keep the target and tracking mode as you browse factory sounds. The pin lasts until you turn it off or close Wave. Imported and personal sounds always open with their own tuning.

### Compare two sounds

Choose a sound you like, then click **2** beside **Compare**. The first click copies sound 1, including any imported tables. Edit the filter or try a different preset. Use **1** and **2** to switch back and forth. Each side has its own undo history. **Original** still plays the sound on the track.

With **Latch** and **Auto play** on, play a chord once to repeat it on each switch. Only the active sound goes to the track when you click **Apply**. Use **Save sound** on the other version to keep both. Closing the window clears the two drafts.

### Play an agent's sound

When the agent proposes several Wave sounds for one track, open **MCP**. Press **1** to hear the original, **2–5** for available takes and **0** to stop. If the track has notes in this passage, choose **Phrase**, **In the mix** or **One note**. On a blank part the preview plays a reference note. **Note map** opens the full comparison.

Click **Wave** next to a take that changes only one track's Wave sound. Use the **MCP** tab in the browser to compare proposals for that track. Try the keys even if the part is empty. Choose **Save sound** to keep any of your adjustments. **Back to MCP** returns to the proposals with your feedback intact. **Accept** applies the version the agent submitted. You can recall your own variation later in **My sounds**.

### Build a patch

Drag a knob up or down. Hold **Shift** to make smaller changes or click its value and type a number. Double-click a knob or slider to reset it. **Undo** and **Redo** inside Wave cover 64 changes, including edits to the patch name, preset switches, **Init** and WAV imports. If you browse past your own adjustment, press **⌘Z** before closing Wave.

- **Voice** blends A and B. Pick one of 16 shapes per oscillator. Pick a second shape after the arrow to set the morph destination. **Auto** follows the next shape in the bank. Drag across either display or sweep **Morph A** or **Morph B** from 0 to 100. The bright trace is the current shape. The other traces show positions along the sweep. B tuning is relative to A in cents. Try +1200 for an octave, then +1203 for a slowly moving octave. FM lets B modulate A even with B blend at zero.
- **Voices** stacks up to seven copies of A. Start at one for bass. Try three with 4 cents of detune on a lead. Sub adds a centered octave below A. Noise adds a short attack texture.
- **Envelope & filter** controls attack, decay, sustain and release. Drag **A**, **D** and **R** horizontally for time, and **S** vertically for the held level. Pick low pass, high pass, band pass, notch or off. Drag across the blue graph to move the cutoff. Drag up to increase resonance or down to soften it. Both changes undo together. The curve shows the base filter at 48 kHz. A second envelope, the LFO, **Key → filter** and **Vel → filter** can move the cutoff for each note.
- **LFO** repeats a pattern at a free rate or in sync with tempo. Choose a shape or draw a cycle on the graph. Use the controls on the right to move the filter, morph, pitch, volume or pan. Try one cycle per bar with a low amount of tremolo. Increase the amount to hear the pattern.
- **Pitch & space** sets the pitch offset at the attack, its glide time, drift, chorus, tempo echo and reverb. Try **Carbon 808**. Reduce Pitch attack to zero, then try +900 cents over 38 ms. The attack slides into the written pitch. Damping darkens the repeats and reverb.
- **Harmonics / WAV** lets you paint the strengths of the first 16 partials. Drawing assigns the custom shape to A if it is unused as a source or destination. Both oscillators can share the drawing.

**Init** starts from a simple sine. Name the patch before applying it. In Lada, save a copy under **My instruments** to use it on another track. The project keeps its own copy.

### Use your own wavetable

For a single cycle, start with **Init**, open **Harmonics / WAV** and select **Single cycle**. For a table of consecutive cycles, pick the number of samples in each cycle. Start at 2048 if the file was made for 2048-sample frames. Click **WAV → A** and choose the file. The result appears above the controls.

- Under **Oscillators**, move **Morph A** from 0 to 100. With **Table** as the destination, you hear the frames in order. Choose another destination to blend from the first frame into a built-in shape. For a single cycle, use a second shape to hear a change.
- Load a second WAV into B and raise its level. **LFO** can sweep the position while you play. Try a slow triangle with **Morph A** at 50.
- Use WAV files with 1–256 complete cycles. A single cycle can contain 32–8192 samples. Import mixes channels to mono, removes DC and keeps up to 16 frames across the table, with up to 64 harmonics and their phase per frame. The project and saved patch work without the original file. For a recording of a whole note, use the sample importer instead.

## Track instruments

Press **⇧I** and double-click the instrument you want. Lada Rift, Lada Wave and installed plug-ins share one list. In the app, this list also includes the sound library. The sound name on the track reopens the current editor. For a gesture-controlled sound, follow the [Lada Rift walkthrough](INSTRUMENTS.md#lada-rift). The two built-in synths also [run as independent VST3 instruments](INSTRUMENTS.md#install-the-vst3-instruments).

Click **Instruments** under the selected track in Lada or Lada Roll. Search for **Omnisphere**, choose the VST3 or Audio Unit entry and click **Connect & open**. Choose a patch in the instrument's own window. Installed instruments stay on your Mac.

1. Match **Pitch bend** in Lada and the instrument. Start with ±2 semitones on both sides. A mismatch changes the tuning of every bent note. For long slides, allow a wider range on both sides.
2. Start with **one** MIDI channel for a melody. For overlapping notes with independent bends, load the same patch on consecutive channels starting at 1 and set the channel count accordingly. A single-channel synth can cut off a conflicting voice. If the part needs a wider bend or more channels, **Use in Lada** fills the suggested values. Match them in the plug-in. If the part exceeds 16 channels or ±24 semitones, split it across tracks or use the built-in Rift or Wave.
3. Return to **Instruments → Open editor** to change the patch. Click **Save patch & routing** after making changes to keep them in the working score. Saving a **.lada** file or a DAW session also asks the plug-in for its current state. **Duplicate track** copies the current patch into an independent instance.
4. When you open a standalone score, press **Space**, review the list and click **Connect & play**. You can also use **Reconnect** on an individual track. If a patch fails to load, use **Load without preset** and choose the sound again. Use **Instruments** to replace a missing plug-in with Rift or Wave. In Lada Roll, **Use main output** returns the track to the shared destination.

Use compatible macOS VST3 instruments or Audio Unit music devices. The instrument must match the architecture of the running host, expose a usable audio output and support the desired pitch controls. Only load trusted plug-ins and projects. Instrument state is limited to 6 MiB per plug-in. Libraries, licenses and plug-in binaries stay on the original system. Send a WAV render to collaborators who do not have your instruments.

## Effects

Select notes in either roll and click **FX** below the track. Switch between **Notes**, **Track** and **Master**. Play the selection to check a change in isolation, then choose **In the mix**. **Original** compares with the saved mix. **Bypass** keeps the settings and disables the selected processor. **Reset** clears that processor. **Apply** commits all the scopes you changed together.

![Track equalizer, compressor and stereo controls in the effects panel](figures/effects.png)

Drag a point sideways to set frequency and up or down to set gain. The low and high shelves adjust broad bands. The center bell has a Q control for width. Turn Low cut to 0 Hz to disable it. The white curve shows the combined filter response. The compressor starts working above Threshold. A ratio of 1 leaves dynamics unchanged. Use Output to match loudness when comparing.

A note insert processes each selected internal voice separately. Changing the note tab gives all selected notes the same settings. The track insert processes that track's combined audio. The master handles the stereo sum. With a hosted instrument's shared stereo output, the latest note controls the return, so overlapping notes can share its processing. Use separate tracks for independent returns. Audio effects cannot travel through a MIDI cable.

## Continuum Roll

Press **6** or click the ribbon next to the pencil in Lada or Lada Roll. Each stroke is a note in the same project. Switch back with **6** at any time. Both views share the selection, sound, transport and undo history.

1. Choose **Brush** and **Free**. Draw from left to right, dipping slightly below a pitch before returning to it. Time runs to the right. Higher lines sound higher. Try a sustained sound to hear the entire motion.
2. Click **Parameter + → Volume**. The roll tilts into a horizontal plane. Drag up at the center of a note to make it swell, then pull its tail down. The pitch stays fixed. At **80** the note plays at its original level. **0** is silence and **127** gives about 4 dB of boost.
3. Switch to **Pan**. Start at the center (**0**). Drag down for left (−100) or up for right (+100). The volume curve continues playing. Click **×** or press **Esc** to return to the flat pitch view. Press **⇧Space** to hear the selection.

![A volume swell above a horizontal pitch and time grid in 24 EDO](figures/continuum.png)

### Shape a stroke

- Click an empty spot for a steady note. Draw in either direction. Going back over the same time replaces the path. **Reshape** redraws part of a stroke. **Cut** splits at a click or removes a dragged section. A right-click in the pitch plane removes one stroke.
- Use **Shift** to select several strokes. With the selection tool, drag a stroke to move it or drag an end to resize it. Hold **⌥** while dragging the body to copy it. Click repeatedly at a crossing to cycle between voices.
- The center line carries one pitch. Width reflects attack velocity and the volume curve. Place two center lines as close as you want. New strokes share gain near unison on the same track, with the strongest correction at identical pitches. To hear deliberate doubling, select both and choose **Assist → Disable unison balance**.
- Under **Grid and brush**, enable pen pressure to write volume while drawing with a supported stylus. Turn down smoothing to keep a narrow vibrato. **⌘Z** undoes a gesture.

### Sculpt volume and pan

Hold **⌘** or **Ctrl** and drag horizontally to rotate or vertically to tilt. The camera button restores the starting view. Use the radius slider or **[** and **]** to change the size of the brush. The ring marks its reach. A vertical drag lifts or lowers the center. Drag across time for a longer change. The effect tapers off at the edge.

| Scope | What changes |
| --- | --- |
| Area | Strokes inside the brush, weighted by distance in time and pitch |
| Stroke | One stroke under the pointer, even in a dense chord |
| Selection | Selected strokes within the brush |
| Slice | All pitches on the track within the brush's time span |

Hold **Shift** to select. Right-drag to smooth a region back toward the neutral plane. Use **↑** and **↓** to adjust the selection or **⌥** with the arrows for finer steps. With Z open, **Delete** resets that parameter for the selection. **⌘Z** undoes a gesture. Use **H** for the full set of note curves, including pressure, brightness and the earlier tone controls. Use **FX** to edit the equalizer and dynamics.

### Zoom and snap

Choose **X**, **Y** or **Z** by the zoom buttons and click **+** or **−**. Scroll to pan. Scroll with **⌘** or **Ctrl** for time, **⌥** for pitch, or both for depth. Press **0** to fit the selection or, with nothing selected, the track.

Show or hide each grid in **Grid and brush**. Snap the ends to time separately. **Magnet** draws nearby pitches toward their rows. Use the project tuning or a fixed spacing in cents. Hold **⌥** while drawing for free positioning. **Assist** can pull the ends toward the scale or tune them by up to 22 cents to a nearby interval above the bass on another audible track. The bends between the two ends keep their shape.

For exact input press **⌥6**. Time uses 960 ticks per quarter. Pitch is measured in cents from the project A4. Try 0 to 50 cents over 960 ticks for a quarter-tone glide. With Z open, enter volume from 0 to 127 or pan from −100 to +100. Equal start and end ticks place one control point. Use **H** on a selected stroke to edit its points.

The brush rounds to one tick and 0.01 cent before smoothing. Each note stores up to 64 interior points per curve plus endpoints. A very wide or intricate path may become several adjoining notes, with a possible new attack at a boundary. Save a **.lada** copy to retain full precision and the unison setting.

## Start with five notes

On an empty track, click **Five notes** at the bottom of the window. In an existing piece, click the scale name beside **EDO** and choose **Five notes**, or search for it with **⌘K**.

![Three five-note choices in 24 EDO with the changed intervals marked in white](figures/five.png)

Try **24 EDO** with root **A4**. Click **Base** and **Higher** in turn. Listen to the second sound. It rises from 300 to 350 cents above the root while the other four notes stay still. **Lower** moves two pitches, to 250 and 950 cents. The numbers are distances from the root. The last mark at 1,200 repeats the root one octave up.

Play the five pitches on **Z X C V B**. **N** repeats the root an octave higher. You can also click the keys. Try a short rhythm on **Z** and **X**, then click **Base** and **Higher** again. Each row now plays your phrase. Only the pitches change. Press **1**, **2** or **3** to switch silently, then **My phrase** to replay it.

- **Insert** adds the notes at the position shown. The project keeps its scale and all existing notes. If the phrase runs past the end, Lada adds whole bars. Press **⌘Z** to undo the insertion and any added bars together.
- **Clear** brings back the ascending scales. A new key after two seconds of silence starts a fresh phrase. Waiting to choose a scale leaves your last phrase available. The panel remembers up to 16 attacks in 12 seconds and holds each key for up to 30 seconds. Closing it clears that history, even with step input on.
- **Draw** keeps the scale and the same fingering in the roll. Use **D** to enter notes one step at a time.

- New pencil strokes snap to the five rows in each octave. Occupied rows stay visible. You can still select, drag and resize those notes.
- Press **F** to restore your usual grid. The scale and root stay in the score. **⌘Z** undoes a change to the scale. The drawing aid lasts for this session and leaves your saved keyboard layout intact.
- **All scales** opens the selected set for editing. On coarse grids, choices that land on the same rows appear once. Below five rows per octave, use the regular scale menu.

## Compare a phrase in context

Select one or more melody notes. Click **Variations** next to **Listen** in the footer. In a narrow window, look for the branching arrow. You can also search for **Phrase variations** with **⌘K**.

![One note highlights the seventh of eight notes. The second occurrence of the third moves from 300 to 350 cents.](figures/variations.png)

1. Choose a root to listen against. It only affects this comparison. With **In mix** checked, each pass includes one beat on either side where possible. Uncheck it to hear the selected notes alone.
2. Click **Original**, then an interval row. In 24 EDO, try **300 → 350 ¢** over a held bass. Each green mark shows a proposed change. The count on the right tells you how many selected notes will move.
3. Use **1** for the original and the numbers beside the other rows to switch by ear. **0** stops playback. **Loop** repeats the excerpt without moving the project loop. It appears for selections at least 60 ticks long.
4. Click **Apply** to commit one undoable edit. **Cancel** or **Esc** leaves the score intact. Timing, dynamics, bends, per-note controls and fine offsets travel with the notes.

For a hands-free comparison, enable **Loop**, then **A/B** next to **Stop**. Choose a variation. The first pass plays the original (A), the next plays your change (B), and they alternate. The letter tells you what you hear. **Apply** always takes the highlighted variation. Press **1** to hear the original alone or **0** to stop.

Lada looks for thirds and sevenths relative to the chosen root. It moves a note by at most 100 cents and avoids reversing or flattening a rise or fall into the next attack. Notes that overlap on the same track stay in place. If no shift fits, change the listening root or try a single melody line.

To change the second of two repeated thirds, keep the full phrase selected and check **One note**. Use **←** and **→** or the arrows beside the time to move the highlighted strip to the second third. Compare **Original** with **300 → 350 ¢**. You still hear the first third. **Apply** changes and selects just the marked note.

The arrows skip notes with no individual variation. Grey rows keep their shortcuts but stay silent. Clear **One note** to return to the whole selection. The control appears when at least two notes offer an individual change.

If another part overlaps your selection, open **Reference** and choose its track under **Follow bass**. The reference now follows the nearest grid row of each held bass note. In 24 EDO, try row 6 above a bass on −24, then row 10 above −20. Both intervals are an octave plus 300 cents. Choose **300 → 350 ¢** to raise both melody notes one step.

The count below the choices shows how many selected notes have one steady lower note throughout. Chords, gaps and moving bass pitches leave that part of the melody alone. The count beside a choice shows how many melody notes it changes. The bass track and project root stay as written.

Try **Neighbor tone** on three consecutive notes at the same pitch. In 24 EDO, draw three eighth notes on A4, select all three, and compare **Original** with **0 → +50 → 0 ¢**. You hear a quarter tone up and back. **Apply** moves just the middle note and selects it. Switch on **One note** to try another repeat inside a longer passage.

Keep each note at least 60 ms long and gaps at most 100 ms. Let the last note ring at least as long as the middle one. The three notes must share a row and fine offset, with no bends or overlaps. The change follows the active tuning, up to 100 cents. Under **Follow bass**, each note needs a steady bass and only upward moves are offered.

Try **Pitch approach** to ease into one sustained note. In the example, **+50 ¢ · 50 ms** starts a quarter tone above the seventh note and settles in 50 milliseconds. Alternate **4** and **1** to hear the difference. Applying selects the changed note. Press **H** to edit its curve.

Lada Roll uses the host tempo when you open the list. If the tempo changes, the bend keeps its place in beats. Reopen the list to calculate a new approach at the current tempo.

Select one note to choose the destination yourself. In a group, Lada prefers a longer note, then a stronger attack. It skips existing bends, overlaps and notes shorter than 120 ms. A small interval may leave too little room for the gesture. This option also works on coarse grids such as 5 EDO. If only a bend is possible, the root picker stays hidden.

## Keep the original and insert an answer

Try a call and response in 24 EDO. Set the grid to **1/16**, draw three eighth notes at the same pitch and select all three. Open **Phrase variations**, choose **Neighbor tone** and check **Insert after**. Listen for the fifth of the six attacks. That is where the answer rises by 50 cents.

![A three-note answer with a 50-cent rise on its middle note. Insert after and Loop are on.](figures/insert-after.png)

- Turn on **In mix** to hear the backing at both positions. **Follow bass** uses the bass under the original to choose the change. The bass under the answer may be different.
- Turn on **Loop** to repeat the whole pair. Clear **Insert after** to return to the in-place comparison and its **A/B** switch.
- Check the start position below the choices. Like **Duplicate**, Lada rounds the time from the first attack to the last release up to the grid. The answer starts that far after the first attack.
- Click **Insert** to keep both phrases. **One note** limits the change inside the copy. The entire copy becomes selected. **Undo** removes it and restores the previous project length.

The destination on this track must be clear, including rests between notes. If it is occupied, the message identifies the first overlap. Other tracks keep playing. If the answer extends the project, Lada adds whole bars and extends a loop ending at the old project boundary.

## Hear the next note

Select the last note of a phrase and press **⌥N**. Or choose **Next note** from the note editing menu. Try three evenly spaced A4s in 24 EDO with the full grid. Compare **Up** with **Color**. With no backing, one rises 200 cents and the other 150. The rhythm stays the same.

![Four endings on the same timeline. Color adds a pitch between semitones with the interval measured from the preceding bend.](figures/next-note.png)

1. Press the number beside an option to hear the lead-in and one possible ending. **0** stops playback. Turn on **In mix** to include the backing. **Esc** leaves the score untouched.
2. Watch the green note. **Up** and **Down** move away from the last pitch. **Color** explores a pitch between semitones relative to the tonic. **Home** lands on the tonic. The list skips duplicates and respects your scale. A bend at the end of the phrase affects the distance shown in cents.
3. Press **Enter** to insert and close. **Shift+Enter** inserts the note and brings up the next choices in the same listening mode. Each insertion has its own undo, including any extra bars.

Lada listens back over up to four notes. Select several notes to limit the lead-in. Three regular attacks set the spacing when the new note fits. Otherwise Lada rounds the last note's duration up to the grid. The new note inherits its length and velocity. Leave room on this track. A note in the way blocks insertion.

### Connect two notes

In 24 EDO with the full grid, draw a quarter note on A4, leave a quarter rest, then put a quarter note on A♯4. Select only the first A4 and press **⌥N**. Choose **Between**. Listen for two 50-cent steps into the existing A♯. The green note occupies the rest. The two distances on the right show the move into the green note and the move out. Click **Insert** to keep just that new note.

Lada includes a single following note when it starts within a quarter note of the proposed ending. **Between** appears only if a pitch in the scale leads in the same direction on both sides. A long rest or an overlapping chord leaves the usual choices. Right-click **Listen** to find **Next note** in the playback menu.

## Choose a tuning

An EDO divides the octave into equal steps. Click the tuning name in the toolbar. Choose one of 24 preset buttons, type an integer from 2 to 600 or select one of five unequal tunings.

Click **One step** to hear A4, the next row up and A4 again through the current instrument. The button shows that distance in cents. Try 100 cents in 12 EDO and 50 cents in 24 EDO. With an unequal tuning, other pairs of neighbours can be different. The preview also works on an empty track.

If your project already contains notes, check **Existing notes** before applying. **Nearest step** moves each pitch to the new grid. **Keep pitch** uses cent offsets where the ±100 cent limit permits it.

![Tuning picker with the seven unequal steps of Pelog](figures/tuning.png)

Step 0 is the project reference, normally A4 at 440 Hz. A step is an integer row offset. A fine adjustment is a fraction of a semitone in cents. These are independent of the scale used to fold the keyboard. For a table of presets, tuning sources and project limits, see [Tunings](tunings.md).

## Compare tunings by ear

Press **⌥B**. A plays the original. B rounds base pitches to the comparison grid while retaining timing and expression. Switch with **A** and **B** during playback. Try the full mix, then the lead alone. Use the blind X test to find out which version you can recognize without seeing the grid. The comparison leaves the project untouched.

![The listening panel compares two renderings of the same passage](figures/listening.png)

## Explore the studies

Open the project menu and select **Études in 20 tunings**. Each study is editable. Listen to the turn at the end of a phrase and inspect the row numbers. For a longer example, open **While the Window Glows** in 31 EDO and compare bars 24–25 with 12 EDO. Return to the opening bars to hear where both versions agree.

![Study browser with pieces written for different divisions of the octave](figures/etudes.png)

## Find a command or note

Press **⌘K** and type a few letters of a command, track name or marker. You can jump to a note by ID or move to a bar. This is also a way to find the shortcut for a panel without leaving the project. Press **?** for the keyboard map or **⌘F** for the searchable guide.

![Command palette filtered for tuning tools](figures/commands.png)

## Edit the piano roll

Switch between **Piano** and **Continuum** above the roll. Both views edit the same notes. The miniature in each track shows its rhythm and pitch contour over the whole project. Each miniature fits its own pitch range. Press **⌘B** to keep just the track numbers and contours in view. Click a number to switch parts.

Drag the window in **Overview** to pan. Pull either edge to zoom while keeping the other edge fixed. Click outside the window to jump. Double-click the overview to see the entire timeline. To give velocity or automation more space, drag the divider above it. Double-click the divider to reset its height. Piano and Continuum remember their own heights while the editor is open.

In **Analyze**, compare the lengths of the bars to see how far each tuning would move your notes. Click a tuning to open the listening comparison for that track. In the plug-in, the same action opens the tuning dialog. Your notes stay unchanged until you apply a tuning.

Use **Shift** while dragging to select a group. Shift-click toggles an individual note. Keep the pointer near a border to scroll during a drag. **Esc** exits an audition or closes the active panel. Keyboard letters refer to physical QWERTY positions.

| Action | Key or gesture |
| --- | --- |
| Draw, select, erase, pan, draw a line | 1, 2, 3, 4, 5 |
| Fit selection or track | 0 |
| Show the entire timeline | ⇧⌘0 |
| Collapse or expand the track list | ⌘B |
| Pan horizontally, zoom time, resize rows | ⇧, ⌘, ⌥ with the wheel |
| Move in time or pitch | Arrow keys |
| Move one octave, resize by a grid unit | ⇧↑ or ⇧↓, ⇧← or ⇧→ |
| Change by one tuning step, one cent | ⌥↑ or ⌥↓, ⌥⇧↑ or ⌥⇧↓ |
| Shift by a tick, change end by a tick | ⌥← or ⌥→, ⌥⇧← or ⌥⇧→ |
| Split at cursor, join | S, ⇧S |
| Duplicate in place while dragging, repeat after selection | ⌥ drag, ⌘D |
| Quantize, open phrasing tools | K, ⇧K |
| Audition repeatedly, set project loop from selection | ⌥L, ⇧L |
| Undo, redo | ⌘Z, ⇧⌘Z |
| Open, save a copy, export | ⌘O, ⌘S, ⇧⌘E |

Drag a note up or down and watch **Δ** beside the pointer. It shows the distance from the starting row in cents. One row in 24 EDO always moves by 50 ¢. In the Pythagorean tuning, moving from row −1 to 0 adds 90.2 ¢ and moving from 0 to +1 adds 203.9 ¢. The frequency next to it includes fine tuning and the pitch curve at the pointer.

Select the notes of a chord and drag one up or down. Each time you cross a row, you hear the selected notes starting with that note. With **↑** and **↓**, you hear the earliest selected attack. Try rows 0, 7 and 14 in 24 EDO. Later notes in the selection move with the group and keep their own timing.

The 375 ms chord preview keeps each velocity and fine offset. For more than 16 simultaneous notes or a chord with pitch or expression curves, you hear the note under the pointer or the first selected attack. To hear the full line, use **⇧Space**.

For exact transposition, open **⌥S**. Set a ratio, a number of steps or a fine pitch offset. Check the preview and remaining headroom before applying it to several notes.

## Design a keyboard

Press **⌥F** or right-click a key to customize the grid for this tuning. Choose row height, labels and colored landmarks. **F** folds unused rows. Occupied pitches remain visible across tracks. Shift-click the keyboard to reveal neighbors in one register and **Esc** to fold them again. A dense grid such as 72 EDO becomes easier to play with a few landmarks.

Keys can show steps, labels or spelled notes. Enharmonic spellings such as C♯ and D♭ may lead to distinct pitches. Use the step number when you need an unambiguous row.

## See intervals on the roll

Press **⌥J**. Choose an anchor and a prime limit, then compare the ratios beside nearby steps. Listen to the pair before changing a note. In an unequal tuning a shift of two rows can mean different intervals depending on where the phrase begins.

![Interval map beside notes and ghost tracks](figures/intervals.png)

## Type a phrase

Press **⌥I**. Choose 19 EDO, an eighth-note unit and an empty destination. Try this short input from the editor examples.

```text
A4:2@104 C♯5 D♭5 E5:2 . | C5↑ A4:2 0,7:2@92
```

Spaces advance time. Use `.` for a rest, a comma for simultaneous notes and `|` for a visual divider. A bare integer is a step from A4 in absolute step mode. The suffix `:2` doubles the duration. The suffix `@92` sets velocity. Use `^` or `v` for an arrow. Set gate to 100% for connected notes. Listen in the mix before pressing **⌘Enter**. Replacing a selection requires choosing that destination explicitly.

![Text entry with a preview of the resulting notes](figures/typing.png)

## Draw a continuous line

Press **5** and drag a contour across the roll. The preview can turn it into separate attacks at a chosen spacing, snap those notes to a scale or follow the line with continuous pitch bends. For a fast sweep, start with a short region. Reduce the pitch change or use separate notes if a bend would exceed the available range.

![Contour converted into steps within the current scale](figures/contour.png)

## Play from the computer keyboard

Press the key left of **1** to show the performance keyboard. With the panel open, use **⌥D** for step input and **⌥A** for recording. With it closed, use **D** and **A**. Hold **Shift** for an accent. In step input, release every key to enter a chord. Backslash advances by one position without adding a note.

For regular intervals in both directions, choose **Auto** or set your own horizontal and vertical steps. Move the same shape to two starting keys to hear a transposition.

![Four-row keyboard with interval controls below the piano roll](figures/keyboard.png)

### Play a piano shape on a laptop

Press the key left of **1**. Choose **Piano · C to C** to play two overlapping piano rows. **Z** and **Q** play the root one octave apart. **S D** and **2 3** are the first pairs of black keys. Use **[** and **]** to shift by octaves. The letters describe physical positions on a QWERTY keyboard, including when you type in another language.

In 24 EDO pick **Five notes → Higher**. Play **Z X C B N** to hear the five pitches. Try **Z X** again with **Base**. The second pitch drops from 350 cents above the root to 300. Dimmed keys repeat a neighbouring degree. Click the root names to change the scale.

![Two rows of piano keys with X and Q held. The comma key shares Q's pitch.](figures/qwerty.png)

## Record with a count-in

Open **⌥M** to set the metronome, count-in and recording offset. Press **A** to record. Press **A** again or **Space** to finish the take as one undoable edit. A free performance can retain its original timing. To tighten it later, select notes and press **K**.

## Connect a MIDI keyboard

Open MIDI input and select a device. Check the key mapping and bend ranges before recording. Use separate channels for expressive input when your controller supports them. Inspect a recorded note with **H** to check pitch, pressure and brightness. Timing offsets correct a consistent delay. A smaller host buffer can help with monitoring.

Choose **In scale · C to C**. Every C plays the root. Without an octave offset, MIDI 72 plays the chosen tonic row and 60 plays it an octave lower. Click the illustrated keys to listen before applying. Tab into the keyboard once, move with the arrow keys, and press Enter to play.

![MIDI keyboard set to C to C, with D playing the 350-cent third](figures/octave.png)

| Selected pitches per octave | Which keys to play |
| --- | --- |
| Five | **C D E G A**, matching **Z X C B N** on the computer |
| Seven | All the white keys, from **C** to **B** |
| Up to twelve | Each degree has a key. Extra keys repeat the preceding pitch. |
| More than twelve | Twelve distinct degrees approximate the twelve physical semitones above the root. |

With no scale selected, the map uses the entire grid as its source. In 24 EDO this gives regular semitones. Choose **Five notes** for a microtonal subset or **One key per tuning step** to reach every row. The map limits live input to the editor range. Octave offset moves that range along the controller.

## Pitch, pressure and brightness

Select one note and press **H**. Draw a pitch bend in cents, pressure for expression or brightness for a timbre change. A pressure wave can animate a long note while the pitch stays fixed. Use the preview to hear the result. Curves follow the note when resized. Hold **⌥** while dragging its edge to preserve the timing of the bend.

![Note editor with a pressure wave and editable control points](figures/modulation.png)

A note accepts up to 64 interior points per curve. Pitch bends span ±1,200 cents, independent of fine tuning. Pressure and brightness use 0–127. External synths need to respond to the corresponding controls. Check the patch and pitch bend settings before exporting.

## Glide into a note

Select consecutive notes on one track and press **⌥H**. The gap tolerance controls which neighbors connect. Start with a short glide and increase it until the arrival feels right. If two notes start together, select one voice first. Inspect the written curves with **H**.

![Glide preview for neighboring notes in one voice](figures/glide.png)

## Tune a chord

Move the cursor into a sustained chord and press **⇧J**. Pick a sounding reference note, inspect the nearest simple ratios and listen. A smaller correction strength preserves more of the original tuning. Keep the reference unchanged so the chord has a stable center.

## Tune a phrase

Select the range and choose a reference part, such as a sustained bass. Listen for beating before and after the correction. Reduce the maximum adjustment if the lead loses the character of the original grid. An anchor track must be audible and remain outside the corrected set.

![Phrase intonation panel showing the range, reference and proposed adjustments](figures/balance.png)

## Morph between tunings

Press **⌥G**. Choose the reference step, tracks and amount over time. Try moving from a 12 EDO approximation to the native grid at the end of a phrase. Lada writes pitch motion to the notes. When you select all tracks, muted parts also receive the edits. Save a version before experimenting with a large range.

## Find repeated motifs

Press **⌥R** to look for repetitions within a track. On the first track in Warm Current, return to the start, clear the selection and search. Select the fourth note in every matching phrase including the original. Press **⌥↑** to change all those turns by one row. **⌥L** loops the selection and **Esc** returns to the previous cursor position.

## Vary a motif

Select a single line and press **⇧G**. Pin notes you want to keep, choose a variation strength and compare the results. Keep a strong first note fixed if the contour is getting lost. Place the result in free bars to hear it as a reply or replace the selection in place.

## Add a second voice

Select one note per onset and press **⇧H**. Listen to the candidates above and below the melody. Change the interval palette or relax the scale constraint if the voice has nowhere to go. A separate destination track lets you hear the two lines in different registers and timbres.

## Arrange sections

Press **⇧F**. A section spans whole bars across the project. Set the first bar, length, insert position and number of copies. Try transposing a copy by a single step and changing just its final note. Review the loop bounds, markers and tempo map after a structural edit.

## Shape the tempo

Click **BPM** or press **⌥T**. Add a tempo event or define a ramp with start, end and spacing. Fewer events often make a short ritardando easier to edit. The piano roll still measures musical time in ticks. MIDI export includes tempo events. In Lada Roll, host transport settings can change the playback timing.

![Tempo map with a graph and editable positions](figures/tempo.png)

## Choose a sound

Press **⇧I**. Try the same passage on a sustained patch and a short pluck. The sustained sound makes beating easier to hear. The pluck exposes gaps and uneven attacks. Search by family or name, move with the arrow keys and audition in the mix. The [instrument library](ACOUSTIC.md) lists the sources and limits of the recorded sounds.

![Acoustic instrument browser with range and source information](figures/acoustic.png)

## Save a personal preset

Open **My instruments** to name and tag the current sound. A saved instrument keeps the tone and sample mapping. Track notes, mix levels and automation stay in the project. Audition a preset against the part before applying. Archive sounds to hide them from the main list.

![Personal sound library with the current instrument and reusable presets](figures/my-instruments.png)

## Tune the partials

Open **⇧T** on a synthesized patch. Adjust brightness, attack, release, width and vibrato. Increase partial tuning to pull the sound’s upper partials toward rows of the current grid. Listen on a held chord and compare against a pure sine. Switching grids can affect both the pitches and the spectrum when this control is active.

![Instrument spectrum and partial tuning controls](figures/tone-grid.png)

## Build an instrument from WAV

Open **Sound** and choose a WAV file containing isolated notes you have permission to use. For one sample, check the root pitch and loop setting. For several notes, open the split view, adjust the silence threshold, listen to each detected region and correct its root frequency. Use distinct roots, up to 16 zones on a track. Save the result to your personal library.

![A recording split into five zones with the center note selected](figures/register-sheet.png)

## Transcribe a single voice

Start with a clean monophonic recording. Choose a short range and inspect the detected onsets, pitch and velocity. Raise the minimum duration if vibrato splits a sustained note. For two attacks that snap to the same point, try a finer grid or retain the original timing. Preview on a new track before replacing a part.

## Mix the tracks

Open **⇧M** or click the speaker. Balance the track levels, pan and effects. Compare at the same passage and check the master meter. An isolated track can sound impressive and still mask a second voice. Use **M** and **S** on the track strip to identify the overlap before changing the notes.

![Mixer with individual channels and output meters](figures/mixer.png)

## Shape a track over time

Press **⇧A** to switch between velocity, dynamics and pan in the lower lane. Velocity controls the onset of an individual note. Dynamics and pan automation affect the track as time passes. Draw a gradual fade across the answer, then listen across the boundary of the loop.

## Play an external synth

1. Choose **MPE output to DAW** in the project menu and click **Create output**.
2. Select **Lada MPE** in the receiving DAW. Enable the lower MPE zone with master channel 1, per-note pitch bend ±48 semitones and master bend ±2. Start the receiver in 12 EDO at A4 = 440 Hz.
3. Pick one track and range. Set local monitoring to the other parts to avoid doubling. Muted parts can still be sent explicitly.
4. Start recording at the receiver and press **Send**. Adjust output timing from −10 to +50 ms if necessary.

![CoreMIDI output panel with the selected track and send range](figures/daw.png)

This route carries up to 14 simultaneous notes. For a synth hosted in FL Studio, see [Lada Roll](FL-STUDIO.md).

## Save a portable project

The editor autosaves to `~/Library/Application Support/Lada` by default. Named versions let you return to an earlier idea, and the workspace retains up to 80 undo steps. **⌘S** writes an independent `.lada` copy with the score, mix and imported samples. Resave the copy after later edits. Factory sounds use stable IDs.

A standalone project and an FL Studio instance have separate storage. Use a portable file to move a score. Keep the DAW project as well to retain the hosted instrument.

## Export audio

Press **⇧⌘E**. A full mix follows mute and solo. A single-track render isolates that track. WAV is stereo 48 kHz, 24-bit PCM. The normal mix includes a three-second effects tail. For a loop, select the exact region and use **One seamless loop of the region**. Listen across the join.

![WAV export with track, range, loop and loudness choices](figures/master.png)

For stems choose a new folder. Each part with notes in the region gets an aligned file, including muted tracks. Stems use unity track volume, centered pan and dry effects so that you can mix again in the DAW. To deliver a level-matched mix, enable WAV loudness, specify integrated LUFS and a true-peak ceiling, then review the measurement.

## Export MIDI, MPE or Scala

| Destination | Choose | Check at the receiver |
| --- | --- | --- |
| Standard multichannel synth | MIDI | Pitch bend and RPN bend range |
| Separate instruments in a DAW | MIDI per track | Align file starts and isolate the receiving ports |
| Expressive synth | MPE per track | Lower zone, master channel 1, per-note ±48 |
| Play the current scale on a synth | C to C keys | Load the stand-alone .tun and play the synth directly |
| Transfer a score to a synth | Tuned MIDI | Match each MIDI file with its .tun or its .scl and .kbm pair |
| Exact sound for a collaborator | WAV | Sample rate and loop length |

A MIDI channel shares one pitch bend. Expressive notes may each need a separate channel. Standard MIDI export can use up to 15 melodic channels. If it runs out, split tracks or render WAV. MIDI carries a performance and approximate program choices. The receiver supplies its own sound.

### Play a scale in Omnisphere

1. Pick a root and a scale in Lada. For a first try in 24 EDO use **Five notes**. The unrestricted 24 EDO grid puts ordinary semitones under the twelve keys.
2. In **Export → C to C keys**, click the keys to hear the tuning. Save the **.tun** file. MIDI 72 plays the root, MIDI 60 plays it one octave down. The file maps all 128 keys, including the ones beyond Lada's recording range.
3. In Omnisphere 3, put the file in the **User** folder under **STEAM/Omnisphere/Settings Library/Presets/Tuning File**. Create the User folder if needed. Choose the file from **Main → Scale**. See [Spectrasonics' instructions](https://www.spectrasonics.net/support/knowledgebase/article/how+to+add+scales+into+omnisphere+3/54/19).
4. Play directly into the synth at its default 440 Hz reference. For Lada Roll or ordinary Lada MIDI, return to standard 12 EDO so the pitch bends apply the tuning just once.

![C to C export with the D key playing a 350-cent interval in 24 EDO](figures/tun.png)

Check the pitch on a plain patch. With the **Higher** set in 24 EDO, root 0 and A4 at 440 Hz, MIDI 60 plays 220 Hz and MIDI 62 plays about 269.29 Hz. Compare these with the readout in Lada. If both are transposed, check the synth's root and octave. If only the interval is wrong, check which scale the current part has loaded.

### Transfer a melody to a synth

Choose **Export → Tuned MIDI**. Put all MIDI files at the same time in the DAW. Give each a separate instrument. For **Map 01** MIDI, load **Map 01.tun** or the matching **Map 01.scl** and **Map 01.kbm** pair. Pick a sound. The map already includes your project's reference pitch. Keep channels separate for fine offsets and pitch curves, which use pitch bend and RPN 0.

The bundle uses pitches in the score, including notes outside the current scale. A part with more pitches than fit on one keyboard may span several maps. Play all its files together. Each part keeps the tempo and markers, including muted tracks. Check the recorded keys and their base frequencies in **mapping.json**. Spare .tun keys beyond the editor range repeat the nearest limit.

For a quick check, play the keys listed in the bundle's **README.txt** through a tuner. Center the wheel and turn off vibrato. Lada picks a reference from the actual part and, when possible, another key that helps you hear a difference from 12 EDO.

## Work with a music agent

Use [the agent guide](AGENT.md) to set a brief, select a region and compare alternate takes. A client with direct edit access can change the shared workspace. Use review mode when you want to decide what enters the score. The [MCP reference](MCP.md) includes a complete example in a fresh workspace.

## Project limits

One project shares one grid, time signature and tempo map. It holds 1–32 melodic tracks, 1–512 bars of 1/4 to 16/4, up to 50,000 notes and 128 simultaneous voices. Tempo ranges from 20 to 400 BPM with up to 4,096 changes. Reference A4 ranges from 380 to 500 Hz. Notes span five octaves below the reference and four above. Imported PCM has a combined limit of 128 MiB.
