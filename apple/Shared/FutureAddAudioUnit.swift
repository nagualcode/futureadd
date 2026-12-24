import AudioToolbox
import AVFoundation
import CoreAudioKit
import CoreMIDI
import Foundation

/// FourCharCode helper ("FtAd" -> UInt32).
public func fourCC(_ s: String) -> FourCharCode {
    var result: FourCharCode = 0
    for byte in s.utf8.prefix(4) {
        result = (result << 8) | FourCharCode(byte)
    }
    return result
}

/// Shared AudioComponentDescription for FutureAdd (matches `truce.toml`: `au_type = "aufx"`).
public let futureAddComponentDescription = AudioComponentDescription(
    componentType: kAudioUnitType_Effect,       // "aufx"
    componentSubType: fourCC("FtAd"),           // "FtAd"
    componentManufacturer: fourCC("JdSn"),      // "JdSn"
    componentFlags: 0,
    componentFlagsMask: 0
)

/// Realtime-safe preallocated scratch buffers used inside `internalRenderBlock`.
private final class RenderScratch: @unchecked Sendable {
    let maxChannels: Int = 2
    let maxFrames: Int
    let maxParamEvents: Int = 256
    let maxMidiEvents: Int = 256

    let inData: UnsafeMutablePointer<UnsafeMutablePointer<Float>>
    let outData: UnsafeMutablePointer<UnsafeMutablePointer<Float>>
    let inConstPtrs: UnsafeMutablePointer<UnsafePointer<Float>?>
    let outPtrs: UnsafeMutablePointer<UnsafeMutablePointer<Float>?>
    let paramEvents: UnsafeMutablePointer<AuParamEvent>
    let midiEvents: UnsafeMutablePointer<AuMidiEvent>
    var inputABL: UnsafeMutableAudioBufferListPointer
    private let rawABL: UnsafeMutableRawPointer

    init(maxFrames: Int) {
        self.maxFrames = max(maxFrames, 512)
        inData = .allocate(capacity: maxChannels)
        outData = .allocate(capacity: maxChannels)
        inConstPtrs = .allocate(capacity: maxChannels)
        outPtrs = .allocate(capacity: maxChannels)
        paramEvents = .allocate(capacity: maxParamEvents)
        midiEvents = .allocate(capacity: maxMidiEvents)

        for ch in 0..<maxChannels {
            let inBuf = UnsafeMutablePointer<Float>.allocate(capacity: self.maxFrames)
            inBuf.initialize(repeating: 0, count: self.maxFrames)
            inData[ch] = inBuf
            inConstPtrs[ch] = UnsafePointer(inBuf)

            let outBuf = UnsafeMutablePointer<Float>.allocate(capacity: self.maxFrames)
            outBuf.initialize(repeating: 0, count: self.maxFrames)
            outData[ch] = outBuf
            outPtrs[ch] = outBuf
        }

        let ablSize = MemoryLayout<AudioBufferList>.size + (maxChannels - 1) * MemoryLayout<AudioBuffer>.size
        rawABL = UnsafeMutableRawPointer.allocate(byteCount: ablSize, alignment: MemoryLayout<AudioBufferList>.alignment)
        let ablPtr = rawABL.bindMemory(to: AudioBufferList.self, capacity: 1)
        ablPtr.pointee.mNumberBuffers = UInt32(maxChannels)
        inputABL = UnsafeMutableAudioBufferListPointer(ablPtr)
        for ch in 0..<maxChannels {
            inputABL[ch] = AudioBuffer(
                mNumberChannels: 1,
                mDataByteSize: UInt32(self.maxFrames * MemoryLayout<Float>.size),
                mData: UnsafeMutableRawPointer(inData[ch])
            )
        }
    }

