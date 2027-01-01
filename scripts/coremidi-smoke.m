// Standalone macOS check. No real device is opened or sent any events.
// Compile only for this check, not into the application bundle.
#import "../native/midi_output.m"
#import "../native/window.m"
#import <mach/mach_time.h>

void lr_tracks(const LTHApi *api) { abort(); }
char *lada_command(void *ctx,const char *command) { abort(); }
void lada_free(char *r) { abort(); }
void lada_audio(void *ctx,float *out,size_t count) { abort(); }

// Capture the exact channel messages handed to WKWebView by the real adapter.
@interface Probe : NSObject
@property(nonatomic,strong) NSMutableArray<NSString *> *events;
@property(nonatomic,strong) NSMutableArray<NSNumber *> *times;
@property(nonatomic,assign) NSUInteger batches;
@end
@implementation Probe
-(void)evaluateJavaScript:(NSString *)s completionHandler:(id)unused{
    if(![s hasPrefix:@"window.ladaMidiPacket("])return;
    NSRange begin=[s rangeOfString:@"["],end=[s rangeOfString:@"]"];
    NSString *data=[s substringWithRange:NSMakeRange(begin.location,end.location+1-begin.location)];
    NSArray *messages=[NSJSONSerialization JSONObjectWithData:[data dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
    self.batches++;
    for(unsigned n=0;n+1<messages.count;n+=2){
        const uint32_t word=[messages[n+1] unsignedIntValue];
        [self.events addObject:[NSString stringWithFormat:@"window.ladaMidi(%u,%u,%u)",(unsigned)(word>>16)&255,
           (unsigned)(word>>8)&127,(unsigned)word&127]];
        [self.times addObject:messages[n]];
    }
}
@end

static void pumpLoop(double seconds) {
    [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]];
}
static int check(LadaWindow *window, MIDIEndpointRef *src) {
    Probe *probe=[Probe new];
    probe.events=[NSMutableArray new];
    probe.times=[NSMutableArray new];
    window.view=(WKWebView *)(id)probe;
    window.ready=YES;
    OSStatus status=[window configureMidi];
    if(status){fprintf(stderr,"configureMidi %d\n",(int)status);return 1;}
    status=MIDISourceCreateWithProtocol(window.midiClient,CFSTR("Lada private test source"),kMIDIProtocol_1_0,src);
    if(status){fprintf(stderr,"MIDISourceCreate %d\n",(int)status);return 2;}
    // Make the endpoint private before sending even the first test note.
    status=MIDIObjectSetIntegerProperty(*src,kMIDIPropertyPrivate,1);
    SInt32 value=0;
    if(status||MIDIObjectGetIntegerProperty(*src,kMIDIPropertyPrivate,&value)||value!=1){
        fprintf(stderr,"private endpoint unavailable %d\n",(int)status);return 3;
    }
    // macOS may hide the endpoint even from its own client's source list.
    // Connect by reference to keep the test private throughout.
    status=MIDIPortConnectSource(window.midiPort,*src,(void *)(uintptr_t)*src);
    if(status){fprintf(stderr,"MIDIPortConnectSource %d\n",(int)status);return 4;}
    window.source=*src;
    // Include a clock and a program change. They must be filtered out.
    UInt32 words[]={0x10f80000,0x20c00300,0x20e10041,0x20914565,0x20d15700,0x20b14a60,0x20b0407f,
                    0x20814500,0x20994d63,0x20894d00,0x20b04000};
    NSArray *expected=@[@"window.ladaMidi(225,0,65)",@"window.ladaMidi(145,69,101)",
        @"window.ladaMidi(209,87,0)",@"window.ladaMidi(177,74,96)",
        @"window.ladaMidi(176,64,127)",@"window.ladaMidi(129,69,0)",
        @"window.ladaMidi(153,77,99)",@"window.ladaMidi(137,77,0)",@"window.ladaMidi(176,64,0)"];
    MIDIEventList list;
    MIDIEventPacket *p=MIDIEventListInit(&list,kMIDIProtocol_1_0);
    MIDITimeStamp when=mach_absolute_time();
    if(!MIDIEventListAdd(&list,sizeof(list),p,when,sizeof(words)/sizeof(words[0]),words))return 5;
    status=MIDIReceivedEventList(*src,&list);
    if(status){fprintf(stderr,"MIDIReceivedEventList %d\n",(int)status);return 6;}
    for(int i=0;i<200&&probe.events.count<expected.count;i++)pumpLoop(0.01);
    if(![expected isEqualToArray:probe.events]){fprintf(stderr,"Unexpected %s\n",probe.events.description.UTF8String);return 7;}
    if(probe.batches!=1||probe.times.count!=expected.count)return 17;
    for(NSNumber *t in probe.times)if(t.unsignedLongLongValue!=lada_host_micros(when))return 18;
    enum {groups=24, perGroup=48};
    uint64_t origin=lada_host_nanos()-40000000;
    for(unsigned n=0;n<groups;n++){
        UInt32 controls[perGroup];
        for(unsigned j=0;j<perGroup;j++)controls[j]=0x20b14a00u+((perGroup*n+j)%128);
        if(lada_output_send(*src,origin+n*1250000,controls,perGroup))return 19;
    }
    // Let the main thread stall. The original, closely spaced device times
    // must emerge in the right order, even after dispatch coalescing.
    [NSThread sleepForTimeInterval:.06];
    const unsigned goal=groups*perGroup;
    for(int i=0;i<200&&probe.events.count<expected.count+goal;i++)pumpLoop(.01);
    if(probe.events.count!=expected.count+goal||probe.batches>groups+1)return 20;
    for(unsigned n=0;n<goal;n++){
        uint64_t stamp=probe.times[n+expected.count].unsignedLongLongValue;
        uint64_t target=origin/1000+(n/perGroup)*1250;
        if(stamp>target+1||stamp+1<target)return 21;
        if(![probe.events[n+expected.count] isEqualToString:[NSString stringWithFormat:@"window.ladaMidi(177,74,%u)",n%128]])return 22;
    }
    printf("CoreMIDI input: %u CC74 words in %zu calls, 60 ms queue stall, 1.25 ms timestamp spacing retained.\n",goal,(size_t)probe.batches-1);
    [probe.events removeObjectsInRange:NSMakeRange(expected.count,goal)];
    [window handleMidi:@{@"id":@2,@"method":@"midiConnect",@"args":@{@"id":@0}}];
    if(window.source)return 8;
    (void)MIDIReceivedEventList(*src,&list);
    pumpLoop(0.08);
    if(![expected isEqualToArray:probe.events])return 9;
    printf("CoreMIDI: %zu messages in order, two unsupported filtered, disconnect verified.\n",(size_t)probe.events.count);
    return 0;
}
static int outputCheck(void) {
    enum {N=131};
    typedef struct { UInt32 words[N]; MIDITimeStamp times[N]; UInt32 n; } Capture;
    __block Capture capture={0};
    dispatch_semaphore_t received=dispatch_semaphore_create(0);
    MIDIClientRef client=0;
    MIDIEndpointRef source=0;
    MIDIPortRef receiver=0;
    int result=10;
    OSStatus status=lada_output_create(1,&client,&source);
    if(status){fprintf(stderr,"Lada virtual output unavailable %d\n",(int)status);return result;}
    SInt32 value=0;
    if(MIDIObjectGetIntegerProperty(source,kMIDIPropertyPrivate,&value)||value!=1){
        lada_output_dispose(client,source);
        return result;
    }
    result=11;
    status=MIDIInputPortCreateWithProtocol(client,CFSTR("Lada private test receiver"),kMIDIProtocol_1_0,&receiver,
        ^(const MIDIEventList *events, void *conn){
            const MIDIEventPacket *p=&events->packet[0];
            for(UInt32 i=0;i<events->numPackets;i++,p=MIDIEventPacketNext(p)){
                for(UInt32 j=0;j<p->wordCount && capture.n<N;j++){
                    capture.words[capture.n]=p->words[j];
                    capture.times[capture.n]=p->timeStamp;
                    capture.n++;
                    if(capture.n==N)dispatch_semaphore_signal(received);
                }
            }
        });
    if(status)goto cleanup;
    result=12;
    if(MIDIPortConnectSource(receiver,source,NULL))goto cleanup;
    UInt32 words[N];
    for(unsigned i=0;i<124;i++)words[i]=0x20b14a00u+i;
    words[124]=0x20e10041;words[125]=0x20d15700;words[126]=0x20b14a60;words[127]=0x20914565;
    words[128]=0x20814500;words[129]=0x20d10000;words[130]=0x20e10040;
    uint64_t start=lada_host_nanos();
    result=13;
    if(lada_output_send(source,start,words,128))goto cleanup;
    if(lada_output_send(source,start+5000000,words+128,3))goto cleanup;
    result=14;
    if(dispatch_semaphore_wait(received,dispatch_time(DISPATCH_TIME_NOW,2*NSEC_PER_SEC)))goto cleanup;
    result=15;
    if(memcmp(words,capture.words,sizeof(words)))goto cleanup;
    result=16;
    mach_timebase_info_data_t info;
    mach_timebase_info(&info);
    for(unsigned i=0;i<N;i++){
        uint64_t ns=(uint64_t)(((__uint128_t)capture.times[i]*info.numer)/info.denom);
        uint64_t goal=start+(i>=128?5000000:0);
        if(ns>goal+100||ns+100<goal)goto cleanup;
    }
    printf("CoreMIDI output: %u UMP words split across 4 packets, ordered, stamped 5 ms apart, private source verified.\n",capture.n);
    result=0;
cleanup:
    if(receiver){MIDIPortDisconnectSource(receiver,source);MIDIPortDispose(receiver);}
    lada_output_dispose(client,source);
    if(result)fprintf(stderr,"MPE output test failed at %d, received %u words\n",result,capture.n);
    return result;
}
int main(void) {
    @autoreleasepool {
        LadaWindow *window=[LadaWindow new];
        MIDIEndpointRef src=0;
        int result=check(window,&src);
        window.closing=YES;
        if(window.source)MIDIPortDisconnectSource(window.midiPort,window.source);
        if(src)MIDIEndpointDispose(src);
        if(window.midiPort)MIDIPortDispose(window.midiPort);
        if(window.midiClient)MIDIClientDispose(window.midiClient);
        return result?result:outputCheck();
    }
}
