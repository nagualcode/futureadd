import AppKit
import AudioToolbox
import AVFoundation
import CoreMIDI
import SwiftUI

private final class StandaloneMidiForwarder: @unchecked Sendable {
    var scheduleBlock: AUScheduleMIDIEventBlock?
}

private func standaloneMidiVisitor(ctx: UnsafeMutableRawPointer?, _: MIDITimeStamp, msg: MIDIUniversalMessage) {
    guard let ctx else { return }
    let forwarder = Unmanaged<StandaloneMidiForwarder>.fromOpaque(ctx).takeUnretainedValue()
    guard let schedule = forwarder.scheduleBlock else { return }

    let status: UInt8
    let d1: UInt8
    let d2: UInt8
    let len: Int
    switch msg.type {
    case .channelVoice1:
        let cv = msg.channelVoice1
        switch cv.status {
        case .controlChange:
            status = 0xB0 | (cv.channel & 0x0F)
            d1 = cv.controlChange.index & 0x7F
            d2 = cv.controlChange.data & 0x7F
            len = 3
        case .programChange:
            status = 0xC0 | (cv.channel & 0x0F)
            d1 = cv.program & 0x7F
            d2 = 0
            len = 2
        default:
            return
        }
    case .channelVoice2:
        let cv = msg.channelVoice2
        switch cv.status {
        case .controlChange:
            status = 0xB0 | (cv.channel & 0x0F)
            d1 = cv.controlChange.index & 0x7F
            d2 = UInt8((cv.controlChange.data >> 25) & 0x7F)
            len = 3
        case .programChange:
            status = 0xC0 | (cv.channel & 0x0F)
            d1 = cv.programChange.program & 0x7F
            d2 = 0
            len = 2
        default:
            return
        }
    default:
        return
    }
    var bytes: (UInt8, UInt8, UInt8) = (status, d1, d2)
    withUnsafeBytes(of: &bytes) { raw in
        if let p = raw.baseAddress?.assumingMemoryBound(to: UInt8.self) {
            schedule(AUEventSampleTimeImmediate, 0, len, p)
        }
    }
}

// MARK: - Standalone Audio Engine (hosts FutureAddAudioUnit in-process)

/// Which device the Standalone uses for one direction. Persisted by UID so a
/// chosen interface comes back when it is plugged in again.
enum DeviceChoice: Hashable {
    case systemDefault
    case none
    case device(String)

    init(stored: String?) {
        switch stored {
        case nil, "default": self = .systemDefault
        case "none": self = .none
        case let s?: self = s.hasPrefix("uid:") ? .device(String(s.dropFirst(4))) : .systemDefault
        }
    }

    var stored: String {
        switch self {
        case .systemDefault: "default"
        case .none: "none"
        case .device(let uid): "uid:" + uid
        }
    }
}

@MainActor
final class FutureAddStandaloneHost: ObservableObject {
    @Published var audioUnit: FutureAddAudioUnit?
    @Published var factoryPresets: [AUAudioUnitPreset] = []
    @Published var currentPresetNumber: Int?
    @Published var currentPresetName: String?
    @Published var startupError: String?
    /// Channels of the input to play from: `left << 8 | right`, counted from 0.
    @Published var route: UInt32 = 0 {
        didSet {
            io.route = route
            UserDefaults.standard.set(Int(route), forKey: "inputRoute")
        }
    }
    /// Muted by the app, not by the player: only that is undone by itself.
    private var autoMuted = false

    @Published private(set) var devices: [AudioDevice] = []
    @Published private(set) var activeInput: AudioDevice?
    @Published private(set) var activeOutput: AudioDevice?
    /// Why the input is not what the user might expect (shown in the Audio menu).
    @Published private(set) var inputNote: String?
    @Published var inputChoice: DeviceChoice {
        didSet {
            UserDefaults.standard.set(inputChoice.stored, forKey: "audioInput")
            scheduleRebuild()
        }
    }
    @Published var outputChoice: DeviceChoice {
        didSet {
            UserDefaults.standard.set(outputChoice.stored, forKey: "audioOutput")
            scheduleRebuild()
        }
    }

