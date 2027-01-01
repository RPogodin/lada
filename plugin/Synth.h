#pragma once
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
typedef struct LSControl LSControl;
typedef struct LSAudio LSAudio;
typedef struct {
    uint32_t offset;
    uint16_t kind;
    uint16_t channel;
    uint32_t key;
    int32_t id;
    double value;
    double tuning;
} LSEvent;

LSControl *ls_new(bool rift, LSAudio **);
bool ls_follow(LSControl *);
void ls_drop(LSControl *, LSAudio *);
void ls_free(char *);
char *ls_describe(const LSControl *);
char *ls_rpc(LSControl *, const char *request);
char *ls_state(const LSControl *);
char *ls_sound(const LSControl *);
bool ls_open_sound(LSControl *, const uint8_t *, size_t);
bool ls_load(LSControl *, const uint8_t *, size_t);
char *ls_table(const uint8_t *, size_t len, size_t cycle);
char *ls_imprint(const uint8_t *, size_t len);
bool ls_param(const LSControl *, uint32_t, double);
double ls_get(const LSControl *, uint32_t);
void ls_disconnect(LSControl *);
void ls_quiet(LSControl *);
bool ls_process(LSAudio *, double rate, double bpm, bool reset, bool offline, const LSEvent *, size_t count,
                float *left, float *right, size_t frames);
#ifdef __cplusplus
}
static_assert(sizeof(LSEvent) == 32);
#endif