    /// After a successful pull: read what the list points to NOW. A host may answer with its
    /// own memory instead of filling ours (out-of-process AUv3 hosts, GarageBand on iOS):
    /// copy it into our buffers, or the plug-in hears silence. nil or a short buffer = zeros.
    @inline(__always)
    func adoptPulled(channels: Int, frames: Int) {
        for ch in 0..<channels {
            let mine = inData[ch]
            var got = 0
            if ch < Int(inputABL.unsafeMutablePointer.pointee.mNumberBuffers), let data = inputABL[ch].mData {
                got = min(frames, Int(inputABL[ch].mDataByteSize) / MemoryLayout<Float>.size)
                let src = data.assumingMemoryBound(to: Float.self)
                if src != mine { mine.update(from: src, count: got) }
            }
            if got < frames { (mine + got).update(repeating: 0, count: frames - got) }
        }
    }

    deinit {
        for ch in 0..<maxChannels {
            inData[ch].deallocate()
            outData[ch].deallocate()
        }
        inData.deallocate()
        outData.deallocate()
        inConstPtrs.deallocate()
        outPtrs.deallocate()
        paramEvents.deallocate()
        midiEvents.deallocate()
        rawABL.deallocate()
    }
}

private struct MidiVisitorContext {
    var buf: UnsafeMutablePointer<AuMidiEvent>
    var count: UInt32
    var cap: UInt32
    var offset: UInt32
    var cable: UInt8
}

private func auMidiVisitor(ctx: UnsafeMutableRawPointer?, _: MIDITimeStamp, msg: MIDIUniversalMessage) {
    guard let ctx else { return }
    let state = ctx.assumingMemoryBound(to: MidiVisitorContext.self)
    guard state.pointee.count < state.pointee.cap else { return }
    switch msg.type {
    case .channelVoice1:
        let cv = msg.channelVoice1
        let status: UInt8
        let d1: UInt8
        let d2: UInt8
        switch cv.status {
        case .controlChange:
            status = 0xB0 | (cv.channel & 0x0F)
            d1 = cv.controlChange.index & 0x7F
            d2 = cv.controlChange.data & 0x7F
        case .programChange:
            status = 0xC0 | (cv.channel & 0x0F)
            d1 = cv.program & 0x7F
            d2 = 0
        default:
            return
        }
        state.pointee.buf[Int(state.pointee.count)] = AuMidiEvent(
            sample_offset: state.pointee.offset,
            status: status,
            data1: d1,
            data2: d2,
            port: state.pointee.cable
        )
        state.pointee.count += 1
    case .channelVoice2:
        let cv = msg.channelVoice2
        let status: UInt8
        let d1: UInt8
        let d2: UInt8
        switch cv.status {
        case .controlChange:
            status = 0xB0 | (cv.channel & 0x0F)
            d1 = cv.controlChange.index & 0x7F
            d2 = UInt8((cv.controlChange.data >> 25) & 0x7F)
        case .programChange:
            status = 0xC0 | (cv.channel & 0x0F)
            d1 = cv.programChange.program & 0x7F
            d2 = 0
        default:
            return
        }
        state.pointee.buf[Int(state.pointee.count)] = AuMidiEvent(
            sample_offset: state.pointee.offset,
            status: status,
            data1: d1,
            data2: d2,
            port: state.pointee.cable
        )
        state.pointee.count += 1
    default:
        break
    }
}

/// Mutable render state shared between `allocateRenderResources()` and a cached
/// `internalRenderBlock`. Allocated once in `init()` so hosts that cache
/// `internalRenderBlock` BEFORE `allocateRenderResources()` (such as AVAudioEngine)
/// always have valid buffers and live transport/bypass state.
private final class RenderState: @unchecked Sendable {
    var scratch: RenderScratch
    var maxInCh: Int = 2
    var maxOutCh: Int = 2
    var bypassed: Bool = false
    var musicalContext: AUHostMusicalContextBlock?
    var transportState: AUHostTransportStateBlock?
    var renderBlockCount: UInt64 = 0

    init(maxFrames: Int) {
        self.scratch = RenderScratch(maxFrames: maxFrames)
    }
}

