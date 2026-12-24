/* As much AppKit as a fixed box with an editor in it needs. */
#include "../abi.h"
typedef double CGFloat;
typedef struct { CGFloat x, y; } NSPoint;
typedef struct { CGFloat width, height; } NSSize;
typedef struct { NSPoint origin; NSSize size; } NSRect;
static inline NSSize NSMakeSize(CGFloat w, CGFloat h) { return (NSSize){w, h}; }
static inline NSRect NSMakeRect(CGFloat x, CGFloat y, CGFloat w, CGFloat h) { return (NSRect){{x, y}, {w, h}}; }
#ifdef __OBJC__
#define nil ((id)0)
__attribute__((objc_root_class)) @interface NSObject
+ (instancetype)alloc;
- (instancetype)init;
@end
@interface NSView : NSObject
- (instancetype)initWithFrame:(NSRect)frame;
- (void)setFrameSize:(NSSize)size;
@end
#endif
