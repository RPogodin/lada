// Called from the MIDI input port. Keep packet timestamps and order, and
// pass fixed-size batches by value. CoreMIDI owns the original packet list.
#import <CoreMIDI/CoreMIDI.h>
#import <mach/mach_time.h>
#define LADA_PACKET_CAP 64
typedef struct {
    uint32_t count;
    uint32_t words[LADA_PACKET_CAP];
    uint64_t host[LADA_PACKET_CAP];
} LadaMidiPacket;
typedef void (^LadaMidiDelivery)(LadaMidiPacket,MIDIEndpointRef);
static void lada_input_words(const MIDIEventList *events,MIDIEndpointRef from,LadaMidiDelivery deliver) {
    LadaMidiPacket batch={0};
    static const uint8_t sizes[]={1,1,1,2,2,4,1,1,2,2,2,3,3,4,4,4};
    const MIDIEventPacket *pkt=&events->packet[0];
    for(uint32_t i=0;i<events->numPackets;i++,pkt=MIDIEventPacketNext(pkt)) {
        const uint64_t host=pkt->timeStamp?pkt->timeStamp:mach_absolute_time();
        for(uint32_t j=0;j<pkt->wordCount;){
            const uint32_t word=pkt->words[j];
            const uint32_t type=word>>28;
            j+=sizes[type];
            if(type!=2)continue;
            const uint32_t opcode=(word>>20)&15;
            if(opcode!=8&&opcode!=9&&opcode!=11&&opcode!=13&&opcode!=14)continue;
            batch.words[batch.count]=word;
            batch.host[batch.count++]=host;
            if(batch.count==LADA_PACKET_CAP){
                deliver(batch,from);
                batch.count=0;
            }
        }
    }
    if(batch.count)deliver(batch,from);
}
static uint64_t lada_host_micros(uint64_t t) {
    mach_timebase_info_data_t info;
    mach_timebase_info(&info);
    return (uint64_t)(((__uint128_t)t*info.numer)/info.denom/1000);
}
