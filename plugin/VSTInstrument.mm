// Keep this TU separate. The SDK single-component base renames controller state accessors.
#include "Instrument.hpp"
#include "TrackPitch.h"
#include "public.sdk/source/common/memorystream.h"
#include "public.sdk/source/vst/hosting/module.h"
#include "public.sdk/source/vst/hosting/hostclasses.h"
#include "public.sdk/source/vst/hosting/eventlist.h"
#include "public.sdk/source/vst/hosting/parameterchanges.h"
#include "pluginterfaces/vst/ivstaudioprocessor.h"
#include "pluginterfaces/vst/ivsteditcontroller.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "pluginterfaces/vst/ivstprocesscontext.h"
#include "pluginterfaces/gui/iplugview.h"
#include <array>
#include <cstring>

namespace Lada::Instruments {
using namespace Steinberg;
using namespace Steinberg::Vst;
using std::string;
using VST3::Hosting::Module;

// Populate the menu from bundle metadata alone. Neither a component state
// nor the web view gets to supply a filesystem path for loading code.
static NSArray *scan(NSString *pick = nil, NSString *__autoreleasing *location = nullptr) {
    NSMutableArray *out = [NSMutableArray array];
    NSMutableSet *known = [NSMutableSet set];
    for (NSString *root in @[
             @"/Library/Audio/Plug-Ins/VST3", [@"~/Library/Audio/Plug-Ins/VST3" stringByExpandingTildeInPath]
         ]) {
        auto *dir = [NSURL fileURLWithPath:root isDirectory:YES];
        auto *list = [NSFileManager.defaultManager enumeratorAtURL:dir
                                        includingPropertiesForKeys:@[ NSURLIsSymbolicLinkKey ]
                                                           options:NSDirectoryEnumerationSkipsHiddenFiles
                                                      errorHandler:nil];
        for (NSURL *url in list) {
            NSNumber *link = nil;
            if (![url getResourceValue:&link forKey:NSURLIsSymbolicLinkKey error:nil] || link.boolValue) {
                [list skipDescendants];
                continue;
            }
            if (![url.pathExtension.lowercaseString isEqualToString:@"vst3"])
                continue;
            [list skipDescendants];
            NSString *file = url.path;
            NSDictionary *info = [NSDictionary
                dictionaryWithContentsOfFile:[file stringByAppendingPathComponent:@"Contents/Info.plist"]];
            NSString *bid = info[@"CFBundleIdentifier"];
            NSString *title = file.lastPathComponent.stringByDeletingPathExtension;
            if (![bid isKindOfClass:NSString.class] || !bid.length || [bid hasPrefix:@"music.lada.roll"] ||
                [title isEqual:@"Lada Roll"])
                continue;
            NSString *identifier = [NSString stringWithFormat:@"v3-%@/%@", bid, title];
            if (pick && location && [identifier isEqual:pick]) {
                *location = file;
                return nil;
            }
            if ([known containsObject:identifier])
                continue;
            [known addObject:identifier];
            [out addObject:@{@"id" : identifier, @"name" : [title stringByAppendingString:@" · VST3"]}];
        }
    }
    return out;
}

struct App final : HostApplication {
    tresult PLUGIN_API getName(String128 text) override {
        constexpr char16_t n[] = u"Lada Roll";
        memcpy(text, n, sizeof(n));
        return kResultOk;
    }
};

// A fixed SPSC queue carries gestures from the hosted editor to its processor.
struct Controller final : IComponentHandler, IPlugFrame {
    std::atomic<int32> changed{0};
    std::atomic<bool> dirty{false};
    std::atomic<unsigned> head{0}, tail{0};
    struct Point {
        ParamID id;
        ParamValue value;
    };
    std::array<Point, 8192> slots{};
    NSView *container = nil;
    tresult PLUGIN_API queryInterface(const TUID iid, void **out) override {
        if (!out)
            return kInvalidArgument;
        *out = nullptr;
        if (FUnknownPrivate::iidEqual(iid, IPlugFrame::iid))
            *out = static_cast<IPlugFrame *>(this);
        else if (FUnknownPrivate::iidEqual(iid, FUnknown::iid) ||
                 FUnknownPrivate::iidEqual(iid, IComponentHandler::iid))
            *out = static_cast<IComponentHandler *>(this);
        return *out ? kResultOk : kNoInterface;
    }
    uint32 PLUGIN_API addRef() override { return 1; }
    uint32 PLUGIN_API release() override { return 1; }
    tresult PLUGIN_API resizeView(IPlugView *view, ViewRect *size) override {
        if (!container || !view || !size || size->getWidth() < 1 || size->getHeight() < 1 ||
            size->getWidth() > 16384 || size->getHeight() > 16384 || ![NSThread isMainThread])
            return kInvalidArgument;
        [container setFrameSize:NSMakeSize(size->getWidth(), size->getHeight())];
        return view->onSize(size);
    }
    tresult PLUGIN_API beginEdit(ParamID) override { return kResultOk; }
    tresult PLUGIN_API endEdit(ParamID) override {
        dirty = true;
        return kResultOk;
    }
    tresult PLUGIN_API performEdit(ParamID id, ParamValue value) override {
        if (!std::isfinite(value))
            return kInvalidArgument;
        auto at = head.load(std::memory_order_relaxed);
        if (at - tail.load(std::memory_order_acquire) >= slots.size())
            return kResultFalse;
        slots[at % slots.size()] = {id, std::clamp(value, 0., 1.)};
        head.store(at + 1, std::memory_order_release);
        dirty = true;
        return kResultOk;
    }
    tresult PLUGIN_API restartComponent(int32 changes) override {
        changed.fetch_or(changes);
        return kResultOk;
    }
};

struct Vst final : Hosted {
    // A module factory can be shared by multiple instances. Its host context
    // must not be a pointer into the instance that happened to open last.
    static App &host() {
        static App app;
        return app;
    }
    Module::Ptr module;
    Controller handler;
    IPtr<IComponent> component;
    IPtr<ITrackPitch> track;
    IPtr<IEditController> controller;
    IPtr<IAudioProcessor> processor;
    IPtr<IConnectionPoint> sender, receiver;
    IPtr<IPlugView> view;
    bool separate = false, componentReady = false, controllerReady = false, attached = false, active = false;
    string classID;
    EventList events{4096};
    static constexpr int fields = 256;
    int maxPoints = 0;
    ParameterChanges params{fields};
    ProcessContext context{};
    std::vector<AudioBusBuffers> ins, outs;
    std::vector<float *> ptrs;
    std::array<std::array<std::atomic<ParamID>, 9>, 16> mapping{};
    std::atomic<int> unavailable{-1};
    std::atomic<bool> shared{false};
    std::array<std::atomic<bool>, 16> duplicates{};

