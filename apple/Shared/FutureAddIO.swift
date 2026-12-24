import AudioToolbox
import AVFoundation
import Foundation
#if os(macOS)
import CoreAudio
#endif

/// Preallocated buffers the IO callback works in (nothing is allocated on
/// the audio thread).
private final class IOState: @unchecked Sendable {
    let maxFrames = 4096
    var unit: AudioUnit?
    var render: AURenderBlock?
    var inputChannels = 0
    /// Which channels of the device: left << 8 | right.
    var route: UInt32 = 0
    var sampleTime: Float64 = 0
    /// Loudest input sample since the last read (diagnostics).
    var inputPeak: Float = 0
    /// Built once: a block literal in the callback would allocate every cycle.
    lazy var pull: AURenderPullInputBlock = { [unowned self] _, _, count, _, abl in
        let list = UnsafeMutableAudioBufferListPointer(abl)
        let bytes = Int(count) * MemoryLayout<Float>.size
        for (i, buf) in list.enumerated() {
            guard let d = buf.mData else { continue }
            memcpy(d, i == 0 ? self.inL : self.inR, bytes)
        }
        return noErr
    }
    let inL: UnsafeMutablePointer<Float>
    let inR: UnsafeMutablePointer<Float>
    /// Up to 32 channels of the input device land here; the two the menu card
    /// picks (`route`) feed FutureAdd.
    let capture: UnsafeMutableAudioBufferListPointer
    private let captureData: [UnsafeMutablePointer<Float>]

    init() {
        inL = .allocate(capacity: maxFrames)
        inR = .allocate(capacity: maxFrames)
        inL.initialize(repeating: 0, count: maxFrames)
        inR.initialize(repeating: 0, count: maxFrames)
        capture = AudioBufferList.allocate(maximumBuffers: 32)
        captureData = (0..<32).map { _ in
            let p = UnsafeMutablePointer<Float>.allocate(capacity: 4096)
            p.initialize(repeating: 0, count: 4096)
            return p
        }
        for i in 0..<32 {
            capture[i] = AudioBuffer(mNumberChannels: 1, mDataByteSize: 0, mData: UnsafeMutableRawPointer(captureData[i]))
        }
    }

    deinit {
        inL.deallocate()
        inR.deallocate()
        captureData.forEach { $0.deallocate() }
        free(capture.unsafeMutablePointer)
    }
}

/// The CoreAudio callback: pull the input, run FutureAdd, write the output.
private let ioCallback: AURenderCallback = { refCon, flags, timeStamp, _, frames, ioData in
    let st = Unmanaged<IOState>.fromOpaque(refCon).takeUnretainedValue()
    guard let ioData, let render = st.render, Int(frames) <= st.maxFrames else { return noErr }
    let n = Int(frames)

    if st.inputChannels > 0, let unit = st.unit {
        st.capture.unsafeMutablePointer.pointee.mNumberBuffers = UInt32(st.inputChannels)
        for i in 0..<st.inputChannels {
            st.capture[i].mDataByteSize = UInt32(n * MemoryLayout<Float>.size)
        }
        if AudioUnitRender(unit, flags, timeStamp, 1, frames, st.capture.unsafeMutablePointer) == noErr {
            // Stereo pair, or one channel sent to both sides.
            let route = st.route
            let li = min(Int(route >> 8 & 0xff), st.inputChannels - 1)
            let ri = min(Int(route & 0xff), st.inputChannels - 1)
            let a = st.capture[li].mData!.assumingMemoryBound(to: Float.self)
            let b = st.capture[ri].mData!.assumingMemoryBound(to: Float.self)
            st.inL.update(from: a, count: n)
            st.inR.update(from: b, count: n)
            var m = st.inputPeak
            for i in 0..<n { m = max(m, abs(a[i])) }
            st.inputPeak = m
        } else {
            st.inL.update(repeating: 0, count: n)
            st.inR.update(repeating: 0, count: n)
        }
    } else {
        st.inL.update(repeating: 0, count: n)
        st.inR.update(repeating: 0, count: n)
    }

    var ts = AudioTimeStamp()
    ts.mSampleTime = st.sampleTime
    ts.mFlags = .sampleTimeValid
    st.sampleTime += Float64(n)
    var renderFlags = AudioUnitRenderActionFlags()
    let status = render(&renderFlags, &ts, frames, 0, ioData, st.pull)
    if status != noErr {
        for buf in UnsafeMutableAudioBufferListPointer(ioData) {
            if let d = buf.mData { memset(d, 0, Int(buf.mDataByteSize)) }
        }
    }
    return noErr
}

