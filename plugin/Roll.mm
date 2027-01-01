// Lada Roll — a single VST3 component with a per-instance Rust document.
#import <WebKit/WebKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include "Instrument.hpp"
#include "TrackHost.h"
namespace Lada::Instruments {
std::unique_ptr<Hosted> create();
NSArray *catalog();
} // namespace Lada::Instruments
#include "public.sdk/source/vst/vstsinglecomponenteffect.h"
#include "public.sdk/source/main/pluginfactory.h"
#include "public.sdk/source/common/pluginview.h"
#include "pluginterfaces/base/ibstream.h"
#include "pluginterfaces/vst/ivstevents.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "pluginterfaces/vst/ivstparameterchanges.h"
#include "pluginterfaces/vst/ivstprocesscontext.h"
#include <array>
#include <mutex>
#include <cstring>
extern CFBundleRef ghInst;
using namespace Steinberg;
using namespace Steinberg::Vst;
namespace Lada {
class Roll;
const FUID classId(0x34908C2A, 0xC7274520, 0xAC684831, 0x3532845B);
enum : ParamID { gainId = 1, bypassId = 2 };
static NSString *take(char *p) {
    if (!p)
        return nil;
    NSString *s = [NSString stringWithUTF8String:p];
    lr_free(p);
    return s;
}
static bool transfer(IBStream *stream, void *data, size_t bytes, bool writing) {
    auto *p = (uint8_t *)data;
    while (bytes) {
        int32 n = 0, chunk = int32(std::min<size_t>(bytes, 1048576));
        tresult r = writing ? stream->write(p, chunk, &n) : stream->read(p, chunk, &n);
        if (n <= 0 || n > chunk || (r != kResultOk && n != chunk))
            return false;
        p += n;
        bytes -= n;
    }
    return true;
}
class Roll final : public SingleComponentEffect {
  public:
    LRControl *control = nullptr;
    LRAudio *audio = nullptr;
    std::recursive_mutex ui;
    std::unique_ptr<Hosted> synth;
    NSString *destination = @"monitor";
    NSString *problem = nil;
    std::atomic<float> gain{0.5f};
    std::atomic<bool> bypass{false}, reset{true}, locked{false};
    std::atomic<unsigned> readers{0}, latency{0};
    std::atomic<int> dropped{0};
    std::atomic<float> level[2]{};
    bool tone = true, sendMidi = false;
    int capacity = 4096;
    double rate = 48000;
    double ppq = 0., bpm = 120.;
    int64 lastSample = 0;
    bool lastPlaying = false;
    uint32 blockLength = 0;
    std::vector<float> work;
    std::array<LRInput, 2048> events{};
    // Only the control thread can wait. A concurrent process call produces
    // silence instead of waiting for third-party preset/GUI operations.
    struct Change {
        Roll &r;
        explicit Change(Roll &r) : r(r) {
            r.locked = true;
            while (r.readers.load())
                std::this_thread::yield();
        }
        ~Change() { r.locked = false; }
    };
    struct Reader {
        Roll &r;
        explicit Reader(Roll &r) : r(r) { ++r.readers; }
        ~Reader() { --r.readers; }
    };
    static FUnknown *create(void *) { return static_cast<IComponent *>(new Roll()); }
    ~Roll() override { finish(); }
    tresult PLUGIN_API initialize(FUnknown *host) override {
        auto ok = SingleComponentEffect::initialize(host);
        if (ok != kResultOk)
            return ok;
        NSURL *resources = ghInst ? CFBridgingRelease(CFBundleCopyResourcesDirectoryURL(ghInst)) : nil;
        lr_tracks(lada_track_api());
        control = lr_new(&audio, resources.path.fileSystemRepresentation);
        if (!control || !audio)
            return kInternalError;
        addAudioOutput(STR16("Main"), SpeakerArr::kStereo);
        addEventInput(STR16("Keys / Trigger"), 16);
        addEventOutput(STR16("Notes + Pitch Bend"), 16);
        parameters.addParameter(STR16("Output"), nullptr, 0, 0.5, ParameterInfo::kCanAutomate, gainId);
        parameters.addParameter(STR16("Bypass"), nullptr, 1, 0.,
                                ParameterInfo::kCanAutomate | ParameterInfo::kIsBypass, bypassId);
        processContextRequirements.needTempo()
            .needProjectTimeMusic()
            .needTransportState()
            .needTimeSignature()
            .needCycleMusic();
        work.resize(5 * capacity);
        return kResultOk;
    }
    void finish() {
        if (control) {
            std::lock_guard<std::recursive_mutex> hold(ui);
            Change lock(*this);
            synth.reset();
            lr_drop(control, audio);
            control = nullptr;
            audio = nullptr;
        }
    }
    tresult PLUGIN_API terminate() override {
        finish();
        return SingleComponentEffect::terminate();
    }
    tresult PLUGIN_API setBusArrangements(SpeakerArrangement *, int32 ni, SpeakerArrangement *outputs,
                                          int32 no) override {
        return ni == 0 && no == 1 && outputs && outputs[0] == SpeakerArr::kStereo ? kResultTrue
                                                                                  : kResultFalse;
    }
    tresult PLUGIN_API canProcessSampleSize(int32 size) override {
        return (size == kSample32 || size == kSample64) ? kResultTrue : kResultFalse;
    }
    tresult PLUGIN_API setupProcessing(ProcessSetup &s) override {
        if (!(s.sampleRate >= 1000 && s.sampleRate <= 2000000) || s.maxSamplesPerBlock < 0 ||
            s.maxSamplesPerBlock > 1048576)
            return kInvalidArgument;
        auto r = SingleComponentEffect::setupProcessing(s);
        if (r != kResultTrue)
            return r;
        std::lock_guard<std::recursive_mutex> hold(ui);
        Change lock(*this);
        int n = std::max(4096, s.maxSamplesPerBlock);
        if (rate != s.sampleRate || capacity < n) {
            rate = s.sampleRate;
            capacity = n;
            work.resize(5 * n);
            lr_rate(control, rate);
            if (synth) {
                problem = synth->setup(rate, capacity);
                latency = synth->latency;
            }
        }
        reset = true;
        return kResultOk;
    }
    tresult PLUGIN_API setActive(TBool value) override {
        reset = true;
        if (!value && synth)
            synth->reset();
        return kResultOk;
    }
    tresult PLUGIN_API setProcessing(TBool) override {
        reset = true;
        return kResultOk;
    }
    uint32 PLUGIN_API getTailSamples() override { return uint32(rate * 5.); }
    uint32 PLUGIN_API getLatencySamples() override { return latency.load(); }
    tresult PLUGIN_API setParamNormalized(ParamID id, ParamValue val) override {
        if (id == gainId)
            gain = float(val);
        if (id == bypassId)
            bypass = val >= 0.5;
        return SingleComponentEffect::setParamNormalized(id, val);
    }
    void markChanged() { setDirty(true); }
    NSString *select(NSString *ident, NSDictionary *preset = nil, bool restoring = false) {
        bool monitor = [ident isEqual:@"monitor"], midi = [ident isEqual:@"midi"];
        std::unique_ptr<Hosted> candidate;
        NSString *failure = nil;
        if (!monitor && !midi) {
            if ([ident hasPrefix:@"v3-"])
                candidate = Instruments::create();
            else
                candidate = std::make_unique<Hosted>();
            failure = candidate->open(ident, preset, rate, capacity);
            if (failure && !restoring)
                return failure;
        }
        auto before = latency.load();
        {
            Change lock(*this);
            if (sendMidi && !midi)
                flushMidi = true;
            synth.swap(candidate);
            destination = [ident copy];
            tone = monitor;
            sendMidi = midi;
            problem = failure;
            latency = synth ? synth->latency : 0;
            reset = true;
            dropped = 0;
        }
        if (!restoring && before != latency.load() && getComponentHandler())
            getComponentHandler()->restartComponent(kLatencyChanged);
        return failure;
    }
    NSDictionary *route(bool list) {
        NSMutableDictionary *d = [@{
            @"id" : destination,
            @"name" : synth ? (synth->name ?: LadaLabel(@"AU unavailable", @"AU недоступен")) : (tone ? LadaLabel(@"Test tone", @"Тестовый тон") : @"MIDI → FL"),
            @"error" : problem ?: @"",
            @"lost" : @(dropped.load()),
            @"auError" : @(synth ? synth->error.load() : 0),
            @"latency" : @(latency.load()),
            @"depth" : synth ? synth->bindings() : @[],
            @"out" : @(eventOutputs.size() && eventOutputs[0]->isActive())
        } mutableCopy];
        if (synth)
            d[@"notice"] = synth->notice();
        if (list)
            d[@"list"] = [Lada::units() arrayByAddingObjectsFromArray:Instruments::catalog()];
        return d;
    }
    tresult PLUGIN_API getState(IBStream *s) override {
        if (!control || !s)
            return kInvalidArgument;
        std::lock_guard<std::recursive_mutex> hold(ui);
        @autoreleasepool {
            auto text = lr_save(control);
            if (!text)
                return kInternalError;
            NSData *score = [NSData dataWithBytes:text length:strlen(text)];
            lr_free(text);
            NSMutableDictionary *state = [@{
                @"sheet" : score,
                @"destination" : destination,
                @"level" : @(gain.load()),
                @"bypass" : @(bypass.load())
            } mutableCopy];
            if (synth) {
                state[@"depth"] = synth->bindings();
                NSDictionary *p = synth->state();
                if (p)
                    state[@"unit"] = p;
                else if (synth->initialized)
                    return kInternalError;
            }
            NSData *data = [NSPropertyListSerialization dataWithPropertyList:state
                                                                      format:NSPropertyListBinaryFormat_v1_0
                                                                     options:0
                                                                       error:nil];
            if (!data || data.length > 300u * 1024 * 1024)
                return kInternalError;
            uint32_t header[] = {0x0152414c, uint32_t(data.length)};
            return transfer(s, header, sizeof(header), true) &&
                           transfer(s, (void *)data.bytes, data.length, true)
                       ? kResultOk
                       : kResultFalse;
        }
    }
    tresult PLUGIN_API setState(IBStream *s) override {
        if (!control || !s)
            return kInvalidArgument;
        std::lock_guard<std::recursive_mutex> hold(ui);
        @autoreleasepool {
            uint32_t header[2]{};
            if (!transfer(s, header, sizeof(header), false) || header[0] != 0x0152414c || !header[1] ||
                header[1] > 300u * 1024 * 1024)
                return kResultFalse;
            NSMutableData *data = [NSMutableData dataWithLength:header[1]];
            if (!data || !transfer(s, data.mutableBytes, header[1], false))
                return kResultFalse;
            NSDictionary *d = [NSPropertyListSerialization propertyListWithData:data
                                                                        options:NSPropertyListImmutable
                                                                         format:nil
                                                                          error:nil];
            if (![d isKindOfClass:NSDictionary.class] || ![d[@"sheet"] isKindOfClass:NSData.class] ||
                ![d[@"destination"] isKindOfClass:NSString.class] ||
                ![d[@"level"] isKindOfClass:NSNumber.class] || ![d[@"bypass"] isKindOfClass:NSNumber.class] ||
                (d[@"unit"] && ![d[@"unit"] isKindOfClass:NSDictionary.class]))
                return kResultFalse;
            NSData *sheet = d[@"sheet"];
            if (!sheet.length || !lr_load(control, (const uint8_t *)sheet.bytes, sheet.length))
                return kResultFalse;
            select(d[@"destination"], d[@"unit"], true);
            if (synth && d[@"depth"]) {
                Change lock(*this);
                if (!synth->assign(d[@"depth"]))
                    problem = LadaLabel(@"Depth mapping unavailable. Using the stereo return.", @"Назначение глубины недоступно. Обрабатывается стереовыход.");
            }
            setParamNormalized(gainId, std::clamp([d[@"level"] doubleValue], 0., 1.));
            setParamNormalized(bypassId, [d[@"bypass"] boolValue] ? 1. : 0.);
            ++restored;
            return kResultOk;
        }
    }
    unsigned restored = 0;
    bool flushMidi = false;
    struct Events {
        Roll *r;
        IEventList *list;
        double ppq, inc;
    };
    static void send(void *ctx, uint32_t offset, uint8_t status, uint8_t x, uint8_t y, uint8_t bend) {
        auto &o = *static_cast<Events *>(ctx);
        if (o.r->synth)
            o.r->synth->midi(offset, status, x, y, bend);
        if (!o.r->sendMidi)
            return;
        if (!o.list) {
            ++o.r->dropped;
            return;
        }
        Event e{};
        e.busIndex = 0;
        e.sampleOffset = offset;
        e.ppqPosition = o.ppq + offset * o.inc;
        int16 ch = status & 15;
        if ((status & 240) == 0x90) {
            e.type = Event::kNoteOnEvent;
            e.noteOn = {ch, (int16)x, 0.f, y / 127.f, 0, ch * 128 + x};
        } else if ((status & 240) == 0x80) {
            e.type = Event::kNoteOffEvent;
            e.noteOff = {ch, (int16)x, 0.f, ch * 128 + x, 0.f};
        } else {
            uint8_t ctrl = (status & 240) == 0xe0 ? kPitchBend : (status & 240) == 0xd0 ? kAfterTouch : x;
            e.type = Event::kLegacyMIDICCOutEvent;
            e.midiCCOut = {ctrl, (int8)ch, (int8)((status & 240) == 0xb0 ? y : x), (int8)y};
        }
        if (o.list->addEvent(e) != kResultOk)
            ++o.r->dropped;
    }
    // The host can deliver many automation points in one buffer. Build the
    // gain envelope in preallocated storage and advance the bypass latch even
    // on zero-frame parameter flushes.
    void automation(IParameterChanges *changes, float *envelope, int n) {
        if (envelope)
            std::fill_n(envelope, n, gain.load() * 2.f);
        if (!changes)
            return;
        for (int i = 0; i < changes->getParameterCount(); i++) {
            auto *q = changes->getParameterData(i);
            if (!q)
                continue;
            int32 last = -1;
            float value = gain.load();
            for (int32 j = 0; j < q->getPointCount(); ++j) {
                int32 at = 0;
                ParamValue v = 0.;
                if (q->getPoint(j, at, v) != kResultOk || !std::isfinite(v))
                    continue;
                if (q->getParameterId() == bypassId)
                    bypass = v >= 0.5;
                if (q->getParameterId() != gainId)
                    continue;
                auto next = std::clamp(float(v), 0.f, 1.f);
                if (envelope && n > 0) {
                    at = std::clamp(at, 0, n - 1);
                    if (at < last)
                        continue;
                    if (at == last)
                        envelope[at] = next * 2.f;
                    else
                        for (int32 k = last + 1; k <= at; k++)
                            envelope[k] = 2.f * (value + (next - value) * float(k - last) / float(at - last));
                    last = at;
                }
                value = next;
                gain = value;
            }
            if (envelope && last >= 0)
                std::fill(envelope + last + 1, envelope + n, value * 2.f);
        }
    }
    tresult PLUGIN_API process(ProcessData &data) override;
    IPlugView *PLUGIN_API createView(FIDString name) override;
};

tresult PLUGIN_API Roll::process(ProcessData &data) {
    const int n = data.numSamples;
    if (n <= 0) {
        automation(data.inputParameterChanges, nullptr, 0);
        return kResultOk;
    }
    auto *out = data.outputs && data.numOutputs > 0 ? data.outputs : nullptr;
    auto clear = [&] {
        if (out && out->channelBuffers32) {
            out->silenceFlags = 3;
            for (int i = 0; i < out->numChannels; i++)
                if (out->channelBuffers32[i])
                    memset(out->channelBuffers32[i], 0, n * (data.symbolicSampleSize == kSample64 ? 8 : 4));
        }
    };
    Reader reader(*this);
    if (locked.load() || !audio || n > capacity || work.size() < size_t(5 * capacity)) {
        clear();
        return kResultOk;
    }
    float *gainEnvelope = work.data() + 2 * capacity;
    automation(data.inputParameterChanges, gainEnvelope, n);
    const auto *c = data.processContext;
    const auto flags = c ? c->state : 0;
    const bool running = (flags & ProcessContext::kPlaying) != 0;
    if ((flags & ProcessContext::kTempoValid) && c->tempo >= 1 && c->tempo <= 2000)
        bpm = c->tempo;
    if ((flags & ProcessContext::kProjectTimeMusicValid) && std::isfinite(c->projectTimeMusic))
        ppq = c->projectTimeMusic;
    else if (c && (!lastPlaying || lastSample + blockLength != c->projectTimeSamples))
        ppq = double(c->projectTimeSamples) * bpm / (60. * rate);
    const double inc = bpm / (60. * rate);
    const bool muted = bypass.load();
    LRClock clock{rate, bpm, ppq, running, reset.exchange(false), tone, muted, data.processMode == kOffline};
    Events target{this, data.outputEvents, ppq, inc};
    if (flushMidi && data.outputEvents) {
        flushMidi = false;
        for (int ch = 0; ch < 16; ch++) {
            Event e{};
            e.type = Event::kLegacyMIDICCOutEvent;
            e.midiCCOut = {123, (int8)ch, 0, 0};
            data.outputEvents->addEvent(e);
            e.midiCCOut = {kPitchBend, (int8)ch, 0, 64};
            data.outputEvents->addEvent(e);
        }
    }
    if (synth) {
        synth->beat = ppq;
        synth->tempo = bpm;
        synth->projectSample = c ? double(c->projectTimeSamples) : 0.;
        synth->playing = running;
        synth->trackOffline = clock.offline;
        synth->changed = running != lastPlaying || clock.reset;
        synth->cycling = (flags & ProcessContext::kCycleActive) != 0;
        if (flags & ProcessContext::kCycleValid) {
            synth->cycleStart = c->cycleStartMusic;
            synth->cycleEnd = c->cycleEndMusic;
        }
        if ((flags & ProcessContext::kTimeSigValid) && c->timeSigNumerator > 0 && c->timeSigDenominator > 0) {
            synth->numerator = c->timeSigNumerator;
            synth->denominator = c->timeSigDenominator;
        }
    }
    lastPlaying = running;
    lastSample = c ? c->projectTimeSamples : 0;
    blockLength = n;
    size_t count = 0;
    if (auto *list = data.inputEvents) {
        int num = list->getEventCount();
        for (int i = 0; i < num; i++) {
            Event e{};
            if (list->getEvent(i, e) != kResultOk || e.busIndex != 0)
                continue;
            if (e.type != Event::kNoteOnEvent && e.type != Event::kNoteOffEvent)
                continue;
            bool on = e.type == Event::kNoteOnEvent;
            int k = on ? e.noteOn.pitch : e.noteOff.pitch;
            int id = on ? e.noteOn.noteId : e.noteOff.noteId;
            int ch = on ? e.noteOn.channel : e.noteOff.channel;
            if (k < 0 || k > 127 || ch < 0 || ch > 15)
                continue;
            if (id < 0)
                id = -1 - k - 128 * ch;
            int v = on && std::isfinite(e.noteOn.velocity)
                        ? int(std::round(127.f * std::clamp(e.noteOn.velocity, 0.f, 1.f)))
                        : 0;
            if (count == events.size()) {
                reset = true;
                ++dropped;
                break;
            }
            events[count++] = {std::clamp(e.sampleOffset, 0, n - 1), id, k, v};
        }
    }
    float *l = work.data(), *r = l + capacity;
    if (!lr_process(audio, &clock, l, r, n, events.data(), count, &target, &Roll::send,
                    synth && !muted ? synth->returnMask() : 0)) {
        clear();
        reset = true;
        return kResultOk;
    }
    if (synth) {
        // Keep the shared destination's automation off dedicated tracks.
        float *a=work.data()+3*capacity, *b=a+capacity;
        std::fill_n(a,n,0.f);std::fill_n(b,n,0.f);
        synth->render(a,b,n,muted);
        if (!muted && synth->returnMask())
            lr_return(audio, a, b, n, rate);
        for(int i=0;i<n;++i){l[i]+=a[i];r[i]+=b[i];}
    }
    lr_finish_mix(audio,l,r,n);
    // Measure the instrument return before the wrapper's gain automation.
    // The Rust side copies only the two requested test windows.
    lr_measure(audio, l, r, n, rate, !running && !sendMidi && !muted && count == 0);
    if (running)
        ppq += inc * n;
    if (!out || out->numChannels != 2 || !out->channelBuffers32 || !out->channelBuffers32[0] ||
        !out->channelBuffers32[1])
        return kResultOk;
    out->silenceFlags = 0;
    for (int channel = 0; channel < 2; channel++) {
        float peak = 0.f;
        const float *source = channel ? r : l;
        for (int i = 0; i < n; ++i) {
            float sample = muted ? 0.f : source[i] * gainEnvelope[i];
            if (!std::isfinite(sample))
                sample = 0;
            if (data.symbolicSampleSize == kSample64)
                out->channelBuffers64[channel][i] = sample;
            else
                out->channelBuffers32[channel][i] = sample;
            peak = std::max(peak, std::abs(sample));
        }
        if (!peak)
            out->silenceFlags |= 1ull << channel;
        level[channel].store(peak);
    }
    return kResultOk;
}
} // namespace Lada

