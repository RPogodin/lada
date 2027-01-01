// Isolated test host. Load the signed bundle through the VST3 ABI, just like
// a host. Do not link the plugin or reach into its C++ or Rust objects.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include "public.sdk/source/vst/hosting/hostclasses.h"
#include "public.sdk/source/vst/hosting/eventlist.h"
#include "public.sdk/source/common/memorystream.h"
#include "pluginterfaces/vst/ivstaudioprocessor.h"
#include "pluginterfaces/vst/ivsteditcontroller.h"
#include "pluginterfaces/vst/ivstmidicontrollers.h"
#include "pluginterfaces/vst/ivstprocesscontext.h"
#include "pluginterfaces/gui/iplugview.h"
#include <vector>
#include <cmath>
#include <cstdio>
#include <cstring>

using namespace Steinberg;
using namespace Steinberg::Vst;
#include "host-ui.h"
// The outer instrument is Lada Roll. These tests also address its
// installed child via the editor that the real VST3 exposes to a host.
static WKWebView *childInstrument(NSString *prefix) {
    for(int attempt=0;attempt<120;++attempt) {
        for(NSWindow *window in NSApp.windows) {
            if(!window.visible || ![window.title hasPrefix:prefix] ||
               ![window.contentView isKindOfClass:NSScrollView.class]) continue;
            NSView *body=[(NSScrollView *)window.contentView documentView];
            for(NSView *view in body.subviews) {
                if(![view isKindOfClass:WKWebView.class])continue;
                WKWebView *web=(WKWebView *)view;
                if(!web.isLoading && [js(web,@"return !!document.body?.dataset.ready;") boolValue])return web;
            }
        }
        spin(.09);
    }
    check(false,"nested instrument editor");
    return nil;
}
static HostApplication *host;
static IPluginFactory *factory;
static PClassInfo info{};
struct Instance {
    IComponent *component = nullptr;
    IAudioProcessor *dsp = nullptr;
    IEditController *controller = nullptr;
    IPlugView *view = nullptr;
    NSWindow *window = nil;
    WKWebView *web = nil;
    double rate = 48000, tempo = 120;
    bool active = false, offline = false;
    Instance() {
        check(factory->createInstance(info.cid, IComponent::iid, (void **)&component) == kResultOk, "create");
        check(component->initialize(host) == kResultOk, "init");
        check(component->queryInterface(IAudioProcessor::iid, (void **)&dsp) == kResultOk, "processor");
        check(component->queryInterface(IEditController::iid, (void **)&controller) == kResultOk,
              "controller");
        component->activateBus(kAudio, kOutput, 0, true);
        component->activateBus(kEvent, kInput, 0, true);
        component->activateBus(kEvent, kOutput, 0, true);
        ProcessSetup s{kRealtime, kSample32, 1024, rate};
        check(dsp->setupProcessing(s) == kResultOk, "setup");
    }
    void bounce() {
        stop();
        ProcessSetup s{kOffline,kSample32,1024,rate};
        check(dsp->setupProcessing(s)==kResultOk,"prepare bounce");
        offline=true;
    }
    void start() {
        if (active)
            return;
        check(component->setActive(true) == kResultOk, "active");
        check(dsp->setProcessing(true) == kResultOk, "processing");
        active = true;
    }
    void stop() {
        if (!active)
            return;
        dsp->setProcessing(false);
        component->setActive(false);
        active = false;
    }
    void hide() {
        if (view) {
            check(view->removed() == kResultOk, "view detach");
            view->release();
            view = nullptr;
            web = nil;
            [window close];
            window = nil;
        }
    }
    void show() {
        view = controller->createView(ViewType::kEditor);
        check(view != nullptr, "create view");
        ViewRect rect{};
        check(view->getSize(&rect) == kResultOk, "size");
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, rect.getWidth(), rect.getHeight())
                                             styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable
                                               backing:NSBackingStoreBuffered
                                                 defer:NO];
        window.releasedWhenClosed = NO;
        window.title = @"Lada Roll · test host";
        [window center];
        if (getenv("LADA_ROLL_VISIBLE")) {
            [window makeKeyAndOrderFront:nil];
            [NSApp activateIgnoringOtherApps:YES];
        } else {
            [window orderBack:nil];
        }
        check(view->attached((__bridge void *)window.contentView, kPlatformTypeNSView) == kResultOk,
              "attach");
        for (NSView *v in window.contentView.subviews)
            if ([v isKindOfClass:WKWebView.class])
                web = (WKWebView *)v;
        check(web != nil, "webview");
        spin(.4);
        for (int i = 0; i < 100; i++) {
            if (!web.isLoading &&
                [js(web, @"return !!(window.LADA_VST && typeof p==='object' && vstUnit)") boolValue])
                return;
            spin(.06);
        }
        id diag =
            js(web,
               @"return [document.body.innerText.slice(-250),document.querySelector('#toast').textContent]");
        fprintf(stderr, "%s\n", [diag description].UTF8String);
        check(false, "boot");
    }
    void resize(int w, int h) {
        ViewRect rect{0, 0, w, h};
        view->checkSizeConstraint(&rect);
        [window setContentSize:NSMakeSize(rect.getWidth(), rect.getHeight())];
        view->onSize(&rect);
        spin(.2);
    }
    void save(MemoryStream &state) {
        check(component->getState(&state) == kResultOk, "save");
        check(state.getSize() > 64, "VST chunk");
        printf("State %lld bytes\n", (long long)state.getSize());
    }
    void load(MemoryStream &state) {
        state.seek(0, IBStream::kIBSeekSet, nullptr);
        check(component->setState(&state) == kResultOk, "restore");
    }
    void play(NSString *label, bool midi = false, bool requireTone = true, bool preview = false,
              int previewNotes = 6, double expectedPitch = -1, double arrival = -1) {
        start();
        EventList in(256), out(4096);
        float l[1024]{}, r[1024]{};
        float *stereo[] = {l, r};
        AudioBusBuffers buffer{};
        buffer.numChannels = 2;
        buffer.channelBuffers32 = stereo;
        ProcessContext context{};
        context.sampleRate = rate;
        context.tempo = tempo;
        context.timeSigNumerator = 4;
        context.timeSigDenominator = 4;
        ProcessData data{};
        data.processMode = offline ? kOffline : kRealtime;
        data.symbolicSampleSize = kSample32;
        data.numOutputs = 1;
        data.outputs = &buffer;
        data.inputEvents = &in;
        data.outputEvents = &out;
        data.processContext = &context;
        int notes = 0, offs = 0, bends = 0, detuned = 0, levels = 0, shelves = 0;
        const bool pair = [label isEqual:@"test-pair"];
        const bool answer = [label isEqual:@"answer-24"];
        const bool nextNote = [label isEqual:@"next-24"];
        const bool between = [label isEqual:@"between-24"];
        const bool neighbor = answer || nextNote || between || [label isEqual:@"neighbor-24"];
        const bool chord = [label isEqual:@"move-chord"];
        const bool stepDemo = [label isEqual:@"step-24"] || [label isEqual:@"step-pelog"];
        const bool fiveKey = [label isEqual:@"five-key"];
        const bool focus = [label isEqual:@"bass-focus"];
        const bool bass = focus || [label isEqual:@"bass-reference"];
        unsigned matched[2]{};
        const bool alternate = [label isEqual:@"approach-ab"];
        const bool repeat = alternate || [label isEqual:@"approach-repeat"];
        int wheel[16]{};
        int voice = -1, key = -1, onset = -1, settled = -1;
        double power = 0, peak = 0;
        NSMutableData *audio = [NSMutableData data];
        const bool duet = [label hasPrefix:@"track-duet"];
        NSMutableData *right = ([label hasPrefix:@"meter-"] || duet || [label hasPrefix:@"track-rift"] ||
                               [label hasPrefix:@"track-wave"]) ? [NSMutableData data] : nil;
        for (int i = 0; i < 97000;) {
            if (fiveKey && i == 64 * 257) {
                check([js(web, @"dialog.dispatchEvent(new KeyboardEvent('keydown',{code:'Digit1'}));"
                               "await rpc('vstInfo');return !$('#fiveKeys .sounding') &&"
                               "$('#fiveKeys button:nth-child(2)').dataset.step==='6';") boolValue],
                      "switch scale with a held key");
            }
            if (alternate && (i == 120 * 257 || i == 180 * 257)) {
                id side = js(web, @"await poll();return $('#varSide').textContent[0];");
                check([side isEqual:(i < 40000 ? @"B" : @"A")], "display follows the host loop");
            }
            if (repeat && i == 260 * 257) {
                check([js(web, @"if($('#varStop').disabled)return false;"
                               "dialog.dispatchEvent(new KeyboardEvent('keydown',{code:'Digit0'}));"
                               "await rpc('vstInfo');return $('#varStop').disabled;") boolValue],
                      "stop repeating variation from keyboard");
            }
            bool playing = !preview && i < 96000;
            context.state = ProcessContext::kTempoValid | ProcessContext::kProjectTimeMusicValid |
                            ProcessContext::kTimeSigValid | (playing ? ProcessContext::kPlaying : 0);
            context.projectTimeSamples = i;
            context.projectTimeMusic = i * tempo / (rate * 60.);
            data.numSamples = std::min(playing ? 96000 - i : 97000 - i, 257);
            out.clear();
            check(dsp->process(data) == kResultOk, "process");
            for (int j = 0; j < out.getEventCount(); j++) {
                Event e{};
                out.getEvent(j, e);
                check(e.sampleOffset >= 0 && e.sampleOffset < data.numSamples, "offset");
                if (e.type == Event::kNoteOnEvent) {
                    if (bass) {
                        const int ch = e.noteOn.channel;
                        check(ch == 0 || ch == 1, "melody and bass routing");
                        const double pitch = e.noteOn.pitch + (wheel[ch] - 8192) / 4096.;
                        const unsigned k = matched[ch]++;
                        printf("Bass comparison channel %d, attack %u, frame %d, key %d, wheel %d, pitch %.3f\n",
                               ch + 1, k, i + e.sampleOffset, e.noteOn.pitch, wheel[ch], pitch);
                        check(k < 4 && i + e.sampleOffset == 24000 * k, "bass and melody start together");
                        const double lead = focus && k < 3 ? 69. : 69.5;
                        check(std::abs(pitch - (ch ? 54. : lead) - 0.5 * k) < 0.001,
                              "move only the requested thirds, keep the lower note");
                    }
                    if (pair) {
                        const int ch = e.noteOn.channel;
                        check(ch >= 0 && ch < 16, "test pair channel");
                        const double pitch = e.noteOn.pitch + (wheel[ch] - 8192) / 4096.;
                        check(pitch == 69. + notes / 2. && i + e.sampleOffset == notes * 21600,
                              "test pitch and onset at 48 kHz");
                    }
                    if (chord) {
                        const int ch = e.noteOn.channel;
                        check(ch == notes && notes < 3 && i + e.sampleOffset == 0,
                              "all three attacks arrive together on independent channels");
                        const double pitches[] = {69.5, 72.945, 76.5};
                        const double pitch = e.noteOn.pitch + (wheel[ch] - 8192) / 4096.;
                        printf("Chord preview %d, pitch %.6f\n", notes, pitch);
                        check(std::abs(pitch - pitches[notes]) < .001, "chord keeps the middle pitch offset");
                    }
                    if (stepDemo || neighbor) {
                        const int ch = e.noteOn.channel;
                        check(ch >= 0 && ch < 16, "tuning demo channel");
                        const double pitch = e.noteOn.pitch + (wheel[ch] - 8192) / 4096.;
                        const double distance = [label isEqual:@"step-pelog"] ? 141. * 12. / 1227. : .5;
                        const double expected = between ? 69. + .5 * notes
                                                : nextNote ? (notes == 3 ? 70.5 : 69.)
                                                        : 69. + (notes == (answer ? 4 : 1) ? distance : 0.);
                        const int onset = (neighbor ? 12000 : 21600) * notes;
                        printf("%s %d, pitch %.6f, expected %.6f\n", label.UTF8String, notes, pitch, expected);
                        check(std::abs(pitch - expected) < .001 && i + e.sampleOffset == onset,
                              "one real step up and back to the reference");
                    }
                    if (expectedPitch >= 0) {
                        const int ch = e.noteOn.channel;
                        check(ch >= 0 && ch < 16, "preview channel");
                        const double pitch = e.noteOn.pitch + (wheel[ch] - 8192) / 4096.;
                        const bool original = alternate && notes % 2 == 0;
                        check(std::abs(pitch - (original ? arrival : expectedPitch)) < 0.001,
                              "preview pitch at note-on");
                        voice = ch;
                        key = e.noteOn.pitch;
                        onset = i + e.sampleOffset;
                        settled = original ? 0 : -1;
                        if (repeat)
                            check(onset == notes * 20000, "exact 800-tick variation loop");
                    }
                    ++notes;
                }
                if (e.type == Event::kNoteOffEvent) {
                    if (pair)
                        check(i + e.sampleOffset == (offs ? 55200 : 17280), "test note release at 48 kHz");
                    if (stepDemo)
                        check(i + e.sampleOffset == 21600 * offs + 19425, "step release at 48 kHz");
                    if (neighbor)
                        check(i + e.sampleOffset == 12000 * offs + 10500, "unchanged 420-tick gates");
                    if (chord)
                        check(i + e.sampleOffset == 18000, "chord preview ends after 375 ms");
                    if (arrival >= 0) {
                        check(voice == e.noteOff.channel && e.noteOff.pitch == key && settled >= 0,
                              "approach settled before release");
                        check(std::abs(key + (wheel[voice] - 8192) / 4096. - arrival) < 0.001,
                              "approach holds target until release");
                        voice = -1;
                    }
                    ++offs;
                }
                if (e.type == Event::kLegacyMIDICCOutEvent) {
                    if(e.midiCCOut.controlNumber==11) ++levels;
                    if(e.midiCCOut.controlNumber==80) ++shelves;
                }
                if (e.type == Event::kLegacyMIDICCOutEvent && e.midiCCOut.controlNumber == kPitchBend) {
                    ++bends;
                    int b = e.midiCCOut.value + 128 * e.midiCCOut.value2;
                    const int ch = e.midiCCOut.channel;
                    check(ch >= 0 && ch < 16, "preview pitch bend channel");
                    wheel[ch] = b;
                    if (arrival >= 0 && ch == voice && settled < 0 &&
                        std::abs(key + (b - 8192) / 4096. - arrival) < 0.001) {
                        settled = i + e.sampleOffset - onset;
                        // The fixture uses 800-tick notes. The final MIDI
                        // update can be one control interval after arrival.
                        const double target = rate * std::min(0.1, 200. * 60 / (960. * tempo));
                        printf("Approach at %.0f BPM reached target after %d frames, expected %.1f\n",
                               tempo, settled, target);
                        check(std::abs(settled - target) <= 48, "approach follows host BPM");
                    }
                    if (abs(b - 8192) > 100)
                        ++detuned;
                }
            }
            for (int k = 0; k < data.numSamples; k++) {
                check(std::isfinite(l[k]) && std::isfinite(r[k]), "finite");
                power += l[k] * l[k];
                peak = std::max(peak, std::abs((double)l[k]));
            }
            [audio appendBytes:l length:data.numSamples * sizeof(float)];
            [right appendBytes:r length:data.numSamples * sizeof(float)];
            i += data.numSamples;
        }
        printf("%s peak %.5f rms %.5f notes %d offs %d bends %d nonzero %d\n", label.UTF8String, peak,
               sqrt(power / 97000), notes, offs, bends, detuned);
        check([audio
                  writeToFile:[output stringByAppendingPathComponent:[label stringByAppendingString:@".f32"]]
                   atomically:YES],
              "audio file");
        if (right)
            check([right writeToFile:[output stringByAppendingPathComponent:
                                                 [label stringByAppendingString:@"-right.f32"]]
                          atomically:YES], "right channel of the test pair");
        if (duet) {
            auto amplitude = [](NSData *buffer, int from, int to) {
                auto p = static_cast<const float *>(buffer.bytes);
                double sum = 0;
                for (int i = from; i < to; ++i)
                    sum += p[i] * p[i];
                return sqrt(sum / (to - from));
            };
            auto first = amplitude(audio, 1000, 11000), before = amplitude(right, 0, 11000);
            auto leftOn = amplitude(audio, 13500, 19000), rightOn = amplitude(right, 13500, 19000);
            printf("Duet RMS %.6f/%.6f and %.6f/%.6f\n", first, before, leftOn, rightOn);
            check(first > 1e-4 && before < 1e-6 && leftOn > 1e-4 && rightOn > 1e-4,
                  "independent VST3 and AU returns");
        }
        if ([label isEqual:@"wave-quiet"]) {
            auto samples = static_cast<const float *>(audio.bytes);
            for (int i = 4096; i < 97000; ++i)
                check(samples[i] == 0.f, "no Wave draft left ringing");
            check(!notes && !offs, "draft release never sends host notes");
        }
        if ([label isEqual:@"continuum-midi"])
            check(offs==4 && notes==4 && bends>50 && levels>50 && shelves>10,"pitch, CC11 and CC80 streams");
        if (preview && midi)
            check(notes == previewNotes && offs == previewNotes &&
                      (previewNotes ? detuned > 0 : detuned == 0) && power < 1e-10,
                  "MIDI preview while host is stopped");
        else if (midi)
            check(notes > 0 && notes == offs && detuned > 0 && power < 1e-10, "MIDI only");
        else if (requireTone)
            check(peak > .00001 && notes == 0, "audible audio");
        stop();
    }
    void testShift(NSString *label, bool midi) {
        check([js(web, @"select([1]);await shiftPanel();"
                       "const start=performance.now();"
                       "while($('#sfAfter')?.disabled && performance.now()-start < 2500)"
                       "  await new Promise(done=>setTimeout(done,40));"
                       "if(!$('#sfAfter') || $('#sfAfter').disabled)return false;"
                       "$('#sfAfter').click();await rpc('vstInfo');"
                       "return $('#dialogError').hidden && $('#sfSteps').value==='1'") boolValue],
              "listen to a one-step shift without applying it");
        play(label, midi, true, true, 1, 69.5);
        check([js(web, @"$('#cancel').click();await rpc('vstInfo');"
                       "return !dialog.open && p.tracks[0].notes[0].step===0") boolValue],
              "close comparison without editing the host score");
    }
    void testMeter(NSString *label, bool exact) {
        check([js(web, @"await vstTestPair();return vstTestState?.ticket!=null") boolValue],
              "request a fresh pitch check");
        play(label, false, true, true);
        id readout = js(web, @"const start=performance.now();"
                              "while(vstTestState?.ticket!=null && performance.now()-start<3000)"
                              "  await new Promise(done=>setTimeout(done,40));"
                              "return $('#lrTest').title");
        check([readout isKindOfClass:NSString.class], "tuning test result");
        printf("Pitch check %s\n%s\n", label.UTF8String, [readout UTF8String]);
        check([js(web, @"const t=$('#lrTest').title;"
                       "return t.includes(uiText('Разница интервалов')) && t===vstTestState?.text &&"
                       "(!uiEnglish || !/[а-яё]/i.test(t))") boolValue], "localized pitch reading");
        if (exact) {
            check([js(web, @"const lines=$('#lrTest').title.split('\\n');"
                           "return lines.length===3 && lines[1].includes(fmt(440,2)) &&"
                           "lines[1].includes(fmt(452.89,2)) && lines[2].endsWith(fmt(0,1)+' ¢')")
                      boolValue], "50-cent control tone");
        }
        capture(web, [label stringByAppendingString:@".png"]);
        // The offline guide shows the pitches and the reading together in
        // the compact 840 × 500 layout. Keep the full window for QA too.
        if ([label isEqual:@"meter-dls"])
            capture(web, @"meter-detail.png", CGRectMake(178, 236, 400, 231));
    }
    // Test via the public event bus. The two bottom keys share a pitch in
    // this five-note map. Release them in reverse order, one with no note ID.
    void liveKeys(bool running = true) {
        start();
        EventList in(64), out(256);
        auto press = [&](int sample, int16 key, int id, bool down) {
            Event e{};
            e.sampleOffset = sample;
            if (down) {
                e.type = Event::kNoteOnEvent;
                e.noteOn = {0, key, 0.f, 0.8f, 0, id};
            } else {
                e.type = Event::kNoteOffEvent;
                e.noteOff = {0, key, 0.f, id, 0.f};
            }
            check(in.addEvent(e) == kResultOk, "queue live input");
        };
        press(1, 60, 919, true);
        press(2, 61, -1, true);
        press(3, 62, 928, true);
        press(4, 72, -1, true);
        press(77, 61, -1, false);
        press(78, 60, 919, false);
        press(79, 72, -1, false);
        press(80, 62, 928, false);
        float l[128]{}, r[128]{};
        float *stereo[] = {l, r};
        AudioBusBuffers buffer{};
        buffer.numChannels = 2;
        buffer.channelBuffers32 = stereo;
        ProcessContext clock{};
        clock.sampleRate = rate;
        clock.tempo = 120;
        clock.state = ProcessContext::kTempoValid | ProcessContext::kProjectTimeMusicValid |
                      (running ? ProcessContext::kPlaying : 0);
        ProcessData data{};
        data.processMode = offline ? kOffline : kRealtime;
        data.symbolicSampleSize = kSample32;
        data.numSamples = 128;
        data.numOutputs = 1;
        data.outputs = &buffer;
        data.inputEvents = &in;
        data.outputEvents = &out;
        data.processContext = &clock;
        check(dsp->process(data) == kResultOk, "play physical keys");
        const int notes[] = {57, 57, 61, 69}, release[] = {78, 77, 80, 79};
        int bends[16]{}, sounding = 0, ended = 0;
        for (int i = 0; i < out.getEventCount(); ++i) {
            Event e{};
            check(out.getEvent(i, e) == kResultOk, "read live output");
            if (e.type == Event::kLegacyMIDICCOutEvent && e.midiCCOut.controlNumber == kPitchBend) {
                const auto &cc = e.midiCCOut;
                check(cc.channel >= 0 && cc.channel < 16, "wheel channel");
                bends[cc.channel] = cc.value + 128 * cc.value2;
            } else if (e.type == Event::kNoteOnEvent) {
                int ch = e.noteOn.channel;
                check(ch >= 0 && ch < 4 && e.noteOn.pitch == notes[ch] && e.sampleOffset == 1 + ch &&
                          bends[ch] == (ch == 2 ? 6144 : 8192) && !(sounding & (1 << ch)),
                      "C to C pitch, sample and bend");
                sounding |= 1 << ch;
            } else if (e.type == Event::kNoteOffEvent) {
                int ch = e.noteOff.channel;
                check(ch >= 0 && ch < 4 && e.noteOff.pitch == notes[ch] && e.sampleOffset == release[ch] &&
                          (sounding & (1 << ch)) && !(ended & (1 << ch)),
                      "independent note releases");
                ended |= 1 << ch;
            }
        }
        check(sounding == 15 && ended == 15, "four live pitches and releases");
        printf("C to C input, four voices, 350-cent third and independent releases OK\n");
        stop();
    }
    ~Instance() {
        hide();
        stop();
        controller->release();
        dsp->release();
        component->terminate();
        component->release();
    }
};
static NSMutableDictionary *decode(MemoryStream &s) {
    NSData *d = [NSData dataWithBytes:s.getData() + 8 length:s.getSize() - 8];
    NSMutableDictionary *obj =
        [NSPropertyListSerialization propertyListWithData:d
                                                  options:NSPropertyListMutableContainers
                                                   format:nil
                                                    error:nil];
    check(obj != nil, "inspect state");
    return obj;
}
static void encode(NSMutableDictionary *obj, MemoryStream &s) {
    NSData *d = [NSPropertyListSerialization dataWithPropertyList:obj
                                                           format:NSPropertyListBinaryFormat_v1_0
                                                          options:0
                                                            error:nil];
    uint32_t head[2] = {0x0152414c, (uint32_t)d.length};
    s.write(head, sizeof(head), nullptr);
    s.write((void *)d.bytes, (int32)d.length, nullptr);
}
// Optional local integration fixtures. Never export a synthesizer state in a distribution.
static void fixture(MemoryStream &buf, NSString *name) {
    if (!getenv("LADA_ROLL_FIXTURES"))
        return;
    NSData *s = [NSData dataWithBytes:buf.getData() length:buf.getSize()];
    check([s writeToFile:[output stringByAppendingPathComponent:[name stringByAppendingString:@".state"]]
              atomically:YES],
          "state fixture");
}
static void test(NSString *which) {
    Instance a, b;
    MemoryStream initial;
    a.save(initial);
    auto d = decode(initial);
    NSMutableDictionary *root = [NSJSONSerialization JSONObjectWithData:d[@"sheet"]
                                                                options:NSJSONReadingMutableContainers
                                                                  error:nil];
    NSMutableDictionary *project = root[@"sheet"][@"project"];
    check([project[@"edo"] intValue] == 24, "default EDO");
    project[@"title"] = @"50-cent steps";
    NSMutableArray *notes = project[@"tracks"][0][@"notes"];
    for (int i = 0; i < 4; i++) {
        [notes addObject:@{
            @"id" : @(i + 1),
            @"step" : @(i),
            @"velocity" : @102,
            @"start" : @(i * 960),
            @"duration" : @800
        }];
    }
    project[@"next_note"] = @5;
    d[@"sheet"] = [NSJSONSerialization dataWithJSONObject:root options:0 error:nil];
    MemoryStream seed;
    encode(d, seed);
    fixture(seed, @"reference");
    a.load(seed);
    a.play(@"monitor");
    MemoryStream empty;
    b.save(empty);
    check([decode(empty)[@"sheet"] isEqual:decode(initial)[@"sheet"]], "instance isolation");
    d[@"destination"] = @"midi";
    MemoryStream midi;
    encode(d, midi);
    fixture(midi, @"midi");
    b.load(midi);
    b.play(@"midi", true);
    if ([which isEqual:@"headless"])
        return;
    if ([which isEqual:@"track-duet"]) {
        b.show();
        b.resize(840, 500);
        // Keep the notes disjoint in pitch. The second instrument first
        // sounds at sample 12000. The master has no stereo processing.
        id linked =
            js(b.web, @"await edit('Duet',[{op:'track',track:1,pan:-1},"
                       "{op:'add_track',name:'Right',instrument:1},{op:'track',track:2,pan:1},"
                       "{op:'write',track:2,notes:[{start:480,duration:2800,step:-25,velocity:110}]}]);"
                       "for(const [track,term,type] of [[1,'Omnisphere','VST3'],[2,'DLS','AU']]){"
                       "selectTrack(track);await rackPanel();$('#rackFind').value=term;"
                       "$('#rackType').value=type;$('#rackFind').oninput();"
                       "if($('#rackLink').disabled) return false;"
                       "await $('#rackLink').onclick();await queue;"
                       "if(!current().external?.connected)return false;"
                       "}return p.tracks.every(t=>t.external?.connected);");
        check([linked boolValue], "Omnisphere and DLS assigned to separate tracks");
        spin(2.);
        b.play(which);
        MemoryStream doc;
        b.save(doc);
        b.hide();
        a.load(doc);
        spin(2.);
        a.play(@"track-duet-loaded");
        a.show();
        check([js(a.web,
                  @"return p.tracks.length===2&&p.tracks.every(t=>t.external?.connected)&&"
                   "p.tracks[0].external.id.startsWith('v3-')&&p.tracks[1].external.id.startsWith('au-');")
                  boolValue],
              "both instruments restored");
        check([js(a.web, @"selectTrack(2);trackPanel();await $('#duplicateTrack').onclick();await queue;"
                          "return p.tracks.length===3&&p.tracks.every(t=>t.external?.connected)&&"
                          "p.tracks[1].external.id===p.tracks[2].external.id&&"
                          "p.tracks[1].external.preset!==p.tracks[2].external.preset;") boolValue],
              "copy has its own connected instrument");
        a.hide();
        return;
    }
    if ([which hasPrefix:@"track-"]) {
        // Start on MIDI out. A dedicated source must be audible and must not
        // also send an extra note stream to the global destination.
        b.show();
        b.resize(840, 500);
        const bool wave = [which isEqual:@"track-wave"];
        NSString *nested = [which isEqual:@"track-rift-vst"] ? @"Lada Rift QA" :
            [which isEqual:@"track-wave-vst"] ? @"Lada Wave QA" : nil;
        if ([which isEqual:@"track-rift"]) {
            check([js(b.web, @"await rackPanel();$('[data-unit=\"lada-rift\"]').click();"
                              "await $('#rackLink').onclick();$('#labAuto').checked=false;"
                              "$('[data-voice=\"3\"]').click();"
                              "$('#rift_arrival').value='choir';$('#rift_arrival').onchange();"
                              "const stage=$('#riftStage');const b=stage.getBoundingClientRect();"
                              "return b.width>430&&b.height>95&&!current().rift&&$('#dialogError').hidden;") boolValue],
                  "Rift draft through the track picker");
            spin(.3);
            capture(b.web,@"track-rift-scan.png");
            check([js(b.web,@"$('#waveHold').click();dialog.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyZ'}));"
                             "await rpc('vstInfo');return !!$('#waveKeys .pressed')&&!current().rift;") boolValue],
                  "monitor Rift without changing the saved sound");
            b.play(@"rift-draft",false,true,true);
            check([js(b.web,@"$('#waveHold').click();await $('#labApply').onclick();await queue;"
                             "return current().rift?.arrival==='choir'&&!current().wave;") boolValue],
                  "Rift on dedicated track");
        } else if (wave) {
            check([js(b.web, @"await rackPanel();$('[data-unit=\"lada-wave\"]').click();"
                              "await $('#rackLink').onclick();$('#labAuto').checked=false;"
                              "$('[data-voice=\"1\"]').click();"
                              "for(const i of [1,2,3,4,5,0]){"
                              "$('#waveTabs').children[i].click();"
                              "for(const s of ['#waveDesk','.waveMain','#wavePage','#waveTabs']){"
                              "const el=$(s);if(el.scrollWidth>el.clientWidth+1||"
                              "el.scrollHeight>el.clientHeight+1)return false;}}"
                              "const v=$('#val_mix');v.value='31';v.onchange();"
                              "$('#waveUndo').click();return $('#val_mix').value==='23';") boolValue],
                  "Wave layout and draft history at 840x500");
            check([js(b.web, @"return ['#shape_a','#shape_b'].every(s=>$(s).getContext('2d')."
                              "getImageData(1,1,1,1).data[3]);") boolValue],
                  "Wave receives visible oscillator frames");
            capture(b.web, [which stringByAppendingString:@"-scan.png"]);
            check([js(b.web, @"$('#waveTune').click();$('[data-ratio=\"3:2\"]').click();"
                              "$('#waveSnap').click();"
                              "return $('#waveSnap').getAttribute('aria-pressed')==='true' && "
                              "Math.abs(Number($('#val_tune').value)-701.955)<0.01;") boolValue],
                  "Wave resolves an interval against the host project grid");
            capture(b.web, @"track-wave-interval.png");
            check([js(b.web, @"const choices=$$('#waveTakes button');choices[1].click();"
                              "$('#waveExact').click();choices[0].click();"
                              "if($('#waveSnap').getAttribute('aria-pressed')!=='true')return false;"
                              "choices[1].click();if($('#waveExact').getAttribute('aria-pressed')!=='true')return false;"
                              "choices[0].click();$('#waveTabs').children[1].click();"
                              "for(const [plot,knob] of [['#waveFilter','#wave_filter'],['#waveEnv','#lab_attack']]){"
                              "const r=$(plot).getBoundingClientRect();if(r.height<35||"
                              "r.bottom>$(knob).getBoundingClientRect().top+1)return false;}"
                              "return !current().wave;") boolValue],
                  "Wave compares two sounds independently and keeps the filter graph clear of the controls");
            check(
                [js(b.web, @"$('#waveHold').click();"
                            "for(const k of ['KeyZ','KeyV','KeyQ'])"
                            "dialog.dispatchEvent(new KeyboardEvent('keydown',{code:k}));"
                            "await rpc('vstInfo');return $('#dialogError').hidden &&"
                            "document.querySelectorAll('#waveKeys .pressed').length===3 && !current().wave;")
                    boolValue],
                "Wave chord plays from the draft before Apply");
            b.play(@"wave-draft", false, true, true);
            check([js(b.web, @"$('#waveHold').click();await rpc('vstInfo');"
                              "return !$('#waveKeys .pressed')&&!current().wave;") boolValue],
                  "hold releases the draft without touching the score");
            b.play(@"wave-quiet", false, false, true);
            check([js(b.web, @"$('#waveSave').click();if(!$('#waveSaveAs').open)return false;"
                              "$('#waveSaveName').value='Session chord';"
                              "await $('#waveSaveForm').onsubmit(new Event('submit'));"
                              "return !$('#waveSaveAs').open && !current().wave && "
                              "$('#waveResults .on span')?.innerText==='Session chord' && "
                              "$('#waveMine').getAttribute('aria-pressed')==='true';") boolValue],
                  "a plug-in session keeps a Wave copy without applying it");
            check(
                [js(b.web, @"await $('#labApply').onclick();await queue;return current().wave?.snap_b === true;") boolValue],
                "Wave on dedicated track");
        } else {
            const bool omni = [which containsString:@"omni"];
            const bool vst = [which hasSuffix:@"vst"];
            NSString *term = nested ?: (omni ? @"Omnisphere" : @"DLS");
            if (nested) {
                NSString *kind = [nested containsString:@"Rift"] ? @"rift" : @"wave";
                NSString *seed = [NSString stringWithFormat:
                    @"const op='%@';await edit('Sound',[{op,track:current().id,preset:op==='rift'?99:14,"
                     "name:'Transfer · Звук'}]);await queue;return current().patch_name==='Transfer · Звук';",kind];
                check([js(b.web, seed) boolValue], "custom sound before switching editions");
            }
            NSString *setup = [NSString
                stringWithFormat:
                    @"await rackPanel();$('#rackFind').value='%@';$('#rackType').value='%@';$('#rackFind').oninput();"
                     "return [$('#rackList button')?.textContent||$('#rackList').textContent,$('#rackLink').disabled];",
                    term, vst ? @"VST3" : @"AU"];
            id list = js(b.web, setup);
            printf("Track catalog %s\n", [list description].UTF8String);
            check([list[0] containsString:term] && ![list[1] boolValue],
                  "track scan");
            capture(b.web, [which stringByAppendingString:@"-scan.png"]);
            id result = js(b.web, @"await $('#rackLink').onclick();await queue;"
                                   "const t=current();return [!!t.external?.connected,t.external?.name||'',"
                                   "t.external?.stored||false,$('#dialogError').textContent];");
            printf("Track connection %s\n", [result description].UTF8String);
            check([result[0] boolValue] && [result[2] boolValue], "connected and saved");
            spin(2.);
            if (nested) {
                WKWebView *child=childInstrument(nested);
                check([js(b.web,@"const x=current().external;return x.track_pitch && x.channels===16 && x.bend>=2;") boolValue],
                      "independent channels in the Lada instrument");
                id transferred = js(child,@"const state=await unitRequest('state');"
                                          "return [state.name,state.edo,state.rift?.ringing?.[0]?.[0]?.[0] ?? -1];");
                check([transferred[0] isEqual:@"Transfer · Звук"] &&
                      [transferred[1] intValue] == [js(b.web,@"return p.edo;") intValue] &&
                      (int)[transferred[2] intValue] == ([nested containsString:@"Rift"] ? 2400 : -1),
                      "built-in sound, object profile and project tuning arrive in the VST3");
                check([js(child,@"$('[data-voice=\"3\"]').click();await writing;"
                                 "const name=$('#riftName,#waveName');name.value='New · Черновик';"
                                 "name.onchange();await writing;"
                                 "const v=$('#unitLevel');v.value='61.2';v.oninput();v.onchange();await writing;"
                                 "$('#unitLower').click();await writing;"
                                 "const state=await unitRequest('state');"
                                 "return unit.trackInput && $('#unit_bend').closest('label').hidden &&"
                                 "state.transpose===-state.edo && state.name==='New · Черновик' && Math.abs(state.output-61.2)<.01;")boolValue],
                      "nested instrument receives a sound, output level and independent preview tuning");
                check([js(b.web,@"const rev=revision,kind=current().external.id.includes('.rift.')?'rift':'wave';"
                                 "await rackPanel();$('[data-unit=\"lada-'+kind+'\"]').click();"
                                 "await $('#rackLink').onclick();"
                                 "if($('#'+kind+'Name').value!=='New · Черновик')return false;"
                                 "dialog.close();return current().external.connected && rev===revision;") boolValue],
                      "cancel built-in copy of the unsaved VST3 keeps the live track");
                spin(.25);
                capture(child,[which stringByAppendingString:@"-child.png"]);
            }
            check([js(b.web, @"const before=current().external.preset;await rackPanel();"
                              "await $('#rackLink').onclick();await queue;"
                              "return current().external.connected && current().external.preset!==before;")
                      boolValue],
                  "save current instrument state");
        }
        check(
            [js(b.web,
                @"await edit('FX',[{op:'effects',track:1,ids:[1],settings:{mid:3}},"
                 "{op:'effects',track:1,settings:{high:2}},{op:'effects',settings:{width:88}},"
                 "{op:'depth',track:1,ids:[1],axis:'pan',points:[[0,64],[750,90]]}]);"
                 "toggleContinuum();select([]);focusNotes(true);chooseDepth('pan');"
                 "await new Promise(r=>setTimeout(r,450));"
                 "return (current().external?.connected||!!current().wave||!!current().rift)&&ink.axis==='pan'&&ink.shapes.length===4;")
                boolValue],
            "track survives edits");
        capture(b.web, [which stringByAppendingString:@"-pan.png"]);
        const bool instrument = wave || [which isEqual:@"track-rift"] || nested;
        if (nested) {
            check([js(childInstrument(nested),
                      @"await unitRequest('key',{key:85,id:20,velocity:.94});return true;") boolValue],
                  "queue an editor key just before export");
        }
        if (instrument)
            b.bounce();
        b.play(which);
        MemoryStream doc;
        b.save(doc);
        // Keep the first instrument alive for a real instance-to-instance
        // restore, but address only the new child through NSApp.windows.
        if (nested) [childInstrument(nested).window orderOut:nil];
        b.hide();
        a.load(doc);
        spin(1.7);
        a.play([which stringByAppendingString:@"-loaded"]);
        if (instrument) {
            for (NSString *suffix in @[@".f32", @"-right.f32"]) {
                NSData *before = [NSData dataWithContentsOfFile:[output stringByAppendingPathComponent:
                                  [which stringByAppendingString:suffix]]];
                NSData *after = [NSData dataWithContentsOfFile:[output stringByAppendingPathComponent:
                                 [NSString stringWithFormat:@"%@-loaded%@",which,suffix]]];
                check(before.length==97000*sizeof(float) && [before isEqualToData:after],
                      "offline bounce with editor auditions matches restored live score");
            }
        }
        a.show();
        check([js(a.web, @"const t=current();return (!!t.wave||!!t.rift||t.external?.connected)&&"
                          "t.notes[0].modulation.fx.mid===3&&t.fx.high===2&&p.fx.width===88;") boolValue],
              "restore the dedicated instrument with all three inserts");
        if(nested) {
            check([js(a.web,@"await rackPanel();await $('#rackEdit').onclick();return $('#dialogError').hidden;") boolValue],
                "reopen connected VST3");
            auto *child=childInstrument(nested);
            check([js(child,@"const state=await unitRequest('state');"
                             "return unit.trackInput&&state.transpose===-state.edo&&Math.abs(state.output-61.2)<.01;")boolValue],
                  "nested instrument restored inside Roll");
            check([js(child, @"$('[data-voice=\"4\"]').click();await writing;"
                             "const name=$('#riftName,#waveName');name.value='Fresh · Новый';"
                             "name.onchange();await writing;"
                             "return (await unitRequest('state')).name===name.value;") boolValue],
                  "change the nested sound without storing a track preset");
            id copy = js(a.web,@"const kind=current().external.id.includes('.rift.')?'rift':'wave',rev=revision;"
                            "const before=await rpc('rackSound',{kind,revision,track:current().id});"
                            "if(!$('#rackList'))await rackPanel();"
                            "$('[data-unit=\"lada-'+kind+'\"]').click();await $('#rackLink').onclick();"
                            "await $('#labApply').onclick();await queue;"
                            "return [!current().external,revision-rev,current().patch_name||'',"
                            "current()[kind]||{},before.patch,$('#dialogError').textContent];");
            bool exact = copy && [copy[0] boolValue] && [copy[1] intValue] == 1 &&
                         [copy[2] isEqual:@"Fresh · Новый"] && [copy[3] isEqual:copy[4]];
            if (!exact) fprintf(stderr, "Transfer: %s\n", [copy description].UTF8String);
            check(exact,
                  "apply the VST3 timbre as a built-in patch in one change");
            id undo = js(a.web, @"const track=current().id,kind=current().wave?'wave':'rift';"
                                "await historyStep(false);await queue;"
                                "if(!current().external)return null;"
                                "applyState((await rpc('rackResume',{track,revision})).state);"
                                "const back=await rpc('rackSound',{kind,revision,track});"
                                "await historyStep(true);await queue;"
                                "return [back.name,back.patch,current()[kind]||{}];");
            bool restored = undo && [undo[0] isEqual:copy[2]] && [undo[1] isEqual:copy[3]] &&
                            [undo[2] isEqual:copy[3]];
            if (!restored && undo) fprintf(stderr, "Undo restored: %s\n", [undo[0] description].UTF8String);
            check(restored, "undo recovers live VST3 changes, redo keeps the built-in timbre");
        }
        a.hide();
        return;
    }
    if ([which isEqual:@"ui"]) {
        {
            Instance ink;
            ink.load(midi);
            ink.show();
            ink.resize(840,500);
            id rail=js(ink.web,
                      @"resizeRoll();const rev=revision, track=trackID;"
                       "const checkWidth=()=>['header','.toolbar','aside .strip','#lrBar','#tuning b','footer']"
                       ".flatMap(s=>$(s).scrollWidth<=$(s).clientWidth+1?[]:[s+' '+$(s).scrollWidth+'/'+$(s).clientWidth]);"
                       "const oldWidth=W, issues=checkWidth();"
                       "$('#sideToggle').click();"
                       "const more=W, preview=$('.track.chosen .partPreview').clientWidth;"
                       "issues.push(...checkWidth());$('#sideToggle').click();issues.push(...checkWidth());"
                       "return [more>oldWidth&&preview>0&&W===oldWidth&&revision===rev&&trackID===track&&!issues.length,"
                       "oldWidth,more,W,preview,issues];");
            if (![rail[0] boolValue]) {
                fprintf(stderr,"Track rail: %s\n",[rail description].UTF8String);
                capture(ink.web, @"compact-rail.png");
            }
            check([rail[0] boolValue], "track rail preserves the score and frees space at 840x500");
            check([js(ink.web,
                      @"await edit('Brush',[{op:'stroke',track:1,replace:1,points:[[0,-50],[200,0],[800,75]]},"
                       "{op:'depth',track:1,ids:[1],axis:'level',points:[[0,5],[799,105]]},"
                       "{op:'depth',track:1,ids:[1],axis:'low',points:[[0,20],[799,91]]}]);"
                       "toggleContinuum();select([]);focusNotes(true);chooseDepth('level');"
                       "await new Promise(r=>setTimeout(r,420));"
                       "return ink.shapes.length===4 && $('#inkRoute').hidden;") boolValue],
                  "per-note depth on the MIDI output");
            ink.play(@"continuum-midi",true);
        }
        {
            Instance fit;
            fit.load(midi);
            fit.show();
            fit.resize(840,500);
            check([js(fit.web, @"await edit('Route',[{op:'add_track',name:'Sub',instrument:2},"
                                 "{op:'phrase',track:2,at:0,unit:960,steps:[-25],gate:1}]);"
                                 "vstStatus=await rpc('vstInfo');vstLabels();"
                                 "if($('#lrWarn').hidden || vstStatus.warning?.at!==0)return false;"
                                 "$('#lrWarn').click();const d=$('#dialogBody');"
                                 "return d.scrollHeight<=d.clientHeight+1 && d.scrollWidth<=d.clientWidth+1 &&"
                                 "!!$('#lrFit') && "
                                 "$('#lrFit').textContent.includes(uiText('Канал на дорожку'));")
                   boolValue], "identify an overlapping bend on one channel before playing");
            capture(fit.web, @"route-before.png");
            check([js(fit.web, @"$('#lrFit').click();"
                                 "const o=await rpc('vstInfo');"
                                 "const d=$('#dialogBody');"
                                 "return d.scrollHeight<=d.clientHeight+1 && d.scrollWidth<=d.clientWidth+1 &&"
                                 "$('#lrRoute').value==='tracks' && o.options.routing==='single' &&"
                                 "!$('#lrCheck').hidden && $('#lrFit').hidden;") boolValue],
                  "fill the routing form without changing the saved route");
            capture(fit.web, @"route-after.png");
            check([js(fit.web, @"$('#cancel').click();await rpc('vstInfo');"
                                 "if(vstStatus.options.routing!=='single')return false;"
                                 "$('#lrOptions').click();$('#lrFit').click();"
                                 "$('#form').requestSubmit();await rpc('vstInfo');"
                                 "const o=await rpc('vstInfo');return o.options.routing==='tracks' && !o.warning;")
                   boolValue], "apply track routing and resolve the conflict");
            fit.play(@"route-fit",true);
            check([js(fit.web, @"return (await rpc('vstInfo')).steals===0") boolValue],
                  "no voices stolen with the suggested route");
        }
        {
            Instance duet;
            duet.load(midi);
            duet.show();
            duet.resize(840,500);
            check([js(duet.web,
                       @"await edit('Bass',[{op:'add_track',name:'Sub',instrument:2},"
                       "{op:'phrase',track:2,at:0,unit:960,steps:[-30,-29,-28,-27],gate:1}]);"
                       "vstStatus=await rpc('vstOptions',{...vstStatus.options,routing:'tracks'});"
                       "selectTrack(1);select([1,2,3,4]);variationPanel(0);"
                       "const root=$('#varRoot');root.value='bass-2';root.dispatchEvent(new Event('change'));"
                       "await rpc('vstInfo');return root.value==='bass-2' && $('#varMix').checked;")
                    boolValue], "compare a melody against the second track");
            spin(.25);
            check([js(duet.web, @"const el=$('[data-variation=lift]');if(!el)return false;"
                                  "el.click();await rpc('vstInfo');return $('#dialogError').hidden;")
                    boolValue], "preview a moving reference on the selected MIDI output");
            duet.play(@"bass-reference", true, false, true, 8);
            check([js(duet.web, @"await poll();$('#varOne').click();await rpc('vstInfo');"
                                  "const el=$('[data-variation=lift]');"
                                  "if(!el || el.disabled || !$('#varAt').title.startsWith('#4 '))return false;"
                                  "el.click();await rpc('vstInfo');"
                                  "const d=$('#dialogBody');"
                                  "return d.scrollHeight<=d.clientHeight+1 && d.scrollWidth<=d.clientWidth+1 &&"
                                  "!$('#varStop').disabled && $('#dialogError').hidden;")
                    boolValue], "target only the last third over the moving bass");
            duet.play(@"bass-focus", true, false, true, 8);
            check([js(duet.web, @"$('#cancel').click();await rpc('vstInfo');"
                                  "return p.tracks[0].notes.every((n,i)=>n.step===i) &&"
                                  "p.tracks[1].notes.every((n,i)=>n.step===i-30);") boolValue],
                  "cancel leaves both parts intact");
            check([js(duet.web,
                      @"await edit('Repeat',[{op:'phrase',track:1,at:3840,unit:480,gate:.875,steps:[0,0,0]}]);"
                       "select(current().notes.filter(n=>n.start>=3840).map(n=>n.id));variationPanel(0);"
                       "await rpc('vstInfo');$('#varMix').checked=false;"
                       "const el=$('[data-variation=neighbor]');if(!el)return false;"
                       "el.click();await rpc('vstInfo');"
                       "return el.innerText.includes('+50') && $('#dialogError').hidden;") boolValue],
                  "audition the middle of three repeated notes through the MIDI output");
            duet.play(@"neighbor-24", true, false, true, 3);
            check([js(duet.web, @"$('#varAfter').click();await rpc('vstInfo');"
                                "return !$('#form [type=submit]').disabled && $('#dialogError').hidden"
                                "&& current().notes.filter(n=>n.start>=3840).length===3;") boolValue],
                  "listen to both statements before adding a variation");
            duet.play(@"answer-24", true, false, true, 6);
            check([js(duet.web, @"$('#cancel').click();await rpc('vstInfo');"
                                "return current().notes.filter(n=>n.start>=3840).map(n=>n.step).join()==='0,0,0';")
                    boolValue], "cancel leaves just the three original notes");
            check([js(duet.web,
                      @"select(current().notes.filter(n=>n.start>=3840).map(n=>n.id));"
                       "await nextNotePanel();$('#nextMix').checked=false;"
                       "const el=$('[data-next=color]');if(!el)return false;"
                       "el.click();await rpc('vstInfo');"
                       "if(!$('#dialogError').hidden)throw Error($('#dialogError').textContent);"
                       "return el.innerText.includes('+150') && !$('#form [type=submit]').disabled"
                       "&& $('#dialogError').hidden;") boolValue],
                  "hear the same three notes with a 150-cent continuation");
            duet.play(@"next-24", true, false, true, 4);
            check([js(duet.web, @"$('#cancel').click();await rpc('vstInfo');"
                                 "return current().notes.filter(n=>n.start>=3840).length===3;")
                    boolValue], "the suggested note was never written");
            check([js(duet.web,
                       @"await edit('Arrival',[{op:'settings',bars:Math.max(p.bars,3)},"
                        "{op:'phrase',track:1,at:7680,unit:480,"
                        "gate:.875,steps:[0,null,2]}]);"
                        "select([current().notes.find(n=>n.start===7680).id]);"
                        "$('#grid').value='240';await nextNotePanel();$('#nextMix').checked=false;"
                        "const b=$('[data-next=between]');if(!b)return false;"
                        "b.click();await rpc('vstInfo');"
                        "return b.querySelector('small').textContent==='+50 ¢' && $('#dialogError').hidden;")
                    boolValue], "audition the arrival on both sides of a single 24 EDO step");
            duet.play(@"between-24", true, false, true, 3);
            check([js(duet.web, @"$('#cancel').click();await rpc('vstInfo');"
                                 "return current().notes.filter(n=>n.start>=7680).length===2;")
                   boolValue], "the notes on both sides of the gap stay in place");
            check([js(duet.web,
                      @"vstStatus=await rpc('vstOptions',{...vstStatus.options,routing:'voices',channels:3});"
                       "await writeNotes([0,7,14,4].map((step,i)=>({step,start:i<3?5760:6720,"
                       "duration:480,fine:i===1?-5.5:0,velocity:85+i})));"
                       "await nudgeNotes(true,1,false,true);await rpc('vstInfo');"
                       "return selected.size===4 && selNotes().some(n=>n.step===8&&n.fine===-5.5);") boolValue],
                  "move a chord and a later note together on the grid");
            duet.play(@"move-chord", true, false, true, 3);
        }
        b.show();
        js(b.web, @"$('#lrTest').click();await rpc('vstInfo');return true");
        b.play(@"test-pair", true, false, true, 2);
        js(b.web, @"$('#lrTest').click();$('#lrPanic').click();await rpc('vstInfo');return true");
        b.play(@"test-cancel", true, false, true, 0);
        b.testShift(@"shift-midi", true);
        check([js(b.web, @"tuningPanel();$('[data-edo=\"24\"]').click();$('#hearStep').click();"
                         "await rpc('vstInfo');return $('#hearStep span').textContent.includes('50');") boolValue],
              "listen to a single 24 EDO step");
        b.play(@"step-24", true, false, true, 3);
        check([js(b.web, @"$('[data-grid=pelog]').click();$('#hearStep').click();"
                         "await rpc('vstInfo');return $('#hearStep span').textContent.includes('137');") boolValue],
              "listen to the first step of Pelog without applying");
        b.play(@"step-pelog", true, false, true, 3);
        check([js(b.web, @"$('#cancel').click();await rpc('vstInfo');return p.edo===24&&!p.temperament;")
               boolValue], "keep current tuning");
        check([js(b.web, @"fivePanel();return !!document.querySelector('#fiveRoot');") boolValue],
              "five-note panel");
        spin(.3);
        check([js(b.web, @"document.querySelector('[data-five=lift]').click();"
                         "await rpc('vstInfo');return document.querySelector('#dialogError').hidden;") boolValue],
              "five-note preview");
        b.play(@"five-midi", true, false, true);
        check([js(b.web, @"$('[data-five=lift]').click();"
                         "dialog.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyX'}));"
                         "await rpc('vstInfo');return $('#fiveKeys .sounding').dataset.step==='7';")
                   boolValue], "a played key interrupts the scale");
        b.play(@"five-key", true, false, true, 1, 72.5);
        check([js(b.web, @"$('[data-five=low]').click();await rpc('vstInfo');"
                         "return !$('#fiveTake').hidden && $('#dialogError').hidden;") boolValue],
              "replay the same button on a different scale");
        b.play(@"five-replay", true, false, true, 1, 71.5);
        js(b.web, @"document.querySelector('#cancel').click();return true");
        check([js(b.web, @"await edit('Test third',[{op:'shift',track:1,ids:[4],steps:3}]);"
                          "select([4]);variationPanel(0);return !!document.querySelector('#varMix')") boolValue],
              "selected phrase panel");
        spin(.3);
        check([js(b.web, @"document.querySelector('#varMix').checked=false;"
                          "document.querySelector('[data-variation=lift]').click();await rpc('vstInfo');"
                          "return document.querySelector('#dialogError').hidden") boolValue],
              "selected phrase audition");
        b.play(@"variation-midi", true, false, true, 1);
        check([js(b.web, @"document.querySelector('[data-variation=approach]').click();await rpc('vstInfo');"
                         "return document.querySelector('#dialogError').hidden") boolValue],
              "pitch approach preview");
        b.play(@"approach-midi", true, false, true, 1, 71.5, 72.);
        check([js(b.web, @"$('#varLoop').click();"
                         "const el=$('[data-variation=approach]');"
                         "const code='Digit'+el.getAttribute('aria-keyshortcuts');"
                         "dialog.dispatchEvent(new KeyboardEvent('keydown',{code}));"
                         "await rpc('vstInfo');return !$('#varStop').disabled;") boolValue],
              "start repeating variation from keyboard");
        // A stopped host can let several editor polls pass before processing
        // the first audio block. Stop must still target the queued variation.
        check([js(b.web, @"await poll();await rpc('vstInfo');await poll();"
                          "return !$('#varStop').disabled && !!pickPlayback?.repeat;") boolValue],
              "stop is available before the first block");
        b.play(@"approach-repeat", true, false, true, 4, 71.5, 72.);
        check([js(b.web, @"$('#varAB').click();await rpc('vstInfo');"
                          "return !$('#varStop').disabled && $('#varSide').textContent.startsWith('A');")
                   boolValue], "loop alternates from the written note");
        b.play(@"approach-ab", true, false, true, 4, 71.5, 72.);
        js(b.web, @"$('#varLoop').checked=false;return true");
        // Change the host tempo without editing the saved 140 BPM sheet.
        b.tempo = 180.;
        js(b.web, @"document.querySelector('[data-variation=lift]').click();await rpc('vstInfo');return true");
        b.play(@"variation-fast", true, false, true, 1);
        // The editor can still show the previous tempo until its next poll.
        check([js(b.web, @"$('#cancel').click();vstStatus.bpm=120;variationPanel(0);"
                         "return p.bpm===140&&(await rpc('vstInfo')).bpm===180;") boolValue],
              "host tempo changes leave saved tempo alone");
        check([js(b.web, @"$('#varMix').checked=false;const el=$('[data-variation=approach]');"
                         "el.click();await rpc('vstInfo');return el.innerText.includes('69');") boolValue],
              "approach length follows transport");
        b.play(@"approach-fast", true, false, true, 1, 71.5, 72.);
        b.tempo = 120.;
        check([js(b.web, @"document.querySelector('#cancel').click();"
                          "const n=current().notes.find(n=>n.id===4);return n.step===6&&!n.bend?.length") boolValue],
              "temporary shift and approach stay out of project");
        b.resize(840, 500);
        check([js(b.web, @"await settings({tonic:0,scale:[0,7,10,14,20]});"
                         "exportPanel();const mode=$('#format');mode.value='tun';mode.onchange();"
                         "const d=$('#dialogBody');"
                         "return $('#octaveKeys').children.length===13&&$('#scope').hidden&&"
                         "$('#formatNote').innerText.includes('.tun')&&d.scrollHeight<=d.clientHeight+1&&"
                         "d.scrollWidth<=d.clientWidth+1;") boolValue], "compact VST3 TUN export");
        check([js(b.web, @"$('#octaveKeys [data-key=\"62\"]').click();await rpc('vstInfo');"
                         "return $('#dialogError').hidden") boolValue], "TUN keyboard audition");
        b.play(@"tun-preview", true, false, true, 1, 60.5);
        js(b.web, @"$('#cancel').click();return true");
        check([js(b.web, @"vstPanel();"
                         "const mode=$('#lrMode');mode.value='octave';$('#lrRoute').value='voices';"
                         "mode.onchange();const d=$('#dialogBody');"
                         "return $('#octaveKeys').children.length===13&&d.scrollHeight<=d.clientHeight+1&&"
                         "d.scrollWidth<=d.clientWidth+1;") boolValue], "compact VST3 keyboard");
        capture(b.web, @"compact-midi.png");
        check([js(b.web, @"$('#octaveKeys [data-key=\"62\"]').click();await rpc('vstInfo');"
                         "return $('#dialogError').hidden;") boolValue], "play keyboard preview");
        b.play(@"octave-preview", true, false, true, 1);
        js(b.web, @"$('#form').requestSubmit();return true");
        spin(.4);
        check([js(b.web, @"return !dialog.open && vstStatus.options.run==='octave' &&"
                         "vstStatus.options.routing==='voices'") boolValue], "keyboard mode");
        check([js(b.web, @"toggleStepEntry();await rpc('vstInfo');return stepEntry") boolValue],
              "arm host step input");
        b.liveKeys();
        check([js(b.web, @"await poll();await queue;return current().notes.length===4") boolValue],
              "FL transport does not write its pattern into the score");
        b.liveKeys(false);
        // A timer poll can already own the WebKit bridge. Wait for the
        // actual edit and seek, including an in-flight reply to that poll.
        bool chord = [js(b.web, @"for(let i=0;i<60;i++){"
                                "await poll();await queue;"
                                "if(!pending&&stepCursor==null&&current().notes.length>4)break;"
                                "await new Promise(done=>setTimeout(done,25));}"
                                "const ns=current().notes.filter(n=>n.id>4);"
                                "return ns.map(n=>n.step).sort((a,b)=>a-b).join()==='-24,-17,0'&&"
                                "ns.every(n=>n.start===ns[0].start&&n.duration===noteLen()&&n.velocity===102)")
                        boolValue];
        if (!chord) {
            id diag = js(b.web, @"return JSON.stringify({pending,polling,playing,stepEntry,trackID,"
                                "target:vstEntryTarget(),noteLen:noteLen(),notes:current().notes.filter(n=>n.id>4),"
                                "toast:$('#toast').textContent})");
            fprintf(stderr, "Step input: %s\n", [diag description].UTF8String);
        }
        check(chord, "input writes one chord without doubling a repeated key");
        check([js(b.web, @"const n=current().notes.find(n=>n.id>4);"
                         "for(let i=0;i<3;i++){await rpc('vstInfo');await poll();}"
                         "return at===n.start+n.duration;") boolValue],
              "step cursor stays on the next grid position while the host is suspended");
        check([js(b.web, @"await historyStep(false);toggleStepEntry();return current().notes.length===4") boolValue],
              "undo the chord in one step");
        b.liveKeys(false);
        check([js(b.web, @"await poll();await queue;return current().notes.length===4") boolValue],
              "disarmed input is monitoring only");
        printf("Host step entry: stopped, armed, voice merge, velocity, undo OK\n");
        b.hide();
        MemoryStream keyboard;
        b.save(keyboard);
        {
            Instance recalled;
            recalled.load(keyboard);
            recalled.liveKeys();
        }
        a.show();
        capture(a.web, @"roll.png");
        check([js(a.web, @"document.querySelector('#tuning').click();return "
                         @"document.querySelectorAll('[data-edo]').length") intValue] == 24,
              "edo presets");
        check([js(a.web, @"document.querySelector('[data-grid=pelog]').click();return "
                         @"document.querySelectorAll('[data-grid]').length") intValue] >= 5,
              "unequal presets");
        capture(a.web, @"presets.png");
        js(a.web, @"document.querySelector('#form').requestSubmit();return true");
        spin(.5);
        check(
            [js(a.web,
                @"return p.temperament==='pelog'&&p.edo===7&&Math.abs(toHz(1)-440*Math.pow(2,141/1227))<.001")
                boolValue],
            "pelog");
        js(a.web, @"document.querySelector('#lrOptions').click();return true");
        capture(a.web, @"routing.png");
        js(a.web, @"document.querySelector('#lrRoute').value='voices';document.querySelector('#form')."
                  @"requestSubmit();return true");
        spin(.4);
        check([js(a.web, @"return vstStatus.options.routing==='voices'") boolValue], "routing");
        a.resize(840, 500);
        if (getenv("LADA_ROLL_VISIBLE")) {
            // WebKit throttles JS timers in occluded host windows. Run the
            // deadline from the native host and keep pumping AppKit events.
            bool painted = false;
            for (int i = 0; i < 100 && !painted; ++i) {
                spin(.04);
                painted = [js(a.web, @"return W===Math.round(roll.getBoundingClientRect().width)&&W<800&&"
                                      "p.temperament==='pelog'&&rows.length===64&&!repaint") boolValue];
            }
            if (!painted) {
                id layout = js(a.web, @"return [W,roll.getBoundingClientRect().width,p.temperament,"
                                      "rows.length,!!repaint,document.visibilityState]");
                fprintf(stderr, "Compact layout: %s\n", [layout description].UTF8String);
            }
            check(painted, "visible compact roll width, rows and animation frame");
        }
        capture(a.web, @"compact.png");
        check([js(a.web, @"document.querySelector('#scale').click();"
                         "document.querySelector('#tryFive').click();return !!document.querySelector('#fiveRoot');") boolValue],
              "five notes available in unequal tuning");
        spin(.3);
        check([js(a.web, @"const el=document.querySelector('#fiveChoices button');"
                         "const submit=document.querySelector('#form [type=submit]');"
                         "return !!el && !submit.disabled && submit.getBoundingClientRect().bottom<=innerHeight;") boolValue],
              "five-note choices fit compact VST3");
        capture(a.web, @"compact-five.png");
        js(a.web, @"document.querySelector('#cancel').click();return true");
        check([js(a.web, @"document.querySelector('#tuning').click();"
            "const button=document.querySelector('#form [type=submit]').getBoundingClientRect();"
            "return button.bottom<=innerHeight&&button.top>=0&&"
            "[5,7,9,12].every(n=>document.querySelector('[data-edo=\"'+n+'\"]'))") boolValue],
            "visible submit button and added EDOs");
        js(a.web, @"document.querySelector('#cancel').click();return true");
        a.hide();
        a.show();
        check([js(a.web, @"return p.temperament==='pelog'&&vstStatus.options.routing==='voices'") boolValue],
              "reopen");
        MemoryStream saved;
        a.save(saved);
        b.load(saved);
        b.play(@"pelog");
        a.hide();
        return;
    }
    const bool continuum = [which hasPrefix:@"continuum-"];
    if (continuum)
        which=[which substringFromIndex:10];
    const bool meter = [which hasPrefix:@"meter-"];
    if (meter)
        which = [which substringFromIndex:6];
    const bool directVST = [which isEqual:@"omni-vst"];
    auto name = ([which isEqual:@"omni"] || directVST) ? @"Omnisphere" : @"DLS";
    a.show();
    if (meter) {
        a.resize(840,500);
        a.testMeter(@"meter-tone",true);
        b.show();
        check([js(b.web, @"await vstTestPair();return vstTestState?.ticket===null&&"
                         "$('#lrTest').title.includes(uiText('Проверьте звук тюнером на канале-приёмнике MIDI.'))")
                     boolValue], "external MIDI has no audio return");
        b.play(@"test-pair",true,false,true,2);
        b.hide();
    }
    NSString *code = [NSString
        stringWithFormat:
            @"let v=vstUnits.find(u=>u.name.includes('%@')&&u.id.startsWith('%@')); if(!v)return "
            @"vstUnits.map(u=>u.name);vstSetUnit(await rpc('vstChoose',{id:v.id}));return vstUnit.name",
            name, directVST ? @"v3-" : @"au-"];
    id resolved = js(a.web, code);
    printf("Chosen %s\n", [resolved description].UTF8String);
    check([resolved isKindOfClass:NSString.class] && [resolved containsString:name], "unit");
    spin(3.0);
    if (continuum) {
        a.resize(840,500);
        id view=js(a.web,
                @"await edit('Continuum', ["
                "{op:'stroke',track:1,replace:1,points:[[0,-50],[200,0],[360,38],[590,18],[800,56]]},"
                "{op:'depth',track:1,axis:'level',points:[[0,115],[240,60],[640,95],[1340,30],[3020,88],[3680,121]]},"
                "{op:'depth',track:1,axis:'low',points:[[0,64],[1610,50],[3680,70]]}]);"
                "toggleContinuum();select([]);focusNotes(true);select([1]);chooseDepth('level');"
                "const until=performance.now()+2400;"
                "while(ink.tween&&performance.now()<until) await new Promise(r=>setTimeout(r,50));"
                "return [ink.active,ink.axis,ink.tilt,ink.shapes.length,!$('#inkRoute').hidden,"
                "$('#inkBar').scrollWidth,$('#inkBar').clientWidth,vstUnit.id,vstUnit.depth, $('#toast').innerText];");
        printf("Continuum view %s\n",[view description].UTF8String);
        capture(a.web,[@"continuum-" stringByAppendingFormat:@"%@.png",which]);
        check([view[0] boolValue] && [view[1] isEqual:@"level"] && [view[2] doubleValue]==1,
              "hosted depth projection");
        check([view[3] intValue]==4, "four strokes in host");
        check([view[4] boolValue],"native parameter routing is available");
        check([view[5] intValue]<=[view[6] intValue]+1,"hosted 840x500 toolbar fits");
        a.play([@"continuum-" stringByAppendingString:which]);
        id options=js(a.web,
                         @"const u=await rpc('vstDepth',{id:vstUnit.id});"
                         "await inkRouting();const n=$('#inkParam').options.length;"
                         "const d=$('#dialogBody');const ok=d.scrollWidth<=d.clientWidth+1;"
                         "$('#cancel').click();return [u.targets.length,n,ok];");
        check([options isKindOfClass:NSArray.class] && [options[1] intValue]==[options[0] intValue]+2 &&
                  [options[2] boolValue], "native parameter menu");
        printf("Automatable plug-in targets %d\n",[options[0] intValue]);
        check([js(a.web,
                   @"const id=vstUnit.id, u=await rpc('vstDepth',{id});"
                    "const first=u.targets[0]?.id;"
                    "if(first!==undefined){"
                    "let bad=false;try{await rpc('vstDepth',{id,depth:[-2,first,first,-2,-2]});}catch{bad=true;}"
                    "if(!bad)return false;"
                    "const direct=await rpc('vstDepth',{id,depth:[-2,-2,-2,-2,first]});"
                    "if(direct.depth[4]!==first)return false;}"
                    "const r=await rpc('vstDepth',{id,depth:[-2,-2,-2,-2,-1]});"
                    "if(r.depth[4]!==-1)return false;"
                    "chooseDepth('');toggleContinuum();"
                    "return current().notes[0].modulation.level.length>2 && current().notes[0].bend.length>2;")
                   boolValue], "assign and validate isolated VST3 parameter and channel bindings");
        MemoryStream brush;
        a.save(brush);
        check([decode(brush)[@"depth"][4] intValue]==-1,"routed parameter saved with host project");
        a.hide();
        b.load(brush);
        spin(1.0);
        b.play([@"continuum-loaded-" stringByAppendingString:which]);
        MemoryStream savedAgain;
        b.save(savedAgain);
        check([decode(savedAgain)[@"depth"] isEqual:decode(brush)[@"depth"]],"bindings survive reload");
        return;
    }
    a.play(which, false, false);
    spin(.9);
    a.play([which stringByAppendingString:@"-warm"], false, false);
    if (!meter)
        a.testShift([@"shift-" stringByAppendingString:which], false);
    if (meter)
        a.testMeter([@"meter-" stringByAppendingString:which],false);
    if ([which isEqual:@"dls"]) {
        check([js(a.web, @"fivePanel();return !!document.querySelector('#fiveRoot');") boolValue],
              "hosted scale picker");
        spin(.3);
        check([js(a.web, @"document.querySelector('[data-five=lift]').click();"
                         "await rpc('vstInfo');return document.querySelector('#dialogError').hidden;") boolValue],
              "hosted scale preview");
        a.play(@"five-dls", false, true, true);
        js(a.web, @"document.querySelector('#cancel').click();return true");
    }
    if ([which isEqual:@"omni"] || directVST) {
        check([js(a.web, @"await rpc('vstShow');return true") boolValue], "AU view");
        spin(.6);
        check(a.window.childWindows.count > 0, "instrument window");
        printf("Hosted UI size %.0f x %.0f\n", a.window.childWindows.firstObject.frame.size.width,
               a.window.childWindows.firstObject.frame.size.height);
    }
    spin(.4);
    a.play([which stringByAppendingString:@"-shown"], false, false);
    printf("Status %s\n", [[js(a.web, @"return vstUnit.notice||vstWarning()||'OK'") description] UTF8String]);
    MemoryStream saved;
    a.save(saved);
    check(decode(saved)[@"unit"] != nil, "AU state");
    fixture(saved, which);
    a.hide();
    b.load(saved);
    spin(2.0);
    b.play([which stringByAppendingString:@"-restored"], false, true);
}
int main(int argc, char **argv) {
    @autoreleasepool {
        setbuf(stdout, nullptr);
        check(argc == 4, "arguments: bundle output mode");
        output = [NSString stringWithUTF8String:argv[2]];
        NSString *mode = [NSString stringWithUTF8String:argv[3]];
        if (![mode isEqual:@"headless"]) {
            [NSApplication sharedApplication];
            [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
            [NSApp finishLaunching];
        }
        NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[1]] isDirectory:YES];
        CFBundleRef bundle = CFBundleCreate(nullptr, (__bridge CFURLRef)url);
        check(bundle && CFBundleLoadExecutable(bundle), "load bundle");
        auto fn = [bundle](CFStringRef name) { return CFBundleGetFunctionPointerForName(bundle, name); };
        auto entry = (bool (*)(CFBundleRef))fn(CFSTR("bundleEntry"));
        auto leave = (bool (*)())fn(CFSTR("bundleExit"));
        auto get = (IPluginFactory * (*)()) fn(CFSTR("GetPluginFactory"));
        check(entry && leave && get && entry(bundle), "factory exports");
        factory = get();
        check(factory && factory->getClassInfo(0, &info) == kResultOk, "factory");
        host = new HostApplication;
        test(mode);
        host->release();
        factory->release();
        leave();
        CFRelease(bundle);
        printf("PASS %s\n", mode.UTF8String);
    }
    return 0;
}
