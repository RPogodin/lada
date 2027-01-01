// Small system adapter. State, MIDI, parsing, scheduling and synthesis are Rust.
#import <Cocoa/Cocoa.h>
#import "language.h"
#import "../plugin/TrackHost.h"
#import <dlfcn.h>

#import <WebKit/WebKit.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreMIDI/CoreMIDI.h>
#import <stdatomic.h>
#import "midi_input.h"
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

extern char *lada_command(void *,const char *);
extern void lada_free(char *);
extern void lada_audio(void *,float *,size_t);
extern MIDIEndpointRef lada_midi_active_output(void);

// Only explicit Copy buttons in the connection panel and guide call this.
// The web view has no command to read the user's clipboard.
static BOOL copySetup(NSPasteboard *board,NSString *text){
    if(![text isKindOfClass:NSString.class]||!text.length||text.length>65536)return NO;
    [board clearContents];
    return [board setString:text forType:NSPasteboardTypeString];
}

enum { kFrames=256, kBufferBytes=kFrames*2*sizeof(float) };
static void pump(void *context,AudioQueueRef queue,AudioQueueBufferRef buffer) {
    lada_audio(context,buffer->mAudioData,kFrames*2);
    buffer->mAudioDataByteSize=kBufferBytes;
    AudioQueueEnqueueBuffer(queue,buffer,0,NULL);
}
static OSStatus openAudio(void *mixer,AudioQueueRef *q) {
    AudioStreamBasicDescription fmt = {
        .mSampleRate=48000, .mFormatID=kAudioFormatLinearPCM,
        .mFormatFlags=kAudioFormatFlagIsFloat|kAudioFormatFlagIsPacked|kAudioFormatFlagsNativeEndian,
        .mBytesPerPacket=8,.mFramesPerPacket=1,.mBytesPerFrame=8,.mChannelsPerFrame=2,.mBitsPerChannel=32
    };
    OSStatus status=AudioQueueNewOutput(&fmt,pump,mixer,NULL,NULL,0,q);
    if(status) return status;
    for(int i=0;i<3;i++){
        AudioQueueBufferRef buf=NULL;
        status=AudioQueueAllocateBuffer(*q,kBufferBytes,&buf);
        if(status) return status;
        memset(buf->mAudioData,0,kBufferBytes);buf->mAudioDataByteSize=kBufferBytes;
        status=AudioQueueEnqueueBuffer(*q,buf,0,NULL);
        if(status) return status;
    }
    return AudioQueueStart(*q,NULL);
}

// For the local ui-stdio test harness only. Exercise the real render
// callback and its hardware clock without sending the test to the speakers.
void *lada_test_queue(void *mixer) {
    AudioQueueRef queue=NULL;
    OSStatus status=openAudio(mixer,&queue);
    if(!status)status=AudioQueueSetParameter(queue,kAudioQueueParam_Volume,0.0f);
    if(!status)return queue;
    if(queue)AudioQueueDispose(queue,true);
    return NULL;
}
void lada_test_end(void *handle) {
    AudioQueueRef queue=handle;
    AudioQueueStop(queue,true);
    AudioQueueDispose(queue,true);
}

@interface LadaWindow : NSObject<NSApplicationDelegate,NSWindowDelegate,WKScriptMessageHandler,WKNavigationDelegate>
@property(nonatomic,assign) BOOL pendingQuit;
@property(nonatomic,strong) NSWindow *window;
@property(nonatomic,strong) WKWebView *view;
@property(nonatomic,strong) NSString *html;
@property(nonatomic,assign) void *state;
@property(nonatomic,assign) void *mixer;
@property(nonatomic,assign) AudioQueueRef audio;
@property(nonatomic,assign) OSStatus audioError;
@property(nonatomic,strong) dispatch_queue_t commands;
@property(nonatomic,assign) BOOL closing;
@property(nonatomic,assign) NSUInteger pendingInstruments;
@property(nonatomic,assign) BOOL ready;
@property(nonatomic,copy) NSString *pendingFile;
@property(nonatomic,assign) MIDIClientRef midiClient;
@property(nonatomic,assign) MIDIPortRef midiPort;
@property(nonatomic,assign) MIDIEndpointRef source;
@property(nonatomic,strong) NSMutableString *midiValues;
@property(nonatomic,assign) NSUInteger midiCount;
@property(nonatomic,assign) BOOL midiWaiting;
@end
@implementation LadaWindow

