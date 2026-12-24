#include "../AppKit/AppKit.h"
@protocol AUCocoaUIBase
- (unsigned)interfaceVersion;
- (NSView *)uiViewForAudioUnit:(AudioUnit)unit withSize:(NSSize)size;
@end
