// UI work is serialized by the editor. The render path never waits for a
// plug-in editor or a preset snapshot. Neither interface accepts code paths.
#include "TrackHost.h"
#include "Instrument.hpp"
#include <cstring>
namespace Lada::Instruments {
NSArray *catalog();
std::unique_ptr<Hosted> create();
} // namespace Lada::Instruments
namespace {
using namespace Lada;
struct Slot {
    std::unique_ptr<Hosted> instrument;
    std::atomic<bool> control{false}, audio{false};
    uint64_t owner = 0;
    uint8_t notes[16][128]{};
    void releaseNotes() {
        for (int ch = 0; ch < 16; ch++)
            for (int key = 0; key < 128; key++) {
                if (notes[ch][key])
                    instrument->midi(0, 0x80 | ch, key, 0);
                notes[ch][key] = 0;
            }
    }
    struct Guard {
        Slot &slot;
        explicit Guard(Slot &s) : slot(s) {
            slot.control = true;
            while (slot.audio.load())
                std::this_thread::yield();
        }
        ~Guard() { slot.control = false; }
    };
};
NSDictionary *failure(NSString *reason) {
    return @{@"error" : reason ?: LadaLabel(@"Instrument unavailable", @"Инструмент недоступен")};
}
NSDictionary *requestOnUI(void **ptr, NSDictionary *a) {
    NSString *op = a[@"op"];
    if (![op isKindOfClass:NSString.class])
        return failure(nil);
    if ([op isEqual:@"list"]) {
        auto items = [units() arrayByAddingObjectsFromArray:Instruments::catalog()];
        return @{@"list" : items};
    }
    auto slot = static_cast<Slot *>(*ptr);
    double rate = [a[@"rate"] doubleValue];
    if ([op isEqual:@"connect"] && !slot) {
        NSString *identifier = a[@"id"];
        if (![identifier isKindOfClass:NSString.class] || identifier.length > 512 ||
            !(rate >= 8000 && rate <= 384000))
            return failure(nil);
        auto candidate = std::make_unique<Slot>();
        if ([identifier hasPrefix:@"v3-"])
            candidate->instrument = Instruments::create();
        else if ([identifier hasPrefix:@"au-"])
            candidate->instrument = std::make_unique<Hosted>();
        else
            return failure(nil);
        auto &inst = *candidate->instrument;
        NSString *saved = a[@"data"];
        NSDictionary *preset = nil;
        if ([saved isKindOfClass:NSString.class] && saved.length) {
            NSData *data = [[NSData alloc] initWithBase64EncodedString:saved options:0];
            if (data.length && data.length <= 6 * 1024 * 1024)
                preset = [NSPropertyListSerialization propertyListWithData:data
                                                                   options:NSPropertyListImmutable
                                                                    format:nil
                                                                     error:nil];
            if (![preset isKindOfClass:NSDictionary.class])
                return failure(LadaLabel(@"Invalid instrument state.", @"Неверное состояние инструмента."));
        }
        if (auto error = inst.open(identifier, preset, rate, 512))
            return failure(error);
        // A seed may only go into a new instance, before any MIDI, UI or
        // audio processing. Never overwrite the state of a reopened project.
        if (!preset && [a[@"seed"] isKindOfClass:NSString.class] && inst.trackPitch &&
            !inst.seedProgram(a[@"seed"]))
            return failure(LadaLabel(@"Could not transfer the track sound to this VST3.",
                                     @"Не удалось перенести звук дорожки в этот VST3."));
        *ptr = candidate.release();
        return @{@"name" : inst.name ?: identifier, @"latency" : @(inst.latency), @"track_pitch" : @(inst.trackPitch)};
    }
    if (!slot)
        return failure(nil);
    auto &inst = *slot->instrument;
    if ([op isEqual:@"show"]) {
        NSWindow *owner = NSApp.mainWindow;
        if ([owner isKindOfClass:NSPanel.class])
            owner = nil;
        if (auto error = inst.show(owner))
            return failure(error);
        return @{};
    }
    if ([op isEqual:@"hide"]) {
        inst.close();
        return @{};
    }
    if ([op isEqual:@"info"]) {
        inst.service();
        return
            @{@"latency" : @(inst.latency),
              @"notice" : inst.notice(),
              @"errorCode" : @(inst.error.load())};
    }
    Slot::Guard lock(*slot);
    if ([op isEqual:@"trackProgram"]) {
        NSString *program = inst.trackProgram();
        return program ? @{@"program" : program} : @{};
    }
    if ([op isEqual:@"setup"] && rate >= 8000 && rate <= 384000) {
        slot->owner = 0;
        if (auto error = inst.setup(rate, 512))
            return failure(error);
        return @{};
    }
    if ([op isEqual:@"store"]) {
        NSDictionary *state = inst.state();
        NSData *data = state
                           ? [NSPropertyListSerialization dataWithPropertyList:state
                                                                        format:NSPropertyListBinaryFormat_v1_0
                                                                       options:0
                                                                         error:nil]
                           : nil;
        if (!data.length || data.length > 6 * 1024 * 1024)
            return failure(LadaLabel(@"This instrument did not return a preset under 6 MiB.",
                                     @"Инструмент не вернул пресет размером до 6 МиБ."));
        return @{@"data" : [data base64EncodedStringWithOptions:0]};
    }
    return failure(nil);
}
char *request(void **ptr, const char *json) {
    @autoreleasepool {
        if (!ptr || !json)
            return nullptr;
        NSData *bytes = [NSData dataWithBytes:json length:strlen(json)];
        NSDictionary *args = [NSJSONSerialization JSONObjectWithData:bytes options:0 error:nil];
        if (![args isKindOfClass:NSDictionary.class])
            return nullptr;
        __block NSDictionary *result = nil;
        auto work = ^{
          @try {
              result = requestOnUI(ptr, args);
          } @catch (NSException *exception) {
              result = failure(exception.reason);
          }
        };
        if (NSThread.isMainThread)
            work();
        else
            dispatch_sync(dispatch_get_main_queue(), work);
        NSData *out = [NSJSONSerialization dataWithJSONObject:result options:0 error:nil];
        if (!out)
            return nullptr;
        char *data = (char *)malloc(out.length + 1);
        if (data) {
            memcpy(data, out.bytes, out.length);
            data[out.length] = 0;
        }
        return data;
    }
}
void releaseText(char *s) { free(s); }
void destroy(void *ptr) {
    if (!ptr)
        return;
    auto work = ^{
      delete static_cast<Slot *>(ptr);
    };
    if (NSThread.isMainThread)
        work();
    else
        dispatch_async(dispatch_get_main_queue(), work);
}
int render(void *p, uint64_t owner, double tempo, double beat, double frame, const LTHEvent *events,
           size_t count, float *left, float *right, uint32_t frames, double rate, uint8_t offline) {
    auto s = static_cast<Slot *>(p);
    if (!s || !frames || frames > 512 || s->audio.exchange(true))
        return -1;
    struct Unlock {
        Slot *s;
        ~Unlock() { s->audio = false; }
    } guard{s};
    if (s->control.load())
        return -1;
    auto &inst = *s->instrument;
    if (!inst.initialized || inst.rate != rate)
        return -2;
    inst.beat = beat;
    inst.tempo = tempo;
    inst.projectSample = frame;
    inst.playing = true;
    inst.trackOffline = offline;
    inst.changed = s->owner != owner;
    if (s->owner != owner) {
        s->releaseNotes();
        s->owner = owner;
    }
    for (size_t i = 0; i < count; i++) {
        auto v = events[i];
        if (v.offset >= frames || v.key >= 128 || v.value >= 128)
            continue;
        if ((v.status & 240) == 0x90 || (v.status & 240) == 0x80)
            s->notes[v.status & 15][v.key] = (v.status & 240) == 0x90 && v.value != 0;
        inst.midi(v.offset, v.status, v.key, v.value, v.bend);
    }
    inst.render(left, right, frames, false);
    return inst.error.load();
}
} // namespace
extern "C" __attribute__((visibility("default"))) const LTHApi *lada_track_api() {
    static const LTHApi api = {request, releaseText, destroy, render};
    return &api;
}