// Keep AppKit's responder chain for text fields. Everywhere else the same
// actions work on piano-roll notes, including when a canvas has the focus.
-(void)dispatchEditorMenu:(NSMenuItem *)item{
    if(!self.ready||self.closing||self.window.attachedSheet)return;
    NSString *name=item.representedObject;
    NSString *js=[NSString stringWithFormat:@"window.ladaMenu('%@')",name];
    [self.view evaluateJavaScript:js completionHandler:^(id handled,NSError *error){
        if(error||[handled boolValue]||self.closing)return;
        if([@[@"cut",@"copy",@"paste",@"selectAll",@"undo",@"redo"] containsObject:name]){
            SEL action=NSSelectorFromString([name stringByAppendingString:@":"]);
            [NSApp sendAction:action to:nil from:item];
        }
    }];
}
-(NSMenu *)submenu:(NSString *)title in:(NSMenu *)bar commands:(NSArray<NSArray<NSString *> *> *)commands{
    NSMenu *menu=[[NSMenu alloc] initWithTitle:title];
    NSMenuItem *parent=[bar addItemWithTitle:title action:nil keyEquivalent:@""];
    parent.submenu=menu;
    for(NSArray<NSString *> *pair in commands){
        if(!pair.count){
            [menu addItem:NSMenuItem.separatorItem];
            continue;
        }
        NSString *key=pair.count>2?pair[2]:@"";
        NSMenuItem *item=[menu addItemWithTitle:pair[0] action:@selector(dispatchEditorMenu:) keyEquivalent:key.lowercaseString];
        item.target=self;
        item.representedObject=pair[1];
        if(![key isEqualToString:key.lowercaseString]){
            item.keyEquivalentModifierMask=NSEventModifierFlagCommand|NSEventModifierFlagShift;
        }
    }
    return menu;
}

// Only numeric UMP words and monotonic clock readings enter the web process.
// Deliver attacks and releases straight away, and coalesce controllers for
// at most 2 ms. The recorder still sees the timestamp of every gesture.
-(void)flushInput{
    if(!self.midiCount)return;
    NSMutableString *values=self.midiValues;
    self.midiValues=nil;self.midiCount=0;
    if(!self.ready||self.closing||!self.source)return;
    NSString *js=[NSString stringWithFormat:@"window.ladaMidiPacket([%@],%llu)",values,
                      (unsigned long long)lada_host_micros(mach_absolute_time())];
    [self.view evaluateJavaScript:js completionHandler:nil];
}
-(void)acceptInput:(LadaMidiPacket)events from:(MIDIEndpointRef)from{
    if(!self.ready||self.closing||!from||self.source!=from)return;
    if(!self.midiValues)self.midiValues=[NSMutableString new];
    BOOL note=NO;
    for(unsigned i=0;i<events.count;i++){
        const uint32_t word=events.words[i];
        const uint32_t op=(word>>20)&15;
        if(op==8||op==9)note=YES;
        [self.midiValues appendFormat:@"%@%llu,%u",self.midiCount?@",":@"",
            (unsigned long long)lada_host_micros(events.host[i]),(unsigned)word];
        self.midiCount++;
    }
    if(note||self.midiCount>=120){[self flushInput];return;}
    if(self.midiWaiting)return;
    self.midiWaiting=YES;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,2*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
        self.midiWaiting=NO;
        [self flushInput];
    });
}
// The input client stays disconnected until the user chooses a source.
-(OSStatus)configureMidi{
    if(self.midiPort)return noErr;
    MIDIClientRef client=self.midiClient;
    if(!client){
        OSStatus result=MIDIClientCreateWithBlock(CFSTR("Lada"),&client,nil);
        if(result)return result;
        self.midiClient=client;
    }
    MIDIPortRef port=0;
    __weak LadaWindow *owner=self;
    LadaMidiDelivery deliver=^(LadaMidiPacket batch,MIDIEndpointRef from){
        dispatch_async(dispatch_get_main_queue(),^{
            [owner acceptInput:batch from:from];
        });
    };
    OSStatus result=MIDIInputPortCreateWithProtocol(client,CFSTR("Lada Input"),kMIDIProtocol_1_0,&port,
        ^(const MIDIEventList *events,void *context){
            lada_input_words(events,(MIDIEndpointRef)(uintptr_t)context,deliver);
        });
    if(result==noErr)self.midiPort=port;
    return result;
}
-(void)handleMidi:(NSDictionary *)msg{
    OSStatus status=[self configureMidi];
    NSMutableArray *devices=[NSMutableArray new];
    const BOOL changing=[msg[@"method"] isEqualToString:@"midiConnect"];
    MIDIEndpointRef requested=[msg[@"args"][@"id"] unsignedIntValue];
    BOOL found=NO;
    if(!status){
        ItemCount count=MIDIGetNumberOfSources();
        for(ItemCount i=0;i<count;i++){
            MIDIEndpointRef source=MIDIGetSource(i);
            if(source==lada_midi_active_output())continue;
            if(!source)continue;
            if(requested==source)found=YES;
            CFStringRef name=NULL;
            MIDIObjectGetStringProperty(source,kMIDIPropertyDisplayName,&name);
            NSString *label=CFBridgingRelease(name);
            [devices addObject:@{@"id":@(source),@"name":label?:@"MIDI"}];
        }
        if(changing){
            self.midiValues=nil;self.midiCount=0;
            if(self.source){MIDIPortDisconnectSource(self.midiPort,self.source);self.source=0;}
            if(requested){
                status=found?MIDIPortConnectSource(self.midiPort,requested,(void *)(uintptr_t)requested):kMIDIUnknownEndpoint;
                if(!status)self.source=requested;
            }
        }
    }
    NSDictionary *response=status?@{@"id":msg[@"id"],@"error":[NSString stringWithFormat:LadaLabel(@"CoreMIDI · error %d", @"CoreMIDI · ошибка %d"),(int)status]}:
        @{@"id":msg[@"id"],@"value":@{@"devices":devices,@"selected":@(self.source)}};
    NSData *encoded=[NSJSONSerialization dataWithJSONObject:response options:0 error:nil];
    [self send:[[NSString alloc]initWithData:encoded encoding:NSUTF8StringEncoding]];
}