@interface LadaRollScriptHandler : NSObject <WKScriptMessageHandler, WKNavigationDelegate>
@property(nonatomic, weak) WKWebView *web;
@property(nonatomic, assign) Lada::Roll *roll;
@property(nonatomic, assign) unsigned restore;
@end
@implementation LadaRollScriptHandler
- (void)webView:(WKWebView *)view
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    NSString *url = action.request.URL.absoluteString;
    handler((!url || [url isEqual:@"about:blank"]) ? WKNavigationActionPolicyAllow
                                                   : WKNavigationActionPolicyCancel);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
    if (self.roll)
        [view loadHTMLString:LadaPage(Lada::take(lr_html())) baseURL:nil];
}
- (void)reply:(NSDictionary *)object {
    if (!self.roll || !self.web)
        return;
    [self.web callAsyncJavaScript:@"window.ladaReply(reply)"
                        arguments:@{@"reply" : object}
                          inFrame:nil
                   inContentWorld:WKContentWorld.pageWorld
                completionHandler:nil];
}
- (void)handle:(NSDictionary *)m {
    Lada::Roll *r = self.roll;
    if (!r)
        return;
    std::lock_guard<std::recursive_mutex> guard(r->ui);
    NSString *method = m[@"method"];
    NSDictionary *args = m[@"args"];
    id ident = m[@"id"];
    if (!r->control) {
        [self reply:@{@"id" : ident, @"error" : LadaLabel(@"Session closed", @"Сессия закрыта")}];
        return;
    }
    if ([method isEqual:@"vstDepth"]) {
        auto error = LadaLabel(@"Choose an available instrument and a different target for each lane.",
                               @"Выберите инструмент и разные параметры для каждой оси.");
        auto *instrument = r->synth.get();
        if (!instrument || ![r->destination isEqual:args[@"id"]]) {
            [self reply:@{@"id" : ident, @"error" : error}];
            return;
        }
        if (args[@"depth"]) {
            bool accepted;
            {
                Lada::Roll::Change lock(*r);
                accepted = instrument->assign(args[@"depth"]);
                if (accepted)
                    r->reset = true;
            }
            if (!accepted) {
                [self reply:@{@"id" : ident, @"error" : error}];
                return;
            }
            r->markChanged();
        }
        [self reply:@{@"id" : ident, @"value" : @{@"depth" : instrument->bindings(),
                    @"targets" : args[@"depth"] ? @[] : instrument->targets()}}];
        return;
    }
    if ([method isEqual:@"vstUnits"] || [method isEqual:@"vstChoose"] || [method isEqual:@"vstShow"]) {
        NSString *error = nil;
        if ([method isEqual:@"vstChoose"]) {
            NSString *key = args[@"id"];
            if (![key isKindOfClass:NSString.class])
                return;
            if (![r->destination isEqual:key] || r->problem) {
                error = r->select(key);
                if (!error) {
                    r->markChanged();
                    // Omnisphere 2 initializes its factory sound when the
                    // editor is first shown. Restored AU presets work headless.
                    if (r->synth && [r->synth->name localizedCaseInsensitiveContainsString:@"Omnisphere"])
                        error = r->synth->show(self.web.window);
                }
            }
        } else if ([method isEqual:@"vstShow"]) {
            error = r->synth ? r->synth->show(self.web.window) : LadaLabel(@"Choose an Audio Unit first", @"Сначала выберите Audio Unit");
            if (!error)
                r->markChanged();
        }
        [self reply:error ? @{@"id" : ident, @"error" : error} : @{@"id" : ident, @"value" : r->route(true)}];
        return;
    }
    if ([method isEqual:@"vstPanic"]) {
        r->dropped = 0;
        if (r->synth)
            r->synth->error = 0;
    }
    if ([method isEqual:@"copySetup"]) {
        NSString *content = args[@"text"];
        if (![content isKindOfClass:NSString.class])
            return;
        [NSPasteboard.generalPasteboard clearContents];
        BOOL ok = [NSPasteboard.generalPasteboard setString:content forType:NSPasteboardTypeString];
        [self reply:@{@"id" : ident, @"value" : @(ok)}];
        return;
    }
    NSData *request = [NSJSONSerialization dataWithJSONObject:m options:0 error:nil];
    if (!request)
        return;
    bool modified = false;
    NSString *s = [[NSString alloc] initWithData:request encoding:NSUTF8StringEncoding];
    char *raw = lr_rpc(r->control, s.UTF8String, &modified);
    if (modified)
        r->markChanged();
    if (!raw) {
        [self reply:@{@"id" : ident, @"error" : LadaLabel(@"Lada editor error", @"Ошибка редактора Lada")}];
        return;
    }
    NSData *data = [NSData dataWithBytes:raw length:strlen(raw)];
    lr_free(raw);
    NSMutableDictionary *reply = [NSJSONSerialization JSONObjectWithData:data
                                                                 options:NSJSONReadingMutableContainers
                                                                   error:nil];
    if ([method isEqual:@"poll"] && reply[@"value"]) {
        if (r->synth && r->synth->service()) {
            r->markChanged();
            if (r->latency.exchange(r->synth->latency) != r->synth->latency && r->getComponentHandler())
                r->getComponentHandler()->restartComponent(kLatencyChanged);
        }
        NSMutableDictionary *v = reply[@"value"];
        v[@"peaks"] = @[ @(r->level[0].load()), @(r->level[1].load()) ];
        v[@"unit"] = r->route(false);
        if (self.restore != r->restored) {
            self.restore = r->restored;
            v[@"restored"] = @YES;
        }
    }
    if (reply)
        [self reply:reply];
}
- (void)fileDialog:(NSDictionary *)m {
    NSString *method = m[@"method"];
    BOOL save = [method isEqual:@"save"];
    NSString *ext = m[@"args"][@"format"] ?: @"lada";
    if ([ext isEqual:@"mid1"])
        ext = @"mid";
    if (![@[ @"wav", @"mid", @"tun", @"scl", @"kbm", @"scala", @"lada", @"ladasynth", @"stems", @"midstems", @"mpe" ]
            containsObject:ext])
        return;
    BOOL folder = save && [@[ @"mpe", @"midstems", @"stems", @"scala" ] containsObject:ext];
    NSSavePanel *panel = save && !folder ? [NSSavePanel savePanel] : [NSOpenPanel openPanel];
    UTType *type = folder ? nil : [UTType typeWithFilenameExtension:ext];
    if (type)
        panel.allowedContentTypes = @[ type ];
    if ([method isEqual:@"partFile"] && ([m[@"args"][@"wave"] boolValue] ||
        [m[@"args"][@"rift"] boolValue] || [m[@"args"][@"sound"] boolValue])) {
        UTType *sound = [UTType typeWithFilenameExtension:@"ladasynth"];
        if (type && sound)
            panel.allowedContentTypes = @[ type, sound ];
    }
    panel.canCreateDirectories = YES;
    if (folder) {
        NSOpenPanel *dir = (NSOpenPanel *)panel;
        dir.canChooseFiles = NO;
        dir.canChooseDirectories = YES;
    } else if (save) {
        NSString *title = m[@"args"][@"title"] ?: @"Lada Roll";
        panel.nameFieldStringValue = [NSString
            stringWithFormat:@"%@.%@", [title stringByReplacingOccurrencesOfString:@"/" withString:@"-"],
                             ext];
    }
    [panel beginSheetModalForWindow:self.web.window
                  completionHandler:^(NSModalResponse result) {
                      if (!self.roll)
                          return;
                      if (result != NSModalResponseOK) {
                          [self reply:@{@"id" : m[@"id"], @"value" : NSNull.null}];
                          return;
                      }
                      NSMutableDictionary *selected = [m mutableCopy];
                      NSString *path = panel.URL.path;
                      if (folder) {
                          unsigned i = 1;
                          do {
                              path = [panel.URL.path
                                  stringByAppendingPathComponent:[NSString
                                                                     stringWithFormat:@"Lada Roll %u", i++]];
                          } while ([NSFileManager.defaultManager fileExistsAtPath:path]);
                      }
                      selected[@"path"] = path;
                      [self handle:selected];
                  }];
}
- (void)userContentController:(WKUserContentController *)controller
      didReceiveScriptMessage:(WKScriptMessage *)message {
    if (!self.roll || !message.frameInfo.isMainFrame || ![message.body isKindOfClass:NSDictionary.class])
        return;
    NSMutableDictionary *m = [message.body mutableCopy];
    [m removeObjectForKey:@"path"];
    if (![m[@"id"] isKindOfClass:NSNumber.class] || ![m[@"method"] isKindOfClass:NSString.class] ||
        ![m[@"args"] isKindOfClass:NSDictionary.class])
        return;
    if ([m[@"method"] isEqual:@"setLanguage"]) {
        if (LadaSetLanguage(m[@"args"][@"language"]))
            [self.web loadHTMLString:LadaPage(Lada::take(lr_html())) baseURL:nil];
        return;
    }
    if ([@[
            @"open", @"save", @"sample", @"midiImport", @"readPhrase", @"scaleFile", @"partFile",
            @"registerFile", @"waveFile", @"riftFile"
        ] containsObject:m[@"method"]])
        [self fileDialog:m];
    else
        [self handle:m];
}
@end

