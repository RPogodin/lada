#pragma once
#import <Cocoa/Cocoa.h>
#import <AudioToolbox/AudioToolbox.h>
#import <AudioUnit/AUCocoaUIView.h>
#import <CoreAudioKit/AUGenericView.h>
#include <array>
#include <atomic>
#include <cmath>
#include <vector>
#include <memory>
#include <algorithm>
#include <thread>
#include "Engine.h"
#import "../native/language.h"

namespace Lada {
// An Audio Unit is acquired by its registered subtype and manufacturer,
// never by executing a file path from a DAW document.
static NSString *unitKey(AudioComponent component) {
    AudioComponentDescription d{};
    if (AudioComponentGetDescription(component, &d))
        return @"";
    return [NSString stringWithFormat:@"au-%08x-%08x", d.componentManufacturer, d.componentSubType];
}
static NSString *unitName(AudioComponent component) {
    CFStringRef label = nullptr;
    if (AudioComponentCopyName(component, &label) != noErr || !label)
        return @"Audio Unit";
    return CFBridgingRelease(label);
}
inline NSArray *units() {
    NSMutableArray *out = [NSMutableArray array];
    AudioComponentDescription d{kAudioUnitType_MusicDevice, 0, 0, 0, 0};
    for (AudioComponent c = nullptr; (c = AudioComponentFindNext(c, &d));) {
        NSString *name = unitName(c);
        if ([name localizedCaseInsensitiveContainsString:@"Lada Roll"])
            continue;
        [out addObject:@{@"id" : unitKey(c), @"name" : name}];
    }
    return out;
}
static NSString *failure(NSString *action, OSStatus status) {
    return [NSString stringWithFormat:@"%@ · OSStatus %d", action, (int)status];
}
struct Hosted {
    // Each extra dimension can process the stereo return (-2), travel as
    // per-channel MIDI (-1), or feed an explicit VST3 parameter. The owner
    // changes these bindings only under its non-realtime Change guard.
    std::array<int64_t,5> links{-2,-2,-2,-2,-2};
    virtual NSArray *targets() const { return @[]; }
    uint32_t returnMask() const {
        uint32_t mask = 1u << 5; // Pan always follows the audio return.
        for (size_t i = 0; i < links.size(); ++i)
            if (links[i] == -2)
                mask |= 1u << i;
        return mask;
    }
    NSArray *bindings() const {
        NSMutableArray *out = [NSMutableArray array];
        for (auto dest : links)
            [out addObject:@(dest)];
        return out;
    }
    bool assign(NSArray *values) {
        if (![values isKindOfClass:NSArray.class] || values.count != links.size())
            return false;
        auto next = links;
        NSMutableSet *ids = nil;
        for (size_t i = 0; i < links.size(); ++i) {
            NSNumber *item = values[i];
            if (![item isKindOfClass:NSNumber.class])
                return false;
            auto id = item.longLongValue;
            if (item.doubleValue != double(id) || id < -2 || id > UINT32_MAX)
                return false;
            if (id >= 0) {
                if (!ids) {
                    ids = [NSMutableSet set];
                    for (NSDictionary *entry in targets())
                        [ids addObject:entry[@"id"]];
                }
                if (![ids containsObject:item])
                    return false;
                [ids removeObject:item];
            }
            next[i] = id;
        }
        links = next;
        return true;
    }
    AudioUnit unit = nullptr;
    NSString *name = nil;
    NSString *key = nil;
    NSDictionary *pending = nil;
    NSPanel *panel = nil;
    id<AUCocoaUIBase> factory = nil;
    double rate = 48000;
    UInt32 capacity = 4096, latency = 0;
    bool initialized = false, interleaved = false, trackPitch = false, trackOffline = false;
    std::vector<float> audio;
    double sample = 0;
    std::atomic<double> beat{0}, tempo{120}, projectSample{0}, cycleStart{0}, cycleEnd{0};
    std::atomic<bool> playing{false}, changed{false}, cycling{false};
    std::atomic<int> numerator{4}, denominator{4};
    std::atomic<int> error{0};
    static OSStatus timing(void *context, Float64 *at, Float64 *bpm) {
        auto &h = *static_cast<Hosted *>(context);
        if (at)
            *at = h.beat.load();
        if (bpm)
            *bpm = h.tempo.load();
        return noErr;
    }
    static OSStatus transport(void *context, Boolean *play, Boolean *jump, Float64 *pos, Boolean *loop,
                              Float64 *start, Float64 *end) {
        auto &h = *static_cast<Hosted *>(context);
        if (play)
            *play = h.playing.load();
        if (jump)
            *jump = h.changed.load();
        if (pos)
            *pos = h.projectSample.load();
        if (loop)
            *loop = h.cycling.load();
        if (start)
            *start = h.cycleStart.load();
        if (end)
            *end = h.cycleEnd.load();
        return noErr;
    }
    static OSStatus location(void *context, UInt32 *delta, Float32 *n, UInt32 *d, Float64 *at) {
        auto &h = *static_cast<Hosted *>(context);
        if (n)
            *n = h.numerator.load();
        if (d)
            *d = h.denominator.load();
        double len = 4. * h.numerator.load() / h.denominator.load(), t = h.beat.load();
        if (at)
            *at = std::floor(t / len) * len;
        if (delta)
            *delta = UInt32((std::ceil(t) - t) * h.rate * 60. / h.tempo.load());
        return noErr;
    }
    Hosted() = default;
    Hosted(const Hosted &) = delete;
    virtual ~Hosted() {
        close();
        if (unit) {
            if (initialized)
                AudioUnitUninitialize(unit);
            AudioComponentInstanceDispose(unit);
        }
    }
    virtual bool service() { return false; }
    // Available only on the matching Lada generators.
    virtual NSString *trackProgram() const { return nil; }
    virtual bool seedProgram(NSString *) { return false; }
    virtual NSString *notice() const { return @""; }
    virtual void reset() {
        if (initialized) {
            for (int ch = 0; ch < 16; ch++)
                midi(0, 0xb0 | ch, 123, 0);
            AudioUnitReset(unit, kAudioUnitScope_Global, 0);
        }
    }
    virtual void close() {
        if (panel) {
            [panel.parentWindow removeChildWindow:panel];
            [panel orderOut:nil];
            panel.contentView = nil;
            [panel close];
            panel = nil;
            factory = nil;
        }
    }
    virtual NSDictionary *state() const {
        if (!unit || !initialized)
            return pending;
        CFPropertyListRef data = nullptr;
        UInt32 size = sizeof(data);
        if (AudioUnitGetProperty(unit, kAudioUnitProperty_ClassInfo, kAudioUnitScope_Global, 0, &data,
                                 &size) != noErr ||
            !data)
            return pending;
        return CFBridgingRelease(data);
    }
    OSStatus load(NSDictionary *preset) {
        CFPropertyListRef data = (__bridge CFPropertyListRef)preset;
        return AudioUnitSetProperty(unit, kAudioUnitProperty_ClassInfo, kAudioUnitScope_Global, 0, &data,
                                    sizeof(data));
    }
    virtual NSString *setup(double sr, UInt32 frames) {
        rate = sr;
        capacity = std::max<UInt32>(4096, frames);
        audio.assign(size_t(capacity) * 2, 0.f);
        if (!unit)
            return nil;
        if (initialized) {
            AudioUnitUninitialize(unit);
            initialized = false;
        }
        AudioStreamBasicDescription fmt{};
        fmt.mSampleRate = sr;
        fmt.mFormatID = kAudioFormatLinearPCM;
        fmt.mFormatFlags = kAudioFormatFlagsNativeFloatPacked | kAudioFormatFlagIsNonInterleaved;
        fmt.mBytesPerPacket = fmt.mBytesPerFrame = sizeof(float);
        fmt.mFramesPerPacket = 1;
        fmt.mChannelsPerFrame = 2;
        fmt.mBitsPerChannel = 32;
        auto format = [&] {
            return AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 0,
                                        &fmt, sizeof(fmt));
        };
        interleaved = false;
        OSStatus e = format();
        if (e) {
            fmt.mFormatFlags = kAudioFormatFlagsNativeFloatPacked;
            fmt.mBytesPerFrame = fmt.mBytesPerPacket = 8;
            interleaved = true;
            if ((e = format()))
                return failure(LadaLabel(@"Could not set up stereo output", @"Не удалось настроить стереовыход"), e);
        }
        e = AudioUnitSetProperty(unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, 0,
                                 &capacity, sizeof(capacity));
        if (e) {
            UInt32 size = sizeof(capacity), available = 0;
            if (AudioUnitGetProperty(unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global,
                                     0, &available, &size) ||
                available < frames)
                return failure(LadaLabel(@"AU buffer size", @"Размер буфера AU"), e);
        }
        HostCallbackInfo callbacks{this, timing, location, transport, nullptr};
        AudioUnitSetProperty(unit, kAudioUnitProperty_HostCallbacks, kAudioUnitScope_Global, 0, &callbacks,
                             sizeof(callbacks));
        if ((e = AudioUnitInitialize(unit)))
            return failure(LadaLabel(@"Start Audio Unit", @"Запуск Audio Unit"), e);
        initialized = true;
        if (pending) {
            e = load(pending);
            if (e) {
                AudioUnitUninitialize(unit);
                initialized = false;
                return failure(LadaLabel(@"Restore preset", @"Восстановление пресета"), e);
            }
            pending = nil;
        }
        Float64 seconds = 0;
        UInt32 size = sizeof(seconds);
        if (!AudioUnitGetProperty(unit, kAudioUnitProperty_Latency, kAudioUnitScope_Global, 0, &seconds,
                                  &size))
            latency = UInt32(std::clamp(seconds * rate, 0., rate * 30.));
        error.store(0);
        sample = 0;
        return nil;
    }
    virtual NSString *open(NSString *ident, NSDictionary *preset, double sr, UInt32 frames) {
        key = [ident copy];
        pending = preset;
        AudioComponentDescription d{kAudioUnitType_MusicDevice, 0, 0, 0, 0};
        for (AudioComponent c = nullptr; (c = AudioComponentFindNext(c, &d));) {
            if (![unitKey(c) isEqualToString:ident])
                continue;
            name = unitName(c);
            if ([name localizedCaseInsensitiveContainsString:@"Lada Roll"])
                break;
            OSStatus e = AudioComponentInstanceNew(c, &unit);
            if (e || !unit)
                return failure(LadaLabel(@"Could not open synth", @"Не удалось открыть синтезатор"), e);
            return setup(sr, frames);
        }
        return LadaLabel(@"Saved Audio Unit missing. Install it or choose another instrument.", @"Сохранённый Audio Unit отсутствует. Установите его или выберите другой инструмент.");
    }
    NSView *custom() {
        UInt32 size = 0;
        constexpr auto prop = kAudioUnitProperty_CocoaUI;
        if (AudioUnitGetPropertyInfo(unit, prop, kAudioUnitScope_Global, 0, &size, nullptr) ||
            size < sizeof(AudioUnitCocoaViewInfo) || size > 65536)
            return nil;
        std::vector<uint8_t> data(size);
        auto info = reinterpret_cast<AudioUnitCocoaViewInfo *>(data.data());
        if (AudioUnitGetProperty(unit, prop, kAudioUnitScope_Global, 0, info, &size))
            return nil;
        NSURL *url = CFBridgingRelease(info->mCocoaAUViewBundleLocation);
        NSBundle *bundle = url ? [NSBundle bundleWithURL:url] : nil;
        NSView *view = nil;
        size_t count = (size - sizeof(CFURLRef)) / sizeof(CFStringRef);
        for (size_t i = 0; i < count; i++) {
            NSString *cls = CFBridgingRelease(info->mCocoaAUViewClass[i]);
            if (!view && cls && [bundle load]) {
                Class type = [bundle classNamed:cls];
                if ([type instancesRespondToSelector:@selector(uiViewForAudioUnit:withSize:)]) {
                    factory = [[type alloc] init];
                    view = [factory uiViewForAudioUnit:unit withSize:NSMakeSize(960, 640)];
                }
            }
        }
        return view;
    }
    virtual NSString *show(NSWindow *owner) {
        if (!initialized)
            return LadaLabel(@"Choose an instrument first", @"Сначала выберите инструмент");
        if (!panel) {
            NSView *view = custom();
            if (!view)
                view = [[AUGenericView alloc] initWithAudioUnit:unit];
            if (!view)
                return LadaLabel(@"This AU has no editor", @"У этого AU нет окна редактора");
            NSSize size = view.frame.size;
            if (size.width < 100 || size.height < 60)
                size = NSMakeSize(820, 520);
            NSRect visible = (owner.screen ?: NSScreen.mainScreen).visibleFrame;
            NSSize fit = NSMakeSize(std::min(size.width, visible.size.width - 14.),
                                    std::min(size.height, visible.size.height - 55.));
            NSUInteger style =
                NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable;
            panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, fit.width, fit.height)
                                               styleMask:style
                                                 backing:NSBackingStoreBuffered
                                                   defer:NO];
            panel.releasedWhenClosed = NO;
            panel.floatingPanel = NO;
            panel.title = name;
            if (fit.width < size.width || fit.height < size.height) {
                NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:panel.contentView.bounds];
                scroll.hasVerticalScroller = YES;
                scroll.hasHorizontalScroller = YES;
                scroll.documentView = view;
                panel.contentView = scroll;
            } else
                panel.contentView = view;
            [panel center];
        }
        if (owner && panel.parentWindow != owner)
            [owner addChildWindow:panel ordered:NSWindowAbove];
        [panel makeKeyAndOrderFront:nil];
        return nil;
    }
    virtual void midi(uint32_t frame, uint8_t status, uint8_t x, uint8_t y, uint8_t = 0) {
        if (initialized) {
            auto e = MusicDeviceMIDIEvent(unit, status, x, y, frame);
            if (e)
                error.store(e);
        }
    }
    virtual void render(float *left, float *right, UInt32 n, bool mute) {
        if (!initialized || n > capacity)
            return;
        struct Stereo {
            UInt32 num;
            AudioBuffer buffers[2];
        };
        Stereo out{2, {{1, n * 4, audio.data()}, {1, n * 4, audio.data() + capacity}}};
        if (interleaved) {
            out.num = 1;
            out.buffers[0] = {2, n * 8, audio.data()};
        }
        AudioTimeStamp time{};
        time.mFlags = kAudioTimeStampSampleTimeValid;
        time.mSampleTime = sample;
        sample += n;
        AudioUnitRenderActionFlags flags = 0;
        OSStatus e = AudioUnitRender(unit, &flags, &time, 0, n, reinterpret_cast<AudioBufferList *>(&out));
        if (e) {
            error.store(e);
            return;
        }
        if (mute || (flags & kAudioUnitRenderAction_OutputIsSilence))
            return;
        auto *l = static_cast<float *>(out.buffers[0].mData);
        if (!l)
            return;
        auto *r = interleaved ? l + 1 : static_cast<float *>(out.buffers[1].mData);
        const int stride = interleaved ? 2 : 1;
        if (!l || !r)
            return;
        for (UInt32 i = 0; i < n; i++) {
            left[i] += l[i * stride];
            right[i] += r[i * stride];
        }
    }
};
} // namespace Lada
