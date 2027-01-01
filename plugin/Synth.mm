// Two independent MIDI instruments. No transport, MIDI output or nested host.
#include "Synth.h"
#include "../native/language.h"
#include "TrackPitch.h"
#include "pluginterfaces/base/ibstream.h"
#include "pluginterfaces/vst/ivstevents.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "pluginterfaces/vst/ivstparameterchanges.h"
#include "pluginterfaces/vst/ivstprocesscontext.h"
#include "public.sdk/source/common/pluginview.h"
#include "public.sdk/source/main/pluginfactory.h"
#include "public.sdk/source/vst/vstnoteexpressiontypes.h"
#include "public.sdk/source/vst/vstsinglecomponenteffect.h"
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <WebKit/WebKit.h>
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstring>
#include <mutex>
#include <thread>
#include <vector>

extern CFBundleRef ghInst;
using namespace Steinberg;
using namespace Steinberg::Vst;
namespace LadaSynth {

#if LADA_RIFT
constexpr bool isRift = true;
#define LS_TITLE "Lada Rift"
#define LSHandler LadaRiftScriptHandler
const FUID classId(0x9CA66ACC, 0xE3454174, 0x991AE353, 0x5DC214F8);
#else
constexpr bool isRift = false;
#define LS_TITLE "Lada Wave"
#define LSHandler LadaWaveScriptHandler
const FUID classId(0x8CB52463, 0x8619426B, 0x9665ABD2, 0x0372D159);
#endif

constexpr size_t maxBytes = Lada::ProgramHeader::limit;
static NSString *consume(char *p) {
    if (!p)
        return nil;
    NSString *s = [NSString stringWithUTF8String:p];
    ls_free(p);
    return s;
}
static id decode(char *p) {
    NSString *s = consume(p);
    return s ? [NSJSONSerialization JSONObjectWithData:[s dataUsingEncoding:NSUTF8StringEncoding]
                                               options:0
                                                 error:nil]
             : nil;
}
static void name(NSString *source, String128 dest) {
    size_t n = std::min<NSUInteger>(source.length, 127);
    [source getCharacters:reinterpret_cast<unichar *>(dest) range:NSMakeRange(0, n)];
    dest[n] = 0;
}
static bool transfer(IBStream *s, void *p, size_t len, bool save) {
    if (!s)
        return false;
    auto *buf = static_cast<uint8_t *>(p);
    while (len) {
        int32 size = static_cast<int32>(len), n = 0;
        tresult ok = save ? s->write(buf, size, &n) : s->read(buf, size, &n);
        if (n <= 0 || n > size || (ok != kResultOk && n != size))
            return false;
        len -= n;
        buf += n;
    }
    return true;
}

class Knob final : public RangeParameter {
    bool logarithmic;

