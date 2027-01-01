# Listening and design

## Why start with five notes?

A producer can hear what one interval contributes by holding the root, register, rhythm and instrument constant. In 24 EDO, compare **Base** and **Higher**. Only the second sound moves, from 300 to 350 cents above the root. The changed mark in the editor shows where to listen.

| Choice | Target intervals above the root | Rows in 24 EDO |
| --- | --- | --- |
| Base | 0, 300, 500, 700, 1,000 cents | 0, 6, 10, 14, 20 |
| Higher | 0, 350, 500, 700, 1,000 cents | 0, 7, 10, 14, 20 |
| Lower | 1/1, 7/6, 4/3, 3/2, 7/4 | 0, 5, 10, 14, 19 |

The first set follows the minor pentatonic pattern. The second introduces a neutral third. The third uses two intervals involving the seventh harmonic. These are starting points we chose for Lada. The [projection code](../src/five.rs) converts the targets to real rows, reserving room for each later pitch. A coarse grid can move an interval a long way from its target. The screen reports the actual distances in cents, rounded for display. In unequal tunings those distances also depend on the root.

## What informed the design

- McBride, Passmore and Tlusty studied 896 octave scales from 73 societies. Many clustered near five or seven roughly even divisions. This motivated a small set with room between pitches. The distribution describes the collection and cannot tell us what a particular listener will like. [PLOS ONE, 2023](https://doi.org/10.1371/journal.pone.0284851)
- Pelofi and Farbood tested how listeners learn new musical patterns in artificial scales. Asymmetry helped learning under the study conditions. We kept distinctive differences between steps where the grid allows them. Their study did not evaluate these presets. [PNAS, 2021](https://doi.org/10.1073/pnas.2014725118)
- In experiments on interval discrimination, familiar tonal contexts gave participants an advantage over hearing intervals without a tonal context. Lada starts with the same root for each demonstration. This is a practical listening aid, and the experiment did not measure songwriting success. [Frontiers in Psychology, 2017](https://doi.org/10.3389/fpsyg.2017.01753)
- Marjieh, Harrison and colleagues found that timbre can affect consonance judgments. This is one reason to hear a pitch set through the actual synth. Their chord ratings do not rank five-note melodies. [Nature Communications, 2024](https://doi.org/10.1038/s41467-024-45812-z)

## What should stay familiar?

[Dowling's experiments on scale and contour](https://bpb-us-e2.wpmucdn.com/labs.utdallas.edu/dist/f/100/files/2021/03/1978-2.pdf) examined how listeners recognized melodies after pitch changes. [Work on rhythm contour](https://pubmed.ncbi.nlm.nih.gov/36991289/) found that relative durations also affected short-term recognition. Both findings concern listening and memory. Whether a listener prefers a variation is a separate question.

The **Phrase variations** command keeps all attacks, durations and expressive controls. It checks the direction of neighbouring steps and their sounding onsets, including the first bend value. It skips a move that would reverse a rise or fall or turn it into a repeated pitch. It leaves overlapping notes on the same track untouched. The comparison can include the surrounding mix.

We use two editable regions of the octave, from the nearest row to 7/6 through the nearest to 400 cents, and from 7/4 through 9/5, plus the third and seventh rows of the available templates. This includes the distinct 6/5 and 5/4 approximations in 53 EDO. The 100-cent maximum move, one beat of listening context and these interval ranges are design choices. They provide a starting point for comparison.

## Which note should change?

A [pooled analysis of 12 frequency discrimination studies](https://doi.org/10.1016/j.heares.2012.07.004) found that tone duration affects the size of a detectable pitch difference. The experiments used pure tones. A busy mix, an instrument's envelope and expressive bends make a melody a different listening task.

**One note** keeps the listening passage intact. Lada suggests a note that can move on the grid, falling back to a note that can take a pitch approach. Within a group it favours a longer duration at the playback tempo, then a stronger attack, then a later occurrence. This last choice leaves the opening intact when the same figure repeats. These are editing defaults. The arrows let the player choose any other eligible note.

## Why change a repeated note?

The [neighbour tone](https://milnepublishing.geneseo.edu/fundamentals-function-form/chapter/15-nonharmonic-tones/) leaves a pitch and returns to it. [Bharucha](https://doi.org/10.2307/40286176) describes how closeness in pitch and the order of tones affect the sense of melodic resolution. [Laden](https://doi.org/10.2307/40285651) found that relative durations can strengthen or weaken this effect in short melodies. Those experiments did not establish an ideal microtonal interval.

**Neighbor tone** is a listening experiment. Select three consecutive repeats. Only the middle attack moves. Lada aims for 50 cents on the current grid and rejects moves over 100 cents. It tries the upper pitch first, then the lower one if the upper move is unavailable. Following a bass limits the move to the upper side. The return lasts at least as long as the excursion. Within a longer run, the default favours a shorter middle note, then a softer one. The 60 ms minimum note, 100 ms maximum gap and movement limits are editing choices. Use **Loop** and **A/B** to judge the result on your patch.

## Why hear the answer in its new position?

[Taher, Hasegawa and McAdams (2018)](https://www.mcgill.ca/mpcl/files/mpcl/taher_2018_muspercept.pdf) studied how musicians recognized motivic variations in different contexts. Recognition depended in part on contrasts and the predictability of the surrounding material. Their experiments used one work and did not test microtonal production or listener preference.

**Insert after** keeps the original rhythm and lets you hear the variation where it will actually play. Compare it in isolation, then switch on **In mix**. Listen for what changes when the bass moves during the answer. The choice to keep the notes and the accompaniment separate is an editing decision.

## Which pitch might follow?

[Schellenberg and colleagues (2002)](https://www.brainmusic.org/EducationalActivitiesFolder/Schellenberg_melody2002.pdf) found that listeners often expected a pitch near the previous one. Older participants also anticipated a change of direction after large leaps. [Pearce and Wiggins (2006)](https://www.marcus-pearce.com/assets/papers/PearceWigginsMP06.pdf) explored how learned patterns and musical context can explain such expectations. Neither study establishes a universal ranking of endings in different tunings.

**Next note** offers contrasting continuations. After a leap of at least 500 cents it tries the opposite direction first. The search stays within the selected scale and favours nearby pitches, familiar degrees and intervals that fit the notes sounding on other tracks. **Color** looks for a degree at least 20 cents from the closest semitone relative to the tonic. These thresholds are editing defaults chosen for Lada. Listen to the alternatives over the same backing to decide whether to confirm or break the pattern.

A [passing tone](https://milnepublishing.geneseo.edu/fundamentals-function-form/chapter/15-nonharmonic-tones/) connects pitches by moving in the same direction on both sides. **Between** borrows that contour for a short gap. Lada listens from the release of the first pitch to the attack of the next. It looks for a legal row with two moves of 20 to 300 cents each and favours a point near the middle. These bounds are design choices for a short, audible gesture. There is no assumption that the endpoints are chord tones.

## Why play the scale before drawing?

In [a recognition study with pianists](https://pubmed.ncbi.nlm.nih.gov/27027544/), participants learned melodies by playing or listening and later heard them with or without a changed pitch. Their responses to a pitch change depended on how they learned the melody. The experiment concerned familiar tonal expectations. It did not test a microtonal keyboard.

**Five notes** lets you compare the same gesture before writing anything. A number key changes the scale silently. The six keys follow the same fingering when you start drawing.

Two precedents for keeping a spontaneous idea are [Capture MIDI in Ableton Live](https://help.ableton.com/hc/en-us/articles/360000776450-Capture-MIDI) and [Dump score log in FL Studio](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm). Lada keeps button positions and timing inside this panel. That makes it possible to play a figure once and hear the same attacks and releases on another scale. The 16-keypress limit and two-second pause before the next idea are interface choices. No microphone or background MIDI history is involved.

## Why alternate versions?

In [Diana Deutsch's pitch memory experiments](https://deutsch.ucsd.edu/psychology/pages.php?i=209), hearing other tones during a delay could make two test tones harder to compare. [A later study](https://doi.org/10.1250/ast.25.457) examined how clearly the intervening sounds conveyed pitch. These were recognition tasks with single tones. They cannot tell us which change a listener would prefer in a song.

Try a short selection with **Loop** and **A/B**. Compare one change in isolation, then turn on **In mix**. Each pair uses the same range and backing. If the change is easy to hear alone but disappears in the mix, try a different register or leave the original in place.

## When the bass changes

[Emily Schwitzgebel and Christopher Wm. White](https://doi.org/10.1525/mp.2021.39.1.41) asked musicians how chord progressions could end. Bass motion and chord tones both influenced their ratings. The effect varied across progressions. Their study concerned tonal harmony. It offers no rule for choosing the most appealing microtonal interval.

**Follow bass** lets the musician name the reference track. For each eligible melody note Lada looks for one sustained lower note that covers it. It checks pitch at both ends and every bend point inside that time span. The nearest grid row to the held pitch supplies the reference. On unequal grids Lada recalculates the intervals at each distinct reference. It keeps the original fine offsets, timing and contours when moving notes.

A shift can collide with the next written pitch while two adjacent shifts preserve the line. Lada compares the two possibilities at each note and keeps the largest set of changes that preserves each distinct rise and fall, including the actual attack with fine tuning and bends. When two sets move the same number of notes, the earlier possible change wins. This choice is a way to make the comparison repeatable.

## What happens at the start of one note?

Brief pitch motion can change the perceived intonation of a sung tone. Listeners took both the pitch over time and the surrounding notes into account in [three experiments by Pfordresher and Larrouy-Maestri](https://doi.org/10.1037/xhp0000550). [Yamamoto and colleagues](https://archives.ismir.net/ismir2022/paper/000046.pdf) found upward scoops frequently in their annotated sample of J-pop performances. These findings motivated an option to audition one gesture in context. Their experiments do not establish an ideal bend for a synthesizer.

**Pitch approach** starts below the note after a rest or repetition. Across a gap of up to 100 ms it uses the preceding single note's release pitch, including fine tuning and bends. It moves from that side by at most half the interval, capped at 50 cents. This leaves space between a close pair of pitches. If the remaining movement would be under 5 cents, Lada skips it.

We chose a minimum length of 120 ms and a curve that settles within the first quarter of the note, up to 100 ms. The editor places five editable points using the tempo map. The plug-in uses the host tempo when the comparison opens. Like any bend, the committed curve stretches with the note if the tempo later changes. Listen to the approach both alone and with the other voices.

## What stays under the fingers?

[A study of isomorphic pitch layouts](https://www.mdpi.com/2076-3417/8/12/2514) found better transfer to a new task for musicians, with mixed results for non-musicians. [A related experiment](https://www.mdpi.com/2076-3417/7/12/1218) looked at the adjacency of scale notes and performance accuracy. These studies used different instruments. Lada keeps its regular interval layouts and also offers an optional familiar piano shape.

In **C to C** the root always lands on C. The same scale size keeps its fingering when the root moves. The five- and seven-degree shapes favour white keys. For a selected scale longer than twelve degrees, fix the root and choose eleven more distinct, ascending degrees that minimise total squared cent error relative to the physical semitones. This can leave out a musically valuable pitch. Select a smaller scale containing that pitch or use consecutive steps to reach it.

## Can the synth play the interval?

The **Test** button offers a quick check with a steady, single-pitch sound. The target comes from the current tuning. The detector receives only the audio returned by the instrument and its sample rate. It estimates each pitch separately so an incorrect bend setting can be heard and measured.

The [McLeod and Wyvill pitch method](https://quod.lib.umich.edu/cgi/p/pod/dod-idx/smarter-way-to-find-pitch.pdf?c=icmc%3Bidno%3Dbbp2372.2005.107%3Bformat%3Dpdf#page=3) uses normalized periodicity peaks to estimate pitch and clarity. A strong harmonic can still produce an octave error. Lada reuses its transcription detector on nine positions within a 240 ms slice of each tone. If the usual 48 ms windows give no clear answer, it tries 96 ms windows for notes below 50 Hz. This gives the detector more than two full cycles at 25 Hz. It checks the candidate against the spectrum and rejects weak, unstable or conflicting readings. The spectral check uses a Blackman window for fewer than 24 cycles and a Hann window otherwise.

Those thresholds are engineering choices. The estimate works best for a clear fundamental around A4. Detuned layers, fades, very low bass, effects and a long release can defeat it. The displayed difference in cents compares intervals. Both notes can be shifted by an octave and still yield the intended interval, so check the two frequencies as well.

## Why separate pitch from sound?

Follow one pitch with your eyes while changing the volume of two overlapping notes. A free brush makes a bend easy to draw, but a second vertical gesture can accidentally change the melody. In Continuum Roll the pitch outline stays visible when a sound parameter is raised. Only one parameter is editable on Z at a time. Closing it restores pitch editing. We kept both views on the same notes so either pass can come first.

Per-note curves in [Bitwig](https://www.bitwig.com/userguide/latest/working_with_note_events/) and [Live](https://www.ableton.com/en/manual/editing-mpe/) informed the choice to keep gestures attached across cuts and stretches. [Procreate's pressure and smoothing controls](https://help.procreate.com/articles/tIdR13-apple-pencil-pressure-and-smoothing) informed the separate brush smoothing and optional pen pressure settings. The coordinate dialog and point editor offer alternatives to dragging, following [W3C guidance on dragging movements](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements).

The 20-cent unison window and 22-cent maximum bass adjustment are engine defaults chosen for listening tests. They do not predict what a listener will perceive. To compare, duplicate a passage, turn unison balance off on one copy and listen at the same monitor level. Try clean and detuned patches. Phase and envelope differences still matter. The best setting for a bass may flatten an intentional beating texture on a pad.

A plug-in may expose automation or a limited set of MIDI controller assignments. [Steinberg's VST3 communication notes](https://steinbergmedia.github.io/vst3_dev_portal/pages/FAQ/Communication.html) describe how these controls reach the processor. A shared stereo return cannot recover individual voices. Lada explicitly offers a per-channel MIDI path when the receiver supports it.

## Can you draw how a note feels?

In [the EXODUS team's account of Musical Analogs](https://schedule.gdconf.com/session/from-vacuum-to-virtuosity-exodus-musical-analog-system/920577), an action in the game helps shape the score. That prompted a smaller question for Lada. What can one key do if you tap it, hold it, lean into it and release it? [Synplant's manual](https://soniccharge.com/public/Synplant%20User%20Guide.pdf?dl=20240830T095912&inline=#page=4) is another example of searching by ear. In Rift you can retrace a particular change. The same five points and travel time describe every new note. A short note may be over before the second material arrives.

Try these comparisons on your own keyboard.

- **Split a note by time.** [The Erlangen introduction to timbre](https://www.audiolabs-erlangen.de/resources/MIR/FMP/C1/C1S3_Timbre.html) illustrates how much the attack contributes to recognition. In Rift, borrow the start of **Reactor** for **Star Chart**. The first two points move with the hit. **Similar sounds** compares modelled partial energies at five times on two pitches. Searching by attack holds the later controls constant. Rankings are listening suggestions, with no learned user profile.
- **Keep pitch under the fingers.** A stable, centred fundamental carries the tuning. The plucked material lets upper modes drift in pairs, inspired by [two planes of string motion](https://quod.lib.umich.edu/cgi/p/pod/dod-idx/parameter-estimation-for-dual-polarization-plucked-string.pdf?c=icmc&format=pdf&idno=bbp2372.2001.009#page=1). Brass gains upper partials with pressure, a response motivated by [measurements of brassiness](https://pubmed.ncbi.nlm.nih.gov/22280689/). The lead uses a [piecewise linear phase map](https://mural.maynoothuniversity.ie/id/eprint/4096/). Rift derives partial magnitudes from it and fades each mode before Nyquist.
- **Play the ring of an object.** [Ren, Yeh and Lin](https://gamma-web.iacs.umd.edu/AUDIO_MATERIAL/examplebasedsoundsynthesis.pdf#page=5) estimate frequencies and damping from examples. Rift tracks a few persistent peaks across overlapping analysis windows and fits a slope to each log amplitude. It stores relative intervals so the keyboard can transpose the result. Compare **Crystal Rim** with **Key Orbit** on the same note, then borrow just the attack. The four Objects presets were tuned by ear using profiles derived from original sound effects generated with Sound.
- **Use articulation as a control.** [A DAFx study of violin playing styles](https://dafx.de/paper-archive/2017/papers/DAFx17_paper_60.pdf#page=2) treats onset spacing, note lengths and energy as measurable aspects of a performance. Rift’s Charge makes a different, causal choice for live playing. Fast repeat attacks brighten a band of existing modes and shorten the release. Chord tones share one attack and a pause cools the instrument. The time constants and spectral curves are listening choices for Rift.
- **Design for a second playback system.** The bass adds a small cluster of consecutive, key-tracking harmonics when the fundamental is low. [Harmonic weighting for virtual bass](https://aes.org/publications/elibrary-page/?id=18242) informed the attention to phase and register. Compare **Underpass** on full-range monitors and a small mono speaker. A useful test is whether the shape of the bass line survives when the bottom octave disappears.

**Space** responds to the pitches in the last six attacks. A small resonator bank shares energy when partials line up, inspired by [parallel filters for sympathetic string vibration](https://home.mit.bme.hu/~bank/publist/dafx08ped.pdf). A slow chord and six quick taps leave different trails. Turn Space down to compare the dry note. These are original synthesis designs. The instrument includes no audio from the game.

## How to check it in your track

1. Choose one patch and a comfortable root. Listen to the available sets with the host transport stopped.
2. Enter a short line. Select one occurrence of the second sound. Open **Variations** and switch between **Original** and the alternative. Keep timing, velocity and register the same.
3. Listen with the bass, then alone. Try an exposed long note and a short passing note. Save both versions if you prefer different choices in different parts of the song.

Automated tests cover pitch projection, playback timing and undo. To evaluate ease of use, compare the time until a new player deliberately places a microtonal note, the number of corrections and whether they can reproduce the choice after leaving the guide. No user study or chart prediction is implied.
