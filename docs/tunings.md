# Tunings and pitch

Click the tuning button above the piano roll. Pick a preset or enter any integer from **2 to 600** in the custom field. The same choices are available in [Lada Roll](FL-STUDIO.md). Step zero is A4 and the reference defaults to 440 Hz. Change that reference in project settings.

## Equal divisions of the octave

In an N-EDO project, one row is `1200 / N` cents. A fine adjustment adds cents to the row pitch. Frequency in hertz follows this formula.

```text
frequency = reference_hz × 2^(step / N + fine_cents / 1200)
```

| Grid | Cents per step | A useful first comparison |
| --- | ---: | --- |
| 5 EDO | 240.00 | Five wide steps, each the same size |
| 7 EDO | 171.43 | A seven-note cycle with equal spacing |
| 9 EDO | 133.33 | Three steps give a 400-cent third |
| 12 EDO | 100.00 | Familiar semitones and a 700-cent fifth |
| 19 EDO | 63.16 | Five steps give a 315.79-cent minor third |
| 24 EDO | 50.00 | Odd rows lie halfway between 12 EDO pitches |
| 31 EDO | 38.71 | Ten steps give a 387.10-cent major third |
| 53 EDO | 22.64 | 31 steps give a 701.89-cent fifth |

In **24 EDO**, alternate row 0 with row 1 above a steady A4. Then move the second note to row 2. At 440 Hz the first three pitches are 440.000, 452.893 and 466.164 Hz. Use **⌥↑** to move exactly one row even on a folded keyboard. See [the editor guide](EDITOR.md#choose-a-tuning) for the retuning options.

## Unequal grids

Every preset repeats at an octave of 2/1. The cents display in the picker gives the actual intervals above the reference. For these grids, the `edo` field in a project is the number of rows per octave. The `temperament` field selects the interval table.

| Preset | Rows | Construction |
| --- | ---: | --- |
| Just major | 7 | 1/1, 9/8, 5/4, 4/3, 3/2, 5/3, 15/8 |
| Pythagorean | 7 | 1/1, 9/8, 81/64, 4/3, 3/2, 27/16, 243/128 |
| ¼-comma meantone | 12 | Chain from −3 to +8 fifths of size ⁴√5, reduced into one octave |
| Slendro | 5 | 0, 252, 490, 731, 967 cents scaled by 1200/1220 |
| Pelog | 7 | 0, 141, 282, 554, 694, 809, 981 cents scaled by 1200/1227 |

The Slendro and Pelog presets use the [1972 measurements of the Kanjutmesem gamelan](https://eamusic.dartmouth.edu/~larry/published_articles/emi_tuning_chart.pdf). Ensembles have individual tunings. These two examples normalize the measured periods so the editor can repeat the pattern every 1,200 cents. The sampled instruments do not replicate that ensemble.

## Import an octave scale

Open a Scala `.scl` file to **compare** its intervals with the project grid. Check the deviations in cents before applying a scale mask. The source must ascend from 1/1 and end at 2/1 or 1,200 cents. Intermediate ratios are mapped onto available rows. The [Scala file format](https://www.huygens-fokker.org/scala/scl_format.html) also permits other periods, which Lada cannot represent as repeating octaves.

## How the quick list was selected

The original 20 grids above 12 EDO came from a count of explicitly labeled examples on the Xenharmonic Wiki [Listen page](https://en.xen.wiki/w/Listen). The 27 December 2026 text snapshot contained 658 lines. We counted rows 57–566, starting at zero, under Compilations, Artists and Other. Each row could contribute once to each N above 12. The search was case-insensitive.

```text
\b(\d+)[ \-‑–]?(?:edo|tet|et)\b
```

The [count table](edo-counts.csv) includes source line numbers. Ties favor the smaller error from a pure 3/2 fifth and then the lower division count. In order, the selected grids were **17, 19, 31, 22, 24, 15, 23, 41, 72, 14, 16, 18, 26, 21, 20, 13, 159, 29, 27 and 53**. Explicit labels miss verbal descriptions such as “quarter tones”. This sample measures mentions in one catalog. It cannot establish global popularity or streaming figures. The four additional buttons for 5, 7, 9 and 12 EDO sit alongside the original selection.
