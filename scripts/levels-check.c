/* Independent check of a canonical Lada stereo PCM24 WAV, with libebur128.
 * For QA only. The editor and server do not link this library. */
#include <ebur128.h>
#include <math.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>

static unsigned read_le(const uint8_t *p, int n) {
    unsigned v = 0;
    for (int i = n - 1; i >= 0; --i) v = (v << 8) | p[i];
    return v;
}

int main(int argc, char **argv) {
    if (argc != 2) return 1;
    FILE *f = fopen(argv[1], "rb");
    if (!f) return 2;
    uint8_t h[44];
    if (fread(h, 1, 44, f) != 44 || memcmp(h, "RIFF", 4) ||
        memcmp(h + 8, "WAVEfmt ", 8) || read_le(h + 20, 2) != 1 ||
        read_le(h + 22, 2) != 2 || read_le(h + 24, 4) != 48000 ||
        read_le(h + 34, 2) != 24 || memcmp(h + 36, "data", 4))
        return 3;
    ebur128_state *m = ebur128_init(2, 48000, EBUR128_MODE_I | EBUR128_MODE_S | EBUR128_MODE_TRUE_PEAK);
    if (!m) return 4;
    unsigned count = 0;
    double imax = -INFINITY, smax = -INFINITY, val, peak = 0.0, tp = 0.0;
    for (;;) {
        uint8_t block[480*6];
        float stereo[480*2];
        size_t n = fread(block, 6, 480, f);
        if (!n) break;
        for (size_t i = 0; i < n*2; ++i) {
            int v = read_le(block + i*3, 3);
            if (v >= 8388608) v -= 16777216;
            stereo[i] = v/8388608.0f;
        }
        if (ebur128_add_frames_float(m, stereo, n)) return 5;
        count += n;
        if (n == 480 && count >= 19200 && !ebur128_loudness_momentary(m, &val)) imax = fmax(imax, val);
        if (n == 480 && count >= 144000 && !ebur128_loudness_shortterm(m, &val)) smax = fmax(smax, val);
    }
    if (count*6 != read_le(h+40, 4)) return 6;
    for (int k = 0; k < 2; ++k) {
        if (ebur128_sample_peak(m, k, &val)) return 7;
        peak = fmax(peak, val);
        if (ebur128_true_peak(m, k, &val)) return 8;
        tp = fmax(tp, val);
    }
    if (ebur128_loudness_global(m, &val) || !isfinite(val)) return 9;
    printf("{\"frames\":%u,\"integrated_lufs\":%.7f,\"momentary_max_lufs\":%.7f,"
           "\"short_term_max_lufs\":%.7f,\"peak_dbfs\":%.7f,\"true_peak_dbtp\":%.7f}\n",
           count, val, imax, smax, 20.*log10(peak), 20.*log10(tp));
    ebur128_destroy(&m);
    fclose(f);
    return 0;
}
