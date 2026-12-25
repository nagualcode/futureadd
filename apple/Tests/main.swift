// A host with no window. `host in` builds the audio unit in this process and
// feeds it as an awkward host would; `host out` asks macOS for the installed
// extension and runs it in a process of its own, as every DAW does.
import AudioToolbox
import AVFoundation
import Foundation

func fail(_ s: String) -> Never { print("FAIL: \(s)"); exit(1) }
func code(_ s: String) -> OSType { s.utf8.reduce(0) { ($0 << 8) | OSType($1) } }
let rate = 48_000.0
let late = 0 // samples the engine reports

/// Switched off, so that what comes out is what went in.
func wire(_ au: AUAudioUnit) {
    guard let tree = au.parameterTree else { fail("no parameters") }
    print("parameters:", tree.allParameters.count, "| presets:", au.factoryPresets?.count ?? 0, "| latency:", au.latency * rate)
    if tree.allParameters.count != 34 { fail("thirty-four parameters expected") }
    if (au.factoryPresets?.count ?? 0) != 60 { fail("sixty presets expected") }
    if au.latency != 0 { fail("nothing here is late") }
    guard let p = tree.allParameters.first(where: { $0.displayName == "On" }) else { fail("no switch") }
    p.value = 0
}

/// How much of a frequency there is, in radians a sample.
func much(_ x: [Float], _ w: Double) -> Double {
    var (a, b) = (0.0, 0.0)
    for (i, v) in x.enumerated() { a += Double(v) * cos(w * Double(i)); b += Double(v) * sin(w * Double(i)) }
    return 2 * (a * a + b * b).squareRoot() / Double(max(x.count, 1))
}

func tone(_ i: Int) -> Float { Float(0.2 * sin(Double(i) * 0.05) + 0.1 * sin(Double(i) * 0.31)) }

#if INSIDE
func inside() {
    let desc = futureAddComponentDescription
    for (channels, swapped) in [(2, false), (2, true), (1, false), (1, true)] {
        guard let au = try? FutureAddAudioUnit(componentDescription: desc, options: []) else { fail("init") }
        let fmt = AVAudioFormat(standardFormatWithSampleRate: rate, channels: AVAudioChannelCount(channels))!
        try! au.inputBusses[0].setFormat(fmt)
        try! au.outputBusses[0].setFormat(fmt)
        au.maximumFramesToRender = 512
        try! au.allocateRenderResources()
        wire(au)
        let render = au.renderBlock
        // The host's own memory: some hosts hand this over instead of filling ours.
        let own = (0..<2).map { _ in UnsafeMutablePointer<Float>.allocate(capacity: 512) }
        let out = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 512)!
        out.frameLength = 512
        var at = 0
        var worst: Float = 0
        for block in 0..<200 {
            var ts = AudioTimeStamp()
            ts.mSampleTime = Double(at)
            ts.mFlags = .sampleTimeValid
            var flags = AudioUnitRenderActionFlags()
            let start = at
            let status = render(&flags, &ts, 512, 0, out.mutableAudioBufferList) { _, _, n, _, abl in
                let list = UnsafeMutableAudioBufferListPointer(abl)
                for ch in 0..<list.count {
                    if swapped { list[ch].mData = UnsafeMutableRawPointer(own[ch]) }
                    let d = list[ch].mData!.assumingMemoryBound(to: Float.self)
                    for i in 0..<Int(n) { d[i] = tone(start + i) }
                }
                return noErr
            }
            if status != noErr { fail("render \(status)") }
            if block > 60 {
                for ch in 0..<channels {
                    for i in 0..<512 { worst = max(worst, abs(out.floatChannelData![ch][i] - tone(at + i - late))) }
                }
            }
            at += 512
        }
        print("in process, \(channels) ch, host \(swapped ? "swaps" : "fills") the buffers: worst error", worst)
        if worst > 1e-4 { fail("not a wire") }

        // State goes out and comes back.
        au.currentPreset = au.factoryPresets![40]
        let state = au.fullState
        guard let other = try? FutureAddAudioUnit(componentDescription: desc, options: []) else { fail("init") }
        other.fullState = state
        let before: [AUParameter] = au.parameterTree!.allParameters
        let after: [AUParameter] = other.parameterTree!.allParameters
        for k in 0..<before.count {
            let x: Float = before[k].value
            let y: Float = after[k].value
            let slack: Float = 0.001 * max(1, abs(x))
            if abs(x - y) > slack { fail("\(before[k].displayName) did not survive: \(x) became \(y)") }
        }
    }
    print("state survives")
}
#endif