    var windowTitle: String {
        currentPresetName.map { "FutureAdd — \($0)" } ?? "FutureAdd"
    }

    /// Every channel by itself, then every pair.
    var routes: [(UInt32, String)] {
        let n = UInt32(min(max(activeInput?.inputChannels ?? 1, 1), 16))
        let mono = (0..<n).map { ($0 << 8 | $0, "\($0 + 1), to both sides") }
        let pairs = stride(from: UInt32(0), to: n - n % 2, by: 2).map { ($0 << 8 | ($0 + 1), "\($0 + 1) + \($0 + 2), stereo") }
        return mono + pairs
    }

    /// Factory presets grouped by the category folder they ship in.
    var presetGroups: [(category: String, presets: [AUAudioUnitPreset])] {
        var order: [String] = []
        var groups: [String: [AUAudioUnitPreset]] = [:]
        for p in factoryPresets {
            let cat = p.name.split(separator: "/", maxSplits: 1).count == 2 ? String(p.name.split(separator: "/")[0]) : ""
            if groups[cat] == nil { order.append(cat) }
            groups[cat, default: []].append(p)
        }
        return order.map { ($0, groups[$0]!) }
    }

    private let io = FutureAddIO()
    private var rebuildPending = false
    private var rebuilds = 0
    private let midiForwarder = StandaloneMidiForwarder()
    private var midiClient = MIDIClientRef()
    private var midiInputPort = MIDIPortRef()

