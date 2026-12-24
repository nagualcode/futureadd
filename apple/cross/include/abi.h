/* The few names of the Audio Unit v2 interface that the truce shim uses, for
 * building where there is no Apple SDK. Written for this project from the
 * public interface; every value and layout was checked against the objc2-*
 * bindings 0.3.2, which are generated from the SDK. Not Apple's headers. */
#ifndef FUTUREADD_ABI_H
#define FUTUREADD_ABI_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef uint8_t UInt8, Byte;
typedef int16_t SInt16;
typedef uint16_t UInt16;
typedef int32_t SInt32, OSStatus;
typedef uint32_t UInt32, OSType;
typedef uint64_t UInt64;
typedef float Float32;
typedef double Float64;
typedef unsigned char Boolean;
typedef unsigned long ByteCount;
enum { noErr = 0, kAudio_MemFullError = -108 };

/* --- CoreFoundation --- */
typedef long CFIndex;
typedef unsigned long CFTypeID;
typedef UInt32 CFStringEncoding;
typedef const void *CFTypeRef;
typedef CFTypeRef CFPropertyListRef;
typedef const struct __CFAllocator *CFAllocatorRef;
typedef const struct __CFString *CFStringRef;
typedef const struct __CFArray *CFArrayRef;
typedef struct __CFArray *CFMutableArrayRef;
typedef const struct __CFDictionary *CFDictionaryRef;
typedef struct __CFDictionary *CFMutableDictionaryRef;
typedef const struct __CFData *CFDataRef;
typedef const struct __CFNumber *CFNumberRef;
typedef const struct __CFURL *CFURLRef;
typedef struct CFArrayCallBacks CFArrayCallBacks;
typedef struct CFDictionaryKeyCallBacks CFDictionaryKeyCallBacks;
typedef struct CFDictionaryValueCallBacks CFDictionaryValueCallBacks;
extern const CFAllocatorRef kCFAllocatorDefault;
extern const CFArrayCallBacks kCFTypeArrayCallBacks;
extern const CFDictionaryKeyCallBacks kCFTypeDictionaryKeyCallBacks;
extern const CFDictionaryValueCallBacks kCFTypeDictionaryValueCallBacks;
enum { kCFStringEncodingUTF8 = 0x08000100 };
typedef CFIndex CFNumberType, CFURLPathStyle;
enum { kCFNumberSInt32Type = 3, kCFURLPOSIXPathStyle = 0 };
#define CFSTR(s) ((CFStringRef)__builtin___CFStringMakeConstantString("" s ""))
extern CFTypeRef CFRetain(CFTypeRef);
extern void CFRelease(CFTypeRef);
extern CFTypeID CFGetTypeID(CFTypeRef);
extern CFTypeID CFStringGetTypeID(void), CFDataGetTypeID(void), CFDictionaryGetTypeID(void);
extern CFStringRef CFStringCreateWithCString(CFAllocatorRef, const char *, CFStringEncoding);
extern Boolean CFStringGetCString(CFStringRef, char *, CFIndex, CFStringEncoding);
extern CFArrayRef CFArrayCreate(CFAllocatorRef, const void **, CFIndex, const CFArrayCallBacks *);
extern CFMutableArrayRef CFArrayCreateMutable(CFAllocatorRef, CFIndex, const CFArrayCallBacks *);
extern void CFArrayAppendValue(CFMutableArrayRef, const void *);
extern CFMutableDictionaryRef CFDictionaryCreateMutable(CFAllocatorRef, CFIndex, const CFDictionaryKeyCallBacks *, const CFDictionaryValueCallBacks *);
extern const void *CFDictionaryGetValue(CFDictionaryRef, const void *);
extern void CFDictionarySetValue(CFMutableDictionaryRef, const void *, const void *);
extern CFDataRef CFDataCreate(CFAllocatorRef, const UInt8 *, CFIndex);
extern const UInt8 *CFDataGetBytePtr(CFDataRef);
extern CFIndex CFDataGetLength(CFDataRef);
extern CFNumberRef CFNumberCreate(CFAllocatorRef, CFNumberType, const void *);
extern CFURLRef CFURLCreateWithFileSystemPath(CFAllocatorRef, CFStringRef, CFURLPathStyle, Boolean);

