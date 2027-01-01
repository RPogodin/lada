// Load both products in the same process, without linking against either of
// them. Exercise the public VST3 interfaces, including the editor in UI mode.
#include "host-ui.h"
#include "pluginterfaces/gui/iplugview.h"
#include "pluginterfaces/vst/ivstaudioprocessor.h"
#include "pluginterfaces/vst/ivsteditcontroller.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "pluginterfaces/vst/ivstnoteexpression.h"
#include "pluginterfaces/vst/ivstprocesscontext.h"
#include "public.sdk/source/common/memorystream.h"
#include "public.sdk/source/vst/hosting/eventlist.h"
#include "public.sdk/source/vst/hosting/hostclasses.h"
#include "public.sdk/source/vst/hosting/parameterchanges.h"
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <vector>

using namespace Steinberg;
using namespace Steinberg::Vst;

struct Bundle {
    CFBundleRef library;
    IPluginFactory *factory;
    PClassInfo info{};
    bool (*leave)();
    NSString *name;
    Bundle(NSString *root, NSString *n) : name(n) {
        NSString *file = [root stringByAppendingPathComponent:[n stringByAppendingString:@".vst3"]];
        NSURL *url = [NSURL fileURLWithPath:file isDirectory:YES];
        library = CFBundleCreate(nullptr, (__bridge CFURLRef)url);
        check(library && CFBundleLoadExecutable(library), "load bundle");
        auto fn = [this](CFStringRef name) { return CFBundleGetFunctionPointerForName(library, name); };
        auto entry = (bool (*)(CFBundleRef))fn(CFSTR("bundleEntry"));
        leave = (bool (*)())fn(CFSTR("bundleExit"));
        auto get = (IPluginFactory * (*)()) fn(CFSTR("GetPluginFactory"));
        check(entry && leave && get && entry(library), "exports");
        factory = get();
        check(factory && factory->countClasses() == 1 && factory->getClassInfo(0, &info) == kResultOk,
              "factory");
        check(std::strcmp(n.UTF8String, info.name) == 0 && !strcmp(info.category, kVstAudioEffectClass),
              "name/category");
    }
    ~Bundle() {
        factory->release();
        leave();
        CFRelease(library);
    }
};