/// AUv3 subclass bridging Apple's AudioToolbox to FutureAdd's Rust DSP core (`truce-au`).
/// Used in-process in the standalone app and inside `FutureAddAUv3.appex`.
@objc(FutureAddAudioUnit)
public final class FutureAddAudioUnit: AUAudioUnit {
    private static let initOnce: Void = {
        truce_au_init()
    }()

    /// Opaque Rust `AuInstance<FutureAddParams>` pointer.
    public private(set) var rustContext: UnsafeMutableRawPointer?

    private var _inputBusses: AUAudioUnitBusArray!
    private var _outputBusses: AUAudioUnitBusArray!
    private var _parameterTree: AUParameterTree!
    private var _factoryPresets: [AUAudioUnitPreset] = []
    private var _currentPreset: AUAudioUnitPreset?
    private let renderState = RenderState(maxFrames: 4096)
    private var sampleRate: Double = 48_000.0

    /// Number of audio blocks rendered so far (monotonic counter for diagnostics/tests).
    public var renderedBlockCount: UInt64 { renderState.renderBlockCount }

    public override init(
        componentDescription: AudioComponentDescription,
        options: AudioComponentInstantiationOptions = []
    ) throws {
        _ = Self.initOnce
        try super.init(componentDescription: componentDescription, options: options)

        guard let cb = g_callbacks else {
            throw NSError(
                domain: "com.jardimsonoro.futureadd",
                code: -1,
                userInfo: [NSLocalizedDescriptionKey: "truce_au_init did not register callbacks"]
            )
        }

        rustContext = cb.pointee.create()
        guard let ctx = rustContext else {
            throw NSError(
                domain: "com.jardimsonoro.futureadd",
                code: -2,
                userInfo: [NSLocalizedDescriptionKey: "Rust plugin create() returned null"]
            )
        }

        // Prime DSP immediately so audio processing works even if a host invokes
        // render before a second reset.
        cb.pointee.reset(ctx, sampleRate, 4096)

        let defaultFormat = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 2)!
        let inBus = try AUAudioUnitBus(format: defaultFormat)
        let outBus = try AUAudioUnitBus(format: defaultFormat)
        inBus.maximumChannelCount = 2
        outBus.maximumChannelCount = 2

        _inputBusses = AUAudioUnitBusArray(audioUnit: self, busType: .input, busses: [inBus])
        _outputBusses = AUAudioUnitBusArray(audioUnit: self, busType: .output, busses: [outBus])