  public:
    Knob(const ParameterInfo &info, double low, double high, bool log)
        : RangeParameter(info, low, high), logarithmic(log) {
        setPrecision(info.stepCount ? 0 : 2);
        setNormalized(info.defaultNormalizedValue);
    }
    ParamValue toPlain(ParamValue v) const override {
        return logarithmic ? minPlain * std::pow(maxPlain / minPlain, v) : RangeParameter::toPlain(v);
    }
    ParamValue toNormalized(ParamValue v) const override {
        return logarithmic
                   ? std::log(std::clamp(v, minPlain, maxPlain) / minPlain) / std::log(maxPlain / minPlain)
                   : RangeParameter::toNormalized(v);
    }
};

struct Packet {
    LSEvent event;
    uint32_t order;
};
constexpr CtrlNumber midiCodes[] = {
    kPitchBend,        kAfterTouch,     74,
    kCtrlSustainOnOff, kCtrlExpression, kCtrlAllNotesOff,
    kCtrlAllSoundsOff, kCtrlModWheel,   kCtrlResetAllCtrlers,
};
static constexpr ParamID midiId(int channel, int i) { return 1000 + channel * 16 + i; }
static bool validChannel(int32 bus, int16 ch) { return !bus && ch >= 0 && ch < 16; }

class Synth final : public SingleComponentEffect,
                    public IMidiMapping,
                    public INoteExpressionController,
                    public Lada::ITrackPitch {
    using Parent = SingleComponentEffect;
    LSAudio *audio = nullptr;
    NoteExpressionTypeContainer expressions;
    std::array<bool, 32> visible{}, editing{};
    std::atomic<bool> reset{true};
    std::atomic<bool> changing{false};
    std::atomic<unsigned> readers{0};
    std::vector<float> work;
    std::vector<Packet> packets;
    std::vector<LSEvent> ordered;
    double rate = 48000.;
    int capacity = 4096;
    size_t used = 0;
    bool overflow = false, trackOffline = false;
    struct Writer {
        Synth &owner;
        explicit Writer(Synth &s) : owner(s) {
            owner.changing = true;
            while (owner.readers.load())
                std::this_thread::yield();
        }
        ~Writer() { owner.changing = false; }
    };
    struct Reader {
        Synth &owner;
        explicit Reader(Synth &s) : owner(s) { ++owner.readers; }
        ~Reader() { --owner.readers; }
    };
    void append(LSEvent e) {
        if (used == packets.size()) {
            overflow = true;
            return;
        }
        packets[used] = {e, uint32_t(used)};
        ++used;
    }
    void collect(ProcessData &data);
    void finish() {
        std::lock_guard<std::recursive_mutex> lock(ui);
        if (control) {
            Writer stop(*this);
            ls_drop(control, audio);
            control = nullptr;
            audio = nullptr;
        }
    }

  public:
    LSControl *control = nullptr;
    std::recursive_mutex ui;
    unsigned revision = 0;
    unsigned programRevision = 0;
    static FUnknown *create(void *) { return static_cast<IComponent *>(new Synth()); }
    ~Synth() override { finish(); }
    OBJ_METHODS(Synth, SingleComponentEffect)
    DEFINE_INTERFACES
    DEF_INTERFACE(IMidiMapping)
    DEF_INTERFACE(INoteExpressionController)
    DEF_INTERFACE(Lada::ITrackPitch)
    END_DEFINE_INTERFACES(SingleComponentEffect)
    REFCOUNT_METHODS(SingleComponentEffect)

    void PLUGIN_API beginTrackBlock(TBool offline, TBool changed) override {
        if (changed || trackOffline != bool(offline))
            reset = true;
        trackOffline = offline;
    }
    tresult PLUGIN_API followTrackPitch() override {
        std::lock_guard<std::recursive_mutex> lock(ui);
        return (control && ls_follow(control)) ? kResultOk : kResultFalse;
    }

    tresult PLUGIN_API initialize(FUnknown *host) override {
        const auto result = Parent::initialize(host);
        if (result != kResultOk)
            return result;
        control = ls_new(isRift, &audio);
        if (!control || !audio)
            return kInternalError;
        addAudioOutput(STR16("Main"), SpeakerArr::kStereo);
        addEventInput(STR16("Notes"), 16);
        processContextRequirements.needTempo();
        work.resize(2 * capacity);
        packets.resize(16384);
        ordered.resize(packets.size());
        NSArray *items = decode(ls_describe(control));
        if (![items isKindOfClass:NSArray.class] || !items.count)
            return kInternalError;
        for (NSDictionary *item in items) {
            ParameterInfo info{};
            info.id = [item[@"id"] unsignedIntValue];
            if (info.id >= visible.size())
                return kInternalError;
            visible[info.id] = true;
            name(item[@"name"], info.title);
            name(item[@"name"], info.shortTitle);
            name(item[@"unit"], info.units);
            info.stepCount = [item[@"steps"] intValue];
            info.defaultNormalizedValue = [item[@"value"] doubleValue];
            info.flags = ParameterInfo::kCanAutomate;
            if (info.id == 2)
                info.flags |= ParameterInfo::kIsBypass;
            parameters.addParameter(new Knob(info, [item[@"min"] doubleValue], [item[@"max"] doubleValue],
                                             [item[@"log"] boolValue]));
        }
        for (int16 ch = 0; ch < 16; ++ch) {
            for (size_t i = 0; i < std::size(midiCodes); ++i) {
                String128 title{};
                name([NSString stringWithFormat:@"MIDI %d / %d", ch + 1, midiCodes[i]], title);
                double initial = i == 0 ? 0.5 : i == 2 ? 64. / 127. : i == 4 ? 1. : 0.;
                parameters.addParameter(title, nullptr, 0, initial,
                                        ParameterInfo::kIsHidden | ParameterInfo::kIsReadOnly,
                                        midiId(ch, int(i)));
            }
        }
        constexpr auto bi = NoteExpressionTypeInfo::kIsBipolar;
        expressions.addNoteExpressionType(new RangeNoteExpressionType(
            kTuningTypeID, STR16("Pitch"), STR16("Pitch"), STR16("ct"), -1, 0., -12000., 12000., bi, 2));
        expressions.addNoteExpressionType(new RangeNoteExpressionType(
            kPanTypeID, STR16("Pan"), STR16("Pan"), STR16("%"), -1, 0., -100., 100., bi, 1));
        expressions.addNoteExpressionType(new RangeNoteExpressionType(
            kVolumeTypeID, STR16("Level"), STR16("Level"), STR16("%"), -1, 100., 0., 400., 0, 1));
        expressions.addNoteExpressionType(new RangeNoteExpressionType(
            kBrightnessTypeID, STR16("Brightness"), STR16("Light"), STR16("%"), -1, 0., -100., 100., bi, 1));
        return kResultOk;
    }
    tresult PLUGIN_API terminate() override {
        finish();
        expressions.removeAll();
        return Parent::terminate();
    }
    tresult PLUGIN_API getMidiControllerAssignment(int32 bus, int16 ch, CtrlNumber cc, ParamID &id) override {
        if (validChannel(bus, ch))
            for (size_t i = 0; i < std::size(midiCodes); ++i)
                if (cc == midiCodes[i]) {
                    id = midiId(ch, int(i));
                    return kResultOk;
                }
        return kResultFalse;
    }
    int32 PLUGIN_API getNoteExpressionCount(int32 bus, int16 ch) override {
        return validChannel(bus, ch) ? expressions.getNoteExpressionCount() : 0;
    }
    tresult PLUGIN_API getNoteExpressionInfo(int32 bus, int16 ch, int32 i,
                                             NoteExpressionTypeInfo &out) override {
        return validChannel(bus, ch) ? expressions.getNoteExpressionInfo(i, out) : kResultFalse;
    }
    tresult PLUGIN_API getNoteExpressionStringByValue(int32 bus, int16 ch, NoteExpressionTypeID id,
                                                      NoteExpressionValue v, String128 s) override {
        return validChannel(bus, ch) ? expressions.getNoteExpressionStringByValue(id, v, s) : kResultFalse;
    }
    tresult PLUGIN_API getNoteExpressionValueByString(int32 bus, int16 ch, NoteExpressionTypeID id,
                                                      const TChar *s, NoteExpressionValue &v) override {
        return validChannel(bus, ch) ? expressions.getNoteExpressionValueByString(id, s, v) : kResultFalse;
    }
    tresult PLUGIN_API setBusArrangements(SpeakerArrangement *, int32 ni, SpeakerArrangement *out,
                                          int32 no) override {
        return ni == 0 && no == 1 && out && out[0] == SpeakerArr::kStereo ? kResultTrue : kResultFalse;
    }
    tresult PLUGIN_API canProcessSampleSize(int32 size) override {
        return size == kSample32 || size == kSample64 ? kResultTrue : kResultFalse;
    }
    tresult PLUGIN_API setupProcessing(ProcessSetup &s) override {
        if (!(s.sampleRate >= 1000. && s.sampleRate <= 2000000.) || s.maxSamplesPerBlock < 0 ||
            s.maxSamplesPerBlock > 1048576)
            return kInvalidArgument;
        auto r = Parent::setupProcessing(s);
        if (r != kResultTrue)
            return r;
        std::lock_guard<std::recursive_mutex> lock(ui);
        Writer stop(*this);
        rate = s.sampleRate;
        capacity = std::max<int32>(4096, s.maxSamplesPerBlock);
        work.resize(2 * capacity);
        reset = true;
        return kResultOk;
    }
    tresult PLUGIN_API setActive(TBool) override {
        reset = true;
        return kResultOk;
    }
    tresult PLUGIN_API setProcessing(TBool) override {
        reset = true;
        return kResultOk;
    }
    uint32 PLUGIN_API getTailSamples() override { return uint32(rate * 10.); }
    tresult PLUGIN_API setParamNormalized(ParamID id, ParamValue v) override {
        if (!std::isfinite(v))
            return kInvalidArgument;
        std::lock_guard<std::recursive_mutex> lock(ui);
        if (id < visible.size() && visible[id] && control) {
            ls_param(control, id, v);
            ++revision;
        }
        return Parent::setParamNormalized(id, v);
    }
    ParamValue PLUGIN_API getParamNormalized(ParamID id) override {
        std::lock_guard<std::recursive_mutex> lock(ui);
        if (id < visible.size() && visible[id] && control)
            return ls_get(control, id);
        return Parent::getParamNormalized(id);
    }
    void endGesture() {
        for (ParamID i = 0; i < editing.size(); ++i)
            if (editing[i]) {
                endEdit(i);
                editing[i] = false;
            }
    }
    bool syncParams(bool notify, bool drag = false, uint32 touched = 0xffffffffu) {
        bool changed = false;
        for (ParamID i = 0; i < visible.size(); ++i) {
            if (!visible[i])
                continue;
            const double v = ls_get(control, i);
            if (std::abs(v - Parent::getParamNormalized(i)) < 1e-8)
                continue;
            changed = true;
            const bool send = notify && i < 32 && (touched & (1u << i));
            if (send && !editing[i]) {
                beginEdit(i);
                editing[i] = true;
            }
            Parent::setParamNormalized(i, v);
            if (send)
                performEdit(i, v);
        }
        if (notify) {
            if (!drag)
                endGesture();
            setDirty(true);
        }
        return changed;
    }
    tresult PLUGIN_API getState(IBStream *s) override {
        std::lock_guard<std::recursive_mutex> lock(ui);
        if (!control)
            return kResultFalse;
        NSString *str = consume(ls_state(control));
        NSData *bytes = [str dataUsingEncoding:NSUTF8StringEncoding];
        if (!bytes.length || bytes.length > maxBytes)
            return kResultFalse;
        Lada::ProgramHeader header;
        header.size = uint32(bytes.length);
        return transfer(s, &header, sizeof(header), true) &&
                       transfer(s, const_cast<void *>(bytes.bytes), bytes.length, true)
                   ? kResultOk
                   : kResultFalse;
    }
    tresult PLUGIN_API setState(IBStream *s) override {
        Lada::ProgramHeader header;
        if (!transfer(s, &header, sizeof(header), false) || !header.valid())
            return kResultFalse;
        std::vector<uint8_t> bytes(header.size);
        if (!transfer(s, bytes.data(), bytes.size(), false))
            return kResultFalse;
        std::lock_guard<std::recursive_mutex> lock(ui);
        if (!control || !ls_load(control, bytes.data(), bytes.size()))
            return kResultFalse;
        syncParams(false);
        programRevision = ++revision;
        return kResultOk;
    }
    tresult PLUGIN_API process(ProcessData &data) override;
    IPlugView *PLUGIN_API createView(FIDString name) override;
};

void Synth::collect(ProcessData &data) {
    used = 0;
    overflow = false;
    auto time = [&](int32 t) { return uint32_t(std::clamp<int32>(t, 0, std::max(0, data.numSamples - 1))); };
    if (auto *changes = data.inputParameterChanges) {
        int32 n = changes->getParameterCount();
        for (int32 i = 0; i < n && !overflow && i < 16384; ++i) {
            auto *q = changes->getParameterData(i);
            if (!q)
                continue;
            const auto id = q->getParameterId();
            const auto size = q->getPointCount();
            for (int32 j = 0; j < size && !overflow && j < 16384; ++j) {
                int32 t;
                ParamValue v;
                if (q->getPoint(j, t, v) == kResultOk && std::isfinite(v)) {
                    append({time(t), 0, 0, id, -1, v, 0.});
                }
            }
        }
    }
    if (auto *events = data.inputEvents) {
        const auto n = events->getEventCount();
        for (int32 i = 0; i < n && !overflow && i < 16384; ++i) {
            Event e{};
            if (events->getEvent(i, e) != kResultOk || e.busIndex != 0)
                continue;
            LSEvent m{};
            m.offset = time(e.sampleOffset);
            switch (e.type) {
            case Event::kNoteOnEvent:
                m.kind = 1;
                m.channel = e.noteOn.channel;
                m.key = e.noteOn.pitch;
                m.id = e.noteOn.noteId;
                m.value = e.noteOn.velocity;
                m.tuning = e.noteOn.tuning;
                break;
            case Event::kNoteOffEvent:
                m.kind = 2;
                m.channel = e.noteOff.channel;
                m.key = e.noteOff.pitch;
                m.id = e.noteOff.noteId;
                break;
            case Event::kPolyPressureEvent:
                m.kind = 3;
                m.channel = e.polyPressure.channel;
                m.key = e.polyPressure.pitch;
                m.id = e.polyPressure.noteId;
                m.value = e.polyPressure.pressure;
                break;
            case Event::kNoteExpressionValueEvent:
                m.id = e.noteExpressionValue.noteId;
                m.value = e.noteExpressionValue.value;
                switch (e.noteExpressionValue.typeId) {
                case kTuningTypeID:
                    m.kind = 4;
                    break;
                case kPanTypeID:
                    m.kind = 5;
                    break;
                case kVolumeTypeID:
                    m.kind = 6;
                    break;
                case kBrightnessTypeID:
                    m.kind = 7;
                    break;
                default:
                    continue;
                }
                break;
            default:
                continue;
            }
            if (m.channel < 16 && m.key <= 127 && std::isfinite(m.value) && std::isfinite(m.tuning))
                append(m);
        }
        if (n > 16384)
            overflow = true;
    }
    if (overflow) {
        // Never lose just a note-off in a truncated event stream.
        used = 0;
        reset = true;
        return;
    }
    std::sort(packets.begin(), packets.begin() + used, [](const Packet &a, const Packet &b) {
        return a.event.offset == b.event.offset ? a.order < b.order : a.event.offset < b.event.offset;
    });
    for (size_t i = 0; i < used; ++i)
        ordered[i] = packets[i].event;
}
tresult PLUGIN_API Synth::process(ProcessData &data) {
    Reader reader(*this);
    const int32 n = data.numSamples;
    if (n < 0 || n > 1048576)
        return kInvalidArgument;
    auto *bus = data.numOutputs > 0 && data.outputs ? &data.outputs[0] : nullptr;
    const bool wide = data.symbolicSampleSize == kSample64;
    auto silence = [&] {
        if (!bus)
            return;
        bus->silenceFlags = 3;
        for (int i = 0; i < std::min(2, bus->numChannels); ++i) {
            if (wide) {
                if (bus->channelBuffers64 && bus->channelBuffers64[i])
                    std::fill_n(bus->channelBuffers64[i], n, 0.);
            } else if (bus->channelBuffers32 && bus->channelBuffers32[i])
                std::fill_n(bus->channelBuffers32[i], n, 0.f);
        }
    };
    if (changing.load() || !audio || n > capacity) {
        silence();
        return kResultOk;
    }
    collect(data);
    auto *ctx = data.processContext;
    double bpm = ctx && (ctx->state & ProcessContext::kTempoValid) ? ctx->tempo : 0.;
    float *l = work.data(), *r = l + capacity;
    if (!ls_process(audio, rate, bpm, reset.exchange(false), trackOffline || data.processMode == kOffline,
                    ordered.data(), used, l, r, size_t(n))) {
        silence();
        reset = true;
        return kInternalError;
    }
    if (!bus || n == 0)
        return kResultOk;
    if (bus->numChannels != 2 || (wide && !bus->channelBuffers64) || (!wide && !bus->channelBuffers32)) {
        silence();
        return kResultOk;
    }
    bus->silenceFlags = 0;
    for (int k = 0; k < 2; k++) {
        const float *source = k ? r : l;
        if (wide) {
            if (bus->channelBuffers64[k])
                std::copy_n(source, n, bus->channelBuffers64[k]);
        } else if (bus->channelBuffers32[k]) {
            std::copy_n(source, n, bus->channelBuffers32[k]);
        }
        if (std::all_of(source, source + n, [](float x) { return x == 0.f; }))
            bus->silenceFlags |= 1ull << k;
    }
    return kResultOk;
}
} // namespace LadaSynth

