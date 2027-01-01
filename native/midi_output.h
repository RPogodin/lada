// Public output exists only during an explicitly opened MPE session.
// A separate CoreMIDI client lets input stay disconnected. This header is
// included once by midi_output.m and reused by the private loopback smoke test.
#import <mach/mach_time.h>
#import <stdatomic.h>

static _Atomic(MIDIEndpointRef) lada_active_output;

OSStatus lada_output_create(int32_t hidden, MIDIClientRef *client, MIDIEndpointRef *port) {
    *client=0;
    *port=0;
    OSStatus status=MIDIClientCreateWithBlock(CFSTR("Lada MPE Output"),client,nil);
    if(status)return status;
    status=MIDISourceCreateWithProtocol(*client,hidden?CFSTR("Lada private MPE test"):CFSTR("Lada MPE"),kMIDIProtocol_1_0,port);
    if(!status&&hidden){
        status=MIDIObjectSetIntegerProperty(*port,kMIDIPropertyPrivate,1);
        SInt32 value=0;
        if(!status)status=MIDIObjectGetIntegerProperty(*port,kMIDIPropertyPrivate,&value);
        if(!status&&value!=1)status=kMIDIInvalidClient;
    }
    if(status){
        if(*port)MIDIEndpointDispose(*port);
        MIDIClientDispose(*client);
        *client=0;
        *port=0;
        return status;
    }
    if(!hidden){
        // Keep a stable reference if no other instance has claimed it.
        (void)MIDIObjectSetIntegerProperty(*port,kMIDIPropertyUniqueID,0x4c644d50);
    }
    atomic_store(&lada_active_output,*port);
    return noErr;
}
void lada_output_dispose(MIDIClientRef client,MIDIEndpointRef port) {
    MIDIEndpointRef expected=port;
    atomic_compare_exchange_strong(&lada_active_output,&expected,0);
    if(port)MIDIEndpointDispose(port);
    if(client)MIDIClientDispose(client);
}
uint64_t lada_host_nanos(void) {
    mach_timebase_info_data_t info;
    mach_timebase_info(&info);
    return (uint64_t)(((__uint128_t)mach_absolute_time()*info.numer)/info.denom);
}
OSStatus lada_output_send(MIDIEndpointRef port,uint64_t hostNanos,const uint32_t *words,size_t count) {
    if(!port||!hostNanos||!words||!count)return paramErr;
    mach_timebase_info_data_t info;
    mach_timebase_info(&info);
    MIDITimeStamp when=(uint64_t)(((__uint128_t)hostNanos*info.denom)/info.numer);
    // Each group has one timestamp and is already ordered by the MPE
    // encoder. Do not rely on an event list being larger than one packet.
    while(count){
        MIDIEventList list;
        MIDIEventPacket *pkt=MIDIEventListInit(&list,kMIDIProtocol_1_0);
        const size_t n=count>48?48:count;
        if(!MIDIEventListAdd(&list,sizeof(list),pkt,when,(UInt32)n,words))return paramErr;
        OSStatus status=MIDIReceivedEventList(port,&list);
        if(status)return status;
        words+=n;
        count-=n;
    }
    return noErr;
}