/* --- CoreAudioTypes --- */
typedef struct {
    Float64 mSampleRate;
    UInt32 mFormatID, mFormatFlags, mBytesPerPacket, mFramesPerPacket, mBytesPerFrame, mChannelsPerFrame, mBitsPerChannel, mReserved;
} AudioStreamBasicDescription;
typedef struct {
    UInt32 mNumberChannels, mDataByteSize;
    void *mData;
} AudioBuffer;
typedef struct {
    UInt32 mNumberBuffers;
    AudioBuffer mBuffers[1];
} AudioBufferList;
typedef struct {
    SInt16 mSubframes, mSubframeDivisor;
    UInt32 mCounter, mType, mFlags;
    SInt16 mHours, mMinutes, mSeconds, mFrames;
} SMPTETime;
typedef struct {
    Float64 mSampleTime;
    UInt64 mHostTime;
    Float64 mRateScalar;
    UInt64 mWordClockTime;
    SMPTETime mSMPTETime;
    UInt32 mFlags, mReserved;
} AudioTimeStamp;
enum {
    kAudioFormatLinearPCM = 0x6c70636d,
    kAudioFormatFlagIsFloat = 1 << 0,
    kAudioFormatFlagIsPacked = 1 << 3,
    kAudioFormatFlagIsNonInterleaved = 1 << 5,
    kAudioFormatFlagsNativeFloatPacked = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
    kAudioTimeStampSampleTimeValid = 1 << 0,
};

/* --- CoreMIDI --- */
typedef UInt64 MIDITimeStamp;
#pragma pack(push, 4)
typedef struct {
    MIDITimeStamp timeStamp;
    UInt16 length;
    Byte data[256];
} MIDIPacket;
typedef struct {
    UInt32 numPackets;
    MIDIPacket packet[1];
} MIDIPacketList;
#pragma pack(pop)
extern MIDIPacket *MIDIPacketListInit(MIDIPacketList *);
extern MIDIPacket *MIDIPacketListAdd(MIDIPacketList *, ByteCount, MIDIPacket *, MIDITimeStamp, ByteCount, const Byte *);

/* --- AudioComponent --- */
typedef struct {
    OSType componentType, componentSubType, componentManufacturer;
    UInt32 componentFlags, componentFlagsMask;
} AudioComponentDescription;
typedef struct OpaqueAudioComponent *AudioComponent;
typedef struct ComponentInstanceRecord *AudioComponentInstance;
typedef AudioComponentInstance AudioUnit;
typedef OSStatus (*AudioComponentMethod)(void *self, ...);
typedef struct {
    OSStatus (*Open)(void *, AudioComponentInstance);
    OSStatus (*Close)(void *);
    AudioComponentMethod (*Lookup)(SInt16);
    void *reserved;
} AudioComponentPlugInInterface;
extern AudioComponent AudioComponentInstanceGetComponent(AudioComponentInstance);
extern OSStatus AudioComponentCopyName(AudioComponent, CFStringRef *);