// Produce setup text from this signed bundle only. No path, command,
// or clipboard payload is accepted from a web message or an MCP client.
static NSString *LSLinkSetup(NSString *format) {
    if (!ghInst)
        return nil;
    NSURL *bundle = CFBridgingRelease(CFBundleCopyBundleURL(ghInst));
    NSString *file = [bundle.path stringByAppendingPathComponent:@"Contents/Helpers/lada-vst-mcp"];
    if (!file || ![NSFileManager.defaultManager isExecutableFileAtPath:file])
        return nil;
    if ([format isEqual:@"codex"]) {
        // Keep spaces, quotes and other shell metacharacters literal.
        if ([file rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location != NSNotFound)
            return nil;
        NSString *quoted = [file stringByReplacingOccurrencesOfString:@"'" withString:@"'\\''"];
        return [NSString stringWithFormat:@"codex mcp add lada-vst -- '%@'", quoted];
    }
    if (![format isEqual:@"json"])
        return nil;
    NSDictionary *entry = @{@"command" : file, @"args" : @[]};
    NSData *data = [NSJSONSerialization
        dataWithJSONObject:@{
            @"mcpServers" : @{@"lada-vst" : entry}
        }
                   options:NSJSONWritingPrettyPrinted | NSJSONWritingWithoutEscapingSlashes
                     error:nil];
    return data ? [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] : nil;
}

static NSString *LSPage(void) {
    if (!ghInst)
        return nil;
    NSURL *url =
        CFBridgingRelease(CFBundleCopyResourceURL(ghInst, CFSTR("instrument"), CFSTR("html"), nullptr));
    NSString *source =
        url ? [NSString stringWithContentsOfURL:url encoding:NSUTF8StringEncoding error:nil] : nil;
    return source ? LadaPage(source) : nil;
}
@interface LSHandler : NSObject <WKScriptMessageHandler, WKNavigationDelegate>
@property(nonatomic, weak) WKWebView *web;
@property(nonatomic, assign) LadaSynth::Synth *synth;
@property(nonatomic, assign) unsigned seen;
@end

@implementation LSHandler
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    NSString *url = action.request.URL.absoluteString;
    handler((!url || [url isEqual:@"about:blank"]) ? WKNavigationActionPolicyAllow
                                                   : WKNavigationActionPolicyCancel);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
    if (self.synth && self.synth->control) {
        ls_disconnect(self.synth->control);
        ls_quiet(self.synth->control);
        [view loadHTMLString:LSPage() baseURL:nil];
    }
}
- (void)reply:(NSNumber *)request result:(id)value {
    if (!self.synth || !self.web)
        return;
    if (!value)
        value = @{@"error" : LadaLabel(@"Could not open the sound.", @"Не удалось открыть звук.")};
    [self.web callAsyncJavaScript:@"window.lsReply(id,response)"
                        arguments:@{@"id" : request, @"response" : value}
                          inFrame:nil
                   inContentWorld:WKContentWorld.pageWorld
                completionHandler:nil];
}
- (void)file:(NSString *)method args:(NSDictionary *)args id:(NSNumber *)request {
    using namespace LadaSynth;
    bool save = [method isEqual:@"save"], wav = [method isEqual:@"waveFile"] || [method isEqual:@"riftFile"];
    NSSavePanel *panel = save ? [NSSavePanel savePanel] : [NSOpenPanel openPanel];
    UTType *type = wav ? UTTypeWAV : [UTType typeWithFilenameExtension:@"ladasynth"];
    if (type)
        panel.allowedContentTypes = @[ type ];
    NSData *data = nil;
    if (save) {
        data = [consume(ls_sound(self.synth->control)) dataUsingEncoding:NSUTF8StringEncoding];
        NSDictionary *program =
            data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:nil] : nil;
        NSString *name = [program[@"name"] isKindOfClass:NSString.class] ? program[@"name"] : @(LS_TITLE);
        name = [[name stringByReplacingOccurrencesOfString:@"/"
                                                withString:@"-"] stringByReplacingOccurrencesOfString:@":"
                                                                                           withString:@"-"];
        panel.nameFieldStringValue = [name stringByAppendingPathExtension:@"ladasynth"];
    }
    LSHandler *owner = self;
    void (^done)(NSModalResponse) = ^(NSModalResponse result) {
      auto *s = owner.synth;
      if (!s || !s->control)
          return;
      if (result != NSModalResponseOK) {
          [owner reply:request result:@{@"ok" : NSNull.null}];
          return;
      }
      NSError *err = nil;
      id answer = nil;
      if (save) {
          if ([data writeToURL:panel.URL options:NSDataWritingAtomic error:&err])
              answer = @{@"ok" : @YES};
      } else {
          NSNumber *size = nil;
          NSUInteger limit = wav ? 80 * 1024 * 1024 : maxBytes;
          if ([panel.URL getResourceValue:&size forKey:NSURLFileSizeKey error:&err] &&
              size.unsignedLongLongValue <= limit) {
              NSData *input = [NSData dataWithContentsOfURL:panel.URL
                                                    options:NSDataReadingMappedIfSafe
                                                      error:&err];
              if (input.length && input.length <= limit) {
                  const auto *bytes = static_cast<const uint8_t *>(input.bytes);
                  std::lock_guard<std::recursive_mutex> lock(s->ui);
                  if ([method isEqual:@"riftFile"]) {
                      answer = decode(ls_imprint(bytes, input.length));
                  } else if (wav) {
                      answer = decode(ls_table(bytes, input.length, [args[@"cycle"] unsignedIntegerValue]));
                  } else if (ls_open_sound(s->control, bytes, input.length)) {
                      s->syncParams(true, false, 0xfffffc00u);
                      owner.seen = s->programRevision = ++s->revision;
                      answer = @{@"ok" : decode(ls_state(s->control))};
                  }
              }
          }
      }
      if (!answer)
          answer = @{
              @"error" : err.localizedDescription
                  ?: LadaLabel(@"Check the file size and instrument type.",
                               @"Проверьте размер файла и тип инструмента.")
          };
      [owner reply:request result:answer];
    };
    if (self.web.window)
        [panel beginSheetModalForWindow:self.web.window completionHandler:done];
    else
        [panel beginWithCompletionHandler:done];
}
- (void)userContentController:(WKUserContentController *)controller
      didReceiveScriptMessage:(WKScriptMessage *)message {
    using namespace LadaSynth;
    Synth *s = self.synth;
    if (!message.frameInfo.mainFrame || !s || !s->control || ![message.body isKindOfClass:NSDictionary.class])
        return;
    NSDictionary *req = message.body;
    NSNumber *request = req[@"id"];
    NSString *method = req[@"method"];
    NSDictionary *args = req[@"args"];
    if (![request isKindOfClass:NSNumber.class] || ![method isKindOfClass:NSString.class] ||
        ![args isKindOfClass:NSDictionary.class])
        return;
    std::lock_guard<std::recursive_mutex> lock(s->ui);
    if ([method isEqual:@"save"] || [method isEqual:@"open"] || [method isEqual:@"waveFile"] ||
        [method isEqual:@"riftFile"]) {
        [self file:method args:args id:request];
        return;
    }
    if ([method isEqual:@"setup"]) {
        NSString *text = LSLinkSetup(args[@"format"]);
        if (text && [args[@"copy"] isEqual:@YES]) {
            [NSPasteboard.generalPasteboard clearContents];
            if (![NSPasteboard.generalPasteboard setString:text forType:NSPasteboardTypeString])
                text = nil;
        }
        [self reply:request
             result:text ? @{@"ok" : text} : @{
                 @"error" : LadaLabel(@"Could not prepare setup. Try MCP → VST3 in Lada.app.",
                                      @"Не удалось подготовить настройку. Откройте MCP → VST3 в Lada.app.")
             }];
        return;
    }
    if ([method isEqual:@"language"]) {
        if (LadaSetLanguage(args[@"code"])) {
            ls_disconnect(s->control);
            ls_quiet(s->control);
            [self.web loadHTMLString:LSPage() baseURL:nil];
        }
        return;
    }
    if ([method isEqual:@"end"]) {
        s->endGesture();
        [self reply:request result:@{@"ok" : @YES}];
        return;
    }
    if ([method isEqual:@"favorites"]) {
        NSString *key = isRift ? @"RiftStars" : @"WaveStars";
        NSUserDefaults *settings = LadaPreferences();
        if ([args[@"values"] isKindOfClass:NSArray.class] && [args[@"values"] count] <= 256) {
            NSMutableArray *safe = [NSMutableArray array];
            for (id v in args[@"values"])
                if ([v isKindOfClass:NSNumber.class])
                    [safe addObject:v];
            [settings setObject:safe forKey:key];
        }
        [self reply:request result:@{@"ok" : [settings arrayForKey:key] ?: @[]}];
        return;
    }
    NSData *data = [NSJSONSerialization dataWithJSONObject:req options:0 error:nil];
    NSString *body = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    const auto requestLimit = ([method isEqual:@"riftBytes"] && isRift) ? 12 * maxBytes : 3 * maxBytes;
    NSDictionary *answer = data.length < requestLimit ? decode(ls_rpc(s->control, body.UTF8String)) : nil;
    if (answer[@"ok"] && [method isEqual:@"update"]) {
        s->syncParams(true, [args[@"drag"] boolValue], [answer[@"ok"][@"mask"] unsignedIntValue]);
        self.seen = ++s->revision;
    }
    if ([method isEqual:@"activity"] && answer[@"ok"]) {
        if (s->syncParams(false))
            ++s->revision;
        if (s->revision != self.seen || [args[@"refresh"] boolValue]) {
            NSMutableDictionary *status = [answer[@"ok"] mutableCopy];
            status[@"state"] = decode(ls_state(s->control));
            status[@"automation"] = @(s->programRevision <= self.seen);
            self.seen = s->revision;
            answer = @{@"ok" : status};
        }
    }
    [self reply:request result:answer];
}
@end