namespace Lada {
class EditorView final : public CPluginView {
    IPtr<Roll> roll;
    WKWebView *web = nil;
    LadaRollScriptHandler *bridge = nil;

  public:
    explicit EditorView(Roll *r) : roll(r) { rect = {0, 0, 1100, 680}; }
    ~EditorView() override { detach(); }
    tresult PLUGIN_API isPlatformTypeSupported(FIDString platform) override {
        return platform && !strcmp(platform, kPlatformTypeNSView) ? kResultTrue : kResultFalse;
    }
    tresult PLUGIN_API attached(void *parent, FIDString platform) override {
        if (!parent || web || !roll->control || isPlatformTypeSupported(platform) != kResultTrue)
            return kResultFalse;
        auto *container = (__bridge NSView *)parent;
        if (![container isKindOfClass:NSView.class])
            return kResultFalse;
        NSString *source = take(lr_html());
        if (!source)
            return kInternalError;
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        bridge = [LadaRollScriptHandler new];
        bridge.roll = roll.get();
        bridge.restore = roll->restored;
        [config.userContentController addScriptMessageHandler:bridge name:@"lada"];
        web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, rect.getWidth(), rect.getHeight())
                                 configuration:config];
        web.navigationDelegate = bridge;
        bridge.web = web;
        web.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        [container addSubview:web];
        [web loadHTMLString:LadaPage(source) baseURL:nil];
        return CPluginView::attached(parent, platform);
    }
    void detach() {
        if (!web)
            return;
        lr_cancel_entry(roll->control);
        if (roll->synth)
            roll->synth->close();
        bridge.roll = nullptr;
        [web.configuration.userContentController removeScriptMessageHandlerForName:@"lada"];
        web.navigationDelegate = nil;
        [web stopLoading];
        [web removeFromSuperview];
        web = nil;
        bridge = nil;
    }
    tresult PLUGIN_API removed() override {
        detach();
        return CPluginView::removed();
    }
    tresult PLUGIN_API onSize(ViewRect *size) override {
        if (!size)
            return kInvalidArgument;
        if (web)
            [web setFrameSize:NSMakeSize(size->getWidth(), size->getHeight())];
        return CPluginView::onSize(size);
    }
    tresult PLUGIN_API canResize() override { return kResultTrue; }
    tresult PLUGIN_API checkSizeConstraint(ViewRect *size) override {
        if (!size)
            return kInvalidArgument;
        size->right = size->left + std::clamp<int32>(size->getWidth(), 840, 4096);
        size->bottom = size->top + std::clamp<int32>(size->getHeight(), 500, 2304);
        return kResultTrue;
    }
};
IPlugView *PLUGIN_API Roll::createView(FIDString name) {
    if (name && !strcmp(name, ViewType::kEditor))
        return new EditorView(this);
    return nullptr;
}
} // namespace Lada
BEGIN_FACTORY_DEF("Mar Zinger", "https://github.com/RPogodin/lada", "")
DEF_CLASS2(INLINE_UID_FROM_FUID(Lada::classId), PClassInfo::kManyInstances, kVstAudioEffectClass, "Lada Roll",
           0, PlugType::kInstrumentSynth, LADA_VERSION, kVstVersionString, Lada::Roll::create)
END_FACTORY