    init() {
        inputChoice = DeviceChoice(stored: UserDefaults.standard.string(forKey: "audioInput"))
        outputChoice = DeviceChoice(stored: UserDefaults.standard.string(forKey: "audioOutput"))
        futureadd_set_top_inset(28)
        // One guitar in the first socket, to both sides, until told otherwise.
        route = UInt32(UserDefaults.standard.object(forKey: "inputRoute") as? Int ?? 0)
        io.route = route
        devices = AudioDevices.all().filter { !$0.uid.hasPrefix("com.jardimsonoro.futureadd.io") }
        // Silent from the first sample if the way in is the microphone next to the
        // loudspeaker: it would howl, and here an octave higher.
        guardAgainstHowl(input: resolveInput(), output: resolveOutput())
        io.onDeviceChange = { [weak self] in
            Task { @MainActor in self?.scheduleRebuild() }
        }
        AudioDevices.observeChanges { [weak self] in
            Task { @MainActor in
                guard let self else { return }
                self.devices = AudioDevices.all().filter { !$0.uid.hasPrefix("com.jardimsonoro.futureadd.io") }
                // Our own private aggregate also posts this notification:
                // reopen only when the devices we would pick actually changed.
                if self.resolveOutput()?.uid != self.activeOutput?.uid || self.resolveInput()?.uid != self.activeInput?.uid {
                    self.scheduleRebuild()
                }
            }
        }
        setupAudioUnit()
        // `FUTUREADD_DEBUG=1 FutureAdd.app/Contents/MacOS/FutureAdd`: one status line a second.
        if ProcessInfo.processInfo.environment["FUTUREADD_DEBUG"] != nil {
            Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
                Task { @MainActor in
                    guard let self else { return }
                    let line = "[futureadd] rebuilds=\(self.rebuilds) running=\(self.io.isRunning) blocks=\(self.audioUnit?.renderedBlockCount ?? 0) "
                        + "in=\(self.activeInput?.name ?? "none") out=\(self.activeOutput?.name ?? "none") "
                        + "rate=\(self.io.sampleRate) inPeak=\(self.io.takeInputPeak()) note=\(self.inputNote ?? "-")\n"
                    FileHandle.standardError.write(Data(line.utf8))
                }
            }
        }
    }

    private func setupAudioUnit() {
        // A dedicated in-process subtype so the Standalone never collides with
        // an installed AUv2 FutureAdd.component ("FtAd") on the same Mac.
        let standaloneDesc = AudioComponentDescription(
            componentType: kAudioUnitType_Effect,
            componentSubType: fourCC("FtAS"),
            componentManufacturer: fourCC("JdSn"),
            componentFlags: 0,
            componentFlagsMask: 0
        )

        // Built directly, not through AVAudioUnit.instantiate: inside the App Sandbox the
        // component registrar refuses an in-process subclass (OSStatus -3000), and the
        // host only needs the AUAudioUnit itself (FutureAddIO calls its render block).
        do {
            let futureaddAU = try FutureAddAudioUnit(componentDescription: standaloneDesc, options: [])
            self.audioUnit = futureaddAU
            self.factoryPresets = futureaddAU.factoryPresets ?? []
            self.midiForwarder.scheduleBlock = futureaddAU.scheduleMIDIEventBlock
            self.rebuildGraph()
            self.setupCoreMIDI()
        } catch {
            self.startupError = "Audio Unit init failed: \(error.localizedDescription)"
        }
    }

    private func setupCoreMIDI() {
        let forwarder = midiForwarder
        let ctxPtr = Unmanaged.passUnretained(forwarder).toOpaque()
        let status = MIDIClientCreateWithBlock("com.jardimsonoro.futureadd.midi" as CFString, &midiClient) { [weak self] notification in
            if notification.pointee.messageID == .msgObjectAdded || notification.pointee.messageID == .msgSetupChanged {
                Task { @MainActor [weak self] in
                    self?.connectAllMIDISources()
                }
            }
        }
        guard status == noErr else { return }
        let portStatus = MIDIInputPortCreateWithProtocol(
            midiClient,
            "FutureAdd Input" as CFString,
            ._1_0,
            &midiInputPort
        ) { evtList, _ in
            MIDIEventListForEachEvent(evtList, standaloneMidiVisitor, ctxPtr)
        }
        if portStatus == noErr {
            connectAllMIDISources()
        }
    }

    private func connectAllMIDISources() {
        guard midiInputPort != 0 else { return }
        for i in 0..<MIDIGetNumberOfSources() {
            let src = MIDIGetSource(i)
            if src != 0 {
                MIDIPortConnectSource(midiInputPort, src, nil)
            }
        }
    }

    // MARK: Devices and graph

    /// The input to open. A Bluetooth headset microphone is never opened
    /// unless the user picks it by name: opening it flips the headset into
    /// its call profile (8 kHz mono, for input AND output).
    private func resolveInput() -> AudioDevice? {
        inputNote = nil
        switch inputChoice {
        case .none:
            return nil
        case .device(let uid):
            if let d = devices.first(where: { $0.uid == uid && $0.inputChannels > 0 }) { return d }
            inputNote = "Chosen input not connected, using the system default"
            fallthrough
        case .systemDefault:
            guard let id = AudioDevices.defaultDevice(input: true), let d = AudioDevices.device(for: id), d.inputChannels > 0 else {
                return nil
            }
            if d.isBluetooth {
                inputNote = "\(d.name) mic skipped: it would drop the headset to 8 kHz. Pick it below to use it anyway."
                return nil
            }
            return d
        }
    }

    private func resolveOutput() -> AudioDevice? {
        if case .device(let uid) = outputChoice,
           let d = devices.first(where: { $0.uid == uid && $0.outputChannels > 0 }) {
            return d
        }
        return AudioDevices.defaultDevice(input: false).flatMap(AudioDevices.device(for:))
    }

    /// Coalesces bursts of device / configuration notifications into one rebuild.
    private func scheduleRebuild() {
        guard audioUnit != nil, !rebuildPending else { return }
        rebuildPending = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
            guard let self else { return }
            self.rebuildPending = false
            self.rebuildGraph()
        }
    }

    /// (Re)opens the chosen devices and starts FutureAdd on them.
    private func rebuildGraph() {
        guard let au = audioUnit else { return }
        rebuilds += 1
        io.stop()
        guard let output = resolveOutput() else {
            activeOutput = nil
            activeInput = nil
            return
        }
        let input = resolveInput()
        guardAgainstHowl(input: input, output: output)
        do {
            try io.start(au: au, output: output, input: input)
            activeOutput = output
            activeInput = input
        } catch {
            // Output only, so it still opens if the input refuses to open.
            if let input {
                inputNote = "\(input.name) could not be opened"
                do {
                    try io.start(au: au, output: output, input: nil)
                    activeOutput = output
                    activeInput = nil
                    return
                } catch {}
            }
            activeOutput = nil
            activeInput = nil
            NSLog("FutureAdd: audio failed to start: \(error.localizedDescription)")
        }
    }

    private func guardAgainstHowl(input: AudioDevice?, output: AudioDevice?) {
        let risky = (input?.isBuiltIn ?? false) && (output?.isBuiltIn ?? false)
        if risky, !autoMuted {
            autoMuted = true
            futureadd_set_muted(true)
        } else if !risky, autoMuted {
            autoMuted = false
            futureadd_set_muted(false)
        }
    }

    // MARK: Presets

    func selectPreset(_ preset: AUAudioUnitPreset) {
        guard let au = audioUnit else { return }
        au.currentPreset = preset
        currentPresetNumber = preset.number
        if let slash = preset.name.lastIndex(of: "/") {
            currentPresetName = String(preset.name[preset.name.index(after: slash)...])
        } else {
            currentPresetName = preset.name
        }
    }

    /// Steps through the presets in menu order (for a foot on the keyboard mid-set).
    func stepPreset(_ delta: Int) {
        let flat = presetGroups.flatMap(\.presets)
        guard !flat.isEmpty else { return }
        let here = flat.firstIndex { $0.number == currentPresetNumber } ?? (delta > 0 ? -1 : 0)
        selectPreset(flat[(here + delta + flat.count) % flat.count])
    }

    func resetToDefault() {
        guard let au = audioUnit, let tree = au.parameterTree else { return }
        if let descs = g_param_descriptors {
            var defaultsByAddr: [AUParameterAddress: AUValue] = [:]
            for i in 0..<Int(g_num_params) {
                let d = descs[i]
                defaultsByAddr[AUParameterAddress(d.id)] = AUValue(d.default_value)
            }
            for param in tree.allParameters {
                if let def = defaultsByAddr[param.address] {
                    param.value = def
                }
            }
        }
        currentPresetNumber = nil
        currentPresetName = nil
    }
}