/* --- AudioUnit --- */
typedef UInt32 AudioUnitPropertyID, AudioUnitScope, AudioUnitElement, AudioUnitParameterID, AudioUnitRenderActionFlags;
typedef UInt32 AudioUnitParameterUnit, AudioUnitParameterOptions, AudioUnitEventType, AUParameterEventType, AUParameterMIDIMappingFlags;
typedef Float32 AudioUnitParameterValue;
typedef OSStatus (*AURenderCallback)(void *, AudioUnitRenderActionFlags *, const AudioTimeStamp *, UInt32, UInt32, AudioBufferList *);
typedef void (*AudioUnitPropertyListenerProc)(void *, AudioUnit, AudioUnitPropertyID, AudioUnitScope, AudioUnitElement);
enum {
    kAudioUnitInitializeSelect = 1, kAudioUnitUninitializeSelect = 2, kAudioUnitGetPropertyInfoSelect = 3,
    kAudioUnitGetPropertySelect = 4, kAudioUnitSetPropertySelect = 5, kAudioUnitGetParameterSelect = 6,
    kAudioUnitSetParameterSelect = 7, kAudioUnitResetSelect = 9, kAudioUnitAddPropertyListenerSelect = 10,
    kAudioUnitRemovePropertyListenerSelect = 11, kAudioUnitRenderSelect = 14, kAudioUnitAddRenderNotifySelect = 15,
    kAudioUnitRemoveRenderNotifySelect = 16, kAudioUnitScheduleParametersSelect = 17,
    kAudioUnitRemovePropertyListenerWithUserDataSelect = 18, kMusicDeviceMIDIEventSelect = 0x101,
};
enum { kAudioUnitScope_Global = 0, kAudioUnitScope_Input = 1, kAudioUnitScope_Output = 2 };
enum {
    kAudioUnitRenderAction_PreRender = 1 << 2, kAudioUnitRenderAction_PostRender = 1 << 3,
    kAudioUnitRenderAction_OutputIsSilence = 1 << 4,
};
enum {
    kAudioUnitErr_InvalidPropertyValue = -10851, kAudioUnitErr_InvalidScope = -10866, kAudioUnitErr_Uninitialized = -10867,
    kAudioUnitErr_FormatNotSupported = -10868, kAudioUnitErr_TooManyFramesToProcess = -10874,
    kAudioUnitErr_FailedInitialization = -10875, kAudioUnitErr_InvalidElement = -10877,
    kAudioUnitErr_InvalidParameter = -10878, kAudioUnitErr_InvalidProperty = -10879,
};
enum {
    kAudioUnitProperty_ClassInfo = 0, kAudioUnitProperty_MakeConnection = 1, kAudioUnitProperty_SampleRate = 2,
    kAudioUnitProperty_ParameterList = 3, kAudioUnitProperty_ParameterInfo = 4, kAudioUnitProperty_StreamFormat = 8,
    kAudioUnitProperty_ElementCount = 11, kAudioUnitProperty_Latency = 12, kAudioUnitProperty_SupportedNumChannels = 13,
    kAudioUnitProperty_MaximumFramesPerSlice = 14, kAudioUnitProperty_ParameterValueStrings = 16,
    kAudioUnitProperty_TailTime = 20, kAudioUnitProperty_BypassEffect = 21, kAudioUnitProperty_LastRenderError = 22,
    kAudioUnitProperty_SetRenderCallback = 23, kAudioUnitProperty_FactoryPresets = 24,
    kAudioUnitProperty_HostCallbacks = 27, kAudioUnitProperty_InPlaceProcessing = 29, kAudioUnitProperty_CocoaUI = 31,
    kAudioUnitProperty_ParameterStringFromValue = 33, kAudioUnitProperty_ParameterClumpName = 35,
    kAudioUnitProperty_PresentPreset = 36, kAudioUnitProperty_OfflineRender = 37,
    kAudioUnitProperty_ParameterValueFromString = 38, kAudioUnitProperty_AllParameterMIDIMappings = 41,
    kAudioUnitProperty_MIDIOutputCallbackInfo = 47, kAudioUnitProperty_MIDIOutputCallback = 48,
    kAudioUnitProperty_ShouldAllocateBuffer = 51,
};
enum { kAudioUnitParameterUnit_Generic = 0, kAudioUnitParameterUnit_Indexed = 1, kAudioUnitParameterUnit_Boolean = 2 };
#define kAudioUnitParameterFlag_CFNameRelease (1u << 4)
#define kAudioUnitParameterFlag_HasClump (1u << 20)
#define kAudioUnitParameterFlag_ValuesHaveStrings (1u << 21)
#define kAudioUnitParameterFlag_CanRamp (1u << 25)
#define kAudioUnitParameterFlag_HasCFNameString (1u << 27)
#define kAudioUnitParameterFlag_IsReadable (1u << 30)
#define kAudioUnitParameterFlag_IsWritable (1u << 31)
enum { kAUParameterMIDIMapping_AnyChannelFlag = 1 << 0 };
enum { kParameterEvent_Immediate = 1, kParameterEvent_Ramped = 2 };
enum {
    kAudioUnitEvent_ParameterValueChange = 0, kAudioUnitEvent_BeginParameterChangeGesture = 1,
    kAudioUnitEvent_EndParameterChangeGesture = 2, kAudioUnitEvent_PropertyChange = 3,
};
typedef struct {
    AURenderCallback inputProc;
    void *inputProcRefCon;
} AURenderCallbackStruct;
typedef struct {
    AudioUnit sourceAudioUnit;
    UInt32 sourceOutputNumber, destInputNumber;
} AudioUnitConnection;
typedef struct {
    SInt16 inChannels, outChannels;
} AUChannelInfo;
typedef struct {
    SInt32 presetNumber;
    CFStringRef presetName;
} AUPreset;
typedef struct {
    char name[52];
    CFStringRef unitName;
    UInt32 clumpID;
    CFStringRef cfNameString;
    AudioUnitParameterUnit unit;
    AudioUnitParameterValue minValue, maxValue, defaultValue;
    AudioUnitParameterOptions flags;
} AudioUnitParameterInfo;
typedef struct {
    AudioUnitParameterID inID;
    SInt32 inDesiredLength;
    CFStringRef outName;
} AudioUnitParameterNameInfo;
typedef struct {
    AudioUnitParameterID inParamID;
    const AudioUnitParameterValue *inValue;
    CFStringRef outString;
} AudioUnitParameterStringFromValue;
typedef struct {
    AudioUnitParameterID inParamID;
    CFStringRef inString;
    AudioUnitParameterValue outValue;
} AudioUnitParameterValueFromString;
typedef struct {
    AudioUnitScope mScope;
    AudioUnitElement mElement;
    AudioUnitParameterID mParameterID;
    AUParameterMIDIMappingFlags mFlags;
    AudioUnitParameterValue mSubRangeMin, mSubRangeMax;
    UInt8 mStatus, mData1, reserved1, reserved2;
    UInt32 reserved3;
} AUParameterMIDIMapping;
typedef struct {
    CFURLRef mCocoaAUViewBundleLocation;
    CFStringRef mCocoaAUViewClass[1];
} AudioUnitCocoaViewInfo;
typedef struct {
    AudioUnitScope scope;
    AudioUnitElement element;
    AudioUnitParameterID parameter;
    AUParameterEventType eventType;
    union {
        struct {
            SInt32 startBufferOffset;
            UInt32 durationInFrames;
            AudioUnitParameterValue startValue, endValue;
        } ramp;
        struct {
            UInt32 bufferOffset;
            AudioUnitParameterValue value;
        } immediate;
    } eventValues;
} AudioUnitParameterEvent;
typedef struct {
    AudioUnit mAudioUnit;
    AudioUnitParameterID mParameterID;
    AudioUnitScope mScope;
    AudioUnitElement mElement;
} AudioUnitParameter;
typedef struct {
    AudioUnit mAudioUnit;
    AudioUnitPropertyID mPropertyID;
    AudioUnitScope mScope;
    AudioUnitElement mElement;
} AudioUnitProperty;
typedef struct {
    AudioUnitEventType mEventType;
    union {
        AudioUnitParameter mParameter;
        AudioUnitProperty mProperty;
    } mArgument;
} AudioUnitEvent;
typedef struct {
    void *hostUserData;
    OSStatus (*beatAndTempoProc)(void *, Float64 *, Float64 *);
    OSStatus (*musicalTimeLocationProc)(void *, UInt32 *, Float32 *, UInt32 *, Float64 *);
    OSStatus (*transportStateProc)(void *, Boolean *, Boolean *, Float64 *, Boolean *, Float64 *, Float64 *);
    OSStatus (*transportStateProc2)(void *, Boolean *, Boolean *, Boolean *, Float64 *, Boolean *, Float64 *, Float64 *);
} HostCallbackInfo;
typedef OSStatus (*AUMIDIOutputCallback)(void *, const AudioTimeStamp *, UInt32, const MIDIPacketList *);
typedef struct {
    AUMIDIOutputCallback midiOutputCallback;
    void *userData;
} AUMIDIOutputCallbackStruct;
extern OSStatus AudioUnitRender(AudioUnit, AudioUnitRenderActionFlags *, const AudioTimeStamp *, UInt32, UInt32, AudioBufferList *);
extern OSStatus AudioUnitSetParameter(AudioUnit, AudioUnitParameterID, AudioUnitScope, AudioUnitElement, AudioUnitParameterValue, UInt32);
extern OSStatus AudioUnitGetProperty(AudioUnit, AudioUnitPropertyID, AudioUnitScope, AudioUnitElement, void *, UInt32 *);
extern OSStatus AUEventListenerNotify(void *, void *, const AudioUnitEvent *);
#endif