        buildParameterTree(cb: cb, ctx: ctx)
        buildFactoryPresets()
        maximumFramesToRender = 4096
    }

    deinit {
        if let ctx = rustContext, let cb = g_callbacks {
            cb.pointee.destroy(ctx)
            rustContext = nil
        }
    }

    // MARK: - Buses & Capabilities

    public override var inputBusses: AUAudioUnitBusArray { _inputBusses }
    public override var outputBusses: AUAudioUnitBusArray { _outputBusses }

    public override var channelCapabilities: [NSNumber]? {
        // Mono->Mono, Mono->Stereo, Stereo->Stereo
        [1, 1, 1, 2, 2, 2]
    }

    public override var canProcessInPlace: Bool { false }

    /// The wall lays itself out for any size and shape, so every view the host offers will do.
    public override func supportedViewConfigurations(_ availableViewConfigurations: [AUAudioUnitViewConfiguration]) -> IndexSet {
        IndexSet(integersIn: 0..<availableViewConfigurations.count)
    }

    public override var virtualMIDICableCount: Int { 1 }

    public override var shouldBypassEffect: Bool {
        get { renderState.bypassed }
        set {
            super.shouldBypassEffect = newValue
            renderState.bypassed = newValue
        }
    }

    public override func reset() {
        super.reset()
        if let ctx = rustContext, let cb = g_callbacks {
            let maxFrames = UInt32(max(Int(maximumFramesToRender), 512))
            cb.pointee.reset(ctx, sampleRate, maxFrames)
        }
    }

    public override var latency: TimeInterval {
        guard let ctx = rustContext, let cb = g_callbacks else { return 0 }
        let ver = cb.pointee.abi_version
        guard (ver & TRUCE_AU_ABI_MAGIC_MASK) == TRUCE_AU_ABI_MAGIC, (ver & 0xFF) >= 3 else {
            return 0
        }
        return Double(cb.pointee.latency_samples(ctx)) / max(sampleRate, 1.0)
    }

    public override var tailTime: TimeInterval {
        // The echo can sing for as long as it is let.
        return 60.0
    }

    public override var isRenderingOffline: Bool {
        didSet {
            guard let ctx = rustContext, let cb = g_callbacks else { return }
            let ver = cb.pointee.abi_version
            if (ver & TRUCE_AU_ABI_MAGIC_MASK) == TRUCE_AU_ABI_MAGIC, (ver & 0xFF) >= 4 {
                cb.pointee.set_render_mode(ctx, isRenderingOffline ? 2 : 0)
            }
        }
    }

    // MARK: - Parameters

    public override var parameterTree: AUParameterTree? {
        get { _parameterTree }
        set { _parameterTree = newValue }
    }

    private func buildParameterTree(cb: UnsafePointer<AuCallbacks>, ctx: UnsafeMutableRawPointer) {
        var params: [AUParameter] = []
        let count = Int(g_num_params)
        if let descs = g_param_descriptors, count > 0 {
            for i in 0..<count {
                let d = descs[i]
                let name = d.name.map { String(cString: $0) } ?? "Param \(d.id)"
                let unitStr = d.unit.map { String(cString: $0) } ?? ""
                let unit: AudioUnitParameterUnit = switch unitStr {
                case "dB": .decibels
                case "%": .percent
                case "Hz": .hertz
                default: d.step_count > 0 ? .indexed : .generic
                }

                let param = AUParameterTree.createParameter(
                    withIdentifier: "param_\(d.id)",
                    name: name,
                    address: AUParameterAddress(d.id),
                    min: AUValue(d.min),
                    max: AUValue(d.max),
                    unit: unit,
                    unitName: unitStr.isEmpty ? nil : unitStr,
                    flags: [.flag_IsReadable, .flag_IsWritable, .flag_CanRamp],
                    valueStrings: nil,
                    dependentParameters: nil
                )
                param.value = AUValue(d.default_value)
                params.append(param)
            }
        }

        let tree = AUParameterTree.createTree(withChildren: params)
        tree.implementorValueObserver = { [weak self] param, value in
            guard let self, let ctx = self.rustContext, let cb = g_callbacks else { return }
            cb.pointee.param_set_value(ctx, UInt32(param.address), Double(value))
        }
        tree.implementorValueProvider = { [weak self] param in
            guard let self, let ctx = self.rustContext, let cb = g_callbacks else { return param.value }
            return AUValue(cb.pointee.param_get_value(ctx, UInt32(param.address)))
        }
        tree.implementorStringFromValueCallback = { [weak self] param, valuePtr in
            guard let self, let ctx = self.rustContext, let cb = g_callbacks else {
                return String(format: "%.2f", valuePtr?.pointee ?? param.value)
            }
            let val = Double(valuePtr?.pointee ?? param.value)
            var buf = [CChar](repeating: 0, count: 128)
            let written = buf.withUnsafeMutableBufferPointer { ptr in
                cb.pointee.param_format_value(ctx, UInt32(param.address), val, ptr.baseAddress, UInt32(ptr.count))
            }
            if written > 0 {
                return String(cString: buf)
            }
            return String(format: "%.2f", val)
        }
        tree.implementorValueFromStringCallback = { [weak self] param, str in
            guard let self, let ctx = self.rustContext, let cb = g_callbacks else {
                return AUValue(str) ?? param.value
            }
            let ver = cb.pointee.abi_version
            if (ver & TRUCE_AU_ABI_MAGIC_MASK) == TRUCE_AU_ABI_MAGIC, (ver & 0xFF) >= 5,
               let parseFn = cb.pointee.param_parse_value {
                var outPlain: Double = 0
                let ok = str.withCString { cstr in
                    parseFn(ctx, UInt32(param.address), cstr, &outPlain)
                }
                if ok != 0 {
                    return AUValue(outPlain)
                }
            }
            return AUValue(str) ?? param.value
        }

        _parameterTree = tree
    }

    /// Refresh AUParameterTree values from Rust (after preset/state load or GUI edits).
    public func syncParametersFromRust() {
        guard let ctx = rustContext, let cb = g_callbacks, let all = _parameterTree?.allParameters else { return }
        for param in all {
            let v = AUValue(cb.pointee.param_get_value(ctx, UInt32(param.address)))
            if abs(param.value - v) > 1e-6 {
                param.setValue(v, originator: nil)
            }
        }
    }

    // MARK: - Factory Presets

    /// The presets are built into the Rust core ("Category/Name"), not read from files:
    /// the extension's sandbox has nothing to find.
    private func buildFactoryPresets() {
        _factoryPresets = (0..<Int(futureadd_preset_count())).map { i in
            let preset = AUAudioUnitPreset()
            preset.number = i
            preset.name = futureadd_preset_name(UInt32(i)).map { String(cString: $0) } ?? "Preset \(i + 1)"
            return preset
        }
    }

    private func loadFactoryPreset(_ number: Int) -> Bool {
        guard let ctx = rustContext, let cb = g_callbacks, number < Int(futureadd_preset_count()) else { return false }
        var id: UInt32 = 0
        var value: Double = 0
        var k: UInt32 = 0
        while futureadd_preset_value(UInt32(number), k, &id, &value) {
            cb.pointee.param_set_value(ctx, id, value)
            k += 1
        }
        return k > 0
    }

    public override var factoryPresets: [AUAudioUnitPreset]? {
        _factoryPresets.isEmpty ? nil : _factoryPresets
    }

    public override var currentPreset: AUAudioUnitPreset? {
        get { _currentPreset }
        set {
            _currentPreset = newValue
            guard let preset = newValue, preset.number >= 0 else { return }
            if loadFactoryPreset(preset.number) { syncParametersFromRust() }
        }
    }

    // MARK: - State Persistence

    public override var fullState: [String: Any]? {
        get {
            var state = super.fullState ?? [:]
            guard let ctx = rustContext, let cb = g_callbacks else { return state }
            var dataPtr: UnsafeMutablePointer<UInt8>?
            var dataLen: UInt32 = 0
            cb.pointee.state_save(ctx, &dataPtr, &dataLen)
            if let ptr = dataPtr, dataLen > 0 {
                state["truce_state"] = Data(bytes: ptr, count: Int(dataLen))
                cb.pointee.state_free(ptr, dataLen)
            }
            return state
        }
        set {
            super.fullState = newValue
            guard let data = newValue?["truce_state"] as? Data,
                  let ctx = rustContext, let cb = g_callbacks else { return }
            data.withUnsafeBytes { raw in
                if let base = raw.bindMemory(to: UInt8.self).baseAddress {
                    cb.pointee.state_load(ctx, base, UInt32(data.count))
                }
            }
            syncParametersFromRust()
        }
    }

    // MARK: - Render Lifecycle

    public override func allocateRenderResources() throws {
        try super.allocateRenderResources()
        let inFormat = _inputBusses[0].format
        let outFormat = _outputBusses[0].format
        sampleRate = outFormat.sampleRate > 0 ? outFormat.sampleRate : 48_000.0
        let maxFrames = max(Int(maximumFramesToRender), 512)

        if maxFrames > renderState.scratch.maxFrames {
            renderState.scratch = RenderScratch(maxFrames: maxFrames)
        }
        renderState.maxInCh = Int(inFormat.channelCount)
        renderState.maxOutCh = Int(outFormat.channelCount)
        renderState.musicalContext = self.musicalContextBlock
        renderState.transportState = self.transportStateBlock

        if let ctx = rustContext, let cb = g_callbacks {
            cb.pointee.reset(ctx, sampleRate, UInt32(maxFrames))
        }
    }

    public override func deallocateRenderResources() {
        renderState.musicalContext = nil
        renderState.transportState = nil
        super.deallocateRenderResources()
    }

    public override var internalRenderBlock: AUInternalRenderBlock {
        // Capture only raw pointers and the long-lived `renderState` object — zero
        // allocations on the audio thread, and safe even when a host caches this
        // block BEFORE calling `allocateRenderResources()`.
        guard let ctx = rustContext, let cb = g_callbacks,
              let processFn = cb.pointee.process else {
            return { _, _, _, _, _, _, _ in kAudioUnitErr_Uninitialized }
        }
        let state = self.renderState

        return { actionFlags, timestamp, frameCount, _, outputData, realtimeEventListHead, pullInputBlock in
            let sc = state.scratch
            let nFrames = Int(frameCount)
            if nFrames <= 0 || nFrames > sc.maxFrames {
                return kAudioUnitErr_TooManyFramesToProcess
            }

            let nIn = max(1, min(state.maxInCh, sc.maxChannels))
            let byteSize = UInt32(nFrames * MemoryLayout<Float>.size)

            // Pull input audio into preallocated non-interleaved scratch buffers.
            if let pull = pullInputBlock {
                sc.inputABL.unsafeMutablePointer.pointee.mNumberBuffers = UInt32(nIn)
                for ch in 0..<nIn {
                    sc.inputABL[ch].mNumberChannels = 1
                    sc.inputABL[ch].mDataByteSize = byteSize
                    sc.inputABL[ch].mData = UnsafeMutableRawPointer(sc.inData[ch])
                }
                var pullFlags = AudioUnitRenderActionFlags()
                let err = pull(&pullFlags, timestamp, frameCount, 0, sc.inputABL.unsafeMutablePointer)
                if err != noErr {
                    for ch in 0..<nIn {
                        sc.inData[ch].update(repeating: 0, count: nFrames)
                    }
                } else {
                    sc.adoptPulled(channels: nIn, frames: nFrames)
                }
            } else {
                for ch in 0..<nIn {
                    sc.inData[ch].update(repeating: 0, count: nFrames)
                }
            }

            // Prepare output channel pointers (supply our own preallocated buffer if host passed mData == nil).
            let outABL = UnsafeMutableAudioBufferListPointer(outputData)
            let nOut = max(1, min(outABL.count, min(state.maxOutCh, sc.maxChannels)))
            for ch in 0..<nOut {
                outABL[ch].mDataByteSize = byteSize
                if let mData = outABL[ch].mData {
                    sc.outPtrs[ch] = mData.assumingMemoryBound(to: Float.self)
                } else {
                    outABL[ch].mData = UnsafeMutableRawPointer(sc.outData[ch])
                    sc.outPtrs[ch] = sc.outData[ch]
                }
            }

            // Buffers beyond the channels we render must not leave with stale memory.
            for ch in nOut..<max(nOut, outABL.count) {
                if let extra = outABL[ch].mData { memset(extra, 0, Int(outABL[ch].mDataByteSize)) }
            }

            // Clean hardware-style bypass passthrough when host sets shouldBypassEffect.
            if state.bypassed {
                for ch in 0..<nOut {
                    let src = sc.inData[min(ch, nIn - 1)]
                    if let dst = sc.outPtrs[ch] {
                        dst.update(from: src, count: nFrames)
                    }
                }
                state.renderBlockCount &+= 1
                return noErr
            }

            // Collect sample-accurate parameter automation and MIDI events.
            var paramCount: UInt32 = 0
            var midiCount: UInt32 = 0
            var evPtr = realtimeEventListHead
            // Int64(NaN) traps: only trust a sample time the host marked valid.
            let stamp = timestamp.pointee
            let blockStart = stamp.mFlags.contains(.sampleTimeValid) && stamp.mSampleTime.isFinite
                ? Int64(stamp.mSampleTime) : 0
            while let ev = evPtr {
                let evType = ev.pointee.head.eventType
                if (evType == .parameter || evType == .parameterRamp), Int(paramCount) < sc.maxParamEvents {
                    let pe = ev.pointee.parameter
                    let offset = max(0, min(nFrames - 1, Int(pe.eventSampleTime - blockStart)))
                    sc.paramEvents[Int(paramCount)] = AuParamEvent(
                        sample_offset: UInt32(offset),
                        param_id: UInt32(pe.parameterAddress),
                        value: pe.value
                    )
                    paramCount += 1
                } else if evType == .MIDI, Int(midiCount) < sc.maxMidiEvents {
                    let me = ev.pointee.MIDI
                    if me.length >= 2 {
                        let offset = max(0, min(nFrames - 1, Int(me.eventSampleTime - blockStart)))
                        sc.midiEvents[Int(midiCount)] = AuMidiEvent(
                            sample_offset: UInt32(offset),
                            status: me.data.0,
                            data1: me.data.1,
                            data2: me.length >= 3 ? me.data.2 : 0,
                            port: me.cable
                        )
                        midiCount += 1
                    }
                } else if evType == .midiEventList, Int(midiCount) < sc.maxMidiEvents {
                    let mel = ev.pointee.MIDIEventsList
                    let offset = max(0, min(nFrames - 1, Int(mel.eventSampleTime - blockStart)))
                    var ctx = MidiVisitorContext(
                        buf: sc.midiEvents,
                        count: midiCount,
                        cap: UInt32(sc.maxMidiEvents),
                        offset: UInt32(offset),
                        cable: mel.cable
                    )
                    if let listPtr = UnsafePointer(ev).pointer(to: \.MIDIEventsList.eventList) {
                        withUnsafeMutablePointer(to: &ctx) { ctxPtr in
                            MIDIEventListForEachEvent(listPtr, auMidiVisitor, ctxPtr)
                        }
                    }
                    midiCount = ctx.count
                }
                evPtr = UnsafePointer(ev.pointee.head.next)
            }

            // Fill host transport snapshot (tempo, bar phase, playing state).
            var transport = AuTransportSnapshot()
            if let mc = state.musicalContext {
                var tempo: Double = 0
                var num: Double = 0
                var den: Int = 0
                var beat: Double = 0
                var barBeat: Double = 0
                if mc(&tempo, &num, &den, &beat, nil, &barBeat) {
                    transport.valid = 1
                    transport.tempo = tempo
                    transport.time_sig_num = Int32(num)
                    transport.time_sig_den = Int32(den)
                    transport.position_beats = beat
                    transport.bar_start_beats = barBeat
                }
            }
            if let ts = state.transportState {
                var flags = AUHostTransportStateFlags()
                var samplePos: Double = 0
                var cycleStart: Double = 0
                var cycleEnd: Double = 0
                if ts(&flags, &samplePos, &cycleStart, &cycleEnd) {
                    transport.valid = 1
                    transport.playing = flags.contains(.moving) ? 1 : 0
                    transport.recording = flags.contains(.recording) ? 1 : 0
                    transport.loop_active = flags.contains(.cycling) ? 1 : 0
                    transport.position_samples = samplePos
                    transport.loop_start_beats = cycleStart
                    transport.loop_end_beats = cycleEnd
                }
            }

            let hasTransport = transport.valid != 0
            withUnsafePointer(to: &transport) { transportPtr in
                processFn(
                    ctx,
                    sc.inConstPtrs,
                    sc.outPtrs,
                    UInt32(nIn),
                    UInt32(nOut),
                    frameCount,
                    sc.midiEvents, midiCount,
                    nil, 0,
                    sc.paramEvents, paramCount,
                    hasTransport ? transportPtr : nil
                )
            }

            state.renderBlockCount &+= 1
            return noErr
        }
    }
}