// MARK: - SwiftUI Bridge for FutureAddAUViewController

struct FutureAddEditorContainer: NSViewControllerRepresentable {
    let audioUnit: FutureAddAudioUnit

    func makeNSViewController(context: Context) -> FutureAddAUViewController {
        FutureAddAUViewController(audioUnit: audioUnit)
    }

    func updateNSViewController(_ nsViewController: FutureAddAUViewController, context: Context) {}
}

// MARK: - A window with no title bar of its own

private struct WindowChromeConfigurator: NSViewRepresentable {
    let title: String

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async {
            configure(view.window)
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        DispatchQueue.main.async {
            configure(nsView.window)
        }
    }

    private func configure(_ window: NSWindow?) {
        guard let window else { return }
        window.titleVisibility = .hidden
        window.title = title
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        window.toolbar = nil
        window.styleMask.insert(.fullSizeContentView)
        window.backgroundColor = NSColor(srgbRed: 6.0 / 255.0, green: 7.0 / 255.0, blue: 12.0 / 255.0, alpha: 1.0)
        window.isOpaque = true
    }
}

// MARK: - The wall, up to the edges of the window

struct FutureAddContentView: View {
    @ObservedObject var host: FutureAddStandaloneHost

    var body: some View {
        ZStack(alignment: .top) {
            if let au = host.audioUnit {
                FutureAddEditorContainer(audioUnit: au)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .ignoresSafeArea()
            } else if let err = host.startupError {
                Text(err)
                    .font(.system(size: 13, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding()
            } else {
                ProgressView()
                    .tint(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .navigationTitle(host.windowTitle)
        .background(WindowChromeConfigurator(title: host.windowTitle))
        .frame(minWidth: 480, minHeight: 408)
    }
}

// MARK: - App Entry Point (Menu Bar: About, View, Audio, Presets)

final class FutureAddAppDelegate: NSObject, NSApplicationDelegate {
    /// The red button closes the window, and the window is the whole app.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

@main
struct FutureAddApp: App {
    @NSApplicationDelegateAdaptor(FutureAddAppDelegate.self) private var appDelegate
    @StateObject private var host = FutureAddStandaloneHost()

    var body: some Scene {
        Window("FutureAdd", id: "wall") {
            FutureAddContentView(host: host)
        }
        .defaultSize(width: 1180, height: 768)
        .commands {
            CommandGroup(replacing: .newItem) {}
            CommandMenu("Audio") {
                Picker("Input", selection: $host.inputChoice) {
                    Text(defaultLabel(input: true)).tag(DeviceChoice.systemDefault)
                    Text("None (output only)").tag(DeviceChoice.none)
                    Divider()
                    ForEach(host.devices.filter { $0.inputChannels > 0 }) { d in
                        Text(d.isBluetooth ? "\(d.name)  (Bluetooth, 8 kHz)" : d.name).tag(DeviceChoice.device(d.uid))
                    }
                }
                Picker("Output", selection: $host.outputChoice) {
                    Text(defaultLabel(input: false)).tag(DeviceChoice.systemDefault)
                    Divider()
                    ForEach(host.devices.filter { $0.outputChannels > 0 }) { d in
                        Text(d.name).tag(DeviceChoice.device(d.uid))
                    }
                }
                Picker("Channels", selection: $host.route) {
                    ForEach(host.routes, id: \.0) { r in Text(r.1).tag(r.0) }
                }
                Divider()
                Text("In: \(host.activeInput?.name ?? "none")  ·  Out: \(host.activeOutput?.name ?? "none")")
                if let note = host.inputNote {
                    Text(note)
                }
            }
            CommandMenu("Presets") {
                if host.factoryPresets.isEmpty {
                    Text("No Factory Presets")
                } else {
                    Button("Next Preset") { host.stepPreset(1) }
                        .keyboardShortcut("]", modifiers: .command)
                    Button("Previous Preset") { host.stepPreset(-1) }
                        .keyboardShortcut("[", modifiers: .command)
                    Divider()
                    ForEach(host.presetGroups, id: \.category) { group in
                        if group.category.isEmpty {
                            presetButtons(group.presets)
                        } else {
                            Menu(group.category) { presetButtons(group.presets) }
                        }
                    }
                    Divider()
                    Button("Reset to Default") { host.resetToDefault() }
                }
            }
        }
    }

    private func defaultLabel(input: Bool) -> String {
        let name = AudioDevices.defaultDevice(input: input).flatMap(AudioDevices.device(for:))?.name
        return "System Default" + (name.map { " (\($0))" } ?? "")
    }

    @ViewBuilder
    private func presetButtons(_ presets: [AUAudioUnitPreset]) -> some View {
        ForEach(presets, id: \.number) { preset in
            let name = preset.name.split(separator: "/").last.map(String.init) ?? preset.name
            Button {
                host.selectPreset(preset)
            } label: {
                if host.currentPresetNumber == preset.number {
                    Label(name, systemImage: "checkmark")
                } else {
                    Text(name)
                }
            }
        }
    }
}