/// Duplex audio for the Standalone on one output unit that calls FutureAdd
/// directly, with every input channel in hand so the menu card can pick
/// a stereo pair or a single channel.
///
/// macOS: a HAL unit bound to exactly the devices the user chose. Unlike
/// AVAudioEngine it never opens the system default input behind our back, and
/// when input and output are different devices it joins them in a private
/// aggregate (output is the clock, the input is drift-corrected).
///
/// iOS: RemoteIO on whatever route the audio session has (a USB interface, a
/// headset, the built-in mic and speaker), at the session's rate and channel
/// count. Nothing between the hardware and FutureAdd converts channels (the
/// AVAudioEngine graph that did failed with a USB interface on iPhone and iPad).
final class FutureAddIO {
    private let state = IOState()
    private(set) var sampleRate: Double = 0
    private(set) var isRunning = false
    /// Input channels open (0: output only).
    var inputChannels: Int { state.inputChannels }
    #if os(macOS)
    private var aggregate: AudioObjectID = 0
    /// Called on the main queue when a bound device changes rate or goes away.
    var onDeviceChange: (() -> Void)?
    private var watched: [(AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertyListenerBlock)] = []
    #endif
    /// Loudest input sample since the previous call (diagnostics).
    func takeInputPeak() -> Float {
        defer { state.inputPeak = 0 }
        return state.inputPeak
    }

    /// Frames rendered since the last start (diagnostics).
    var renderedFrames: Int { Int(state.sampleTime) }

    deinit { stop() }

    /// "48 kHz", "44.1 kHz".
    var rateLabel: String {
        let k = sampleRate / 1000
        return k == k.rounded() ? "\(Int(k)) kHz" : String(format: "%.1f kHz", k)
    }

    /// Channels to play from, `left << 8 | right`, counted from 0.
    var route: UInt32 {
        get { state.route }
        set { state.route = newValue }
    }