-(void)openPendingFile{
    if(!self.ready||!self.pendingFile)return;
    NSString *path=self.pendingFile;
    self.pendingFile=nil;
    [self handle:@{@"method":@"finderOpen",@"path":path,@"id":@(-1),@"args":@{}}];
}
-(BOOL)application:(NSApplication *)app openFile:(NSString *)filename{
    if(![filename.pathExtension.lowercaseString isEqualToString:@"lada"])return NO;
    self.pendingFile=filename;
    [self openPendingFile];
    return YES;
}

-(void)installMenus {
    NSMenu *bar=[NSMenu new];
    NSMenuItem *appItem=[bar addItemWithTitle:@"Lada" action:nil keyEquivalent:@""];
    NSMenu *appMenu=[[NSMenu alloc] initWithTitle:@"Lada"];
    [appMenu addItemWithTitle:LadaLabel(@"Hide Lada", @"Скрыть Lada") action:@selector(hide:) keyEquivalent:@"h"];
    [appMenu addItemWithTitle:LadaLabel(@"Quit Lada", @"Завершить Lada") action:@selector(terminate:) keyEquivalent:@"q"];
    appItem.submenu=appMenu;
    [self submenu:LadaLabel(@"File", @"Файл") in:bar commands:@[
        @[LadaLabel(@"New melody", @"Новая мелодия"),@"new",@"n"],@[LadaLabel(@"Open Project…", @"Открыть проект…"),@"open",@"o"],
        @[LadaLabel(@"Import a Part…", @"Взять партию из файла…"),@"part"],@[LadaLabel(@"Import MIDI…", @"Импортировать MIDI…"),@"import"],@[LadaLabel(@"Notes from WAV…", @"Ноты из WAV…"),@"transcribe"],@[LadaLabel(@"Études in 20 Tunings…", @"Этюды для 20 строев…"),@"etudes"],@[],
        @[LadaLabel(@"Save a Copy…", @"Сохранить копию…"),@"save",@"s"],@[LadaLabel(@"Named Versions…", @"Именованные версии…"),@"versions"],
        @[LadaLabel(@"Export…", @"Экспортировать…"),@"export",@"E"],@[],@[LadaLabel(@"Project Settings…", @"Параметры проекта…"),@"settings",@","]]];
    [self submenu:LadaLabel(@"Edit", @"Правка") in:bar commands:@[
        @[LadaLabel(@"Find Command or Jump…", @"Найти команду или перейти…"),@"commands",@"k"],@[],
        @[LadaLabel(@"Undo", @"Отменить"),@"undo",@"z"],@[LadaLabel(@"Redo", @"Повторить"),@"redo",@"Z"],@[],
        @[LadaLabel(@"Cut", @"Вырезать"),@"cut",@"x"],@[LadaLabel(@"Copy", @"Скопировать"),@"copy",@"c"],@[LadaLabel(@"Insert", @"Вставить"),@"paste",@"v"],
        @[LadaLabel(@"Select All", @"Выбрать всё"),@"selectAll",@"a"],@[LadaLabel(@"Duplicate", @"Дублировать"),@"duplicate",@"d"],@[],
        @[LadaLabel(@"Split at cursor", @"Разделить у курсора"),@"split"],@[LadaLabel(@"Join notes", @"Объединить ноты"),@"join"],@[LadaLabel(@"Note Properties…", @"Параметры нот…"),@"notes"]]];
    [self submenu:LadaLabel(@"Melody", @"Мелодия") in:bar commands:@[
        @[LadaLabel(@"Type a Phrase…", @"Набрать фразу…"),@"typing"],@[LadaLabel(@"Compare Tunings by Ear…", @"Сравнить строи на слух…"),@"listen"],
        @[LadaLabel(@"Sections and Tracks…", @"Разделы и дорожки…"),@"arrange"],@[LadaLabel(@"Tempo Map…", @"Карта темпа…"),@"tempoMap"],
        @[LadaLabel(@"Tuning…", @"Строй…"),@"tuning"],@[LadaLabel(@"Scale and Root…", @"Лад и тоника…"),@"scale"],@[LadaLabel(@"Scala Scale…", @"Шкала Scala…"),@"scalaImport"],@[LadaLabel(@"Instruments…", @"Инструменты…"),@"rack"],@[LadaLabel(@"Sound Library…", @"Банк звуков…"),@"instruments"],
        @[LadaLabel(@"Morph Between Tunings…", @"Переход между строями…"),@"morph"],@[LadaLabel(@"Instrument Tone…", @"Звучание инструмента…"),@"timbre"],@[LadaLabel(@"Grid and Keys…", @"Сетка и клавиши…"),@"piano"],@[LadaLabel(@"Performance keyboard", @"Игровая клавиатура"),@"keyboard"],
        @[LadaLabel(@"Pitch, Pressure and Brightness…", @"Высота, давление и яркость…"),@"bend"],@[LadaLabel(@"Harmony…", @"Созвучия…"),@"harmony"],@[LadaLabel(@"Motif Variations…", @"Варианты мотива…"),@"motif"],@[LadaLabel(@"Second Voice…", @"Второй голос…"),@"counterline"],@[LadaLabel(@"Chord Tuning…", @"Интонация аккорда…"),@"intonation"],
        @[LadaLabel(@"Phrase Tuning…", @"Интонация фразы…"),@"balance"],@[LadaLabel(@"Phrasing…", @"Фразировка…"),@"shape"],@[LadaLabel(@"Expression and Pan…", @"Динамика и панорама…"),@"automation"],@[LadaLabel(@"Analysis…", @"Анализ…"),@"analyze"],@[],@[LadaLabel(@"Recording and Metronome…", @"Запись и метроном…"),@"monitor"],@[LadaLabel(@"MIDI Keyboard…", @"MIDI-клавиатура…"),@"midi"],@[LadaLabel(@"MPE Output to DAW…", @"Выход MPE в DAW…"),@"daw"],
        @[LadaLabel(@"Sound and Samples…", @"Sound и сэмплы…"),@"sound"],@[LadaLabel(@"Work with an Agent…", @"Работа с агентом…"),@"mcp"]]];
    NSMenuItem *winItem=[bar addItemWithTitle:LadaLabel(@"Window", @"Окно") action:nil keyEquivalent:@""];
    NSMenu *windowMenu=[[NSMenu alloc] initWithTitle:LadaLabel(@"Window", @"Окно")];
    [windowMenu addItemWithTitle:LadaLabel(@"Minimize", @"Свернуть") action:@selector(performMiniaturize:) keyEquivalent:@"m"];
    [windowMenu addItemWithTitle:LadaLabel(@"Close", @"Закрыть") action:@selector(performClose:) keyEquivalent:@"w"];
    winItem.submenu=windowMenu;
    NSMenu *help=[self submenu:LadaLabel(@"Help", @"Справка") in:bar commands:@[
        @[LadaLabel(@"Lada Guide…", @"Руководство Lada…"),@"guide",@"f"],@[LadaLabel(@"Controls and Shortcuts…", @"Управление и клавиши…"),@"help"],@[LadaLabel(@"Connect MCP…", @"Подключение MCP…"),@"connect"]]];
    NSApp.mainMenu=bar;
    NSApp.helpMenu=help;
}

