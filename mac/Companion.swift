import AppKit
import Foundation

#if !PAWKO_NATIVE_STANDALONE
@_silgen_name("pawko_route") func pawkoRoute(_ source: Int32, _ task: Int32) -> Int32
#endif

final class Companion: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextFieldDelegate {
    #if PAWKO_NATIVE_STANDALONE
    var onEvent: ((String, String) -> Void)?
    #endif
    private var window: NSWindow!
    private lazy var open = NSButton(title: "打开主窗口", target: self, action: #selector(openMain))
    private let draft = NSTextField(string: "")
    private let send = NSButton(title: "发送", target: nil, action: nil)
    private let status = NSTextField(labelWithString: "语音未开启")
    private let title = NSTextField(labelWithString: "Pawko · 主对话")
    private let history = NSTextField(wrappingLabelWithString: "")
    private let mute = NSButton(title: "静音 / 继续", target: nil, action: nil)
    private let end = NSButton(title: "结束语音", target: nil, action: nil)
    private let result = NSTextField(wrappingLabelWithString: "")
    private var updating = false, editable = false
    private var contextId = ""

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 340, height: 420),
                          styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
        #if PAWKO_NATIVE_TESTING
        window.isRestorable = false
        #endif
        window.title = "Pawko · 伴随对话"
        window.minSize = NSSize(width: 290, height: 300)
        window.delegate = self
        draft.placeholderString = "主对话草稿"
        draft.isEnabled = false
        draft.delegate = self
        title.font = .boldSystemFont(ofSize: 18)
        send.target = self; send.action = #selector(sendText); send.isEnabled = false
        mute.target = self; mute.action = #selector(muteVoice); mute.isEnabled = false
        end.target = self; end.action = #selector(endVoice); end.isEnabled = false
        let stack = NSStackView(views: [title, status, history, result, draft, send, mute, end, open])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.edgeInsets = NSEdgeInsets(top: 20, left: 20, bottom: 20, right: 20)
        stack.translatesAutoresizingMaskIntoConstraints = false
        window.contentView!.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: window.contentView!.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: window.contentView!.trailingAnchor),
            stack.topAnchor.constraint(equalTo: window.contentView!.topAnchor),
            draft.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -40),
            result.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -40),
            history.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -40)
        ])
        window.center()
        #if PAWKO_NATIVE_STANDALONE
        show()
        lockPresentation()
        #else
        window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.global(qos: .userInitiated).async {
            while let line = readLine() {
                let fields = line.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false)
                guard fields.count == 2, let data = Data(base64Encoded: String(fields[1])), let value = String(data: data, encoding: .utf8) else { continue }
                DispatchQueue.main.async { self.update(String(fields[0]), value) }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
        emit("ready", "")
        #endif
    }
    private func emit(_ kind: String, _ value: String) {
        #if PAWKO_NATIVE_STANDALONE
        onEvent?(kind, value)
        #else
        let encoded = Data(value.utf8).base64EncodedString()
        FileHandle.standardOutput.write(Data("\(kind)\t\(encoded)\n".utf8))
        #endif
    }
    private func update(_ kind: String, _ value: String) {
        switch kind {
        case "draft":
            if draft.stringValue != value { updating = true; draft.stringValue = value; updating = false }
            draft.isEnabled = editable; send.isEnabled = editable
        case "editable": editable = value == "1"; draft.isEnabled = editable; send.isEnabled = editable
        case "yield":
            emit("draft", contextId + "\t" + draft.stringValue)
            editable = false; draft.isEnabled = false; send.isEnabled = false; emit("yielded", value)
        case "status": status.stringValue = value
        case "contextId": contextId = value; draft.isEnabled = false; send.isEnabled = false
        case "voicecontrols": mute.isEnabled = value == "1"; end.isEnabled = value == "1"
        case "result": result.stringValue = value
        case "context": title.stringValue = "Pawko · " + value; draft.placeholderString = value + "草稿"
        case "history": history.stringValue = value
        case "show": window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        #if PAWKO_TESTING
        case "test-edit": if editable { draft.stringValue = value; emit("draft", contextId + "\t" + value) }
        case "test-close": window.performClose(nil)
        case "test-open": openMain()
        case "test-draft-state": emit("test-report", draft.stringValue)
        case "test-voice-state": emit("test-report", status.stringValue + "|" + (mute.isEnabled ? "1" : "0") + "|" + (end.isEnabled ? "1" : "0"))
        #endif
        default: break
        }
    }
    func controlTextDidChange(_ notification: Notification) { if !updating && editable { emit("draft", contextId + "\t" + draft.stringValue) } }
    @objc private func sendText() { if editable && pawkoRoute(1, contextId.isEmpty ? 0 : 1) == 1 { emit("send", contextId + "\t" + draft.stringValue) } }
    @objc private func muteVoice() { emit("mute", status.stringValue == "语音已静音" ? "resume" : "mute") }
    @objc private func endVoice() { emit("end", "") }
    @objc private func openMain() { emit("open", "") }
    #if PAWKO_NATIVE_STANDALONE
    func presentChat(_ label: String, _ text: String, _ value: String, _ generation: String) {
        if contextId != generation { window.endEditing(for: nil); window.undoManager?.removeAllActions() }
        contextId = generation
        update("context", label)
        update("history", text)
        update("editable", "1")
        update("draft", value)
    }
    func show() {
        window.makeKeyAndOrderFront(nil)
        #if !PAWKO_NATIVE_TESTING
        NSApp.activate(ignoringOtherApps: true)
        #endif
    }
    func showTaskState(_ text: String) { result.stringValue = text }
    func lockPresentation() {
        editable = false; window.endEditing(for: nil); window.undoManager?.removeAllActions()
        updating = true; draft.stringValue = ""; updating = false
        contextId = ""; editable = false; draft.isEnabled = false; send.isEnabled = false
        history.stringValue = ""; title.stringValue = "Pawko · 主对话"; draft.placeholderString = "主对话草稿"
        status.stringValue = "语音服务暂不可用"; result.stringValue = NativeAvailability.locked
        mute.isEnabled = false; end.isEnabled = false
    }
    #if PAWKO_NATIVE_TESTING
    func presentSyntheticVoice(_ text: String, muted: Bool, canMute: Bool, canEnd: Bool) {
        status.stringValue = text
        mute.action = muted ? #selector(resumeForTest) : #selector(muteVoice)
        mute.title = muted ? "继续" : "静音"
        mute.isEnabled = canMute
        end.isEnabled = canEnd
    }

    @objc private func resumeForTest() { emit("mute", "resume") }
    func pressVoiceForTest() { mute.performClick(nil) }
    func endVoiceForTest() { end.performClick(nil) }
    var testVoiceStatus: String { status.stringValue }
    var canToggleVoice: Bool { mute.isEnabled }
    var canEndVoice: Bool { end.isEnabled }

    func editForTest(_ value: String) {
        guard editable else { return }
        draft.stringValue = value
        controlTextDidChange(Notification(name: NSControl.textDidChangeNotification, object: draft))
    }
    func openMainForTest() { open.performClick(nil) }
    func closeForTest() { window.performClose(nil) }
    func sendForTest() { send.performClick(nil) }
    var testDraft: String { draft.stringValue }
    var testHistory: String { history.stringValue }
    var isShowing: Bool { window.isVisible }
    var testWindow: NSWindow { window }
    var hasVoiceLabelForTest: Bool { status.window === window && !status.isHiddenOrHasHiddenAncestor }
    func hasTaskState(_ text: String) -> Bool { result.stringValue == text && draft.stringValue.isEmpty && !draft.isEnabled && !send.isEnabled }
    var hasLockedPresentation: Bool {
        result.stringValue == NativeAvailability.locked && contextId.isEmpty && history.stringValue.isEmpty &&
        draft.stringValue.isEmpty && !draft.isEnabled && !send.isEnabled && !mute.isEnabled && !end.isEnabled
    }
    func seedLockFixture() {
        contextId = "test-session"; history.stringValue = "test-private-history"; draft.stringValue = "test-private-draft"
        editable = true; draft.isEnabled = true; send.isEnabled = true
    }
    #endif
    func windowShouldClose(_ sender: NSWindow) -> Bool { sender.orderOut(nil); return false }
    #else
    func windowWillClose(_ notification: Notification) { NSApp.terminate(nil) }
    #endif
}

#if !PAWKO_NATIVE_STANDALONE
@main
struct CompanionEntrypoint {
    static func main() {
        let app = NSApplication.shared
        let delegate = Companion()
        app.delegate = delegate
        app.setActivationPolicy(.regular)
        app.run()
    }
}
#endif