    #if os(macOS)
    /// Opens `output` (and `input`, if any) and starts calling `au`.
    func start(au: AUAudioUnit, output: AudioDevice, input: AudioDevice?) throws {
        stop()
        var device = output.id
        var inputChannels = 0
        if let input {
            if input.id == output.id {
                inputChannels = input.inputChannels
            } else {
                device = try makeAggregate(output: output, input: input)
                inputChannels = input.inputChannels
            }
        }

        let unit = try makeUnit(kAudioUnitSubType_HALOutput)
        var enable: UInt32 = inputChannels > 0 ? 1 : 0
        try check(AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &enable, 4), "enable input")
        try check(AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &device,
                                       UInt32(MemoryLayout<AudioDeviceID>.size)), "set device")

        // Run at the device's own rate: no resampling between the hardware and FutureAdd.
        var rate = Float64(0)
        var size = UInt32(MemoryLayout<Float64>.size)
        try check(AudioUnitGetProperty(unit, kAudioUnitProperty_SampleRate, kAudioUnitScope_Output, 0, &rate, &size), "read rate")
        if rate <= 0 {
            var asbd = AudioStreamBasicDescription()
            size = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
            AudioUnitGetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 0, &asbd, &size)
            rate = asbd.mSampleRate > 0 ? asbd.mSampleRate : 48_000
        }
        try run(au: au, unit: unit, rate: rate, inputChannels: inputChannels)
        for id in Set([output.id] + (input.map { [$0.id] } ?? [])) {
            watch(id, kAudioDevicePropertyNominalSampleRate)
            watch(id, kAudioDevicePropertyDeviceIsAlive)
        }
    }
    #else
    /// Opens the audio session's current route, all of its inputs (when
    /// `withInput` and the session has any), and starts calling `au`.
    func start(au: AUAudioUnit, withInput: Bool) throws {
        stop()
        let session = AVAudioSession.sharedInstance()
        let inputChannels = withInput && session.isInputAvailable ? session.inputNumberOfChannels : 0
        let unit = try makeUnit(kAudioUnitSubType_RemoteIO)
        var enable: UInt32 = inputChannels > 0 ? 1 : 0
        try check(AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &enable, 4), "enable input")
        let rate = session.sampleRate > 0 ? session.sampleRate : 48_000
        try run(au: au, unit: unit, rate: rate, inputChannels: inputChannels)
    }
    #endif

    private func makeUnit(_ subType: OSType) throws -> AudioUnit {
        var desc = AudioComponentDescription(
            componentType: kAudioUnitType_Output,
            componentSubType: subType,
            componentManufacturer: kAudioUnitManufacturer_Apple,
            componentFlags: 0,
            componentFlagsMask: 0
        )
        guard let comp = AudioComponentFindNext(nil, &desc) else { throw err("no output unit") }
        var unitOpt: AudioUnit?
        try check(AudioComponentInstanceNew(comp, &unitOpt), "instantiate output unit")
        guard let unit = unitOpt else { throw err("no output unit") }
        state.unit = unit
        return unit
    }

    /// Formats, FutureAdd's render resources, the callback, and go.
    private func run(au: AUAudioUnit, unit: AudioUnit, rate: Double, inputChannels requested: Int) throws {
        var inputChannels = requested
        sampleRate = rate
        var outFmt = Self.format(rate: rate, channels: 2)
        try check(AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &outFmt,
                                       UInt32(MemoryLayout<AudioStreamBasicDescription>.size)), "output format")
        if inputChannels > 0 {
            inputChannels = min(inputChannels, 32)
            var inFmt = Self.format(rate: rate, channels: UInt32(inputChannels))
            try check(AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 1, &inFmt,
                                           UInt32(MemoryLayout<AudioStreamBasicDescription>.size)), "input format")
        }
        state.inputChannels = inputChannels

        var maxFrames = UInt32(state.maxFrames)
        AudioUnitSetProperty(unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, 0, &maxFrames, 4)

        // FutureAdd at the device rate, stereo in and out.
        if au.renderResourcesAllocated { au.deallocateRenderResources() }
        let stereo = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2)!
        try au.inputBusses[0].setFormat(stereo)
        try au.outputBusses[0].setFormat(stereo)
        au.maximumFramesToRender = AUAudioFrameCount(state.maxFrames)
        try au.allocateRenderResources()
        _ = state.pull
        state.render = au.renderBlock
        state.sampleTime = 0

        var cb = AURenderCallbackStruct(inputProc: ioCallback, inputProcRefCon: Unmanaged.passUnretained(state).toOpaque())
        try check(AudioUnitSetProperty(unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &cb,
                                       UInt32(MemoryLayout<AURenderCallbackStruct>.size)), "render callback")
        try check(AudioUnitInitialize(unit), "initialize")
        try check(AudioOutputUnitStart(unit), "start")
        isRunning = true
    }

    #if os(macOS)
    private func watch(_ id: AudioObjectID, _ selector: AudioObjectPropertySelector) {
        var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        let block: AudioObjectPropertyListenerBlock = { [weak self] _, _ in self?.onDeviceChange?() }
        if AudioObjectAddPropertyListenerBlock(id, &addr, DispatchQueue.main, block) == noErr {
            watched.append((id, addr, block))
        }
    }

    #endif

    func stop() {
        #if os(macOS)
        for (id, addr, block) in watched {
            var a = addr
            AudioObjectRemovePropertyListenerBlock(id, &a, DispatchQueue.main, block)
        }
        watched.removeAll()
        #endif
        if let unit = state.unit {
            AudioOutputUnitStop(unit)
            AudioUnitUninitialize(unit)
            AudioComponentInstanceDispose(unit)
            state.unit = nil
        }
        state.render = nil
        state.inputChannels = 0
        isRunning = false
        #if os(macOS)
        if aggregate != 0 {
            AudioHardwareDestroyAggregateDevice(aggregate)
            aggregate = 0
        }
        #endif
    }

    #if os(macOS)
    private func makeAggregate(output: AudioDevice, input: AudioDevice) throws -> AudioObjectID {
        let desc: [String: Any] = [
            kAudioAggregateDeviceNameKey: "FutureAdd I/O",
            kAudioAggregateDeviceUIDKey: "com.jardimsonoro.futureadd.io.\(getpid())",
            kAudioAggregateDeviceIsPrivateKey: 1,
            kAudioAggregateDeviceMainSubDeviceKey: output.uid,
            kAudioAggregateDeviceSubDeviceListKey: [
                [kAudioSubDeviceUIDKey: output.uid],
                [kAudioSubDeviceUIDKey: input.uid, kAudioSubDeviceDriftCompensationKey: 1],
            ],
        ]
        var id = AudioObjectID(0)
        try check(AudioHardwareCreateAggregateDevice(desc as CFDictionary, &id), "create aggregate device")
        aggregate = id
        return id
    }
    #endif

    private static func format(rate: Double, channels: UInt32) -> AudioStreamBasicDescription {
        AudioStreamBasicDescription(
            mSampleRate: rate,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked | kAudioFormatFlagIsNonInterleaved,
            mBytesPerPacket: 4,
            mFramesPerPacket: 1,
            mBytesPerFrame: 4,
            mChannelsPerFrame: channels,
            mBitsPerChannel: 32,
            mReserved: 0
        )
    }

    private func check(_ status: OSStatus, _ what: String) throws {
        if status != noErr { throw err("\(what) failed (\(status))") }
    }

    private func err(_ msg: String) -> NSError {
        NSError(domain: "com.jardimsonoro.futureadd.io", code: 1, userInfo: [NSLocalizedDescriptionKey: msg])
    }
}
