#pragma once
#include <cstddef>
#include <cstdint>

extern "C" {
struct LRControl;
struct LRAudio;
struct LRClock {
    double rate, bpm, ppq;
    int32_t playing, reset, tone, bypass, offline;
};
struct LRInput {
    int32_t offset, id, key, velocity;
};
using LRSink = void (*)(void *, uint32_t, uint8_t, uint8_t, uint8_t, uint8_t);
LRControl *lr_new(LRAudio **, const char *);
void lr_drop(LRControl *, LRAudio *);
void lr_free(char *);
char *lr_html();
char *lr_rpc(LRControl *, const char *, bool *);
void lr_cancel_entry(LRControl *);
char *lr_save(LRControl *);
bool lr_load(LRControl *, const uint8_t *, size_t);
bool lr_process(LRAudio *, const LRClock *, float *, float *, size_t, const LRInput *, size_t, void *,
                LRSink, uint32_t);
void lr_return(LRAudio *, float *, float *, size_t, double);
void lr_rate(LRControl *, double);
void lr_finish_mix(LRAudio *,float *,float *,size_t);
void lr_measure(LRAudio *, const float *, const float *, size_t, double, bool);
}