-(void)applicationDidFinishLaunching:(NSNotification *)notification {
    self.commands=dispatch_queue_create("app.lada.requests",DISPATCH_QUEUE_SERIAL);
    AudioQueueRef audio=NULL;
    self.audioError=openAudio(self.mixer,&audio);
    self.audio=audio;
    [self installMenus];
    WKWebViewConfiguration *config=[WKWebViewConfiguration new];
    [config.userContentController addScriptMessageHandler:self name:@"lada"];
    NSString *initial=[NSString stringWithFormat:@"window.LADA_AUDIO=%d;",(int)self.audioError];
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:initial injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSRect visible=NSScreen.mainScreen.visibleFrame;
    NSRect rect=NSMakeRect(0,0,MIN(1460,visible.size.width-44),MIN(940,visible.size.height-72));
    self.window=[[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable|NSWindowStyleMaskResizable backing:NSBackingStoreBuffered defer:NO];
    self.window.title=@"Lada";
    self.window.delegate=self;
    self.window.releasedWhenClosed=NO;
    self.window.contentMinSize=NSMakeSize(900,620);
    self.window.appearance=[NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    self.window.backgroundColor=[NSColor colorWithCalibratedWhite:0.11 alpha:1];
    [self.window setFrameAutosaveName:@"LadaMain"];
    self.view=[[WKWebView alloc] initWithFrame:rect configuration:config];
    self.view.navigationDelegate=self;
    self.view.allowsBackForwardNavigationGestures=NO;
    self.window.contentView=self.view;
    [self.view loadHTMLString:LadaPage(self.html) baseURL:nil];
    [self.window center];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    if(getenv("LADA_SMOKE_PNG")){
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(getenv("LADA_SMOKE_TRACK")?100:15)*NSEC_PER_SEC),dispatch_get_main_queue(),^{[NSApp terminate:nil];});
    }
}
-(void)webView:(WKWebView *)webView decidePolicyForNavigationAction:(WKNavigationAction *)action decisionHandler:(void (^)(WKNavigationActionPolicy))handler{
    NSString *url=action.request.URL.absoluteString;
    handler(([url isEqualToString:@"about:blank"]||!url)?WKNavigationActionPolicyAllow:WKNavigationActionPolicyCancel);
}
-(void)webViewWebContentProcessDidTerminate:(WKWebView *)view{
    self.ready=NO;
    self.midiValues=nil;self.midiCount=0;
    if(self.source){MIDIPortDisconnectSource(self.midiPort,self.source);self.source=0;}
    if(!self.closing){
        // A vanished WebKit process also lost the panel that owns the port.
        // Release notes and stop previews before another boot is serviced.
        dispatch_async(self.commands,^{
            char *reply=lada_command(self.state,"{\"method\":\"detach\"}");
            lada_free(reply);
        });
        [view loadHTMLString:LadaPage(self.html) baseURL:nil];
    }
}
-(void)send:(NSString *)json{
    if(self.closing||!json)return;
    [self.view evaluateJavaScript:[NSString stringWithFormat:@"window.ladaReply(%@,%llu)",json,
        (unsigned long long)lada_host_micros(mach_absolute_time())] completionHandler:nil];
}
-(void)handle:(NSDictionary *)message{
    NSData *encoded=[NSJSONSerialization dataWithJSONObject:message options:0 error:nil];
    NSString *raw=[[NSString alloc] initWithData:encoded encoding:NSUTF8StringEncoding];
    BOOL hosting=[message[@"method"] hasPrefix:@"rack"] || [message[@"method"] isEqual:@"save"];
    if(hosting)self.pendingInstruments++;
    dispatch_async(self.commands,^{
        @autoreleasepool {
            char *result=lada_command(self.state,raw.UTF8String);
            NSString *reply=[NSString stringWithUTF8String:result];
            lada_free(result);
            dispatch_async(dispatch_get_main_queue(),^{if(hosting)self.pendingInstruments--;[self send:reply];});
        }
    });
}
-(void)fileDialog:(NSDictionary *)message{
    BOOL saving=[message[@"method"] isEqualToString:@"save"];
    NSString *ext=message[@"args"][@"format"]?:@"lada";
    if([ext isEqualToString:@"mid1"])ext=@"mid";
    if(![@[@"wav",@"mid",@"tun",@"scl",@"kbm",@"scala",@"lada",@"ladasynth",@"stems",@"midstems",@"mpe"] containsObject:ext])return;
    BOOL mpeFolder=[ext isEqualToString:@"mpe"];
    BOOL midiFolder=mpeFolder||[ext isEqualToString:@"midstems"];
    BOOL scalaFolder=[ext isEqualToString:@"scala"];
    BOOL folder=saving&&(midiFolder||scalaFolder||[ext isEqualToString:@"stems"]);
    NSSavePanel *panel=saving&&!folder?[NSSavePanel savePanel]:[NSOpenPanel openPanel];
    UTType *type=folder?nil:[UTType typeWithFilenameExtension:ext];
    if(type)panel.allowedContentTypes=@[type];
    if([message[@"method"] isEqual:@"partFile"] && ([message[@"args"][@"wave"] boolValue] || [message[@"args"][@"rift"] boolValue] || [message[@"args"][@"sound"] boolValue])){
        UTType *sound=[UTType typeWithFilenameExtension:@"ladasynth"];
        if(type && sound)panel.allowedContentTypes=@[type,sound];
    }
    panel.canCreateDirectories=YES;
    if(folder){
        NSOpenPanel *dir=(NSOpenPanel *)panel;
        dir.canChooseFiles=NO;
        dir.canChooseDirectories=YES;
        dir.allowsMultipleSelection=NO;
        dir.prompt=LadaLabel(@"Save stems", @"Сохранить дорожки");
        dir.message=midiFolder?LadaLabel(@"Choose a parent folder for a new set of MIDI files", @"Выберите папку для нового каталога с отдельными MIDI"):LadaLabel(@"Choose a parent folder for a new set of WAV stems", @"Выберите папку для нового каталога с отдельными WAV");
        if(scalaFolder){
            dir.prompt=LadaLabel(@"Save bundle", @"Сохранить комплект");
            dir.message=LadaLabel(@"Choose a parent folder for MIDI files with matching Scala scales and keyboard maps", @"Выберите папку для нового каталога с MIDI и соответствующими шкалами и картами клавиш Scala");
        }
    }else if(saving){
        NSString *title=message[@"args"][@"title"]?:@"Lada";
        panel.nameFieldStringValue=[NSString stringWithFormat:@"%@.%@",[title stringByReplacingOccurrencesOfString:@"/" withString:@"-"],ext];
    }else{
        ((NSOpenPanel *)panel).allowsMultipleSelection=NO;
        ((NSOpenPanel *)panel).canChooseDirectories=NO;
    }
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse result){
        if(result==NSModalResponseOK){
            NSMutableDictionary *m=[message mutableCopy];
            if(folder){
                NSString *base=[NSString stringWithFormat:LadaLabel(@"Lada — tracks v%@", @"Lada — дорожки v%@"),message[@"args"][@"revision"]];
                if(mpeFolder)base=[NSString stringWithFormat:@"Lada — MPE v%@",message[@"args"][@"revision"]];
                if(scalaFolder)base=[NSString stringWithFormat:@"Lada — Scala v%@",message[@"args"][@"revision"]];
                NSString *name=base;
                NSUInteger number=1;
                while([NSFileManager.defaultManager fileExistsAtPath:[panel.URL.path stringByAppendingPathComponent:name]]){
                    name=[base stringByAppendingFormat:@" (%lu)",(unsigned long)++number];
                }
                m[@"path"]=[panel.URL.path stringByAppendingPathComponent:name];
            }else m[@"path"]=panel.URL.path;
            [self handle:m];
        } else {
            [self send:[NSString stringWithFormat:@"{\"id\":%@,\"value\":null}",message[@"id"]]];
        }
    }];
}
-(void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)incoming{
    if(!incoming.frameInfo.isMainFrame||![incoming.body isKindOfClass:NSDictionary.class]||self.closing)return;
    NSMutableDictionary *m=[incoming.body mutableCopy];
    if(![m[@"id"] isKindOfClass:NSNumber.class])return;
    [m removeObjectForKey:@"path"];
    NSString *method=m[@"method"];
    if([method isEqualToString:@"setLanguage"]){
        if(![m[@"args"] isKindOfClass:NSDictionary.class] || !LadaSetLanguage(m[@"args"][@"language"])) return;
        [self installMenus];
        // The document stays with Rust. Release held keys and reconnect the
        // new page only after all edits from this page have been processed.
        self.ready=NO;
        if(self.source){MIDIPortDisconnectSource(self.midiPort,self.source);self.source=0;}
        self.midiValues=nil; self.midiCount=0;
        dispatch_async(self.commands,^{
            char *reply=lada_command(self.state,"{\"method\":\"detach\"}");
            lada_free(reply);
            dispatch_async(dispatch_get_main_queue(),^{
                if(!self.closing) [self.view loadHTMLString:LadaPage(self.html) baseURL:nil];
            });
        });
        return;
    }
    if([method isEqualToString:@"copySetup"]){
        BOOL copied=copySetup(NSPasteboard.generalPasteboard,m[@"args"][@"text"]);
        [self send:[NSString stringWithFormat:@"{\"id\":%@,\"value\":%@}",m[@"id"],copied?@"true":@"false"]];
        return;
    }
    if([method isEqualToString:@"quitReady"]){
        if(self.pendingQuit){
            self.pendingQuit=NO;
            [NSApp replyToApplicationShouldTerminate:[m[@"args"][@"ok"] boolValue]];
        }
        return;
    }
    if([method isEqualToString:@"midiDevices"]||[method isEqualToString:@"midiConnect"]){[self handleMidi:m];return;}
    if([method isEqualToString:@"ready"]){self.ready=YES;[self openPendingFile];}
    if([@[@"open",@"save",@"sample",@"midiImport",@"readPhrase",@"scaleFile",@"partFile",@"registerFile",@"waveFile",@"riftFile"] containsObject:method]){[self fileDialog:m];return;}
    if([method isEqualToString:@"ready"]&&getenv("LADA_SMOKE_PNG")){
        NSPasteboard *test=[NSPasteboard pasteboardWithUniqueName];
        NSString *example=@"Lada Студия — mcp --review-only";
        BOOL ok=copySetup(test,example)&&[[test stringForType:NSPasteboardTypeString] isEqualToString:example];
        [test releaseGlobally];
        fprintf(stderr,"Lada smoke private pasteboard: %s\n",ok?"ok":"failed");
        NSString *path=[NSString stringWithUTF8String:getenv("LADA_SMOKE_PNG")];
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,600*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            NSString *probe=@"(()=>{const c=document.querySelector('#roll'),g=c.getContext('2d');const colors=new Set();for(let iy=2;iy<c.height;iy+=23){const rgb=g.getImageData(14,iy,1,1).data;colors.add(rgb[0]*65536+rgb[1]*256+rgb[2]);}return [c.width,c.height,colors.size,document.querySelector('#toast').innerText].join(' ')})()";
            [self.view evaluateJavaScript:probe completionHandler:^(id reply,NSError *error){
                fprintf(stderr,"Lada smoke canvas width height colors: %s\n",[(reply?:error) description].UTF8String);
            }];
            [self.view takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *image,NSError *error){
                NSBitmapImageRep *bitmap=[NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
                NSData *png=[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
                if(png&&![NSFileManager.defaultManager fileExistsAtPath:path])[png writeToFile:path atomically:YES];
                fprintf(stderr,"Lada smoke WKWebView %ld bytes, AudioQueue %d\n",(long)png.length,(int)self.audioError);
                NSMenu *editMenu=[NSApp.mainMenu itemWithTitle:LadaLabel(@"Edit", @"Правка")].submenu;
                NSMenuItem *all=[editMenu itemWithTitle:LadaLabel(@"Select All", @"Выбрать всё")];
                if(all)[editMenu performActionForItemAtIndex:[editMenu indexOfItem:all]];
                [self.view evaluateJavaScript:@"[selected.size,current().notes.length].join('/')" completionHandler:^(id reply,NSError *error){
                    fprintf(stderr,"Lada smoke menu selection %s\n",[(reply?:error) description].UTF8String);
                    if(getenv("LADA_SMOKE_TRACK"))[self checkTrackInScratch:path];
                    else if(getenv("LADA_SMOKE_DAW"))[self checkPrivateOutput];
                    else [NSApp terminate:nil];
                }];
            }];
        });
    }
    [self handle:m];
}
// The optional integration test runs only on a fresh scratch score. Use
// the same WebKit requests and track host as the installed app.
-(void)checkTrackInScratch:(NSString *)picture {
    NSString *root=picture.stringByDeletingLastPathComponent;
    NSString *session=[root stringByAppendingPathComponent:@"session"];
    NSArray *args=NSProcessInfo.processInfo.arguments;
    NSUInteger index=[args indexOfObject:@"--workspace"];
    if(![root.lastPathComponent hasPrefix:@"lada-rack-test-"] || index==NSNotFound ||
       index+1>=args.count || ![args[index+1] isEqual:session]){
        [NSApp terminate:nil];return;
    }
    NSString *unit=@(getenv("LADA_SMOKE_TRACK"));
    NSString *test=@"if(revision!==1||!current().wave)throw Error('Fresh session expected');"
        "const original=current().wave;"
        "await rackPanel();const own={rift:'Lada Rift QA',wave:'Lada Wave QA'}[mode];"
        "$('#rackFind').value=own||(mode==='dls'?'DLS':'Omnisphere');"
        "$('#rackType').value=own||mode==='vst'?'VST3':'AU';$('#rackFind').oninput();"
        "if(!$('#rackList button'))throw Error($('#rackList').textContent);"
        "await new Promise(r=>setTimeout(r,460));"
        "await $('#rackLink').onclick();await queue;"
        "if(!current().external?.connected)throw Error($('#dialogError').textContent);"
        "if(own&&!current().external.track_pitch)throw Error('Missing track pitch negotiation');"
        "if(mode==='wave'){const sound=await rpc('rackSound',{kind:mode,revision,track:current().id});"
        "if(!waveSamePatch(sound.patch,original))throw Error('Wave sound changed');}"
        "await new Promise(r=>setTimeout(r,1900));"
        "await setTrack({solo:true});await queue;"
        "await transport('play');await new Promise(r=>setTimeout(r,1050));"
        "await transport('stop');await queue;"
        "const saved=await rpc('rackStore',{revision,track:current().id});applyState(saved.state);"
        "return {revision,track:current().id,name:current().external.name,stored:current().external.stored};";
    if([unit isEqual:@"resume"]){
        test=@"const rev=revision;"
            "if(!current().external?.stored||current().external.connected)throw Error('Expect an offline patch');"
            "await transport('play');"
            "if(!$('#resumePlay'))throw Error('Missing reconnect control');"
            "await $('#resumePlay').onclick();await queue;"
            "if(!current().external?.connected || !playing || rev!==revision)throw Error('Reconnect failed');"
            "await new Promise(r=>setTimeout(r,1100));"
            "await transport('stop');await queue;"
            "return {revision,track:current().id,name:current().external.name,stored:current().external.stored};";
    }
    [self.view callAsyncJavaScript:test arguments:@{@"mode":unit} inFrame:nil inContentWorld:WKContentWorld.pageWorld
        completionHandler:^(id reply,NSError *error){
            fprintf(stderr,"Lada track snapshot %s\n",[(reply?:error) description].UTF8String);
            if(!reply || ![reply[@"stored"] boolValue]){[NSApp terminate:nil];return;}
            NSDictionary *params=@{@"revision":reply[@"revision"],@"track":reply[@"track"],@"from":@0,@"to":@3840};
            dispatch_async(self.commands,^{
                for(NSString *fmt in @[@"lada",@"wav"]){
                    NSMutableDictionary *a=[params mutableCopy];a[@"format"]=fmt;
                    NSString *path=[root stringByAppendingPathComponent:[@"test." stringByAppendingString:fmt]];
                    if([NSFileManager.defaultManager fileExistsAtPath:path])break;
                    NSDictionary *msg=@{@"id":@1,@"method":@"save",@"args":a,@"path":path};
                    NSString *input=[[NSString alloc] initWithData:[NSJSONSerialization dataWithJSONObject:msg options:0 error:nil] encoding:NSUTF8StringEncoding];
                    char *result=lada_command(self.state,input.UTF8String);
                    fprintf(stderr,"Lada track export %s\n",result);lada_free(result);
                }
                for(int attempt=0;attempt<700;attempt++){
                    char *result=lada_command(self.state,"{\"method\":\"exportBusy\"}");
                    bool busy=result && strstr(result,"true");lada_free(result);
                    if(!busy)break;
                    [NSThread sleepForTimeInterval:.1];
                }
                dispatch_async(dispatch_get_main_queue(),^{[NSApp terminate:nil];});
            });
        }];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,250*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
        [self.view takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *image,NSError *error){
            NSBitmapImageRep *bitmap=[NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
            NSData *png=[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            [png writeToFile:[root stringByAppendingPathComponent:@"rack.png"] options:NSDataWritingWithoutOverwriting error:nil];
        }];
    });
}
// Optional native end-to-end test. Available only from the isolated
// screenshot check. Connect only after the private-property readback.
-(void)checkPrivateOutput{
    NSString *begin=@"await dawPanel(); await $('#dawOpen').onclick(); return $('#dawLink').textContent;";
    [self.view callAsyncJavaScript:begin arguments:@{} inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:^(id reply,NSError *error){
        MIDIEndpointRef source=lada_midi_active_output();
        SInt32 hidden=0;
        if(error||!source||MIDIObjectGetIntegerProperty(source,kMIDIPropertyPrivate,&hidden)||hidden!=1||
           [self configureMidi]||MIDIPortConnectSource(self.midiPort,source,(void *)(uintptr_t)source)){
            fprintf(stderr,"Lada private test could not connect: %s\n",[(reply?:error) description].UTF8String);
            [NSApp terminate:nil];return;
        }
        self.source=source;
        NSString *run=@"const received=[];window.ladaMidi=(s,a,b)=>received.push([s,a,b]);"
            "$('#dawMonitor').value='mute';await $('#dawPlay').onclick();"
            "await new Promise(r=>setTimeout(r,1400));"
            "const delay=$('#dawMessage').title;const playing=$('#dawLamp').classList.contains('sending');"
            "await $('#dawStop').onclick();await new Promise(r=>setTimeout(r,180));"
            "const count=t=>received.filter(x=>(x[0]>>4)===t).length;"
            "return JSON.stringify({playing,delay,events:received.length,on:count(9),off:count(8),pressure:count(13),wheels:count(14),error:$('#dialogError').textContent});";
        [self.view callAsyncJavaScript:run arguments:@{} inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:^(id report,NSError *problem){
            fprintf(stderr,"Lada private MPE loopback %s\n",[(report?:problem) description].UTF8String);
            if(self.source){MIDIPortDisconnectSource(self.midiPort,self.source);self.source=0;}
            [self.view callAsyncJavaScript:@"await $('#dawOpen').onclick();dialog.close();" arguments:@{} inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:^(id done,NSError *issue){
                fprintf(stderr,"Lada private MPE released %s\n",!issue&&!lada_midi_active_output()?"ok":"failed");
                [NSApp terminate:nil];
            }];
        }];
    }];
}
-(BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app{return YES;}
-(BOOL)windowShouldClose:(NSWindow *)window{
    if(self.closing)return YES;
    [NSApp terminate:nil];
    return NO;
}
-(NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)app{
    if(!self.ready||self.closing)return NSTerminateNow;
    if(self.pendingQuit)return NSTerminateLater;
    if(self.pendingInstruments)return NSTerminateCancel;
    __block BOOL busy=NO;
    dispatch_sync(self.commands,^{
        char *response=lada_command(self.state,"{\"method\":\"exportBusy\"}");
        busy=strstr(response,"\"value\":true")!=NULL;
        lada_free(response);
    });
    if(busy){
        NSAlert *alert=[NSAlert new];
        alert.messageText=LadaLabel(@"Export in progress", @"Идёт экспорт");
        alert.informativeText=LadaLabel(@"Quitting stops the current export. Completed stems stay in the folder.", @"При выходе текущий экспорт остановится. Уже готовые дорожки останутся в папке.");
        [alert addButtonWithTitle:LadaLabel(@"Keep working", @"Продолжить работу")];
        [alert addButtonWithTitle:LadaLabel(@"Stop and quit", @"Остановить и выйти")];
        if([alert runModal]!=NSAlertSecondButtonReturn)return NSTerminateCancel;
    }
    // Let the editor finish a recording and drain outstanding score commits
    // before tearing down the command and audio queues.
    self.pendingQuit=YES;
    [self.view evaluateJavaScript:@"void window.ladaBeforeClose()" completionHandler:^(id value,NSError *error){
        if(error&&self.pendingQuit){
            self.pendingQuit=NO;
            [app replyToApplicationShouldTerminate:YES];
        }
    }];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,10*NSEC_PER_SEC),dispatch_get_main_queue(),^{
        if(self.pendingQuit){
            self.pendingQuit=NO;
            [app replyToApplicationShouldTerminate:NO];
        }
    });
    return NSTerminateLater;
}
-(void)applicationWillTerminate:(NSNotification *)notification{
    self.closing=YES;
    if(self.source)MIDIPortDisconnectSource(self.midiPort,self.source);
    if(self.midiPort)MIDIPortDispose(self.midiPort);
    if(self.midiClient)MIDIClientDispose(self.midiClient);
    [self.view.configuration.userContentController removeScriptMessageHandlerForName:@"lada"];
    dispatch_sync(self.commands,^{
        char *response=lada_command(self.state,"{\"method\":\"shutdown\"}");
        lada_free(response);
    });
    if(self.audio){AudioQueueStop(self.audio,true);AudioQueueDispose(self.audio,true);}
}
@end

void lada_window(void *state,void *mixer,const char *html){
    @autoreleasepool {
        NSApplication *app=[NSApplication sharedApplication];
        // The helper lives inside this app's signed bundle. There is no
        // dynamic-library path in a score, preference or browser message.
        NSBundle *bundle=NSBundle.mainBundle;
        if([bundle.bundleURL.pathExtension isEqual:@"app"]){
            NSURL *url=[bundle.privateFrameworksURL URLByAppendingPathComponent:@"LadaTracks.dylib"];
            if(url && [url checkResourceIsReachableAndReturnError:nil]){
                void *lib=dlopen(url.fileSystemRepresentation,RTLD_NOW|RTLD_LOCAL);
                const LTHApi *(*getAPI)(void)=lib?dlsym(lib,"lada_track_api"):NULL;
                if(getAPI)lr_tracks(getAPI());
            }
        }
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        __attribute__((objc_precise_lifetime)) LadaWindow *delegate=[LadaWindow new];
        delegate.state=state;delegate.mixer=mixer;
        delegate.html=[NSString stringWithUTF8String:html];
        app.delegate=delegate;
        [app run];
        (void)delegate;
    }
}
