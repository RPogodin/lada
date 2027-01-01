#pragma once
#include "pluginterfaces/base/funknown.h"

namespace Lada {
// The two Mac instruments use the same size-delimited JSON program in
// their component state. Only a negotiated Lada host reads this header.
struct ProgramHeader {
    static constexpr Steinberg::uint32 limit = 512 * 1024;
    Steinberg::uint32 signature = 0x3153444c; // LDS1
    Steinberg::uint32 size = 0;
    bool valid() const { return signature == 0x3153444c && size > 0 && size <= limit; }
};
static_assert(sizeof(ProgramHeader) == 8);

// Optional connection between a Lada track host and a Lada instrument.
// The host queries this after initialize(), before loading the first state.
// On success all 16 MIDI channels carry absolute concert pitch, encoded as
// a 12-tone key at A4 = 440 and a wheel scaled to +/-24 semitones. This
// is an instance property, never a saved parameter or a plug-in requirement.
struct ITrackPitch : Steinberg::FUnknown {
    inline static const Steinberg::FUID iid{0x5838131C, 0x8C484689, 0x9B001AFA, 0xCC62EF8C};
    virtual Steinberg::tresult PLUGIN_API followTrackPitch() = 0;
    // Called on the audio thread before a nested process() block. The
    // outer host can bounce without reinitializing its child processor.
    virtual void PLUGIN_API beginTrackBlock(Steinberg::TBool offline, Steinberg::TBool reset) = 0;
};
} // namespace Lada