constexpr int capacity = 1024;
struct SynthTest {
    Bundle &bundle;
    IComponent *component = nullptr;
    IAudioProcessor *dsp = nullptr;
    IEditController *ui = nullptr;
    IMidiMapping *midi = nullptr;
    INoteExpressionController *expression = nullptr;
    bool running = false, wide = false, offline = false;
    double rate = 48000;
    IPlugView *view = nullptr;
    NSWindow *window = nil;
    WKWebView *web = nil;
    std::array<float, capacity> l{}, r{};
    std::array<double, capacity> l64{}, r64{};
    EventList events{256};
    ParameterChanges params{40};
    SynthTest(Bundle &module, HostApplication *host) : bundle(module) {
        check(module.factory->createInstance(module.info.cid, IComponent::iid, (void **)&component) ==
                  kResultOk,
              "create");
        check(component->initialize(host) == kResultOk, "initialize");
        check(component->queryInterface(IAudioProcessor::iid, (void **)&dsp) == kResultOk, "audio");
        check(component->queryInterface(IEditController::iid, (void **)&ui) == kResultOk, "controller");
        check(component->queryInterface(IMidiMapping::iid, (void **)&midi) == kResultOk, "MIDI");
        check(component->queryInterface(INoteExpressionController::iid, (void **)&expression) == kResultOk,
              "note expression");
        check(component->getBusCount(kAudio, kInput) == 0 && component->getBusCount(kAudio, kOutput) == 1,
              "stereo output only");
        check(component->getBusCount(kEvent, kInput) == 1 && component->getBusCount(kEvent, kOutput) == 0,
              "MIDI instrument");
        check(component->activateBus(kAudio, kOutput, 0, true) == kResultOk, "activate audio");
        check(component->activateBus(kEvent, kInput, 0, true) == kResultOk, "activate MIDI");
        for (int i = 0; i < 16; i++) {
            check(expression->getNoteExpressionCount(0, i) == 4, "expressions on all channels");
            auto id = cc(i, kPitchBend);
            if (i)
                check(id != cc(i - 1, kPitchBend), "independent MIDI channels");
        }
        check(ui->getParameterCount() > 15, "exposed controls");
        setup(false, 48000);
    }
    void stop() {
        if (!running)
            return;
        check(dsp->setProcessing(false) == kResultOk, "processing off");
        check(component->setActive(false) == kResultOk, "deactivate");
        running = false;
    }
    void setup(bool use64, double hz, bool bounce = false) {
        offline = bounce;
        stop();
        wide = use64;
        rate = hz;
        ProcessSetup setup{offline ? kOffline : kRealtime, wide ? kSample64 : kSample32, capacity, rate};
        check(dsp->setupProcessing(setup) == kResultOk, "setup");
        check(component->setActive(true) == kResultOk, "activate");
        check(dsp->setProcessing(true) == kResultOk, "processing on");
        running = true;
    }
    ~SynthTest() {
        hide();
        stop();
        expression->release();
        midi->release();
        ui->release();
        dsp->release();
        check(component->terminate() == kResultOk, "terminate");
        component->release();
    }
    ParamID cc(int channel, CtrlNumber cc) {
        ParamID id = 0;
        check(midi->getMidiControllerAssignment(0, channel, cc, id) == kResultOk, "map MIDI controller");
        return id;
    }
    void param(ParamID id, double value, int offset = 0) {
        int32 i = 0;
        auto *q = params.addParameterData(id, i);
        check(q && q->addPoint(offset, value, i) == kResultOk, "add parameter point");
    }
    void note(bool on, int pitch, int id, int ch, int offset, float cents = 0, float velocity = .87f) {
        Event e{};
        e.busIndex = 0;
        e.sampleOffset = offset;
        if (on) {
            e.type = Event::kNoteOnEvent;
            e.noteOn.channel = ch;
            e.noteOn.pitch = pitch;
            e.noteOn.noteId = id;
            e.noteOn.velocity = velocity;
            e.noteOn.tuning = cents;
        } else {
            e.type = Event::kNoteOffEvent;
            e.noteOff.channel = ch;
            e.noteOff.pitch = pitch;
            e.noteOff.noteId = id;
        }
        check(events.addEvent(e) == kResultOk, "add MIDI note");
    }
    void pressure(int id, int pitch, int ch, int offset) {
        Event e{};
        e.type = Event::kPolyPressureEvent;
        e.sampleOffset = offset;
        e.polyPressure.channel = ch;
        e.polyPressure.pitch = pitch;
        e.polyPressure.noteId = id;
        e.polyPressure.pressure = .94;
        check(events.addEvent(e) == kResultOk, "poly pressure");
    }
    void expr(int id, NoteExpressionTypeID type, double value, int offset) {
        Event e{};
        e.type = Event::kNoteExpressionValueEvent;
        e.sampleOffset = offset;
        e.noteExpressionValue.typeId = type;
        e.noteExpressionValue.noteId = id;
        e.noteExpressionValue.value = value;
        check(events.addEvent(e) == kResultOk, "note expression value");
    }
    double process(int n = capacity, double tempo = 129.5, int64 start = 0) {
        float *a[] = {l.data(), r.data()};
        double *b[] = {l64.data(), r64.data()};
        AudioBusBuffers buffer{};
        buffer.numChannels = 2;
        if (wide)
            buffer.channelBuffers64 = b;
        else
            buffer.channelBuffers32 = a;
        ProcessContext context{};
        context.state = ProcessContext::kTempoValid;
        context.sampleRate = rate;
        context.tempo = tempo;
        context.projectTimeSamples = start;
        context.projectTimeMusic = start * tempo / (rate * 60.);
        context.state |= ProcessContext::kProjectTimeMusicValid | ProcessContext::kPlaying;
        ProcessData data{};
        data.processMode = offline ? kOffline : kRealtime;
        data.symbolicSampleSize = wide ? kSample64 : kSample32;
        data.numSamples = n;
        data.numOutputs = n ? 1 : 0;
        data.outputs = n ? &buffer : nullptr;
        data.inputEvents = &events;
        data.inputParameterChanges = &params;
        data.processContext = &context;
        check(dsp->process(data) == kResultOk, "process");
        events.clear();
        params.clearQueue();
        double peak = 0;
        for (int i = 0; i < n; ++i) {
            if (wide) {
                l[i] = l64[i];
                r[i] = r64[i];
            }
            check(std::isfinite(l[i]) && std::isfinite(r[i]), "finite output");
            peak = std::max(peak, double(std::max(std::abs(l[i]), std::abs(r[i]))));
        }
        check(peak <= .956, "peak guard");
        return peak;
    }
    // Start the FL projects from the state the finished plug-in actually
    // returns. Only our two factory instruments enter these fixtures.
    void checkKeyboardState() {
        auto program = [](MemoryStream &state) -> NSMutableDictionary * {
            check(state.getSize() > 8, "program header");
            NSData *json = [NSData dataWithBytes:state.getData() + 8 length:state.getSize() - 8];
            return [NSJSONSerialization JSONObjectWithData:json
                                                   options:NSJSONReadingMutableContainers
                                                     error:nil];
        };
        MemoryStream original;
        check(component->getState(&original) == kResultOk, "initial program");
        NSMutableDictionary *p = program(original);
        p[@"edo"] = @24;
        p[@"transpose"] = @(-24);
        NSData *bytes = [NSJSONSerialization dataWithJSONObject:p options:0 error:nil];
        check(bytes && bytes.length < 524288, "fixture program");
        uint32_t header[2] = {0x3153444c, uint32_t(bytes.length)};
        MemoryStream input;
        input.write(header, sizeof(header), nullptr);
        input.write(const_cast<void *>(bytes.bytes), int32(bytes.length), nullptr);
        input.seek(0, IBStream::kIBSeekSet, nullptr);
        check(component->setState(&input) == kResultOk, "load low register");
        MemoryStream saved;
        check(component->getState(&saved) == kResultOk, "save low register");
        auto *stored = program(saved);
        check([stored[@"edo"] intValue] == 24 && [stored[@"transpose"] intValue] == -24,
              "recall low register");
        check([stored[@"name"] isEqual:p[@"name"]], "recall sound");
        if (getenv("LADA_INSTRUMENT_FIXTURES")) {
            NSString *file = [bundle.name stringByAppendingPathExtension:@"state"];
            NSData *state = [NSData dataWithBytes:saved.getData() length:saved.getSize()];
            check([state writeToFile:[output stringByAppendingPathComponent:file] atomically:YES],
                  "starter sound");
        }
        original.seek(0, IBStream::kIBSeekSet, nullptr);
        check(component->setState(&original) == kResultOk, "return to default program");
    }
    void checkAudio() {
        checkKeyboardState();
        for (bool wide : {false, true}) {
            setup(wide, wide ? 96000 : 48000);
            check(process() == 0, "clean reset");
            note(true, 55, 9, 7, 173, 50.75);
            param(cc(7, kPitchBend), .625, 173);
            param(cc(7, kCtrlSustainOnOff), 1, 350);
            check(process() > .0001, "non-silent note");
            for (int i = 0; i < 173; i++)
                check(l[i] == 0 && r[i] == 0, "sample-accurate attack");
            pressure(9, 55, 7, 62);
            expr(9, kTuningTypeID, .504, 76);
            expr(9, kPanTypeID, .65, 95);
            expr(9, kBrightnessTypeID, .8, 105);
            expr(9, kVolumeTypeID, .25, 147);
            note(false, 55, 9, 7, 512);
            check(process() > .001, "pressure and pedal");
            param(cc(7, kCtrlSustainOnOff), 0, 291);
            param(10, .27, 490);
            param(10, .23, 728);
            param(2, 1, 811);
            process();
            for (int i = 811; i < capacity; i++)
                check(l[i] == 0 && r[i] == 0, "sample-accurate bypass");
            check(std::abs(ui->getParamNormalized(10) - .23) < 1e-5, "last automation point");
            param(2, 0);
            param(1, .73);
            process(0);
            check(std::abs(ui->getParamNormalized(1) - .73) < 1e-5, "zero-length automation flush");
            check(process() > .00001, "release after bypass");
            MemoryStream state;
            check(component->getState(&state) == kResultOk && state.getSize() > 80, "save");
            check(ui->setParamNormalized(10, .72) == kResultOk, "GUI value");
            state.seek(0, IBStream::kIBSeekSet, nullptr);
            check(component->setState(&state) == kResultOk, "restore");
            check(std::abs(ui->getParamNormalized(10) - .23) < 1e-5, "parameter round-trip");
            MemoryStream bad(state.getData(), state.getSize() - 4);
            check(component->setState(&bad) != kResultOk, "reject truncated state");
            check(std::abs(ui->getParamNormalized(10) - .23) < 1e-5, "state remains intact");
        }
        setup(false, 44100);
        for (int i = 0; i < 80; i++)
            note(true, 40 + i % 33, i, i % 16, i * 2, ((i % 5) - 2) * 24.1f);
        check(process() > .01, "polyphonic saturation");
        for (int i = 0; i < 80; i++)
            note(false, 40 + i % 33, i, i % 16, i * 2);
        process();
        setup(false, 48000);
        check(process() == 0, "no lingering notes on stop");
        printf("%s audio, 32/64-bit, MIDI, expression, automation and state OK\n", bundle.info.name);
    }
    void hide() {
        if (!view)
            return;
        check(view->removed() == kResultOk, "remove editor");
        view->release();
        view = nullptr;
        web = nil;
        [window close];
        window = nil;
    }
    void show() {
        view = ui->createView(ViewType::kEditor);
        ViewRect rect{};
        check(view && view->getSize(&rect) == kResultOk, "create editor");
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, rect.getWidth(), rect.getHeight())
                                             styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable
                                               backing:NSBackingStoreBuffered
                                                 defer:NO];
        window.releasedWhenClosed = NO;
        window.title = bundle.name;
        [window center];
        if (getenv("LADA_SYNTH_VISIBLE"))
            [window makeKeyAndOrderFront:nil];
        else
            [window orderBack:nil];
        check(view->attached((__bridge void *)window.contentView, kPlatformTypeNSView) == kResultOk,
              "attach editor");
        for (NSView *v in window.contentView.subviews)
            if ([v isKindOfClass:WKWebView.class])
                web = (WKWebView *)v;
        check(web != nil, "webview");
        spin(.35);
        for (int i = 0; i < 100; i++) {
            if (!web.isLoading && [js(web, @"return !!document.body.dataset.ready") boolValue])
                return;
            spin(.065);
        }
        NSLog(
            @"Editor error %@",
            js(web,
               @"return "
               @"[document.body.innerText.slice(-250),document.getElementById('dialogError')?.textContent]"));
        check(false, "editor boot");
    }
};

