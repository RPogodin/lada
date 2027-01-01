// Link the language preference without the app delegate or the audio device.
// The instrument plug-ins and their small MCP helper use the same setting.
#import "language.h"

bool lada_in_english(void) {
    @autoreleasepool { return LadaEnglish(); }
}