func outside() {
    let desc = AudioComponentDescription(componentType: code("aufx"), componentSubType: code("FtAd"), componentManufacturer: code("JdSn"), componentFlags: 0, componentFlagsMask: 0)
    var node: AVAudioUnit?
    AVAudioUnit.instantiate(with: desc, options: [.loadOutOfProcess]) { u, e in
        if let e { fail("instantiate: \(e)") }
        node = u
    }
    let t0 = Date()
    while node == nil {
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        if Date().timeIntervalSince(t0) > 40 { fail("nobody answered") }
    }
    let unit = node!
    print("out of process:", unit.auAudioUnit.isLoadedInProcess ? "NO, in process" : "yes", unit.auAudioUnit.audioUnitName ?? "?")
    func play(_ setUp: (AUAudioUnit) -> Void) -> (Float, Float, [Float]) {
        let fmt = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2)!
        let engine = AVAudioEngine(), player = AVAudioPlayerNode()
        engine.attach(player)
        engine.attach(unit)
        engine.connect(player, to: unit, format: fmt)
        engine.connect(unit, to: engine.mainMixerNode, format: fmt)
        try! engine.enableManualRenderingMode(.offline, format: fmt, maximumFrameCount: 512)
        setUp(unit.auAudioUnit)
        RunLoop.main.run(until: Date().addingTimeInterval(0.3))
        try! engine.start()
        let n = 96_000
        let x = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: AVAudioFrameCount(n))!
        x.frameLength = AVAudioFrameCount(n)
        for ch in 0..<2 { for i in 0..<n { x.floatChannelData![ch][i] = tone(i) } }
        player.scheduleBuffer(x, at: nil)
        player.play()
        let out = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 512)!
        var (a, b, k): (Float, Float, Float) = (0, 0, 0)
        var heard: [Float] = []
        while engine.manualRenderingSampleTime < 90_000 {
            guard (try? engine.renderOffline(512, to: out)) == .success else { fail("render") }
            if engine.manualRenderingSampleTime > 48_000 {
                for i in 0..<Int(out.frameLength) { let v = out.floatChannelData![0][i]; a += v * v; k += 1; heard.append(v) }
            }
        }
        for i in 48_000..<90_000 { b += tone(i) * tone(i) }
        engine.stop()
        engine.detach(unit)
        return ((a / k).squareRoot(), (b / 42_000).squareRoot(), heard)
    }
    let (o, i, _) = play(wire)
    print("out of process, as a wire: in", i, "out", o)
    if abs(o / i - 1) > 0.02 { fail("the wire is broken") }
    // The first preset is an octave up: 0.05 radians a sample become 0.1.
    let (_, _, up) = play { $0.currentPreset = $0.factoryPresets![0] }
    let (was, now) = (much(up, 0.05), much(up, 0.1))
    print("an octave up: \(was) left where it was, \(now) an octave higher")
    if !(now > 0.1 && now > 10 * was) { fail("that is not an octave") }
    let (p, _, _) = play { $0.currentPreset = $0.factoryPresets![25] }
    print("out of process, preset \(unit.auAudioUnit.currentPreset?.name ?? "?"):", p)
    if !(p > 0.01 && p < 1) { fail("the preset does not sound") }
}

switch CommandLine.arguments.dropFirst().first {
#if INSIDE
case "in": inside()
#endif
case "out": outside()
default: fail("in or out")
}
print("OK")