namespace LadaSynth {
class View final : public CPluginView {
    IPtr<Synth> synth;
    WKWebView *web = nil;
    LSHandler *bridge = nil;

  public:
    explicit View(Synth *s) : synth(s) { rect = {0, 0, isRift ? 1016 : 1112, isRift ? 680 : 740}; }
    ~View() override { detach(); }
    tresult PLUGIN_API isPlatformTypeSupported(FIDString platform) override {
        return platform && !std::strcmp(platform, kPlatformTypeNSView) ? kResultTrue : kResultFalse;
    }
    tresult PLUGIN_API attached(void *parent, FIDString platform) override {
        if (!parent || web || !synth->control || isPlatformTypeSupported(platform) != kResultTrue)
            return kResultFalse;
        auto *container = (__bridge NSView *)parent;
        if (![container isKindOfClass:NSView.class])
            return kResultFalse;
        NSString *source = LSPage();
        if (!source)
            return kInternalError;
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        bridge = [LSHandler new];
        bridge.synth = synth.get();
        bridge.seen = synth->revision;
        [config.userContentController addScriptMessageHandler:bridge name:@"synth"];
        web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, rect.getWidth(), rect.getHeight())
                                 configuration:config];
        web.navigationDelegate = bridge;
        bridge.web = web;
        web.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        [container addSubview:web];
        [web loadHTMLString:source baseURL:nil];
        return CPluginView::attached(parent, platform);
    }
    void detach() {
        if (!web)
            return;
        std::lock_guard<std::recursive_mutex> lock(synth->ui);
        if (synth->control) {
            ls_disconnect(synth->control);
            ls_quiet(synth->control);
            synth->endGesture();
        }
        bridge.synth = nullptr;
        [web.configuration.userContentController removeScriptMessageHandlerForName:@"synth"];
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
        size->right = size->left + std::clamp<int32>(size->getWidth(), isRift ? 740 : 860, 4096);
        size->bottom = size->top + std::clamp<int32>(size->getHeight(), isRift ? 500 : 540, 2304);
        return kResultTrue;
    }
};
IPlugView *PLUGIN_API Synth::createView(FIDString type) {
    return type && !std::strcmp(type, ViewType::kEditor) ? new View(this) : nullptr;
}
} // namespace LadaSynth
BEGIN_FACTORY_DEF("Mar Zinger", "https://github.com/RPogodin/lada", "")
DEF_CLASS2(INLINE_UID_FROM_FUID(LadaSynth::classId), PClassInfo::kManyInstances, kVstAudioEffectClass,
           LS_TITLE, 0, PlugType::kInstrumentSynth, LADA_VERSION, kVstVersionString, LadaSynth::Synth::create)
END_FACTORY
