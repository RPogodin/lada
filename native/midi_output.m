// CoreMIDI is shared with the plug-in host and the CLI. Keep this object
// independent of the window class and the desktop WebView callbacks.
#import <Foundation/Foundation.h>
#import <CoreMIDI/CoreMIDI.h>
#import "midi_output.h"

MIDIEndpointRef lada_midi_active_output(void) {
    return atomic_load(&lada_active_output);
}
