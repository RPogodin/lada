#pragma once
#include <stdint.h>
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct {
    uint32_t offset;
    uint8_t status, key, value, reserved;
} LTHEvent;
typedef struct {
    char *(*request)(void **, const char *);
    void (*releaseText)(char *);
    void (*destroy)(void *);
    int (*render)(void *, uint64_t, double, double, double, const LTHEvent *, size_t, float *, float *,
                  uint32_t, double);
} LTHApi;
const LTHApi *lada_track_api(void);
void lr_tracks(const LTHApi *);
#ifdef __cplusplus
}
#endif