static void testSoundDrop(WKWebView *web) {
    // Send a real DOM File across the same JS/ObjC/Rust boundary as a drop.
    // Only the sound should change, even if the file carries DAW state.
    NSString *drop = @"const kind=document.body.dataset.ready, before=await unitRequest('state');"
                     @"const target=$(kind==='rift'?'#riftStage':'.waveMain'), dt=new DataTransfer();"
                     @"const incoming={...before,edo:31,transpose:13,output:4,bypass:true,name:'Test drop',"
                     @"[kind]:unit.scenes[kind==='rift'?98:2].patch};"
                     @"dt.items.add(new File([JSON.stringify(incoming)],'replacement.ladasynth'));"
                     @"const event=new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:dt});"
                     @"if(target.dispatchEvent(event))return false;"
                     @"for(let i=0;i<60;i++){"
                     @"const name=$('#'+kind+'Name').value;"
                     @"if(name==='Test drop')break;"
                     @"await new Promise(r=>setTimeout(r,16));}"
                     @"await writing;const after=await unitRequest('state');"
                     @"if(after.name!=='Test drop'||after.edo!==24||after.output!==before.output||"
                     @"after.transpose!==before.transpose||after.bypass!==before.bypass)return false;"
                     @"if(kind==='rift'&&after.rift.ringing[0][0][0]!==2400)return false;"
                     @"$('#waveUndo').click();await writing;"
                     @"return (await unitRequest('state')).name===before.name;";
    check([js(web, drop) boolValue], "drop sound, preserve DAW controls and undo");
}

