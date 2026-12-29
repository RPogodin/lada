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

## How to check it in your track

1. Choose one patch and a comfortable root. Listen to the available sets with the host transport stopped.
2. Enter a short line. Duplicate it and change only one occurrence of the second sound to the other version. Keep timing, velocity and register the same.
3. Listen with the bass, then alone. Try an exposed long note and a short passing note. Save both versions if you prefer different choices in different parts of the song.

Automated tests cover pitch projection, playback timing and undo. To evaluate ease of use, compare the time until a new player deliberately places a microtonal note, the number of corrections and whether they can reproduce the choice after leaving the guide. No user study or chart prediction is implied.
