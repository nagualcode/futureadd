import AudioToolbox
import CoreAudioKit

import AppKit

/// Host view that forwards bounds changes to the Rust `truce-egui` editor.
final class FutureAddHostView: NSView {
    var onLayout: ((CGSize) -> Void)?

    override func isAccessibilityElement() -> Bool { false }
    override func accessibilityRole() -> NSAccessibility.Role? { .group }
    override func accessibilityLabel() -> String? { "FutureAdd" }

    override func layout() {
        super.layout()
        onLayout?(bounds.size)
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        onLayout?(newSize)
    }
}

/// The corner a DAW's plug-in window is dragged by. It lies over the grip the editor draws and
/// turns the drag into a new `preferredContentSize`, which the host follows. Mouse deltas are
/// summed rather than positions read, so it works however the host anchors the window.
final class FutureAddResizeGrip: NSView {
    var onResize: ((NSSize) -> Void)?
    var currentSize: () -> NSSize = { .zero }
    private var start = NSSize.zero
    private var moved = CGVector.zero

    static let side: CGFloat = 22
    static let minSize = NSSize(width: 480, height: 380)

    override func resetCursorRects() {
        if #available(macOS 15.0, *) {
            addCursorRect(bounds, cursor: NSCursor.frameResize(position: .bottomRight, directions: .all))
        } else {
            addCursorRect(bounds, cursor: .crosshair)
        }
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) {
        start = currentSize()
        moved = .zero
    }

    override func mouseDragged(with event: NSEvent) {
        moved.dx += event.deltaX
        moved.dy += event.deltaY // positive is downward
        let size = NSSize(width: max(Self.minSize.width, (start.width + moved.dx).rounded()),
                          height: max(Self.minSize.height, (start.height + moved.dy).rounded()))
        onResize?(size)
    }
}

/// AUv3 view controller + factory shared by the macOS Standalone app and `FutureAddAUv3.appex`.
@objc(FutureAddAUViewController)
public final class FutureAddAUViewController: AUViewController, AUAudioUnitFactory {
    private var audioUnit: FutureAddAudioUnit?
    private var editorOpen = false
    private var lastReportedSize: (UInt32, UInt32) = (0, 0)
    private var paramSyncTimer: Timer?
    private var grip: FutureAddResizeGrip?

    /// Inside a DAW the host owns the window; the standalone app's window resizes by itself.
    private var isPlugInExtension: Bool { Bundle.main.bundlePath.hasSuffix(".appex") }

    public override init(nibName nibNameOrNil: NSNib.Name?, bundle nibBundleOrNil: Bundle?) {
        super.init(nibName: nibNameOrNil, bundle: nibBundleOrNil)
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
    }

    public convenience init(audioUnit: FutureAddAudioUnit) {
        self.init(nibName: nil, bundle: nil)
        self.audioUnit = audioUnit
    }

    public func createAudioUnit(with componentDescription: AudioComponentDescription) throws -> AUAudioUnit {
        let au = try FutureAddAudioUnit(componentDescription: componentDescription, options: [])
        self.audioUnit = au
        DispatchQueue.main.async { [weak self] in
            self?.openEditorIfReady()
        }
        return au
    }

    public override func loadView() {
        let host = FutureAddHostView(frame: NSRect(x: 0, y: 0, width: 1180, height: 740))
        host.wantsLayer = true
        host.layer?.backgroundColor = NSColor(red: 0.937, green: 0.914, blue: 0.859, alpha: 1.0).cgColor
        host.autoresizingMask = [.width, .height]
        host.onLayout = { [weak self] size in
            self?.notifyEditorResize(size)
        }
        self.view = host
        self.preferredContentSize = NSSize(width: 1180, height: 740)
    }

    public override func viewDidAppear() {
        super.viewDidAppear()
        openEditorIfReady()
    }

    public override func viewWillDisappear() {
        super.viewWillDisappear()
        closeEditor()
    }

    deinit {
        closeEditor()
    }

    private func openEditorIfReady() {
        guard !editorOpen,
              isViewLoaded,
              let au = audioUnit,
              let ctx = au.rustContext,
              let cb = g_callbacks,
              cb.pointee.gui_has_editor(ctx) != 0 else {
            return
        }

        let parentPtr = Unmanaged.passUnretained(view).toOpaque()
        cb.pointee.gui_open(ctx, parentPtr)
        editorOpen = true
        installResizeGrip()
        notifyEditorResize(view.bounds.size)

        // Keep AUParameterTree synchronized with edits made directly inside the Rust egui view.
        paramSyncTimer?.invalidate()
        paramSyncTimer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
            self?.audioUnit?.syncParametersFromRust()
        }
    }

    /// Laid over the editor's bottom-right corner (added after it, so it is on top).
    private func installResizeGrip() {
        futureadd_show_grip(isPlugInExtension)
        guard isPlugInExtension, grip == nil else { return }
        let s = FutureAddResizeGrip.side
        let g = FutureAddResizeGrip(frame: NSRect(x: view.bounds.width - s, y: 0, width: s, height: s))
        if view.isFlipped { g.frame.origin.y = view.bounds.height - s }
        g.autoresizingMask = view.isFlipped ? [.minXMargin, .minYMargin] : [.minXMargin, .maxYMargin]
        g.currentSize = { [weak self] in self?.view.bounds.size ?? .zero }
        g.onResize = { [weak self] size in
            guard let self else { return }
            self.preferredContentSize = size
        }
        view.addSubview(g, positioned: .above, relativeTo: nil)
        grip = g
    }

    private func notifyEditorResize(_ size: CGSize) {
        guard editorOpen,
              let au = audioUnit,
              let ctx = au.rustContext,
              let cb = g_callbacks,
              cb.pointee.gui_can_resize(ctx) != 0 else {
            return
        }

        let w = UInt32(max(1, Int(size.width.rounded())))
        let h = UInt32(max(1, Int(size.height.rounded())))
        guard w != lastReportedSize.0 || h != lastReportedSize.1 else { return }
        lastReportedSize = (w, h)
        cb.pointee.gui_set_size(ctx, w, h)
    }

    private func closeEditor() {
        paramSyncTimer?.invalidate()
        paramSyncTimer = nil
        guard editorOpen, let au = audioUnit, let ctx = au.rustContext, let cb = g_callbacks else {
            return
        }
        cb.pointee.gui_close(ctx)
        editorOpen = false
        grip?.removeFromSuperview()
        grip = nil
        lastReportedSize = (0, 0)
    }
}