    ~Vst() override {
        close();
        deactivate();
        if (controllerReady)
            controller->setComponentHandler(nullptr);
        if (sender && receiver) {
            sender->disconnect(receiver);
            receiver->disconnect(sender);
        }
        sender = nullptr;
        receiver = nullptr;
        if (separate && controllerReady)
            controller->terminate();
        controller = nullptr;
        processor = nullptr;
        track = nullptr;
        if (componentReady)
            component->terminate();
        component = nullptr;
        // The module is destroyed last, after all interface pointers.
    }
    void deactivate() {
        if (initialized)
            processor->setProcessing(false);
        if (active)
            component->setActive(false);
        initialized = active = false;
        events.clear();
        params.clearQueue();
    }
    void reset() override {
        if (!initialized)
            return;
        processor->setProcessing(false);
        events.clear();
        params.clearQueue();
        unavailable = -1;
        shared = false;
        processor->setProcessing(true);
    }
    void close() override {
        if (view) {
            if (attached)
                view->removed();
            view->setFrame(nullptr);
            view = nullptr;
        }
        handler.container = nil;
        attached = false;
        Hosted::close();
    }
    NSArray *targets() const override {
        if (!controller || !initialized)
            return @[];
        NSMutableArray *out = [NSMutableArray array];
        const auto count = std::min<int32>(controller->getParameterCount(), 32768);
        for (int32 i = 0; i < count; ++i) {
            ParameterInfo p{};
            if (controller->getParameterInfo(i, p) != kResultOk || p.id == kNoParamId ||
                !(p.flags & ParameterInfo::kCanAutomate) ||
                (p.flags & (ParameterInfo::kIsReadOnly | ParameterInfo::kIsProgramChange | ParameterInfo::kIsBypass)))
                continue;
            size_t len = 0;
            while (len < 128 && p.title[len])
                ++len;
            NSString *name = [NSString stringWithCharacters:reinterpret_cast<const unichar *>(p.title) length:len];
            if (name.length)
                [out addObject:@{@"id" : @(p.id), @"name" : name}];
        }
        return out;
    }
    void refreshMap() {
        FUnknownPtr<IMidiMapping> m(controller.get());
        constexpr CtrlNumber codes[] = {kPitchBend, kAfterTouch, 74, 123, 11, 80, 81, 82, 83};
        for (int ch = 0; ch < 16; ch++) {
            for (size_t i = 0; i < mapping[ch].size(); i++) {
                ParamID id = kNoParamId;
                if (!m || m->getMidiControllerAssignment(0, ch, codes[i], id) != kResultOk)
                    id = kNoParamId;
                mapping[ch][i].store(id);
            }
            bool alias = false;
            for (int prev = 0; prev < ch; prev++)
                alias |= mapping[ch][0].load() == mapping[prev][0].load();
            duplicates[ch] = alias;
        }
        unavailable = -1;
        shared = false;
    }
    bool service() override {
        if (!initialized)
            return false;
        int32 flags = handler.changed.exchange(0);
        if (flags & kMidiCCAssignmentChanged)
            refreshMap();
        if (flags & kLatencyChanged)
            latency = processor->getLatencySamples();
        return handler.dirty.exchange(false) || flags;
    }
    NSString *notice() const override {
        auto ch = unavailable.load();
        if (ch >= 0)
            return [NSString
                stringWithFormat:LadaLabel(@"VST3 did not map pitch bend on channel %d. Try AU.", @"VST3 не сообщил Pitch Bend на канале %d. Попробуйте AU."), ch + 1];
        if (shared.load())
            return LadaLabel(@"VST3 uses a shared pitch bend. Try AU for chords.", @"У VST3 общий Pitch Bend. Попробуйте AU для аккордов.");
        return @"";
    }
    template <typename T> static NSData *save(T *src) {
        MemoryStream stream;
        if (!src || src->getState(&stream) != kResultOk || stream.getSize() <= 0 ||
            stream.getSize() > 256 * 1024 * 1024)
            return nil;
        return [NSData dataWithBytes:stream.getData() length:stream.getSize()];
    }
    // Copy the timbre when the user selects the other edition of this
    // instrument. Keep third-party state opaque, including on readback.
    bool supportsProgram() const {
        return initialized && trackPitch && !separate &&
               (classID == "9CA66ACCE3454174991AE3535DC214F8" ||
                classID == "8CB524638619426B9665ABD20372D159");
    }
    NSString *trackProgram() const override {
        if (!supportsProgram())
            return nil;
        NSData *p = save(component.get());
        ProgramHeader header;
        if (p.length < sizeof(header))
            return nil;
        [p getBytes:&header length:sizeof(header)];
        if (!header.valid() || p.length != sizeof(header) + header.size)
            return nil;
        return [[NSString alloc] initWithBytes:static_cast<const uint8_t *>(p.bytes) + sizeof(header)
                                       length:header.size encoding:NSUTF8StringEncoding];
    }
    bool seedProgram(NSString *text) override {
        if (!supportsProgram() || !text.length || text.length > ProgramHeader::limit)
            return false;
        NSData *bytes = [text dataUsingEncoding:NSUTF8StringEncoding];
        if (!bytes.length || bytes.length > ProgramHeader::limit)
            return false;
        ProgramHeader header;
        header.size = uint32(bytes.length);
        NSMutableData *copy = [NSMutableData dataWithBytes:&header length:sizeof(header)];
        [copy appendData:bytes];
        MemoryStream stream(copy.mutableBytes, copy.length);
        return component->setState(&stream) == kResultOk;
    }
    NSDictionary *state() const override {
        if (!initialized)
            return pending;
        NSData *p = save(component.get());
        if (!p)
            return nil;
        NSMutableDictionary *d =
            [@{@"cid" : [NSString stringWithUTF8String:classID.c_str()], @"processor" : p} mutableCopy];
        if (separate) {
            NSData *c = save(controller.get());
            if (c)
                d[@"controller"] = c;
        }
        return d;
    }
    NSString *open(NSString *ident, NSDictionary *preset, double sr, UInt32 frames) override {
        pending = preset;
        key = ident;
        NSString *file = nil;
        scan(ident, &file);
        if (!file)
            return LadaLabel(@"Saved VST3 instrument missing from standard folders.", @"Сохранённый инструмент VST3 не найден в стандартных папках.");
        name = [file.lastPathComponent.stringByDeletingPathExtension stringByAppendingString:@" · VST3"];
        std::string message;
        module = Module::create(file.fileSystemRepresentation, message);
        if (!module)
            return LadaLabel(@"Could not load VST3. Check plugin version and architecture.", @"Не удалось загрузить VST3. Проверьте версию плагина и архитектуру.");
        auto &factory = module->getFactory();
        factory.setHostContext(&host());
        for (auto &c : factory.classInfos()) {
            if (c.category() != kVstAudioEffectClass)
                continue;
            string cid = c.ID().toString();
            if (cid == "34908C2AC7274520AC6848313532845B")
                continue;
            if (preset) {
                if (![preset[@"cid"] isEqual:[NSString stringWithUTF8String:cid.c_str()]])
                    continue;
            } else if (c.subCategoriesString().find("Instrument") == string::npos &&
                       c.subCategoriesString().find("Synth") == string::npos &&
                       !c.subCategoriesString().empty())
                continue;
            component = factory.createInstance<IComponent>(c.ID());
            classID = cid;
            if (component)
                break;
        }
        if (!component)
            return LadaLabel(@"No VST3 instrument found in this bundle.", @"В сборке не найден инструмент VST3.");
        if (component->initialize(&host()) != kResultOk)
            return LadaLabel(@"VST3 failed to start.", @"VST3 не запустился.");
        componentReady = true;
        track = FUnknownPtr<ITrackPitch>(component.get());
        trackPitch = track && track->followTrackPitch() == kResultOk;
        processor = FUnknownPtr<IAudioProcessor>(component.get());
        if (!processor || processor->canProcessSampleSize(kSample32) != kResultTrue)
            return LadaLabel(@"Requires a VST3 with 32-bit float support.", @"Нужен VST3 с поддержкой 32-bit float.");
        controller = FUnknownPtr<IEditController>(component.get());
        if (!controller) {
            TUID cid{};
            if (component->getControllerClassId(cid) != kResultOk)
                return LadaLabel(@"Missing VST3 controller.", @"Нет контроллера VST3.");
            controller = factory.createInstance<IEditController>(VST3::UID(cid));
            if (!controller || controller->initialize(&host()) != kResultOk)
                return LadaLabel(@"VST3 controller failed to start.", @"Контроллер VST3 не запустился.");
            separate = true;
        }
        controllerReady = true;
        controller->setComponentHandler(&handler);
        if (separate) {
            sender = FUnknownPtr<IConnectionPoint>(component.get());
            receiver = FUnknownPtr<IConnectionPoint>(controller.get());
            if (sender && receiver) {
                sender->connect(receiver);
                receiver->connect(sender);
            }
        }
        if (component->getBusCount(kEvent, kInput) < 1)
            return LadaLabel(@"This plugin has no note input.", @"У плагина нет нотного входа.");
        if (preset) {
            NSData *p = preset[@"processor"], *c = preset[@"controller"];
            if (![p isKindOfClass:NSData.class] || !p.length || (c && ![c isKindOfClass:NSData.class]))
                return LadaLabel(@"Invalid VST3 state.", @"Неверное состояние VST3.");
            NSMutableData *copy = [p mutableCopy];
            MemoryStream stream(copy.mutableBytes, copy.length);
            if (component->setState(&stream) != kResultOk)
                return LadaLabel(@"VST3 failed to restore the patch.", @"VST3 не восстановил патч.");
            stream.seek(0, IBStream::kIBSeekSet, nullptr);
            controller->setComponentState(&stream);
            if (c && separate) {
                NSMutableData *cc = [c mutableCopy];
                MemoryStream cs(cc.mutableBytes, cc.length);
                controller->setState(&cs);
            }
        } else if (separate) {
            MemoryStream stream;
            if (component->getState(&stream) == kResultOk) {
                stream.seek(0, IBStream::kIBSeekSet, nullptr);
                controller->setComponentState(&stream);
            }
        }
        refreshMap();
        return setup(sr, frames);
    }
    NSString *setup(double sr, UInt32 frames) override {
        if (!componentReady || !processor || !controllerReady)
            return LadaLabel(@"Check VST3 connection.", @"Проверьте подключение VST3.");
        deactivate();
        rate = sr;
        capacity = frames;
        sample = 0;
        ProcessSetup cfg{};
        cfg.processMode = kRealtime;
        cfg.symbolicSampleSize = kSample32;
        cfg.sampleRate = sr;
        cfg.maxSamplesPerBlock = frames;
        if (processor->setupProcessing(cfg) != kResultOk)
            return LadaLabel(@"VST3 does not support this sample rate or block size.", @"VST3 не поддерживает эту частоту или размер блока.");
        int channels = 0;
        for (auto dir : {kInput, kOutput}) {
            auto &buses = dir == kInput ? ins : outs;
            int n = component->getBusCount(kAudio, dir);
            if (n < 0 || n > 64 || (dir == kOutput && !n))
                return LadaLabel(@"A main VST3 audio output is required.", @"Нужен основной аудиовыход VST3.");
            buses.clear();
            buses.resize(n);
            for (int i = 0; i < n; ++i) {
                BusInfo info{};
                if (component->getBusInfo(kAudio, dir, i, info) != kResultOk || info.channelCount < 1 ||
                    info.channelCount > 64)
                    return LadaLabel(@"Unsupported VST3 audio bus.", @"Неподдерживаемая аудиошина VST3.");
                buses[i].numChannels = info.channelCount;
                channels += info.channelCount;
                component->activateBus(kAudio, dir, i, dir == kOutput && i == 0);
            }
            int ports = component->getBusCount(kEvent, dir);
            if (ports > 128)
                return LadaLabel(@"Too many VST3 note inputs.", @"Слишком много нотных входов VST3.");
            for (int i = 0; i < ports; i++)
                component->activateBus(kEvent, dir, i, dir == kInput && i == 0);
        }
        if (channels > 512 || size_t(channels) * capacity > 32 * 1024 * 1024)
            return LadaLabel(@"Lower the FL buffer size.", @"Уменьшите аудиобуфер FL.");
        audio.assign(size_t(channels) * capacity, 0);
        ptrs.resize(channels);
        for (int i = 0; i < channels; i++)
            ptrs[i] = audio.data() + size_t(i) * capacity;
        int offset = 0;
        for (auto *list : {&ins, &outs})
            for (auto &bus : *list) {
                bus.channelBuffers32 = &ptrs[offset];
                offset += bus.numChannels;
            }
        // Warm the SDK's parameter queues before entering realtime code.
        maxPoints = int(std::clamp<double>(frames * 1000. / sr + 64, 128, 4096));
        for (int i = 0; i < fields; ++i) {
            int32 index = 0;
            auto *q = params.addParameterData(i, index);
            if (!q)
                return LadaLabel(@"VST3 parameter buffer unavailable.", @"Буфер параметров VST3 недоступен.");
            for (int j = 0; j < maxPoints; j++)
                q->addPoint(j, 0., index);
        }
        params.clearQueue();
        if (component->setActive(true) != kResultOk)
            return LadaLabel(@"Could not activate the VST3 instrument.", @"Не удалось активировать инструмент VST3.");
        active = true;
        auto r = processor->setProcessing(true);
        if (r != kResultOk && r != kNotImplemented) {
            deactivate();
            return LadaLabel(@"VST3 failed to start processing audio.", @"VST3 не начал обработку звука.");
        }
        latency = processor->getLatencySamples();
        initialized = true;
        error = 0;
        pending = nil;
        return nil;
    }
    NSString *show(NSWindow *owner) override {
        if (!initialized)
            return LadaLabel(@"Choose an instrument first.", @"Сначала выберите инструмент.");
        if (!panel) {
            view = owned(controller->createView(ViewType::kEditor));
            if (!view || view->isPlatformTypeSupported(kPlatformTypeNSView) != kResultTrue) {
                close();
                return LadaLabel(@"Instrument has no VST3 editor for macOS.", @"Инструмент не предоставил редактор VST3 для macOS.");
            }
            ViewRect rect{};
            if (view->getSize(&rect) != kResultOk || rect.getWidth() <= 0 || rect.getHeight() <= 0)
                rect = {0, 0, 840, 550};
            auto size = NSMakeSize(std::min(16384, rect.getWidth()), std::min(16384, rect.getHeight()));
            auto area = (owner.screen ?: NSScreen.mainScreen).visibleFrame;
            NSSize fit = NSMakeSize(std::min(size.width, area.size.width - 14.),
                                    std::min(size.height, area.size.height - 55.));
            NSUInteger style =
                NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable;
            panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, fit.width, fit.height)
                                               styleMask:style
                                                 backing:NSBackingStoreBuffered
                                                   defer:NO];
            panel.releasedWhenClosed = NO;
            panel.floatingPanel = NO;
            panel.title = name;
            auto *scroll = [[NSScrollView alloc] initWithFrame:panel.contentView.bounds];
            scroll.hasHorizontalScroller = YES;
            scroll.hasVerticalScroller = YES;
            scroll.autohidesScrollers = YES;
            handler.container = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, size.width, size.height)];
            scroll.documentView = handler.container;
            panel.contentView = scroll;
            view->setFrame(&handler);
            if (view->attached((__bridge void *)handler.container, kPlatformTypeNSView) != kResultOk) {
                close();
                return LadaLabel(@"Could not open VST3 editor.", @"Не удалось открыть интерфейс VST3.");
            }
            attached = true;
            if (view->getSize(&rect) == kResultOk && handler.resizeView(view, &rect) == kResultOk) {
                [panel
                    setContentSize:NSMakeSize(std::min(CGFloat(rect.getWidth()), area.size.width - 14.),
                                              std::min(CGFloat(rect.getHeight()), area.size.height - 55.))];
            }
            [panel center];
        }
        if (owner && panel.parentWindow != owner)
            [owner addChildWindow:panel ordered:NSWindowAbove];
        [panel makeKeyAndOrderFront:nil];
        return nil;
    }
    void queue(ParamID id, int32 at, double value) {
        if (id == kNoParamId)
            return;
        int32 i = 0;
        if (params.getParameterCount() >= fields) {
            error = -1002;
            return;
        }
        auto *q = params.addParameterData(id, i);
        if (!q || q->getPointCount() >= maxPoints || q->addPoint(at, value, i) != kResultOk)
            error = -1003;
    }
    void midi(uint32_t frame, uint8_t status, uint8_t x, uint8_t y, uint8_t range = 0) override {
        if (!initialized)
            return;
        const int16 ch = status & 15;
        if ((status & 240) == 0x90 || (status & 240) == 0x80) {
            Event e{};
            e.sampleOffset = frame;
            e.ppqPosition = beat.load() + frame * tempo.load() / (60. * rate);
            if ((status & 240) == 0x90) {
                e.type = Event::kNoteOnEvent;
                e.noteOn = {ch, (int16)x, 0.f, y / 127.f, 0, ch * 128 + x};
            } else {
                e.type = Event::kNoteOffEvent;
                e.noteOff = {ch, (int16)x, 0.f, ch * 128 + x, 0.f};
            }
            if (events.addEvent(e) != kResultOk)
                error = -1001;
            return;
        }
        if ((status & 240) == 0xe0) {
            const int bend = x + 128 * y;
            auto id = mapping[ch][0].load();
            if (bend != 8192) {
                if (id == kNoParamId)
                    unavailable = ch;
                if (duplicates[ch])
                    shared = true;
            }
            // The producer can change the range while reusing the same slot,
            // including on undo. Keep it with the event that produced the wheel.
            double amount = (bend - 8192) / 16384.;
            if (trackPitch && range >= 1 && range <= 24)
                amount *= range / 24.;
            queue(id, frame, .5 + amount);
        } else if ((status & 240) == 0xd0)
            queue(mapping[ch][1], frame, x / 127.);
        else if ((status & 240) == 0xb0 && x == 74)
            queue(mapping[ch][2], frame, y / 127.);
        else if ((status & 240) == 0xb0 && x == 123)
            queue(mapping[ch][3], frame, 1.);
        else if ((status & 240) == 0xb0 && (x == 11 || (x >= 80 && x <= 83))) {
            size_t i = x == 11 ? 0 : x - 79;
            auto dest = links[i];
            if (dest != -2)
                queue(dest == -1 ? mapping[ch][i + 4].load() : ParamID(dest), frame, y / 127.);
        }
    }
    void render(float *left, float *right, UInt32 n, bool mute) override {
        if (!initialized || n > capacity)
            return;
        auto cursor = handler.tail.load(std::memory_order_relaxed);
        auto end = handler.head.load(std::memory_order_acquire);
        for (unsigned batch = 0; cursor != end && batch < 128; batch++, cursor++) {
            auto point = handler.slots[cursor % handler.slots.size()];
            queue(point.id, 0, point.value);
        }
        handler.tail.store(cursor, std::memory_order_release);
        context.state = ProcessContext::kProjectTimeMusicValid | ProcessContext::kTempoValid |
                        ProcessContext::kTimeSigValid | ProcessContext::kContTimeValid;
        if (playing)
            context.state |= ProcessContext::kPlaying;
        if (cycling)
            context.state |= ProcessContext::kCycleActive | ProcessContext::kCycleValid;
        context.sampleRate = rate;
        context.projectTimeSamples = (int64)projectSample.load();
        context.continousTimeSamples = (int64)sample;
        context.projectTimeMusic = beat;
        context.tempo = tempo;
        context.timeSigNumerator = numerator;
        context.timeSigDenominator = denominator;
        context.cycleStartMusic = cycleStart;
        context.cycleEndMusic = cycleEnd;
        sample += n;
        for (auto &b : ins)
            b.silenceFlags = ~uint64(0);
        for (auto &b : outs)
            b.silenceFlags = 0;
        for (auto ptr : ptrs)
            std::fill_n(ptr, n, 0.f);
        ProcessData d;
        d.processMode = kRealtime;
        d.symbolicSampleSize = kSample32;
        d.numSamples = n;
        d.numInputs = int(ins.size());
        d.numOutputs = int(outs.size());
        d.inputs = ins.empty() ? nullptr : ins.data();
        d.outputs = outs.data();
        d.processContext = &context;
        d.inputEvents = &events;
        d.inputParameterChanges = &params;
        if (trackPitch)
            track->beginTrackBlock(trackOffline, changed.load());
        auto result = processor->process(d);
        events.clear();
        params.clearQueue();
        if (result != kResultOk) {
            error = result;
            return;
        }
        if (mute)
            return;
        auto *l = outs[0].channelBuffers32[0];
        auto *r = outs[0].channelBuffers32[outs[0].numChannels >= 2 ? 1 : 0];
        for (UInt32 i = 0; i < n; i++) {
            left[i] += l[i];
            right[i] += r[i];
        }
    }
};
std::unique_ptr<Hosted> create() {
    return std::make_unique<Vst>();
}
NSArray *catalog() {
    return scan();
}
} // namespace Lada::Instruments