static void testEditors(SynthTest &rift, SynthTest &wave) {
    rift.show();
    wave.show();
    for (auto *s : {&rift, &wave}) {
        WKWebView *web = s->web;
        check([js(web, @"return document.body.dataset.ready") isEqual:s == &rift ? @"rift" : @"wave"],
              "right UI per bundle");
        check([js(web, @"return document.querySelectorAll('[data-voice]').length") intValue] ==
                  (s == &rift ? 100 : 208),
              "factory library");
        check([js(web, @"document.querySelector('[data-voice=\"1\"]').click();await writing;return !writing;")
                  boolValue],
              "preset load");
        if (s == &rift) {
            check([js(web,
                      @"document.querySelector('.riftPoint').dispatchEvent(new "
                      @"KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true}));await writing;return true;")
                      boolValue],
                  "gesture");
            check(std::abs(s->ui->getParamNormalized(14) - .93) < 1e-4, "editor to audio control");
        } else {
            for (int i = 1; i <= 6; i++) {
                check([js(web,
                          [NSString stringWithFormat:@"document.querySelector('[data-tab=\"%d\"]').click();"
                                                     @"return document.getElementById('dialogError').hidden",
                                                     i % 6]) boolValue],
                      "Wave page");
            }
        }
        check(s->ui->setParamNormalized(10, .41) == kResultOk, "host edit");
        s->process();
        spin(.4);
        const double value = [js(web, s == &rift ? @"return +$('#rift_punch').value"
                                                 : @"return +$('#val_mix').value") doubleValue];
        check(std::abs(value - 41) < .1, "DAW to control");
        check(
            [js(web, @"$('#unitTuning').click();const "
                     @"menu=$('#unitScale');menu.value='just';menu.dispatchEvent(new Event('change'));await "
                     @"writing;return (await unitRequest('state')).temperament==='just' && p.edo===7 && "
                     @"Math.abs(toHz(2)-550)<1e-6;") boolValue],
            "unequal tuning");
        check([js(web, @"const menu=$('#unitScale');menu.value='24';menu.dispatchEvent(new "
                       @"Event('change'));$('#unitTuning').click();await writing;return (await "
                       @"unitRequest('state')).edo;") intValue] == 24,
              "retune");
        testSoundDrop(web);
        check([js(web, @"$('#waveHold').click(); document.querySelector('#waveKeys button').click();return "
                       @"document.querySelectorAll('#waveKeys .pressed').length;") intValue] == 1,
              "editor keyboard");
        spin(.09);
        check(s->process() > .0001, "editor sound");
        s->note(true, 66, 21, 0, 500, 18);
        s->process();
        spin(.12);
        check([js(web, @"return (await unitRequest('activity')).voices;") intValue] == 2,
              "keyboard plus MIDI");
        check([js(web, @"return $('#dialogError').hidden;") boolValue], "no UI error");
        if (s == &rift)
            check([js(web, @"return "
                           @"Array.from(document.querySelectorAll('.riftPoint')).every(x=>x.title.length>8&&"
                           @"x.style.transform.includes('translate'))") boolValue],
                  "Rift is painted while occluded");
        capture(web, [s->bundle.name stringByAppendingString:@".png"]);
        s->hide();
        s->process();
        s->show();
        check([js(s->web, @"return p.edo") intValue] == 24, "reopen");
        check([js(s->web, @"return (await unitRequest('activity')).keys[2]===4") boolValue],
              "host note survives close, preview released");
        s->note(false, 66, 21, 0, 0);
        s->process();
        s->hide();
        printf("%s editor, preview, tuning, host automation, reopen OK\n", s->bundle.info.name);
    }
}
#include "synth-link.h"
#include "synth-starter.h"
int main(int argc, char **argv) {
    @autoreleasepool {
        check(argc == 4, "arguments");
        bool links = !strcmp(argv[3], "links");
        bool gui = links || !strcmp(argv[3], "ui");
        bool starter = !strcmp(argv[3], "starter");
        check(gui || starter || !strcmp(argv[3], "headless"), "expected ui, starter, links or headless");
        if (gui) {
            [NSApplication sharedApplication];
            [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
            [NSApp finishLaunching];
        }
        NSString *root = [NSString stringWithUTF8String:argv[1]];
        output = [NSString stringWithUTF8String:argv[2]];
        Bundle r(root, @"Lada Rift"), w(root, @"Lada Wave");
        check(memcmp(r.info.cid, w.info.cid, 16) != 0, "different component IDs");
        auto *host = new HostApplication;
        {
            SynthTest rift(r, host), wave(w, host);
            if (starter) {
                testStarter(rift);
                testStarter(wave);
            } else if (links)
                testLink(rift, wave);
            else if (gui)
                testEditors(rift, wave);
            else {
                rift.checkAudio();
                wave.checkAudio();
                MemoryStream state;
                check(rift.component->getState(&state) == kResultOk, "Rift state");
                state.seek(0, IBStream::kIBSeekSet, nullptr);
                check(wave.component->setState(&state) != kResultOk, "reject other instrument");
                SynthTest another(r, host);
                check(std::abs(another.ui->getParamNormalized(10) - rift.ui->getParamNormalized(10)) > .1,
                      "independent instances");
            }
        }
        host->release();
        printf("PASS %s\n", argv[3]);
    }
    return 0;
}
