import AppKit
import Foundation
import UniformTypeIdentifiers

@_silgen_name("pawko_route") func pawkoRoute(_ source: Int32, _ task: Int32) -> Int32
@_silgen_name("pawko_select") func pawkoSelect(_ page: UInt, _ index: UInt)
@_silgen_name("pawko_selected") func pawkoSelected(_ page: UInt, _ count: UInt) -> UInt
#if PAWKO_NATIVE_STANDALONE
@_silgen_name("pawko_desktop_chat") func desktopChat(_ op: UnsafePointer<CChar>, _ version: UInt64, _ value: UnsafePointer<CChar>, _ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_desktop_task_read") func desktopTaskRead(_ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_desktop_task_invalidate") func desktopTaskInvalidate()
#if PAWKO_NATIVE_TESTING
@_silgen_name("pawko_desktop_chat_test") func desktopChatTest(_ event: UInt32) -> Bool
@_silgen_name("pawko_test_album_entries") private func albumTestCall(_ op: UnsafePointer<CChar>, _ out: UnsafeMutablePointer<UInt8>?, _ count: Int) -> Int
@_silgen_name("pawko_desktop_test_case") func desktopTestCase(_ which: UInt32) -> Bool
@_silgen_name("pawko_desktop_test_reads") func desktopTestReads() -> UInt
@_silgen_name("pawko_services_create") func servicesCreate(_ parent: UnsafeMutableRawPointer) -> UInt64
@_silgen_name("pawko_services_update") func servicesUpdate(_ id: UInt64, _ json: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_services_seen") func servicesSeen(_ id: UInt64) -> Bool
@_silgen_name("pawko_services_destroy") func servicesDestroy(_ id: UInt64)
@_silgen_name("pawko_services_read") func servicesReadJSON(_ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_services_test") func servicesTestCall(_ op: UnsafePointer<CChar>, _ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_services_invalidate") func servicesInvalidate()
@_silgen_name("pawko_nsh_test_interaction_create") func interactionCreate(_ parent: UnsafeMutableRawPointer, _ callback: @escaping @convention(c) (UInt64, UInt32) -> Void) -> UInt64
@_silgen_name("pawko_nsh_test_interaction_album") func interactionAlbum(_ state: UInt32)
private func interactionAlbumAction(_ view: UInt64, _ command: UInt32) {
    DispatchQueue.main.async {
        (NSApp.delegate as? MainWindow)?.albumControl(view, command)
    }
}
@_silgen_name("pawko_nsh_test_interaction_destroy") func interactionDestroy()
#endif
#endif

#if PAWKO_NSH
#if PAWKO_NSH_CHAT
@_silgen_name("pawko_chat_create") func chatCreate(_ parent: UnsafeMutableRawPointer, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UnsafePointer<CChar>?) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_chat_update") func chatUpdate(_ id: UInt64, _ json: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_chat_seen") func chatSeen(_ id: UInt64) -> Bool
@_silgen_name("pawko_chat_destroy") func chatDestroy(_ id: UInt64)
private func chatCallback(_ context: UnsafeMutableRawPointer?, _ view: UInt64, _ value: UnsafePointer<CChar>?) {
    guard let context = context, let value = value else { return }
    let text = String(cString: value)
    DispatchQueue.main.async { Unmanaged<MainWindow>.fromOpaque(context).takeUnretainedValue().chatSelect(view, text) }
}
#endif
#if PAWKO_NSH_TASKS
@_silgen_name("pawko_tasks_create") func tasksCreate(_ parent: UnsafeMutableRawPointer, _ mode: UInt32, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UnsafePointer<CChar>?) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_tasks_update") func tasksUpdate(_ id: UInt64, _ json: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_tasks_seen") func tasksSeen(_ id: UInt64) -> Bool
@_silgen_name("pawko_tasks_destroy") func tasksDestroy(_ id: UInt64)
private func tasksCallback(_ context: UnsafeMutableRawPointer?, _ view: UInt64, _ value: UnsafePointer<CChar>?) {
    guard let context = context, let value = value else { return }
    let text = String(cString: value)
    DispatchQueue.main.async { Unmanaged<MainWindow>.fromOpaque(context).takeUnretainedValue().tasksSelect(view, text) }
}
#endif
@_silgen_name("pawko_nsh_create") func nshCreate(_ parent: UnsafeMutableRawPointer, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UInt64, UnsafePointer<CChar>?) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_nsh_update") func nshUpdate(_ id: UInt64, _ json: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_nsh_reply") func nshReply(_ id: UInt64, _ request: UInt64, _ ok: Bool)
#if PAWKO_NSH_PERSONAL_TEST
@_silgen_name("pawko_nsh_test_personal_create") func personalCreate(_ parent: UnsafeMutableRawPointer, _ db: UnsafePointer<CChar>, _ user: UInt32, _ defaults: UInt32, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UInt32) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_nsh_test_personal_revoke") func personalRevoke(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal_switch") func personalSwitch(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal_destroy") func personalDestroy(_ id: UInt64)
#if PAWKO_NSH_PERSONAL_EXCLUSIVE_TEST
@_silgen_name("pawko_nsh_test_exclusive_hold") func exclusiveHold(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_exclusive_release") func exclusiveRelease(_ id: UInt64) -> Bool
#endif
#if PAWKO_NSH_PERSONAL65_TEST
@_silgen_name("pawko_nsh_test_personal65_create") func personal65Create(_ parent: UnsafeMutableRawPointer, _ db: UnsafePointer<CChar>, _ user: UInt32, _ defaults: UInt32, _ initialize: Bool, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UInt32) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_nsh_test_personal65_pause") func personal65Pause(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal65_resume") func personal65Resume(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal65_arm") func personal65Arm(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal65_refresh") func personal65Refresh(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_test_personal65_recover") func personal65Recover(_ db: UnsafePointer<CChar>, _ user: UInt32) -> Bool
#endif
private func personalCallback(_ context: UnsafeMutableRawPointer?, _ view: UInt64, _ result: UInt32) {
    guard let context = context else { return }
    DispatchQueue.main.async { Unmanaged<MainWindow>.fromOpaque(context).takeUnretainedValue().personalResult(view, result) }
}
#endif
#if PAWKO_NSH_TRUST_TEST
@_silgen_name("pawko_nsh_test_policy") func nshPolicy(_ parent: UnsafeMutableRawPointer, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt32) -> Void, _ context: UnsafeMutableRawPointer?) -> Bool
private func policyCallback(_ context: UnsafeMutableRawPointer?, _ result: UInt32) {
    guard let context = context else { return }
    DispatchQueue.main.async { Unmanaged<MainWindow>.fromOpaque(context).takeUnretainedValue().policyResult(result) }
}
@_silgen_name("pawko_nsh_test_preflight") func nshPreflight(_ root: UnsafePointer<CChar>, _ package: UnsafePointer<CChar>, _ store: UnsafePointer<CChar>, _ mode: UInt32, _ fixture: UInt32) -> UInt32
#endif
@_silgen_name("pawko_nsh_seen") func nshSeen(_ id: UInt64) -> Bool
@_silgen_name("pawko_nsh_destroy") func nshDestroy(_ id: UInt64)
private func nshCallback(_ context: UnsafeMutableRawPointer?, _ view: UInt64, _ request: UInt64, _ value: UnsafePointer<CChar>?) {
    guard let context = context, let value = value else { return }
    let text = String(cString: value)
    DispatchQueue.main.async { Unmanaged<MainWindow>.fromOpaque(context).takeUnretainedValue().nshIntent(view, request, text) }
}
#endif
struct Card { let title: String; let body: String; let kind: String; let id: String; let actions: [String] }
final class MainWindow: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextFieldDelegate {
    #if PAWKO_NSH
    #if PAWKO_NSH_PERSONAL_TEST
    private var personalId: UInt64 = 0
    private weak var personalContainer: NSView?
    func personalResult(_ view: UInt64, _ result: UInt32) { if view == personalId { emit("test-report", "personal-result:\(result)") } }
    #endif
    #if PAWKO_NSH_TRUST_TEST
    func policyResult(_ result: UInt32) { emit("test-report", "policy-\(result)") }
    #endif
    #if PAWKO_NSH_CHAT
    private var chatId: UInt64 = 0
    private var chatGeneration = "", chatPayload = "", chatMounted = false, chatUnavailable = false
    private weak var chatContainer: NSView?
    private var chatFallback: NSStackView?
    func chatSelect(_ view: UInt64, _ text: String) {
        let parts = text.split(separator: "|", maxSplits: 1, omittingEmptySubsequences: false)
        guard page == 1, view == chatId, parts.count == 2, String(parts[0]) == chatGeneration, !chatGeneration.isEmpty else { return }
        #if PAWKO_NATIVE_STANDALONE
        let target = String(parts[1])
        if target.hasPrefix("@") { syncChat("split", String(target.dropFirst())) }
        else { syncChat("select", target) }
        #else
        emit("chat-select", text)
        #endif
    }
    private func updateChat() {
        if chatId != 0 {
            if !chatPayload.isEmpty && !chatPayload.withCString({ chatUpdate(chatId, $0) }) { chatUnavailable = true; chatMounted = false; render() }
        } else if let fallback = chatFallback, let data = chatPayload.data(using: .utf8),
                  let state = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] {
            clear(fallback)
            fallback.addArrangedSubview(NSTextField(labelWithString: (state["title"] as? String ?? "主对话") + " · 语音属于主对话"))
            if let sessions = state["sessions"] as? [[String: String]] {
                for (i, session) in sessions.enumerated() {
                    let button = NSButton(title: session["title"] ?? "会话", target: self, action: #selector(fallbackChatSelect(_:)))
                    button.tag = i; fallback.addArrangedSubview(button)
                }
            }
            fallback.addArrangedSubview(NSTextField(wrappingLabelWithString: state["history"] as? String ?? ""))
        }
    }
    @objc private func fallbackChatSelect(_ sender: NSButton) {
        guard let data = chatPayload.data(using: .utf8), let state = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let sessions = state["sessions"] as? [[String: String]], sessions.indices.contains(sender.tag), let id = sessions[sender.tag]["id"] else { return }
        chatSelect(chatId, chatGeneration + "|" + id)
    }
    #endif
    #if PAWKO_NSH_TASKS
    private var tasksId: UInt64 = 0, detailTasksId: UInt64 = 0
    private var tasksUnavailable = false
    private weak var tasksContainer: NSView?, detailTasksContainer: NSView?
    func tasksSelect(_ view: UInt64, _ text: String) {
        let parts = text.split(separator: ",")
        guard parts.count >= 3, String(parts[1]) == generation,
              let index = Int(parts[2]), cards.indices.contains(index) else { return }
        if parts[0] == "select", view == tasksId, parts.count == 3 {
            pawkoSelect(UInt(page), UInt(index)); render()
            updateSelectedTaskPresentation()
            #if PAWKO_NATIVE_TESTING
            if albumPhase != nil && page == 0 {
                if cards[index].kind == "相册" { publishAlbumReview() }
                updateAlbumMenu()
            }
            #endif
        } else if parts[0] == "action", view == detailTasksId, parts.count == 4,
                  index == Int(pawkoSelected(UInt(page), UInt(cards.count))), let action = Int(parts[3]), cards[index].actions.indices.contains(action) {
            #if PAWKO_NATIVE_TESTING
            if canReadAlbumResult, page == 3, index == 0, action == 0, albumStage == 7,
               cards[index].id == selectedTasks[0] {
                guard let result = desktopTaskSnapshot(cards[index].id), result.0.id == cards[index].id,
                      result.0.title == "已完成", result.0.body == cards[index].body else { nativeTestFailure("stale result") }
                taskRevisions[result.0.id] = result.1
                cards[index] = Card(title: result.0.title, body: result.0.body, kind: "相册", id: result.0.id, actions: [])
                render()
                albumCall("grant-result")
                publishAlbumReview("result")
                albumStage = 8
                return
            }
            #endif
            emit("action", "\(generation),\(index),\(action)")
        }
    }
    #endif
    private var nshId: UInt64 = 0
    private weak var nshContainer: NSView?
    private var photoPanel: NSOpenPanel?
    private var photoRequest: (view: UInt64, request: UInt64, context: String)?
    private func cancelPhotoPanel() {
        guard let request = photoRequest else { return }
        photoRequest = nil
        photoPanel?.cancel(nil); photoPanel = nil
        nshReply(request.view, request.request, false)
    }
    private func choosePhotos(_ view: UInt64, _ request: UInt64) {
        guard view == nshId, photoRequest == nil, window.isVisible else { nshReply(view, request, false); return }
        let panel = NSOpenPanel()
        panel.canChooseFiles = true; panel.canChooseDirectories = false; panel.allowsMultipleSelection = true
        panel.allowedContentTypes = [.png, .jpeg]
        #if PAWKO_NATIVE_TESTING
        if let root = ProcessInfo.processInfo.environment["TMPDIR"] {
            let dir = URL(fileURLWithPath: root).appendingPathComponent("panel-fixture-" + UUID().uuidString, isDirectory: true)
            do {
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
                for (i, data) in nativeTestPhotos.enumerated() { try data.write(to: dir.appendingPathComponent("fixture-\(i).png")) }
                panel.directoryURL = dir
            } catch { nshReply(view, request, false); return }
        } else { nshReply(view, request, false); return }
        #endif
        photoPanel = panel
        photoRequest = (view, request, contextId)
        panel.beginSheetModal(for: window) { [weak self] response in
            self?.completePhotoPanel(view, request, response)
        }
    }
    private func completePhotoPanel(_ view: UInt64, _ request: UInt64, _ response: NSApplication.ModalResponse) {
        guard let current = photoRequest, current.view == view, current.request == request else { return }
        photoRequest = nil; photoPanel = nil
        guard nshId == view, contextId == current.context, window.isVisible else {
            nshReply(view, request, false); return
        }
        // A panel selection is not a durable system grant; do not read the URLs.
        if response == .cancel {
            #if PAWKO_NATIVE_TESTING
            nativePanelCancelled = true
            #endif
            nshReply(view, request, true)
        } else { nshReply(view, request, false) }
    }
    func nshIntent(_ view: UInt64, _ request: UInt64, _ text: String) {
        guard view == nshId else { return }
        if text == "choose" { choosePhotos(view, request); return }
        #if PAWKO_NATIVE_TESTING
        if albumPhase != nil { selectAlbumCover(view, request, text); return }
        nativeTestIntent(view, request, text)
        #elseif PAWKO_NATIVE_STANDALONE
        nshReply(view, request, false)
        #else
        emit("nsh-action", "\(request)|\(text)")
        #endif
    }
    #endif
    private var window: NSWindow!
    private let navigation = NSStackView(), list = NSStackView(), detail = NSStackView()
    private let cover = NSImageView()
    private var split: NSSplitView!, compact = false
    private var navigationButtons: [NSButton] = []
    private let status = NSTextField(wrappingLabelWithString: "")
    private let input = NSTextField(string: "")
    private let send = NSButton(title: "发送", target: nil, action: nil)
    private var contextId = "", contextLabel = "主对话", history = ""
    private var cards: [Card] = [], pending: [Card] = []
    private var selectedTasks: [Int: String] = [:]
    private var taskRevisions: [String: UInt64] = [:]
    private var albumReviewID = ""
    private var page = 0, generation = "", pendingGeneration = ""
    private var updating = false, editable = true, sendPending = ""
    private var sendSequence: UInt64 = 0
    private let basePages = ["首页", "主对话", "任务", "记录", "设备", "自动化", "设置"]
    private var pages: [String] {
        #if PAWKO_NATIVE_TESTING
        basePages + ["服务"] + (interactionPhase == nil ? [] : ["交互"])
        #else
        basePages
        #endif
    }
    #if PAWKO_NATIVE_TESTING
    private var interactionPhase: String? { albumPhase?.hasPrefix("voice-") == true ? albumPhase : nil }
    private var servicesPage: Int { basePages.count }
    private var interactionPage: Int { basePages.count + 1 }
    private var servicesId: UInt64 = 0
    private weak var servicesContainer: NSView?
    private var servicesPayload = ""
    private var servicesState = "unavailable"
    private var interactionId: UInt64 = 0
    private weak var interactionContainer: NSView?
    private var interactionMenuItems: [String: NSMenuItem] = [:]
    private var interactionLastMenuAction = ""
    #endif
    #if PAWKO_NATIVE_STANDALONE
    private var statusItem: NSStatusItem?
    private var taskMenuItem: NSMenuItem?
    private var standaloneTaskState = "locked"
    private var companion: Companion?
    #endif

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1080, height: 720), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        #if PAWKO_NATIVE_TESTING
        window.isRestorable = false
        #endif
        window.title = "Pawko"; window.minSize = NSSize(width: 650, height: 440); window.delegate = self
        split = NSSplitView(); split.isVertical = true; split.dividerStyle = .thin
        for stack in [navigation, list, detail] {
            stack.orientation = .vertical; stack.alignment = .leading; stack.spacing = 10
            stack.edgeInsets = NSEdgeInsets(top: 20, left: 16, bottom: 20, right: 16)
            let scroll = NSScrollView(); scroll.hasVerticalScroller = true; scroll.documentView = stack
            stack.translatesAutoresizingMaskIntoConstraints = false
            NSLayoutConstraint.activate([stack.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor)])
            split.addArrangedSubview(scroll)
        }
        window.contentView = split
        split.setPosition(175, ofDividerAt: 0); split.setPosition(480, ofDividerAt: 1)
        for (index, name) in pages.enumerated() {
            let button = NSButton(title: name, target: self, action: #selector(navigate(_:))); button.tag = index
            button.setAccessibilityLabel(name); navigation.addArrangedSubview(button); navigationButtons.append(button)
        }
        let companion = NSButton(title: "伴随侧栏", target: self, action: #selector(openCompanion))
        navigation.addArrangedSubview(companion); navigation.addArrangedSubview(status)
        cover.imageScaling = .scaleProportionallyDown; cover.setAccessibilityLabel("当前任务封面预览")
        input.placeholderString = "主对话"; input.delegate = self
        send.target = self; send.action = #selector(sendText)
        input.target = self; input.action = #selector(sendText)
        window.center()
        #if PAWKO_NATIVE_STANDALONE
        showNativeMain()
        generation = "1"; editable = false; input.isEnabled = false; send.isEnabled = false
        status.stringValue = NativeAvailability.locked
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.title = "Pawko"
        let menu = NSMenu()
        menu.addItem(NSMenuItem(title: "打开 Pawko", action: #selector(showNativeMain), keyEquivalent: ""))
        menu.addItem(NSMenuItem(title: "伴随侧栏", action: #selector(openCompanion), keyEquivalent: ""))
        menu.addItem(NSMenuItem.separator())
        let unavailable = NSMenuItem(title: NativeAvailability.locked, action: nil, keyEquivalent: ""); unavailable.isEnabled = false; menu.addItem(unavailable); taskMenuItem = unavailable
        let voiceUnavailable = NSMenuItem(title: "语音服务暂不可用", action: nil, keyEquivalent: ""); voiceUnavailable.isEnabled = false; menu.addItem(voiceUnavailable)
        #if PAWKO_NATIVE_TESTING
        if interactionPhase != nil {
            menu.autoenablesItems = false
            interactionMenuItems["status"] = voiceUnavailable
            for (name, title) in [("interrupt", "打断"), ("mute", "静音"), ("resume", "继续"), ("end", "结束语音"), ("emergency", "紧急停止")] {
                let item = NSMenuItem(title: title, action: #selector(interactionControl(_:)), keyEquivalent: "")
                item.representedObject = name
                item.target = self
                menu.addItem(item)
                interactionMenuItems[name] = item
            }
        }
        #endif
        menu.addItem(NSMenuItem(title: "退出 Pawko", action: #selector(NSApplication.terminate(_:)), keyEquivalent: ""))
        for entry in menu.items where entry.action == #selector(showNativeMain) || entry.action == #selector(openCompanion) { entry.target = self }
        item.menu = menu; statusItem = item
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(standaloneSessionResigned(_:)), name: NSWorkspace.sessionDidResignActiveNotification, object: nil)
        refreshDesktopTask()
        #if PAWKO_NATIVE_TESTING
        beginNativeTest()
        #endif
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
        if kind == "nav" { render() }
        #else
        FileHandle.standardOutput.write(Data("\(kind)\t\(Data(value.utf8).base64EncodedString())\n".utf8))
        #endif
    }
    private func update(_ kind: String, _ value: String) {
        switch kind {
        case "begin": pending = []; pendingGeneration = value
        case "card":
            let parts = value.split(separator: "|", omittingEmptySubsequences: false).compactMap { Data(base64Encoded: String($0)).flatMap { String(data: $0, encoding: .utf8) } }
            if parts.count >= 4 { pending.append(Card(title: parts[0], body: parts[1], kind: parts[2], id: parts[3], actions: Array(parts.dropFirst(4)))) }
        case "end":
            cards = pending; generation = pendingGeneration
            if let id = selectedTasks[page] {
                if let index = cards.firstIndex(where: { $0.id == id }) { pawkoSelect(UInt(page), UInt(index)) }
                else { selectedTasks.removeValue(forKey: page); pawkoSelect(UInt(page), 0) }
            }
            render()
        case "image":
            let fields = value.split(separator: ",", maxSplits: 2, omittingEmptySubsequences: false)
            if fields.count == 3, String(fields[0]) == generation, Int(fields[1]) == Int(pawkoSelected(UInt(page), UInt(cards.count))) {
                cover.image = Data(base64Encoded: String(fields[2])).flatMap { NSImage(data: $0) }
                cover.isHidden = cover.image == nil
            }
        #if PAWKO_NSH
        case "album":
            let parts = value.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false)
            if parts.count == 2 {
                let target = parts[0].split(separator: ",")
                if target.count == 2, String(target[0]) == generation, Int(target[1]) == Int(pawkoSelected(UInt(page), UInt(cards.count))), nshId != 0 {
                    cancelPhotoPanel()
                    _ = String(parts[1]).withCString { nshUpdate(nshId, $0) }
                }
            }
        case "nsh-reply":
            let parts = value.split(separator: ","); if parts.count == 2, let request = UInt64(parts[0]), nshId != 0 { nshReply(nshId, request, parts[1] == "1") }
        #endif
        case "status": status.stringValue = value
        case "contextId":
            #if PAWKO_NSH
            if contextId != value { cancelPhotoPanel() }
            #endif
            contextId = value; sendPending = ""; input.isEnabled = false; send.isEnabled = false
        case "context": contextLabel = value
        case "history": history = value
        #if PAWKO_NSH_CHAT
        case "chat-state":
            if let data = value.data(using: .utf8), let state = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any], let gen = state["generation"] as? String {
                chatPayload = value; chatGeneration = gen; if page == 1 { updateChat() }
            }
        #endif
        case "send-complete": if value == sendPending { sendPending = ""; send.isEnabled = editable }
        case "editable": editable = value == "1"; input.isEnabled = editable; send.isEnabled = editable && sendPending.isEmpty
        case "draft":
            if input.stringValue != value { updating = true; input.stringValue = value; updating = false }
            input.isEnabled = editable; send.isEnabled = editable && sendPending.isEmpty
        case "page": if let n = Int(value), pages.indices.contains(n) { page = n }
        case "show": window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        #if PAWKO_TESTING
        #if PAWKO_NSH
        #if PAWKO_NSH_PERSONAL_TEST
        case "test-personal-open":
            let parts = value.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            if parts.count == 3, let user = UInt32(parts[1]), let defaults = UInt32(parts[2]), personalId == 0 {
                let container = NSView(frame: NSRect(x: 0, y: 0, width: 400, height: 250)); window.contentView?.addSubview(container)
                personalId = parts[0].withCString { personalCreate(Unmanaged.passUnretained(container).toOpaque(), $0, user, defaults, personalCallback, Unmanaged.passUnretained(self).toOpaque()) }
                if personalId != 0 { personalContainer = container } else { container.removeFromSuperview(); emit("test-report", "personal-create-failed") }
            }
        #if PAWKO_NSH_PERSONAL65_TEST
        case "test-personal65-open":
            let parts = value.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            if parts.count == 4, let user = UInt32(parts[1]), let defaults = UInt32(parts[2]), let initFlag = UInt32(parts[3]), initFlag <= 1, personalId == 0 {
                let container = NSView(frame: NSRect(x: 0, y: 0, width: 400, height: 250)); window.contentView?.addSubview(container)
                personalId = parts[0].withCString { personal65Create(Unmanaged.passUnretained(container).toOpaque(), $0, user, defaults, initFlag == 1, personalCallback, Unmanaged.passUnretained(self).toOpaque()) }
                if personalId != 0 { personalContainer = container } else { container.removeFromSuperview(); emit("test-report", "personal-create-failed") }
            }
        #if PAWKO_NSH_PERSONAL_EXCLUSIVE_TEST
        case "test-exclusive-hold": emit("test-report", personalId != 0 && exclusiveHold(personalId) ? "exclusive-holding" : "exclusive-error")
        case "test-exclusive-release": emit("test-report", personalId != 0 && exclusiveRelease(personalId) ? "exclusive-released" : "exclusive-error")
        #endif
        case "test-personal65-pause": emit("test-report", personalId != 0 && personal65Pause(personalId) ? "personal-paused" : "personal-error")
        case "test-personal65-resume": emit("test-report", personalId != 0 && personal65Resume(personalId) ? "personal-resumed" : "personal-resume-denied")
        case "test-personal65-arm": emit("test-report", personalId != 0 && personal65Arm(personalId) ? "personal-armed" : "personal-arm-failed")
        case "test-personal65-refresh": emit("test-report", personalId != 0 && personal65Refresh(personalId) ? "personal-refreshed" : "personal-refresh-failed")
        case "test-personal65-recover":
            let parts = value.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            if parts.count == 2, let user = UInt32(parts[1]) {
                let ok = parts[0].withCString { personal65Recover($0,user) }
                emit("test-report", ok ? "personal-recovered" : "personal-recovery-denied")
            }
        #endif
        case "test-personal-press":
            func press(_ view: NSView) -> Bool {
                if view.accessibilityLabel() == value && view.accessibilityPerformPress() { return true }
                return view.subviews.contains(where: press)
            }
            emit("test-report", personalContainer.map(press) == true ? "personal-pressed" : "personal-not-ready")
        #if PAWKO_NSH_PERSONAL65_TEST
        case "test-personal-revoke": emit("test-report", personalId != 0 && personalRevoke(personalId) ? "personal-revoked" : "personal-revoke-failed")
        #else
        case "test-personal-revoke": emit("test-report", personalId != 0 && personalRevoke(personalId) ? "personal-revoked" : "personal-error")
        #endif
        #if PAWKO_NSH_PERSONAL65_TEST
        case "test-personal-switch": emit("test-report", personalId != 0 && personalSwitch(personalId) ? "personal-switched" : "personal-switch-failed")
        #else
        case "test-personal-switch": emit("test-report", personalId != 0 && personalSwitch(personalId) ? "personal-switched" : "personal-error")
        #endif
        case "test-personal-close":
            if personalId != 0 { personalDestroy(personalId); personalId = 0 }; personalContainer?.removeFromSuperview(); personalContainer = nil
            emit("test-report", "personal-closed")
        #endif
        #if PAWKO_NSH_TRUST_TEST
        case "test-policy":
            let container = NSView(frame: NSRect(x: 0, y: 0, width: 200, height: 120))
            window.contentView?.addSubview(container)
            if !nshPolicy(Unmanaged.passUnretained(container).toOpaque(), policyCallback, Unmanaged.passUnretained(self).toOpaque()) { emit("test-report", "policy-failed") }
        case "test-preflight":
            let parts = value.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            if parts.count == 5, let mode = UInt32(parts[3]), let fixture = UInt32(parts[4]) {
                let result = parts[0].withCString { root in parts[1].withCString { package in parts[2].withCString { store in nshPreflight(root, package, store, mode, fixture) } } }
                emit("test-report", result == 1 ? "verified-execution-denied" : "preflight-rejected")
            }
        #endif
        #if PAWKO_NSH_TASKS
        case "test-list-press", "test-detail-press", "test-detail-has":
            func press(_ view: NSView) -> Bool {
                if view.accessibilityLabel() == value && (kind == "test-detail-has" || view.accessibilityPerformPress()) { return true }
                return view.subviews.contains(where: press)
            }
            let container = kind == "test-list-press" ? tasksContainer : detailTasksContainer
            emit("test-report", container.map(press) == true ? "list-pressed" : "list-not-found")
        #endif
        case "test-nsh": emit("test-report", nshId != 0 && nshSeen(nshId) ? "nsh-snapshot-requested" : "nsh-pending")
        case "test-nsh-has":
            func contains(_ view: NSView) -> Bool {
                if (view.accessibilityLabel() ?? "").contains(value) || String(describing: view.accessibilityValue() ?? "").contains(value) { return true }
                return view.subviews.contains(where: contains)
            }
            emit("test-report", nshContainer.map(contains) == true ? "nsh-found" : "nsh-not-found")
        case "test-nsh-press":
            func press(_ view: NSView) -> Bool {
                if view.accessibilityLabel() == value && view.accessibilityPerformPress() { return true }
                return view.subviews.contains(where: press)
            }
            emit("test-report", nshContainer.map(press) == true ? "nsh-pressed" : "nsh-not-found")
        #endif
        case "test-nav": if let n = Int(value), pages.indices.contains(n) { let b = NSButton(); b.tag = n; navigate(b) }
        case "test-send": emit("send", contextId + "\t" + value)
        case "test-native-send-twice":
            if page == 1 && editable {
                input.stringValue = value; controlTextDidChange(Notification(name: NSControl.textDidChangeNotification))
                send.performClick(nil); send.performClick(nil)
            }
        case "test-edit": if editable { input.stringValue = value; controlTextDidChange(Notification(name: NSControl.textDidChangeNotification)) }
        case "test-resize":
            if let width = Double(value) { window.setContentSize(NSSize(width: width, height: 600)) }
        case "test-hide": window.performClose(nil)
        case "test-visible": emit("test-report", window.isVisible ? "visible" : "hidden")
        case "test-layout": emit("test-report", compact ? "compact" : "wide")
        #if PAWKO_NSH_CHAT
        case "test-chat-press", "test-chat-has":
            func contains(_ view: NSView) -> Bool {
                let matches = (view.accessibilityLabel() ?? "").contains(value) || String(describing: view.accessibilityValue() ?? "").contains(value)
                if matches && (kind == "test-chat-has" || view.accessibilityPerformPress()) { return true }
                return view.subviews.contains(where: contains)
            }
            emit("test-report", chatContainer.map(contains) == true ? "chat-found" : "chat-not-found")
        #endif
        case "test-input-visible": emit("test-report", input.superview == nil ? "input-hidden" : "input-visible")
        case "test-report":
            if !cards.isEmpty {
                let i = Int(pawkoSelected(UInt(page), UInt(cards.count)))
                emit("test-report", cards[i].title + "|" + (cover.image == nil ? "no" : "yes"))
            }
        case "test-sync": emit("test-report", "generation:" + generation)
        case "test-select":
            let parts = value.split(separator: ",")
            if parts.count == 2, String(parts[0]) == generation, let index = Int(parts[1]), cards.indices.contains(index) {
                let button = NSButton(); button.tag = index; selectCard(button)
            }
        case "test-action":
            if let i = cards.firstIndex(where: { $0.actions.contains(value) }), let j = cards[i].actions.firstIndex(of: value) {
                pawkoSelect(UInt(page), UInt(i)); let b = NSButton(); b.tag = j; performAction(b)
                emit("test-report", "action:" + value)
            }
        #endif
        default: break
        }
    }
    private func clear(_ stack: NSStackView) { for view in stack.arrangedSubviews { stack.removeArrangedSubview(view); view.removeFromSuperview() } }
    private func render() {
        #if PAWKO_NSH
        cancelPhotoPanel()
        if nshId != 0 { nshDestroy(nshId); nshId = 0 }; nshContainer = nil
        #endif
        #if PAWKO_NSH_TASKS
        if tasksId != 0 { tasksDestroy(tasksId); tasksId = 0 }; tasksContainer = nil
        if detailTasksId != 0 { tasksDestroy(detailTasksId); detailTasksId = 0 }; detailTasksContainer = nil
        #endif
        #if PAWKO_NATIVE_TESTING
        if servicesId != 0 { servicesDestroy(servicesId); servicesId = 0 }; servicesContainer = nil
        if interactionId != 0 { interactionDestroy(); interactionId = 0 }; interactionContainer = nil
        #endif
        clear(list)
        #if PAWKO_NSH_CHAT
        if page != 1 || !chatMounted {
            if chatId != 0 { chatDestroy(chatId); chatId = 0 }; chatContainer = nil; chatFallback = nil; chatMounted = false
            clear(detail)
        }
        #else
        clear(detail)
        #endif
        let heading = NSTextField(labelWithString: pages[page]); heading.font = .boldSystemFont(ofSize: 20); list.addArrangedSubview(heading)
        #if PAWKO_NATIVE_TESTING
        if page == servicesPage {
            let host = NSView(); detail.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: 1400).isActive = true
            servicesId = servicesCreate(Unmanaged.passUnretained(host).toOpaque())
            guard servicesId != 0 else {
                host.removeFromSuperview(); servicesContainer = nil; servicesState = "unavailable"; return
            }
            servicesContainer = host
            refreshServices()
            let view = servicesId
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
                if self.servicesId == view && !servicesSeen(view) { self.servicesState = "unavailable"; self.render() }
            }
            return
        }
        if interactionPhase != nil, page == interactionPage {
            let host = NSView(); detail.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: 360).isActive = true
            interactionId = interactionCreate(Unmanaged.passUnretained(host).toOpaque(), interactionAlbumAction)
            guard interactionId != 0 else {
                host.removeFromSuperview(); interactionContainer = nil; nativeTestFailure("P06 NSH create")
            }
            interactionContainer = host
            return
        }
        #endif
        var groups: [String] = [], group = ""
        for card in cards {
            let next = page == 0 ? (card.title.contains("待确认") || card.title.contains("待核实") || card.title.contains("待接收") ? "等你确认" :
                (card.title.contains("执行中") || card.title.contains("进行中")) ? "正在做" : card.title.contains("已暂停") ? "已暂停" : "开始") : ""
            groups.append(next != group ? next : ""); group = next
        }
        var listRendered = false
        #if PAWKO_NSH_TASKS
        if !tasksUnavailable, cards.count <= 512 {
            let host = NSView(); list.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: list.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: CGFloat(max(140, cards.count * 70 + 65))).isActive = true
            tasksId = tasksCreate(Unmanaged.passUnretained(host).toOpaque(), 0, tasksCallback, Unmanaged.passUnretained(self).toOpaque())
            let payload: [String: Any] = ["generation": generation, "mode": "list", "selected": Int(pawkoSelected(UInt(page), UInt(cards.count))),
                "cards": cards.enumerated().map { ["id": $0.element.id, "title": $0.element.title, "group": groups[$0.offset], "body": "", "actions": [String]()] as [String: Any] }]
            #if PAWKO_NATIVE_STANDALONE
            // No session is not an empty task list; retain the unavailable state.
            let published = tasksId != 0 && ((cards.isEmpty && standaloneTaskState != "empty") || (try? JSONSerialization.data(withJSONObject: payload)).flatMap { String(data: $0, encoding: .utf8) }.map { json in json.withCString { tasksUpdate(tasksId, $0) } } == true)
            #else
            let published = tasksId != 0 && (try? JSONSerialization.data(withJSONObject: payload)).flatMap { String(data: $0, encoding: .utf8) }.map { json in json.withCString { tasksUpdate(tasksId, $0) } } == true
            #endif
            if published {
                tasksContainer = host; listRendered = true
                let view = tasksId
                DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
                    if self.tasksId == view && !tasksSeen(view) { self.tasksUnavailable = true; self.render() }
                }
            } else {
                if tasksId != 0 { tasksDestroy(tasksId); tasksId = 0 }
                list.removeArrangedSubview(host); host.removeFromSuperview()
            }
        }
        #endif
        if !listRendered {
            for (i, card) in cards.enumerated() {
                if !groups[i].isEmpty { let label = NSTextField(labelWithString: groups[i]); label.font = .boldSystemFont(ofSize: 12); list.addArrangedSubview(label) }
                let b = NSButton(title: card.title, target: self, action: #selector(selectCard(_:))); b.tag = i; list.addArrangedSubview(b)
            }
        }
        #if PAWKO_NATIVE_STANDALONE
        if page == 1 && chatPayload.isEmpty {
            detail.addArrangedSubview(NSTextField(labelWithString: "对话已锁定或暂不可用"))
            return
        }
        #endif
        if page == 1 {
            #if PAWKO_NSH_CHAT
            if !chatMounted {
                chatMounted = true
                if !chatUnavailable {
                    let host = NSView(); detail.addArrangedSubview(host)
                    host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
                    host.heightAnchor.constraint(equalToConstant: 380).isActive = true
                    chatId = chatCreate(Unmanaged.passUnretained(host).toOpaque(), chatCallback, Unmanaged.passUnretained(self).toOpaque())
                    if chatId != 0 {
                        chatContainer = host; let view = chatId
                        DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
                            if self.chatId == view && !chatSeen(view) { self.chatUnavailable = true; self.chatMounted = false; self.render() }
                        }
                    } else { detail.removeArrangedSubview(host); host.removeFromSuperview(); chatUnavailable = true }
                }
                if chatUnavailable {
                    let fallback = NSStackView(); fallback.orientation = .vertical; fallback.alignment = .leading; fallback.spacing = 8
                    detail.addArrangedSubview(fallback); chatFallback = fallback
                }
                detail.addArrangedSubview(input); detail.addArrangedSubview(send)
            }
            updateChat(); return
            #else
            detail.addArrangedSubview(NSTextField(labelWithString: contextLabel + " · 语音属于主对话"))
            detail.addArrangedSubview(NSTextField(wrappingLabelWithString: history))
            detail.addArrangedSubview(input); detail.addArrangedSubview(send)
            #endif
        }
        #if PAWKO_NATIVE_STANDALONE
        guard !cards.isEmpty else { detail.addArrangedSubview(NSTextField(wrappingLabelWithString: status.stringValue)); return }
        #else
        guard !cards.isEmpty else { detail.addArrangedSubview(NSTextField(wrappingLabelWithString: "暂无内容")); return }
        #endif
        let index = Int(pawkoSelected(UInt(page), UInt(cards.count))), card = cards[index]
        if card.id.isEmpty { selectedTasks.removeValue(forKey: page) } else { selectedTasks[page] = card.id }
        #if PAWKO_NSH
        if card.kind == "相册" {
            let host = NSView(); detail.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: 520).isActive = true
            nshId = nshCreate(Unmanaged.passUnretained(host).toOpaque(), nshCallback, Unmanaged.passUnretained(self).toOpaque())
            if nshId != 0 {
                nshContainer = host
                for (i, action) in card.actions.enumerated() where !["选第一张封面", "选第二张封面", "确认导出"].contains(action) {
                    let button = NSButton(title: action, target: self, action: #selector(performAction(_:)))
                    button.tag = i; detail.addArrangedSubview(button)
                }
                emit("select", "\(generation),\(index)"); return
            }
            detail.removeArrangedSubview(host); host.removeFromSuperview()
        }
        #endif
        #if PAWKO_NSH_TASKS
        if !tasksUnavailable, cards.count <= 512 {
            let host = NSView(); detail.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: CGFloat(min(4000, max(180, 100 + card.body.count / 20 * 20 + card.actions.count * 55)))).isActive = true
            detailTasksId = tasksCreate(Unmanaged.passUnretained(host).toOpaque(), 1, tasksCallback, Unmanaged.passUnretained(self).toOpaque())
            let payload: [String: Any] = ["generation": generation, "mode": "detail", "selected": index,
                "cards": cards.enumerated().map { ["id": $0.element.id, "title": $0.element.title, "group": groups[$0.offset], "body": $0.offset == index ? $0.element.body : "", "actions": $0.offset == index ? $0.element.actions : [String]()] as [String: Any] }]
            if detailTasksId != 0, let data = try? JSONSerialization.data(withJSONObject: payload), let json = String(data: data, encoding: .utf8), json.withCString({ tasksUpdate(detailTasksId, $0) }) {
                detailTasksContainer = host
                let view = detailTasksId
                DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
                    if self.detailTasksId == view && !tasksSeen(view) { self.tasksUnavailable = true; self.render() }
                }
                emit("select", "\(generation),\(index)"); return
            }
            if detailTasksId != 0 { tasksDestroy(detailTasksId); detailTasksId = 0 }
            detail.removeArrangedSubview(host); host.removeFromSuperview()
        }
        #endif
        let title = NSTextField(wrappingLabelWithString: card.title); title.font = .boldSystemFont(ofSize: 18); detail.addArrangedSubview(title)
        cover.image = nil; cover.isHidden = true; detail.addArrangedSubview(cover)
        cover.widthAnchor.constraint(lessThanOrEqualTo: detail.widthAnchor, constant: -32).isActive = true
        cover.heightAnchor.constraint(lessThanOrEqualToConstant: 220).isActive = true
        let body = NSTextField(wrappingLabelWithString: card.body); detail.addArrangedSubview(body)
        body.widthAnchor.constraint(lessThanOrEqualTo: detail.widthAnchor, constant: -32).isActive = true
        for (i, action) in card.actions.enumerated() {
            let b = NSButton(title: action, target: self, action: #selector(performAction(_:))); b.tag = i; detail.addArrangedSubview(b)
        }
        emit("select", "\(generation),\(index)")
    }
    @objc private func navigate(_ sender: NSButton) {
        #if PAWKO_NATIVE_STANDALONE
        if page == 1 { window.endEditing(for: nil) }
        if sender.tag == 1 { syncChat() }
        #endif
        page = sender.tag; emit("nav", String(page))
    }
    @objc private func selectCard(_ sender: NSButton) { pawkoSelect(UInt(page), UInt(sender.tag)); render(); updateSelectedTaskPresentation() }
    private func updateSelectedTaskPresentation() {
        #if PAWKO_NATIVE_STANDALONE
        guard page != 1, let id = selectedTasks[page], let card = cards.first(where: { $0.id == id }) else { return }
        status.stringValue = card.body
        taskMenuItem?.title = card.body
        companion?.showTaskState(card.body)
        #endif
    }
    @objc private func performAction(_ sender: NSButton) { emit("action", "\(generation),\(pawkoSelected(UInt(page), UInt(cards.count))),\(sender.tag)") }
    @objc private func openCompanion() {
        #if PAWKO_NATIVE_STANDALONE
        if let companion = companion { syncChat(); companion.show(); return }
        let side = Companion(); side.onEvent = { [weak self] kind, value in self?.sideEvent(kind, value) }
        companion = side; side.applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
        side.showTaskState(status.stringValue); syncChat()
        #else
        emit("companion", "")
        #endif
    }
    #if PAWKO_NATIVE_STANDALONE
    // Only the host can bind a session. The view supplies a generation and a local intent.
    @discardableResult
    private func syncChat(_ operation: String = "view", _ value: String = "", ticket: String? = nil) -> Bool {
        guard !value.utf8.contains(0) else { return false }
        let version = UInt64(ticket ?? chatGeneration) ?? 0
        var bytes = [UInt8](repeating: 0, count: 1_100_000)
        let count = bytes.withUnsafeMutableBufferPointer { out in
            operation.withCString { op in value.withCString { desktopChat(op, version, $0, out.baseAddress, out.count) } }
        }
        guard count > 0, count <= bytes.count,
              var state = (try? JSONSerialization.jsonObject(with: Data(bytes.prefix(count)))) as? [String: Any],
              let gen = state["generation"] as? String, let id = state["current"] as? String,
              let label = state["title"] as? String, let text = state["history"] as? String,
              let draft = state.removeValue(forKey: "draft") as? String,
              let data = try? JSONSerialization.data(withJSONObject: state, options: .sortedKeys),
              let payload = String(data: data, encoding: .utf8) else {
            if operation != "view", syncChat() { return false }
            clearChat()
            if page == 1 { render() }
            return false
        }
        let changed = gen != chatGeneration
        if changed { window.endEditing(for: nil); window.undoManager?.removeAllActions() }
        chatGeneration = gen
        contextId = id; contextLabel = label; history = text
        editable = true; input.isEnabled = true; send.isEnabled = true
        input.placeholderString = label + "草稿"
        if input.stringValue != draft { updating = true; input.stringValue = draft; updating = false }
        companion?.presentChat(label, text, draft, gen)
        if changed || chatPayload != payload {
            chatPayload = payload
            if page == 1 {
                if changed && chatMounted { chatMounted = false; render() }
                else { updateChat() }
            }
        }
        return true
    }

    private func clearChat() {
        editable = false
        window.endEditing(for: nil)
        window.undoManager?.removeAllActions()
        contextId = ""; contextLabel = "主对话"; history = ""; sendPending = ""
        updating = true; input.stringValue = ""; updating = false
        input.isEnabled = false; send.isEnabled = false; input.placeholderString = "主对话"
        chatGeneration = ""; chatPayload = ""; chatMounted = false
        companion?.lockPresentation()
        companion?.showTaskState(status.stringValue)
    }

    private func sideEvent(_ kind: String, _ data: String) {
        if kind == "open" { showNativeMain(); return }
        #if PAWKO_NATIVE_TESTING
        if interactionPhase != nil, kind == "mute" || kind == "end" {
            let op = kind == "end" ? "end" : (data == "resume" ? "resume" : "mute")
            guard let item = interactionMenuItems[op], item.isEnabled else { return }
            interactionControl(item)
            return
        }
        #endif
        guard kind == "draft" || kind == "send" else { return }
        let parts = data.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false)
        guard parts.count == 2, String(parts[0]) == chatGeneration, !chatGeneration.isEmpty else { return }
        let value = String(parts[1])
        guard !value.utf8.contains(0) else { _ = syncChat(); return }
        syncChat(kind, value, ticket: String(parts[0]))
    }
    @objc private func showNativeMain() {
        window.makeKeyAndOrderFront(nil)
        #if !PAWKO_NATIVE_TESTING
        NSApp.activate(ignoringOtherApps: true)
        #endif
    }
    @objc private func standaloneSessionResigned(_ notification: Notification) {
        guard Thread.isMainThread else {
            DispatchQueue.main.async { [weak self] in self?.standaloneSessionResigned(notification) }; return
        }
        #if PAWKO_NATIVE_TESTING
        if albumPhase != nil {
            albumCall("invalidate")
            if let item = approvalItem { item.menu?.removeItem(item); approvalItem = nil }
        }
        servicesInvalidate()
        servicesPayload = ""; servicesState = "unavailable"
        if servicesId != 0 { servicesDestroy(servicesId); servicesId = 0 }; servicesContainer = nil
        #endif
        desktopTaskInvalidate()
        refreshDesktopTask()
    }
    private func readDesktopSummary() -> [String: Any] {
        var buffer = [UInt8](repeating: 0, count: 16384)
        let length = buffer.withUnsafeMutableBufferPointer { desktopTaskRead($0.baseAddress, $0.count) }
        let value: [String: Any]
        if length > 0, length <= buffer.count,
           let decoded = (try? JSONSerialization.jsonObject(with: Data(buffer.prefix(length)))) as? [String: Any] { value = decoded }
        else { value = ["state": "unavailable"] }
        #if PAWKO_NATIVE_TESTING
        let summaryKeys: Set<String> = ["state", "generation", "tasks"]
        let taskKeys: Set<String> = ["id", "term", "revision", "count", "cover", "progress", "status"]
        guard Set(value.keys).isSubset(of: summaryKeys) else { nativeTestFailure("private fields in task.read") }
        if let tasks = value["tasks"] as? [[String: Any]] {
            for task in tasks { guard Set(task.keys).isSubset(of: taskKeys) else { nativeTestFailure("private fields in task.read") } }
        }
        #endif
        return value
    }
    private func desktopCard(_ value: [String: Any]) -> Card? {
        guard let id = value["id"] as? String, !id.isEmpty,
           let count = value["count"] as? Int,
           let cover = value["cover"] as? Int, let progress = value["progress"] as? Int,
           let taskStatus = value["status"] as? String else { return nil }
        let labels = ["review": "待确认", "running": "进行中", "paused": "已暂停", "pause_pending": "暂停中", "stop_unconfirmed": "尚未确认停止", "waiting_transfer": "等待接手", "authorization_required": "待授权", "verifying": "结果待核实", "done": "已完成", "cancelled": "已取消", "failed": "失败"]
        let label = labels[taskStatus] ?? "状态暂不可用"
        let message = "\(label) · 进度 \(progress)/\(count) · 封面第 \(cover) 张"
        return Card(title: label, body: message, kind: "任务", id: id, actions: [])
    }
    private func desktopTaskSnapshot(_ id: String) -> (Card, UInt64)? {
        let value = readDesktopSummary()
        guard let tasks = value["tasks"] as? [[String: Any]],
              let task = tasks.first(where: { ($0["id"] as? String) == id }),
              let card = desktopCard(task), let revision = task["revision"] as? UInt64 else { return nil }
        return (card, revision)
    }
    private func refreshDesktopTask() {
        #if PAWKO_NSH
        cancelPhotoPanel()
        #endif
        #if PAWKO_NATIVE_TESTING
        if let item = approvalItem { item.menu?.removeItem(item); approvalItem = nil }
        oldApproval = nil
        albumSelected = false
        #endif
        cards.removeAll(); pending.removeAll(); selectedTasks.removeAll(); taskRevisions.removeAll()
        albumReviewID = ""; generation = "1"; pendingGeneration = ""
        for index in pages.indices { pawkoSelect(UInt(index), 0) }
        clearChat()
        cover.image = nil; cover.isHidden = true

        let value = readDesktopSummary()
        standaloneTaskState = value["state"] as? String ?? "unavailable"
        if let snapshot = value["generation"] as? String { generation = snapshot }
        let message: String
        switch standaloneTaskState {
        case "locked": message = NativeAvailability.locked
        case "denied": message = "无权查看任务"
        case "empty":
            message = "暂无任务"
        case "present":
            if let tasks = value["tasks"] as? [[String: Any]], !tasks.isEmpty,
               value["generation"] is String {
                var parsed: [Card] = []
                for task in tasks {
                    guard let card = desktopCard(task), let revision = task["revision"] as? UInt64 else {
                        standaloneTaskState = "unavailable"; parsed.removeAll(); break
                    }
                    taskRevisions[card.id] = revision
                    parsed.append(card)
                }
                if standaloneTaskState == "present" {
                    cards = parsed
                    message = cards[0].body
                } else { message = "任务暂不可用" }
            } else { standaloneTaskState = "unavailable"; message = "任务暂不可用" }
        default: standaloneTaskState = "unavailable"; message = "任务暂不可用"
        }
        status.stringValue = message; taskMenuItem?.title = message; companion?.showTaskState(message)
        render()
    }
    #endif
    @objc private func sendText() {
        guard editable, sendPending.isEmpty, !input.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              pawkoRoute(0, contextId.isEmpty ? 0 : 1) == 1 else { return }
        #if PAWKO_NATIVE_STANDALONE
        guard page == 1, !input.stringValue.utf8.contains(0) else { return }
        syncChat("send", input.stringValue)
        #else
        sendSequence &+= 1; sendPending = String(sendSequence); send.isEnabled = false
        emit("send", contextId + "\t" + sendPending + "\t" + input.stringValue)
        #endif
    }
    func controlTextDidChange(_ notification: Notification) {
        guard !updating else { return }
        #if PAWKO_NATIVE_STANDALONE
        guard page == 1, editable, notification.object as? NSTextField === input else { return }
        if input.stringValue.utf8.contains(0) { syncChat(); return }
        syncChat("draft", input.stringValue)
        #else
        emit("draft", contextId + "\t" + input.stringValue)
        #endif
    }
    func windowDidResize(_ notification: Notification) {
        let narrow = window.frame.width < 800
        if narrow != compact {
            compact = narrow
            for (i, button) in navigationButtons.enumerated() { button.title = narrow ? String(pages[i].prefix(1)) : pages[i] }
            split.setPosition(narrow ? 70 : 175, ofDividerAt: 0)
            split.setPosition(narrow ? 330 : 480, ofDividerAt: 1)
        }
    }
    #if PAWKO_NATIVE_TESTING
    // Only the isolated binary links the synthetic writer. B and A display
    // authenticated projections, never a guessed state after a menu click.
    private let albumPhase = ProcessInfo.processInfo.environment["PAWKO_M02_PHASE"]
    private var approvalItem: NSMenuItem?
    private var oldApproval: NSMenuItem?
    private var albumSelected = false
    private var approvalResults = [Bool]()
    private var canReadAlbumResult: Bool {
        guard let phase = albumPhase else { return false }
        return ["agent-switch", "agent-audit", "scheduler-query", "scheduler-audit", "resume", "auth", "reconcile", "auth-reopen", "auth-audit"].contains(phase)
    }
    private var authReason: String?
    private var oldApprovalTicket: UInt64? {
        ProcessInfo.processInfo.environment["PAWKO_P07_OLD_TICKET"].flatMap { UInt64($0) }
    }
    private var albumStage = 0

    @discardableResult
    private func albumCall(_ action: String) -> [String: Any] {
        var buffer = [UInt8](repeating: 0, count: 8192)
        let length = buffer.withUnsafeMutableBufferPointer { bytes in
            action.withCString { albumTestCall($0, bytes.baseAddress, bytes.count) }
        }
        guard length > 0, length <= buffer.count,
              let projection = try? JSONSerialization.jsonObject(with: Data(buffer.prefix(length))) as? [String: Any]
        else { nativeTestFailure("album fixture step \(albumStage)") }
        return projection
    }

    // NSH gets an album snapshot only from its scoped preview path, never task.read.
    private func publishAlbumReview(_ operation: String = "review") {
        let value = albumCall(operation)
        guard nshId != 0, let selectedID = selectedTasks[page],
              let snapshot = value["snapshot"] as? [String: Any], snapshot["task_id"] as? String == selectedID,
              snapshot["revision"] as? UInt64 == taskRevisions[selectedID] else { nativeTestFailure("view binding") }
        guard let data = try? JSONSerialization.data(withJSONObject: value), let json = String(data: data, encoding: .utf8),
              json.withCString({ nshUpdate(nshId, $0) }) else { nativeTestFailure("album binding") }
    }

    private func projectAlbums(_ selected: Int, selectID: String? = nil, bind: Bool = false) {
        if bind { albumCall("snapshot-bind") }
        let value = readDesktopSummary()
        guard value["state"] as? String == "present",
              let tasks = value["tasks"] as? [[String: Any]], !tasks.isEmpty,
              let snapshotGeneration = value["generation"] as? String else { nativeTestFailure("album snapshot") }
        generation = snapshotGeneration
        taskRevisions.removeAll()
        var entries: [Card] = []
        // One atomic snapshot; each task row is bound to its own task.read
        // metadata capability and keeps its own revision for album binding.
        for task in tasks {
            guard let projection = desktopCard(task), let id = task["id"] as? String,
                  let state = task["status"] as? String,
                  let revision = task["revision"] as? UInt64 else { nativeTestFailure("album metadata") }
            taskRevisions[id] = revision
            let detail = state == "review"
            let canRead = page == 3 && state == "done" && canReadAlbumResult
                && (albumReviewID.isEmpty || id == albumReviewID)
            entries.append(Card(title: projection.title, body: projection.body, kind: detail ? "相册" : "任务",
                                id: projection.id, actions: canRead ? ["回读受保护结果"] : []))
            if state == "review" && albumReviewID.isEmpty { albumReviewID = id }
            if state == "done" && albumReviewID.isEmpty { albumReviewID = id }
        }
        guard Set(entries.map { $0.id }).count == entries.count else { nativeTestFailure("task identity") }
        if page == 3 {
            cards = entries.filter { $0.title == "已完成" }
            let target = selectID ?? selectedTasks[0] ?? ""
            guard cards.count == 1, cards[0].id == target else { nativeTestFailure("history identity") }
        } else {
            cards = entries
        }
        var targetIndex = selected
        if let id = selectID, let index = cards.firstIndex(where: { $0.id == id }) { targetIndex = index }
        else if let id = selectedTasks[page], let index = cards.firstIndex(where: { $0.id == id }) { targetIndex = index }
        targetIndex = min(max(targetIndex, 0), max(cards.count - 1, 0))
        pawkoSelect(UInt(page), UInt(targetIndex))
        render()
        if cards.indices.contains(targetIndex), cards[targetIndex].kind == "相册" { publishAlbumReview() }
        updateAlbumMenu()
    }

    private func updateAlbumMenu() {
        guard let menu = statusItem?.menu else { nativeTestFailure("missing A") }
        if let old = approvalItem { menu.removeItem(old); approvalItem = nil }
        let selected = Int(pawkoSelected(UInt(page), UInt(cards.count)))
        guard cards.indices.contains(selected) else { return }
        let card = cards[selected]
        status.stringValue = card.body
        taskMenuItem?.title = card.body
        companion?.showTaskState(card.body)
        guard page == 0, card.id == albumReviewID, card.kind == "相册",
              albumSelected || albumPhase == "resume" || albumPhase == "rollback" || albumPhase == "voice-reopen" || albumPhase == "voice-cold" || albumPhase == "auth-reopen" else { return }
        guard let ticket = albumCall("bind")["ticket"] as? UInt64 else { return }
        let item = NSMenuItem(title: "确认导出 · " + card.body, action: #selector(approveAlbum(_:)), keyEquivalent: "")
        item.target = self
        item.representedObject = ticket
        menu.insertItem(item, at: 2)
        approvalItem = item
    }

    @objc private func approveAlbum(_ item: NSMenuItem) {
        guard item === approvalItem, item.isEnabled, !window.isVisible,
              let selectedID = selectedTasks[page], selectedID == albumReviewID,
              let index = cards.firstIndex(where: { $0.id == selectedID }), cards[index].kind == "相册",
              let ticket = item.representedObject as? UInt64 else {
            approvalResults.append(false); return
        }
        let reply = albumCall("approve:\(ticket)")
        authReason = reply["pending"] as? Bool == true ? "Pending" : reply["reason"] as? String
        let accepted = reply["accepted"] as? Bool == true
        approvalResults.append(accepted)
        item.isEnabled = false
        if albumPhase == "rollback" || albumPhase == "scheduler-switch", !accepted, reply["unknown"] as? Bool == true {
            status.stringValue = "导出结果未知 · 只可核对"
        }
        if accepted { projectAlbums(0, selectID: selectedID) }
    }

    private func selectAlbumCover(_ view: UInt64, _ request: UInt64, _ text: String) {
        guard !albumSelected, window.isVisible, let selectedID = selectedTasks[page],
              selectedID == albumReviewID,
              cards.contains(where: { $0.id == selectedID && $0.kind == "相册" }),
              text.hasPrefix("select|"), text.hasSuffix("|2") else { nshReply(view, request, false); return }
        albumCall(text)
        albumSelected = true
        nshReply(view, request, true)
        DispatchQueue.main.async {
            guard view == self.nshId, self.window.isVisible else { return }
            self.projectAlbums(0, selectID: selectedID)
        }
    }

    private func testExportAuth(_ menu: NSMenu, _ before: NSDictionary) {
        let cases = [("missing", "Missing"), ("timeout", "Timeout"), ("denied", "Denied"),
                     ("approved", "Directory"), ("approved", "Pending")]
        for (input, reason) in cases {
            updateAlbumMenu()
            guard let item = approvalItem, let ticket = item.representedObject as? UInt64
            else { nativeTestFailure("P07 menu") }
            albumCall("auth-\(input)")
            if reason == "Directory" { albumCall("revoke") }
            if reason == "Pending" { albumCall("auth-delay") }
            menu.performActionForItem(at: menu.index(of: item))
            guard approvalResults.last == false, !item.isEnabled,
                  authReason == reason,
                  before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 \(reason)") }
            if reason == "Pending" {
                albumCall("revoke")
                let peer = albumCall("auth-peer")
                guard peer["peer"] as? Int == 2, peer["writes"] as? Int == 0,
                      before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 peer") }
            }
            if reason == "Directory" || reason == "Pending" { albumCall("renew") }
            albumCall("auth-approved")
            guard albumCall("approve:\(ticket)")["reason"] as? String == "Replay",
                  albumCall("auth-empty")["empty"] as? Bool == true,
                  before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 replay") }
            print("NATIVE_P07_BLOCK \(reason) replay=refused writes=0")
        }
        guard albumCall("auth-callback")["accepted"] as? Bool == false,
              albumCall("auth-empty")["empty"] as? Bool == true,
              before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 late grant") }
        print("NATIVE_P07_PASS late=refused peer=2 writes=0")
    }

    @objc private func chooseUpgrade(_ item: NSMenuItem) {
        guard let action = item.representedObject as? String else { nativeTestFailure("P09 choice") }
        albumCall(action)
        item.isEnabled = false
    }

    // Test driver follows the installed menu action using synthetic consent.
    private func upgradeChoice(_ menu: NSMenu, _ title: String, _ operation: String) {
        let item = NSMenuItem(title: title, action: #selector(chooseUpgrade(_:)), keyEquivalent: "")
        item.target = self
        item.representedObject = operation
        menu.addItem(item)
        guard menu.item(withTitle: title) === item, item.isEnabled else { nativeTestFailure("P09 prompt") }
        print(operation == "scheduler-handoff" ? "NATIVE_P04_CHOICE \(title)" : "NATIVE_P09_CHOICE \(title)")
        fflush(stdout)
        menu.performActionForItem(at: menu.index(of: item))
        guard !item.isEnabled else { nativeTestFailure("P09 choice") }
        menu.removeItem(item)
    }

    @discardableResult
    private func voice(_ op: String) -> String {
        let state = albumCall("voice:" + op)
        guard let label = state["label"] as? String, let mode = state["mode"] as? String
        else { nativeTestFailure("P06 " + op) }
        if let partial = state["draft"] as? String, input.stringValue.isEmpty {
            guard syncChat("draft", partial, ticket: chatGeneration)
            else { nativeTestFailure("M04 unsent partial") }
        }
        let muted = mode == "muted", live = mode == "active" || mode == "switching"
        interactionMenuItems["status"]?.title = label
        interactionMenuItems["resume"]?.isEnabled = muted
        interactionMenuItems["mute"]?.isEnabled = live
        interactionMenuItems["end"]?.isEnabled = mode != "stopped"
        interactionMenuItems["interrupt"]?.isEnabled = live
        companion?.presentSyntheticVoice(label, muted: muted, canMute: muted || live, canEnd: mode != "stopped")
        return label
    }

    @objc private func interactionControl(_ sender: NSMenuItem) {
        guard let action = sender.representedObject as? String, interactionMenuItems[action] === sender, sender.isEnabled else { return }
        interactionLastMenuAction = voice(action)
    }

    func albumControl(_ view: UInt64, _ command: UInt32) {
        guard view != 0, interactionId == view, page == interactionPage,
              let phase = interactionPhase, ["voice-cross", "voice-cold"].contains(phase) else { return }
        let operations = ["status", "pause", "resume"]
        guard Int(command) < operations.count else { return }
        let state = albumCall("live:" + operations[Int(command)])
        switch state["status"] as? String {
        case "running": interactionAlbum(1)
        case "pause_pending": interactionAlbum(2)
        case "paused": interactionAlbum(3)
        default: nativeTestFailure("M04 album controls")
        }
    }

    private func testInterview(_ menu: NSMenu, _ finish: @escaping (String) -> Void) {
        guard syncChat(), let side = companion, let voiceItem = interactionMenuItems["status"],
              let task = taskMenuItem else { nativeTestFailure("M05 entries") }
        let queued = albumCall("version") as NSDictionary
        let session = chatGeneration
        let deadline = Date().addingTimeInterval(12)
        let events = ["status", "m05-barge", "m05-target", "m05-wrong", "m05-stale", "m05-deliver", "m05-repeat", "m05-late"]
        let states = ["进行中", "进行中", "暂停中", "暂停中", "暂停中", "已暂停", "已暂停", "已暂停"]
        var index = 0
        var label = voice("status")
        side.show()
        menu.performActionForItem(at: 0)
        navigationButtons[interactionPage].performClick(nil)
        func poll() {
            guard Date() < deadline else { nativeTestFailure("M05 presentation at \(index) \(label)") }
            guard let root = interactionContainer, containsCaption(root, label) else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1, execute: poll)
                return
            }
            let state = "访谈转写 " + states[index]
            guard window.isVisible, root.window === window, side.isShowing, voiceItem.menu === menu, voiceItem.title == label,
                  index >= 5 || !["已停", "已暂停"].contains(where: { containsCaption(root, $0) }),
                  label.contains(state), label.hasPrefix(index == 0 ? "正在回答" : "继续听"),
                  side.testVoiceStatus == label, side.canToggleVoice, side.canEndVoice,
                  interactionMenuItems["resume"]?.isEnabled == false,
                  syncChat(), chatGeneration == session, contextId == "main", history.isEmpty,
                  side.testHistory.isEmpty else { nativeTestFailure("M05 A/B/C \(index)") }
            print("NATIVE_M05_UI \(events[index]) unix_ms=\(Int64(Date().timeIntervalSince1970 * 1000)) A=\(voiceItem.title) B=\(label) C=\(side.testVoiceStatus)")
            fflush(stdout)
            if index == 2 {
                // Waiting for the interview executor cannot block an independent AppKit confirmation.
                guard queued.isEqual(to: albumCall("version")) else { nativeTestFailure("M05 changed at interrupt") }
                navigationButtons[0].performClick(nil)
                projectAlbums(0, selectID: albumReviewID)
                window.performClose(nil)
                guard let approval = approvalItem,
                      approval.isEnabled, approval.menu === menu,
                      task.title.contains("封面第 2 张") else { nativeTestFailure("M05 approval changed") }
                menu.performActionForItem(at: menu.index(of: approval))
                let confirmed = albumCall("version")
                guard approvalResults == [false, true], confirmed["head"] as? Int == 4,
                      confirmed["writes"] as? Int == 0 else { nativeTestFailure("M05 approval") }
                print("NATIVE_M05_CONFIRM head=4 writes=0 stale=refused current=approved")
                menu.performActionForItem(at: 0)
                navigationButtons[interactionPage].performClick(nil)
            }
            if index == 5 {
                guard albumCall("m05-dispatch")["writes"] as? Int == 1 else { nativeTestFailure("M05 export") }
                albumCall("grant-result")
                guard albumCall("result")["result_label"] as? String == "已回读唯一导出 · 第二张在前"
                else { nativeTestFailure("M05 output") }
                print("NATIVE_M05_EXPORT head=6 cover=2 writes=1 readback=verified")
            }
            index += 1
            if index == events.count {
                guard albumCall("version")["writes"] as? Int == 1, voice("status") == label,
                      !NSApp.isActive else { nativeTestFailure("M05 completion") }
                print("NATIVE_M05_PASS entries=3 receipt=child cover=2 writes=1")
                finish("M05-interview")
                return
            }
            label = voice(events[index])
            DispatchQueue.main.async(execute: poll)
        }
        DispatchQueue.main.async(execute: poll)
    }

    private func testInteraction(_ phase: String, _ menu: NSMenu, _ finish: @escaping (String) -> Void) {
        let unfinished = "合成半句保留在原会话"
        guard desktopChatTest(0), syncChat(), contextId == "main", history.isEmpty,
              let side = companion else { nativeTestFailure("M04 chat open") }
        let conversation = chatGeneration
        func checkDraft() {
            guard syncChat(), chatGeneration == conversation, contextId == "main",
                  input.stringValue == unfinished, side.testDraft == unfinished,
                  history.isEmpty, side.testHistory.isEmpty else { nativeTestFailure("M04 session draft") }
        }
        let initial = albumCall("version") as NSDictionary
        func preserved() {
            checkDraft()
            let value = albumCall("p06-preserved")
            guard value["cover"] as? Int == 2, value["confirmed"] as? Bool == false,
                  value["progress"] as? Int == 2,
                  value["writes"] as? Int == 0, initial.isEqual(to: albumCall("version")),
                  albumCall("auth-empty")["empty"] as? Bool == true else { nativeTestFailure("P06 album changed") }
        }
        if phase == "voice-reopen" {
            preserved()
            guard !side.canToggleVoice, !side.canEndVoice else { nativeTestFailure("M04 auto reopen") }
            guard voice("reopen") == "synthetic-clear 已生效" else { nativeTestFailure("P06 replay") }
            print("NATIVE_P06_REOPEN_PASS duplicate_requests=4 listeners=2 segments=4 replay=0")
            print("NATIVE_M04_DRAFT_PASS process=reopen draft=sealed sent=0")
            finish("P06-reopen")
            return
        }

        let clear = "synthetic-clear 已生效", guided = "synthetic-guided 已生效"
        let both = "等待收音与播报停止后生效 · synthetic-guided"
        let remaining = "等待播报停止后生效 · synthetic-guided"
        let stopped = "已停止", muted = "语音已静音"
        func expect(_ op: String, _ label: String) {
            let actual = voice(op)
            guard actual == label else { nativeTestFailure("P06 \(op) \(actual) expected \(label)") }
        }
        func systemAction(_ name: String, _ expected: String) {
            guard !window.isVisible, let item = interactionMenuItems[name], item.isEnabled, item.menu === menu
            else { nativeTestFailure("P06 hidden window menu") }
            interactionLastMenuAction = ""
            menu.performActionForItem(at: menu.index(of: item))
            guard interactionLastMenuAction == expected, interactionMenuItems["status"]?.title == expected,
                  side.testVoiceStatus == expected else { nativeTestFailure("P06 menu \(name) \(interactionLastMenuAction)") }
        }
        if phase == "voice-cross" || phase == "voice-cold" {
            let cold = phase == "voice-cold"
            let deadline = Date().addingTimeInterval(15)
            func record(_ op: String, _ expected: String) {
                let result = albumCall("live:" + op)
                guard result["status"] as? String == expected, result["writes"] as? Int == 0,
                      albumCall("auth-empty")["empty"] as? Bool == true else { nativeTestFailure("M04 album " + op) }
            }
            func openPage() {
                menu.performActionForItem(at: 0)
                navigationButtons[interactionPage].performClick(nil)
            }
            func closePage() {
                navigationButtons[0].performClick(nil)
                window.performClose(nil)
                guard !window.isVisible, interactionId == 0, interactionContainer == nil, !side.isShowing
                else { nativeTestFailure("M04 controls still present") }
            }
            side.closeForTest()
            if cold {
                checkDraft()
                guard !side.canToggleVoice, !side.canEndVoice else { nativeTestFailure("M04 cold voice") }
                record("restore", "paused")
            } else {
                expect("start-cross", clear)
                record("tick", "running")
            }
            openPage()
            var stage = cold ? 3 : 0
            func pollAlbum() {
                guard Date() < deadline else { nativeTestFailure("M04 album stage \(stage)") }
                defer {
                    if stage < 7 { DispatchQueue.main.asyncAfter(deadline: .now() + 0.12, execute: pollAlbum) }
                }
                switch stage {
                case 0:
                    guard let root = interactionContainer, containsCaption(root, "相册执行端 进行中"),
                          let pause = nshControl(root, "暂停相册") else { return }
                    stage = 1
                    guard pause.accessibilityPerformPress() else { nativeTestFailure("M04 request") }
                case 1:
                    guard let root = interactionContainer, containsCaption(root, "相册执行端 暂停中") else { return }
                    record("tick", "pause_pending")
                    closePage()
                    record("ack", "paused")
                    record("tick", "paused")
                    systemAction("mute", "等待收音与播报停止后生效 · 停止")
                    expect("playback", "等待收音停止后生效 · 停止")
                    record("tick", "paused")
                    expect("capture", muted)
                    record("tick", "paused")
                    checkDraft()
                    systemAction("resume", clear)
                    record("tick", "paused")
                    expect("fresh-input", clear)
                    record("tick", "paused")
                    checkDraft()
                    systemAction("end", "等待收音与播报停止后生效 · 停止")
                    expect("capture", "等待播报停止后生效 · 停止")
                    expect("playback", stopped)
                    record("hold", "paused")
                    checkDraft()
                    openPage()
                    stage = 2
                case 2:
                    guard let root = interactionContainer, containsCaption(root, "相册执行端 已暂停") else { return }
                    stage = 7
                    print("NATIVE_M04_ALBUM_PASS same_process=1 hidden=1 peer=7 draft=unsent exports=0")
                    finish("M04-paused")
                case 3:
                    guard let root = interactionContainer, containsCaption(root, "相册执行端 已暂停"),
                          let button = nshControl(root, "继续相册") else { return }
                    stage = 4
                    guard button.accessibilityPerformPress() else { nativeTestFailure("M04 explicit album resume") }
                case 4:
                    guard let root = interactionContainer, containsCaption(root, "相册执行端 进行中") else { return }
                    record("tick", "running")
                    checkDraft()
                    record("review", "review")
                    navigationButtons[0].performClick(nil)
                    projectAlbums(0, bind: true)
                    stage = 5
                case 5:
                    guard let listView = tasksContainer, let review = nshControl(listView, "任务 待确认") else { return }
                    stage = 6
                    guard review.accessibilityPerformPress() else { nativeTestFailure("M04 review again") }
                case 6:
                    guard let root = nshContainer, containsCaption(root, "当前封面：第 2 张"),
                          let current = approvalItem, current.isEnabled, menu.index(of: current) >= 0 else { return }
                    window.performClose(nil)
                    menu.performActionForItem(at: menu.index(of: current))
                    guard approvalResults == [true], let ticket = current.representedObject as? UInt64,
                          albumCall("approve:\(ticket)")["accepted"] as? Bool == false,
                          albumCall("live:dispatch")["writes"] as? Int == 1,
                          albumCall("live:verify")["writes"] as? Int == 1 else { nativeTestFailure("M04 unique result") }
                    checkDraft()
                    stage = 7
                    print("NATIVE_M04_ALBUM_COLD_PASS paused=1 explicit=1 reconfirmed=1 stale=denied cover=2 writes=1")
                    finish("M04-explicit")
                default: nativeTestFailure("M04 cross stage")
                }
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: pollAlbum)
            return
        }
        func observeSide(_ event: String, _ label: String, main: Bool, shown: Bool) {
            let c = side.testWindow
            guard !NSApp.isActive, !window.isKeyWindow, !c.isKeyWindow,
                  window.isVisible == main, c.isVisible == shown, companion === side,
                  side.testVoiceStatus == label, side.hasVoiceLabelForTest, interactionMenuItems["status"]?.title == label,
                  chatGeneration == conversation, contextId == "main", history.isEmpty,
                  input.stringValue == unfinished, side.testDraft == unfinished
            else { nativeTestFailure("M06 \(event)") }
            // Read both controls before querying Rust. voice() would repaint a stale label.
            guard albumCall("voice:status")["label"] as? String == label else { nativeTestFailure("M06 host \(event)") }
            print("NATIVE_M06_WINDOW \(event) active=0 key=none B=\(main) C=\(shown)" +
                  " B_exposed=\(window.occlusionState.contains(.visible)) C_exposed=\(c.occlusionState.contains(.visible))" +
                  " B_space=\(window.isOnActiveSpace) C_space=\(c.isOnActiveSpace) voice=\(label)")
        }
        func controls(_ stage: String) {
            for name in ["mute", "interrupt", "emergency"] {
                expect("start-\(stage)-\(name)", clear)
                if stage != "before" { expect("switch", both) }
                if stage == "after" {
                    expect("playback", "等待收音停止后生效 · synthetic-guided")
                    expect("capture", guided)
                }
                let active = stage == "after" ? guided : clear
                if name == "interrupt" {
                    if stage == "during" {
                        systemAction(name, "等待收音停止后生效 · synthetic-guided")
                        expect("capture", guided)
                    } else {
                        systemAction(name, active)
                    }
                } else {
                    let stopping = "等待收音与播报停止后生效 · 停止"
                    if stage == "during" && name == "mute" {
                        guard !window.isVisible, !side.isShowing else { nativeTestFailure("M04 hidden B/C") }
                        menu.performActionForItem(at: 1)
                        guard side.isShowing, side.canToggleVoice else { nativeTestFailure("M04 C mute") }
                        side.pressVoiceForTest()
                        guard side.testVoiceStatus == stopping else { nativeTestFailure("M04 C waiting") }
                        side.closeForTest()
                    } else {
                        systemAction(name, stopping)
                    }
                    guard interactionMenuItems["resume"]?.isEnabled == false, !side.canToggleVoice
                    else { nativeTestFailure("M04 premature resume") }
                    expect("capture", "等待播报停止后生效 · 停止")
                    guard interactionMenuItems["resume"]?.isEnabled == false else { nativeTestFailure("M04 partial") }
                    if name == "mute" {
                        guard !window.isVisible, !side.canToggleVoice else { nativeTestFailure("M04 premature C") }
                        expect("playback", muted)
                        expect("switch-muted", muted)
                        preserved()
                        menu.performActionForItem(at: 1)
                        guard side.isShowing, side.canToggleVoice, side.testVoiceStatus == muted,
                              interactionMenuItems["resume"]?.isEnabled == true
                        else { nativeTestFailure("M04 hidden mute") }
                        if stage == "during" {
                            observeSide("muted", muted, main: false, shown: true)
                            side.closeForTest()
                            observeSide("muted-hidden", muted, main: false, shown: false)
                            menu.performActionForItem(at: 1)
                            observeSide("muted-back", muted, main: false, shown: true)
                            side.pressVoiceForTest()
                            guard side.testVoiceStatus == active else { nativeTestFailure("M04 C resume") }
                        } else {
                            systemAction("resume", active)
                        }
                        guard let item = interactionMenuItems["resume"], !item.isEnabled
                        else { nativeTestFailure("M04 resume enabled twice") }
                        interactionControl(item)
                        expect("status", active)
                        expect("fresh-input", active)
                        side.endVoiceForTest()
                        guard side.testVoiceStatus == stopping else { nativeTestFailure("M04 C end") }
                        expect("playback", "等待收音停止后生效 · 停止")
                        expect("capture", stopped)
                        side.closeForTest()
                        menu.performActionForItem(at: 0)
                        window.performClose(nil)
                        expect("status", stopped)
                        guard !side.canToggleVoice, !side.canEndVoice else { nativeTestFailure("M04 ended") }
                        print("NATIVE_M04_RESUME_PASS stage=\(stage) same_session=1 replay=0 sent=0 writes=0")
                    } else {
                        expect("playback", stopped)
                    }
                    expect("repeat-stop", stopped)
                }
                preserved()
                print("NATIVE_P06_MENU_PASS stage=\(stage) action=\(name) hidden=1 writes=0")
            }
        }
        companion?.closeForTest()
        controls("before")
        for action in ["end", "emergency", "revoke", "replace-grant"] {
            expect("start-muted-" + action, clear)
            systemAction("mute", "等待收音与播报停止后生效 · 停止")
            expect("playback", "等待收音停止后生效 · 停止")
            expect("capture", muted)
            if action == "revoke" {
                expect("revoke", stopped)
                expect("regrant", stopped)
            } else if action == "replace-grant" {
                expect(action, stopped)
            } else { systemAction(action, stopped) }
            guard interactionMenuItems["resume"]?.isEnabled == false, !side.canToggleVoice
            else { nativeTestFailure("M04 cancelled resume") }
            expect("status", stopped)
            menu.performActionForItem(at: 1)
            guard side.isShowing, !side.canToggleVoice, !side.canEndVoice, side.testVoiceStatus == stopped
            else { nativeTestFailure("M04 automatic restart") }
            side.closeForTest()
            preserved()
            print("NATIVE_M04_CANCEL_PASS action=\(action) resumed=0 writes=0")
        }
        expect("start-revoked", clear)
        expect("switch", both)
        expect("revoke", "等待收音与播报停止后生效 · 停止")
        expect("playback", "等待收音停止后生效 · 停止")
        expect("capture", stopped)
        expect("regrant", stopped)
        print("NATIVE_P06_REVOKE_PASS waiting=cancelled regrant=stopped late=denied")
        expect("start-switch", clear)
        menu.performActionForItem(at: 0)
        navigationButtons[interactionPage].performClick(nil)
        let deadline = Date().addingTimeInterval(12)
        var step = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("P06 NSH step \(step) " + voice("status")) }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.12, execute: poll) }
            if step == 4 {
                guard let chat = chatContainer, chat.window === window, input.window === window,
                      chatSeen(chatId), nshControl(chat, "会话 主对话") != nil else { return }
                observeSide("returned", guided, main: true, shown: false)
                checkDraft()
                navigationButtons[0].performClick(nil)
                window.performClose(nil)
                controls("during")
                controls("after")
                preserved()
                print("NATIVE_M06_PASS chat=main draft=preserved sent=0 active=guided muted=retained")
                print("NATIVE_P06_REVIEW_PASS cover=2 draft=verified progress=2 review=1 confirmed=0 writes=0")
                print("NATIVE_M04_DRAFT_PASS process=switch same_chat=1 sent=0")
                finish("P06-pending")
                return
            }
            guard let root = interactionContainer else { return }
            switch step {
            case 0:
                guard containsCaption(root, clear), let button = nshControl(root, "切换交互方式") else { return }
                step = 1
                guard button.accessibilityPerformPress() else { nativeTestFailure("P06 switch button") }
            case 1:
                guard containsCaption(root, both) else { return }
                expect("capture", remaining)
                step = 2
            case 2:
                guard containsCaption(root, remaining) else { return }
                expect("playback", guided)
                step = 3
            case 3:
                guard containsCaption(root, guided) else { return }
                navigationButtons[0].performClick(nil)
                window.performClose(nil)
                guard interactionId == 0, interactionContainer == nil else { nativeTestFailure("P06 page still mounted") }
                print("NATIVE_P06_SWITCH_PASS clear->guided capture=1 playback=1 late=stale duplicate=refused callback=1")
                menu.performActionForItem(at: 1)
                observeSide("open", guided, main: false, shown: true)
                side.closeForTest()
                observeSide("hidden", guided, main: false, shown: false)
                menu.performActionForItem(at: 1)
                observeSide("reopen", guided, main: false, shown: true)
                side.openMainForTest()
                observeSide("both", guided, main: true, shown: true)
                navigationButtons[1].performClick(nil)
                side.closeForTest()
                step = 4
            default: nativeTestFailure("P06 stage")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: poll)
    }

    private func testAlbumEntries(_ phase: String) {
        guard let menu = statusItem?.menu, ["scheduler-switch", "scheduler-offline", "scheduler-query", "scheduler-audit", "agent-switch", "agent-audit", "voice-switch", "voice-reopen", "voice-interview", "voice-cross", "voice-cold", "create", "resume", "verify", "denied", "multi", "auth", "auth-before", "auth-after", "auth-reopen", "auth-audit", "upgrade", "rollback", "reconcile"].contains(phase)
        else { nativeTestFailure("M02 mode") }
        let readOnly = phase == "verify"
        let reopened = phase == "resume" || phase == "rollback" || phase == "voice-reopen" || phase == "auth-reopen"
        let schedule = phase.hasPrefix("scheduler-")
        if reopened || phase == "reconcile" || phase == "voice-cold" || phase == "agent-audit" || phase == "auth-audit" || (schedule && phase != "scheduler-switch") {
            albumCall("init-existing")
            albumCall("resume")
            if phase == "rollback" {
                upgradeChoice(menu, "确认已停用 · 保留草稿和任务 · 手动回退画册 1.0.0", "upgrade-rollback")
            }
        } else if readOnly {
            albumCall("init-existing")
        } else {
            albumCall("setup")
        }
        if phase == "agent-audit" {
            guard desktopChatTest(0), albumCall("agent-events")["events"] as? Int == 3
            else { nativeTestFailure("P03 transcript reopen") }
        }
        if phase == "voice-cold" {
            testInteraction(phase, menu, finish)
            return
        }
        if phase == "multi" { testMultiTaskDiscovery(menu); return }
        projectAlbums(0, bind: true)
        let deadline = Date().addingTimeInterval(24)
        guard let albumCard = cards.first(where: { $0.title == "待确认" || $0.title == "已完成" ||
                  (phase == "scheduler-offline" && $0.body.contains("封面第 2 张")) }),
              let otherCard = cards.first(where: { $0.title == "进行中" && $0.id != albumCard.id }) else { nativeTestFailure("initial task identities") }
        let otherID = otherCard.id, albumID = albumCard.id
        func finish(_ signal: String) {
            let stats = albumCall("version")
            guard let head = stats["head"] as? Int, let other = stats["other"] as? Int,
                  let writes = stats["writes"] as? Int else { nativeTestFailure("metrics") }
            print("NATIVE_M02_PASS \(signal) checkpoints=\(head) other=\(other) writes=\(writes)")
            fflush(stdout); NSApp.terminate(nil)
        }
        func albumIndex() -> Int? { cards.firstIndex(where: { $0.id == albumID }) }
        if phase == "scheduler-offline" {
            guard !NSApp.isActive, approvalItem == nil, albumCard.title == "进行中", albumCard.body.contains("封面第 2 张")
            else { nativeTestFailure("P04 premature completion") }
            print("NATIVE_P04_PENDING cover=2 receipt=none approval=none")
            finish("P04-unknown")
            return
        }
        if phase == "reconcile" || phase == "agent-audit" || phase == "scheduler-query" || phase == "scheduler-audit" || phase == "auth-audit" {
            guard albumCard.title == "已完成",
                  approvalItem == nil else { nativeTestFailure("P09 query summary") }
            if schedule {
                albumCall("p04-result")
            } else if phase == "agent-audit" {
                print("NATIVE_P03_REOPEN pid=\(getpid()) transcript=3 review=none")
            } else if phase != "auth-audit" {
                print("NATIVE_P09_QUERY reissue=denied reconcile=verified repeat=denied writes=0")
            }
            albumStage = 5
            projectAlbums(0, selectID: albumID)
        }
        func poll() {
            guard Date() < deadline else { nativeTestFailure("M02 controls \(albumStage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            if albumStage == 9 { return }
            if albumStage >= 6 {
                guard page == 3, cards.count == 1, cards[0].id == selectedTasks[0],
                      cards[0].id == selectedTasks[3], let root = tasksContainer,
                      nshControl(root, "任务 已完成") != nil, nshControl(root, "任务 待确认") == nil,
                      nshControl(root, "任务 进行中") == nil else { return }
                if albumStage == 6 {
                    guard let detailRoot = detailTasksContainer, let action = nshControl(detailRoot, "操作 回读受保护结果") else { return }
                    albumStage = 7
                    guard action.accessibilityPerformPress() else { nativeTestFailure("result control") }
                } else if albumStage == 8, let root = nshContainer, containsCaption(root, "当前封面：第 2 张"),
                          containsCaption(root, "已回读唯一导出"), nshControl(root, "当前封面预览") != nil {
                    if (phase.hasPrefix("agent-") || schedule) && NSApp.isActive { nativeTestFailure("album foreground") }
                    finish("export-one-result-cover-2")
                }
                return
            }
            guard let listView = tasksContainer, nshControl(listView, "任务 进行中") != nil,
                  cards.count == 2, let otherNow = cards.first(where: { $0.id == otherID }),
                  otherNow.body == otherCard.body, let albumNow = albumIndex() else { return }
            let done = nshControl(listView, "任务 已完成")
            let review = nshControl(listView, "任务 待确认")
            switch albumStage {
            case 0:
                guard selectedTasks[page] == otherID, approvalItem == nil,
                      let button = readOnly ? done : review else { return }
                albumStage = 1
                guard button.accessibilityPerformPress() else { nativeTestFailure("select review") }
            case 1:
                guard selectedTasks[page] == albumID else { return }
                if readOnly {
                    guard tasksSeen(detailTasksId), detailTasksContainer != nil else { return }
                    guard done != nil, approvalItem == nil, cards[albumNow].body.contains("封面第 2 张"), review == nil,
                          status.stringValue == cards[albumNow].body, taskMenuItem?.title == cards[albumNow].body,
                          nshId == 0 else { nativeTestFailure("read only") }
                    guard albumCall("result-denied")["denied"] as? Bool == true else { nativeTestFailure("summary had delivery rights") }
                    finish("metadata-only-reopen")
                    return
                }
                guard let root = nshContainer, let button = nshControl(root, "选择第 2 张封面"),
                      tasksSeen(tasksId) else { return }
                if phase == "voice-interview" {
                    guard desktopChatTest(0), companion != nil,
                          voice("start-interview").hasPrefix("正在回答") else { nativeTestFailure("M05 start") }
                }
                if !reopened {
                    guard cards[albumNow].body.contains("封面第 1 张"), approvalItem == nil, button.accessibilityPerformPress()
                    else { nativeTestFailure("cover button") }
                }
                albumStage = 2
            case 2:
                if phase == "auth-reopen" {
                    guard let host = nshContainer,
                          containsCaption(host, "当前封面：第 2 张"), let index = albumIndex(),
                          cards[index].body.contains("封面第 2 张") else { return }
                    guard approvalItem == nil else { nativeTestFailure("P07 unauthorized ticket") }
                    let before = albumCall("version") as NSDictionary
                    guard before["head"] as? Int == 5, before["writes"] as? Int == 0,
                          before["other"] as? Int == 2, let old = oldApprovalTicket else {
                        nativeTestFailure("P07 reopen state")
                    }
                    let review = albumCall("auth-review")
                    guard review["cover"] as? Int == 2, review["progress"] as? Int == 2,
                          review["confirmed"] as? Bool == false, review["receipt"] as? Bool == false,
                          review["writes"] as? Int == 0, review["reviews"] as? Int == 0,
                          review["pending"] as? Bool == false,
                          albumCall("approve:\(old)")["accepted"] as? Bool == false,
                          albumCall("auth-callback")["accepted"] as? Bool == false,
                          albumCall("auth-callback")["reason"] as? String == "NoPending",
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 review") }
                    print("NATIVE_P07_REVIEW cover=2 draft=2 pending=1 writes=0 old=refused late=refused other=2")
                    fflush(stdout)
                    albumStage = 3
                    guard let running = nshControl(listView, "任务 进行中"), running.accessibilityPerformPress()
                    else { nativeTestFailure("other NSH task") }
                    return
                }
                guard let current = approvalItem, let host = nshContainer,
                      containsCaption(host, "当前封面：第 2 张"), let index = albumIndex(),
                      cards[index].body.contains("封面第 2 张"),
                      current.title == "确认导出 · " + cards[index].body else { return }
                if phase == "agent-switch", oldApproval == nil {
                    guard desktopChatTest(0), let ticket = current.representedObject as? UInt64,
                          albumCall("version")["head"] as? Int == 3 else { nativeTestFailure("P03 pending") }
                    oldApproval = current
                    guard albumCall("agent-switch")["pending"] as? Bool == true
                    else { nativeTestFailure("P03 handoff") }
                    let saved = albumCall("version") as NSDictionary
                    guard saved["head"] as? Int == 5, saved["writes"] as? Int == 0,
                          albumCall("approve:\(ticket)")["accepted"] as? Bool == false,
                          saved.isEqual(to: albumCall("version")) else { nativeTestFailure("P03 old ticket") }
                    projectAlbums(0, selectID: albumID)
                    return
                }
                if oldApproval == nil { oldApproval = current }
                albumStage = 3
                guard let running = nshControl(listView, "任务 进行中"), running.accessibilityPerformPress()
                else { nativeTestFailure("other NSH task") }
            case 3:
                guard selectedTasks[page] == otherID, nshId == 0, approvalItem == nil,
                      status.stringValue == otherCard.body, let button = review else { return }
                albumStage = 4
                guard button.accessibilityPerformPress() else { nativeTestFailure("return to album") }
            case 4:
                if phase == "auth-reopen" {
                    guard let root = nshContainer, containsCaption(root, "当前封面：第 2 张"),
                          selectedTasks[page] == albumID, let index = albumIndex(),
                          approvalItem == nil, oldApproval == nil,
                          taskMenuItem?.title == cards[index].body else { return }
                    let before = albumCall("version") as NSDictionary
                    guard before["head"] as? Int == 5, before["writes"] as? Int == 0,
                          before["other"] as? Int == 2, let old = oldApprovalTicket else {
                        nativeTestFailure("P07 reopen before")
                    }
                    albumCall("renew")
                    guard albumCall("approve:\(old)")["accepted"] as? Bool == false,
                          albumCall("auth-callback")["accepted"] as? Bool == false,
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 old after renew") }
                    updateAlbumMenu()
                    guard let fresh = approvalItem, fresh.isEnabled,
                          let newTicket = fresh.representedObject as? UInt64, newTicket != old,
                          fresh.title == "确认导出 · " + cards[index].body,
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 fresh ticket") }
                    print("NATIVE_P07_RECOVER renewed=1 old=refused late=refused fresh=1 writes=0")
                    fflush(stdout)
                    window.performClose(nil)
                    guard !window.isVisible, fresh.isEnabled, menu.index(of: fresh) >= 0 else {
                        nativeTestFailure("P07 hidden and A active")
                    }
                    menu.performActionForItem(at: menu.index(of: fresh))
                    let after = albumCall("version") as NSDictionary
                    guard approvalResults.last == true, approvalItem == nil,
                          after["head"] as? Int == 8,
                          after["writes"] as? Int == 1, after["other"] as? Int == 2 else {
                        nativeTestFailure("P07 confirm")
                    }
                    guard let duplicate = fresh.action,
                          NSApp.sendAction(duplicate, to: fresh.target, from: fresh),
                          approvalResults.last == false,
                          albumCall("approve:\(newTicket)")["accepted"] as? Bool == false,
                          after.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 duplicate") }
                    menu.performActionForItem(at: 0)
                    projectAlbums(0, selectID: albumID)
                    albumStage = 5
                    return
                }
                guard let root = nshContainer, containsCaption(root, "当前封面：第 2 张"),
                      selectedTasks[page] == albumID, let index = albumIndex(),
                      let current = approvalItem, current.isEnabled,
                      current.title == "确认导出 · " + cards[index].body, taskMenuItem?.title == cards[index].body,
                      let retired = oldApproval, retired !== current else { return }
                window.performClose(nil)
                guard !window.isVisible, companion?.hasTaskState(cards[index].body) == true,
                      current.isEnabled, menu.index(of: current) >= 0 else { nativeTestFailure("B hidden and A active") }
                let before = albumCall("version") as NSDictionary
                guard before["writes"] as? Int == 0, before["head"] as? Int == (reopened || phase == "agent-switch" ? 5 : 3),
                      before["other"] as? Int == 2 else { nativeTestFailure("before approval") }
                print("NATIVE_M02_BEFORE: review=1 confirmed=0 summary_cover=2 writes=0")
                if schedule { fflush(stdout) }
                guard let action = retired.action, NSApp.sendAction(action, to: retired.target, from: retired)
                else { nativeTestFailure("retired callback not dispatched") }
                guard approvalResults == [false], before.isEqual(to: albumCall("version")) else { nativeTestFailure("old action") }
                if phase == "agent-switch" {
                    guard !NSApp.isActive, let old = retired.representedObject as? UInt64,
                          let ticket = current.representedObject as? UInt64,
                          let repeatAction = current.action else { nativeTestFailure("P03 menu") }
                    menu.performActionForItem(at: menu.index(of: current))
                    guard approvalResults == [false, true], albumCall("version")["writes"] as? Int == 0,
                          albumCall("agent-dispatch:\(old)")["writes"] as? Int == 1 else { nativeTestFailure("P03 confirmation") }
                    let done = albumCall("version") as NSDictionary
                    guard NSApp.sendAction(repeatAction, to: current.target, from: current),
                          approvalResults == [false, true, false], approvalItem == nil,
                          albumCall("approve:\(ticket)")["accepted"] as? Bool == false,
                          done.isEqual(to: albumCall("version")), done["writes"] as? Int == 1
                    else { nativeTestFailure("P03 duplicate") }
                    print("NATIVE_P03_MENU_PASS second=1 retired=denied accepted=1 duplicate=denied writes=1")
                    menu.performActionForItem(at: 0)
                    projectAlbums(0, selectID: albumID)
                    albumStage = 5
                    return
                }
                if phase == "voice-interview" {
                    albumStage = 9
                    testInterview(menu, finish)
                    return
                }
                if interactionPhase != nil {
                    albumStage = 9
                    if phase == "voice-cross" {
                        menu.performActionForItem(at: menu.index(of: current))
                        guard approvalResults == [false, true] else { nativeTestFailure("M04 confirm before enqueue") }
                    }
                    testInteraction(phase, menu, finish)
                    return
                }
                if phase == "create" { finish("cover-2-pending"); return }
                if phase == "upgrade" {
                    let proposal = albumCall("upgrade-preview")
                    guard let action = proposal["action"] as? String, action.hasPrefix("network."),
                          let version = proposal["version"] as? String, let original = proposal["original"] as? String,
                          let id = current.representedObject as? UInt64 else { nativeTestFailure("P09 permission") }
                    upgradeChoice(menu, "画册 \(original) → \(version) 新增联网 · \(action) · 拒绝并保留旧版", "upgrade-deny")
                    guard before.isEqual(to: albumCall("version")) else { nativeTestFailure("P09 denial") }
                    upgradeChoice(menu, "停用并注销画册 · 保留封面、进度和待确认草稿 · 重装原版", "upgrade-reinstall")
                    guard albumCall("approve:\(id)")["accepted"] as? Bool == false,
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("P09 reinstalled preview") }
                    print("NATIVE_P09_REINSTALL old=refused callbacks=0 fresh=1 duplicate=refused writes=0")
                    upgradeChoice(menu, "模拟同意新增联网 · 停用旧版并尝试升级", "upgrade-stop")
                    menu.performActionForItem(at: menu.index(of: current))
                    guard approvalResults == [false, false],
                          albumCall("approve:\(id)")["accepted"] as? Bool == false,
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("P09 retired grant") }
                    print("NATIVE_P09_FAILURE old=refused stopped=1 init=1 persistent=1 auto=0 writes=0")
                    finish("P09-blocked")
                    return
                }
                if phase == "rollback" || phase == "scheduler-switch" {
                    if phase == "rollback" {
                        print("NATIVE_P09_REVIEW explicit=1 cover=2 progress=2 draft=verified pending=1 writes=0")
                    }
                    menu.performActionForItem(at: menu.index(of: current))
                    guard let ticket = current.representedObject as? UInt64,
                          approvalResults == [false, false], !current.isEnabled,
                          albumCall("approve:\(ticket)")["accepted"] as? Bool == false
                    else { nativeTestFailure("P09 submitted twice") }
                    guard status.stringValue == "导出结果未知 · 只可核对" else { nativeTestFailure("P09 receipt status") }
                    if phase == "scheduler-switch" {
                        guard !NSApp.isActive, albumCall("version")["writes"] as? Int == 1,
                              albumCall("version")["head"] as? Int == 5 else { nativeTestFailure("P04 write") }
                        print("NATIVE_P04_MENU cover=2 explicit=1 receipt=unknown retired=denied repeat=denied writes=1")
                        fflush(stdout)
                        upgradeChoice(menu, "调度 轮询 1 → 优先级 1 · 当前相册 · 本机 · 无新增权限 · 先核对", "scheduler-handoff")
                        guard albumCall("approve:\(ticket)")["accepted"] as? Bool == false,
                              albumCall("version")["head"] as? Int == 7, !NSApp.isActive else { nativeTestFailure("P04 late click") }
                        finish("P04-pending")
                        return
                    }
                    print("NATIVE_P09_UNKNOWN submitted=1 receipt=0 repeat=denied writes=1")
                    finish("P09-unknown")
                    return
                }
                if phase == "auth" {
                    testExportAuth(menu, before)
                } else if phase == "auth-before" || phase == "auth-after" {
                    guard let ticket = current.representedObject as? UInt64 else { nativeTestFailure("P07 ticket") }
                    albumCall("auth-approved")
                    if phase == "auth-before" {
                        albumCall("revoke")
                        menu.performActionForItem(at: menu.index(of: current))
                        guard approvalResults.last == false, authReason == "Directory",
                              before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 before") }
                    } else {
                        albumCall("auth-delay")
                        menu.performActionForItem(at: menu.index(of: current))
                        guard approvalResults.last == false, authReason == "Pending",
                              before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 after pending") }
                        albumCall("revoke")
                        guard before.isEqual(to: albumCall("version")) else { nativeTestFailure("P07 after revoke") }
                    }
                    print("NATIVE_P07_STOP \(phase) ticket=\(ticket) writes=0")
                    fflush(stdout)
                    finish("revoked-pending")
                    return
                } else {
                    albumCall("revoke")
                    menu.performActionForItem(at: menu.index(of: current))
                    guard approvalResults == [false, false], before.isEqual(to: albumCall("version"))
                    else { nativeTestFailure("revoked") }
                }
                if phase == "denied" {
                    standaloneSessionResigned(Notification(name: NSWorkspace.sessionDidResignActiveNotification))
                    guard let stale = current.action, NSApp.sendAction(stale, to: current.target, from: current),
                          approvalResults == [false, false, false], approvalItem == nil, cards.isEmpty,
                          taskMenuItem?.title == NativeAvailability.locked, companion?.hasLockedPresentation == true,
                          before.isEqual(to: albumCall("version")) else { nativeTestFailure("session reset") }
                    finish("revoked-zero")
                    return
                }
                if phase != "auth" { albumCall("renew") }
                guard let old = current.representedObject as? UInt64,
                      albumCall("approve:\(old)")["accepted"] as? Bool == false,
                      before.isEqual(to: albumCall("version")) else { nativeTestFailure("old grant revived") }
                updateAlbumMenu()
                guard let fresh = approvalItem else { nativeTestFailure("new ticket") }
                menu.performActionForItem(at: menu.index(of: fresh))
                guard approvalResults.last == true, approvalItem == nil, !window.isVisible else { nativeTestFailure("A approve") }
                let after = albumCall("version") as NSDictionary
                guard let duplicate = fresh.action, NSApp.sendAction(duplicate, to: fresh.target, from: fresh)
                else { nativeTestFailure("second callback not dispatched") }
                let rejected = Array(repeating: false, count: phase == "auth" ? 6 : 2)
                guard approvalResults == rejected + [true, false],
                      let currentTicket = fresh.representedObject as? UInt64,
                      albumCall("approve:\(currentTicket)")["accepted"] as? Bool == false,
                      after.isEqual(to: albumCall("version")) else { nativeTestFailure("duplicate write") }
                print("NATIVE_M02_MENU_PASS: old choice, revoked, old grant, duplicate refused")
                menu.performActionForItem(at: 0)
                // Rebuild the same atomic snapshot on the reopened main window.
                projectAlbums(0, selectID: albumID)
                albumStage = 5
            case 5:
                guard window.isVisible, done != nil, review == nil, detailTasksContainer != nil, tasksSeen(detailTasksId) else { return }
                guard let index = albumIndex(), cards[index].body.contains("封面第 2 张"),
                      selectedTasks[page] == albumID, taskMenuItem?.title == cards[index].body,
                      approvalItem == nil else { nativeTestFailure("result summary") }
                guard albumCall("result-denied")["denied"] as? Bool == true else { nativeTestFailure("missing delivery scope") }
                navigationButtons[3].performClick(nil)
                guard page == 3 else { nativeTestFailure("B history") }
                projectAlbums(0, selectID: albumID)
                albumStage = 6
            default: nativeTestFailure("album driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3, execute: poll)
    }

    private func testMultiTaskDiscovery(_ menu: NSMenu) {
        albumCall("snapshot-bind")
        projectAlbums(0)
        let deadline = Date().addingTimeInterval(24)
        guard cards.count == 2, let review = cards.first(where: { $0.title == "待确认" }),
              let other = cards.first(where: { $0.title == "进行中" }),
              review.id != other.id, albumReviewID == review.id else { nativeTestFailure("discovery initial") }
        var stage = 0
        var addedID = ""
        var oldGeneration = ""
        var oldView: UInt64 = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("discovery stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            switch stage {
            case 0:
                guard let listView = tasksContainer, tasksSeen(tasksId), tasksSeen(detailTasksId),
                      nshControl(listView, "任务 待确认") != nil, nshControl(listView, "任务 进行中") != nil,
                      selectedTasks[page] == other.id,
                      let button = nshControl(listView, "任务 待确认") else { return }
                oldView = tasksId
                stage = 1
                guard button.accessibilityPerformPress() else { nativeTestFailure("discovery select") }
            case 1:
                guard selectedTasks[page] == review.id,
                      let index = cards.firstIndex(where: { $0.id == review.id }),
                      cards[index].body == review.body, cards[index].kind == "相册",
                      let root = nshContainer, nshControl(root, "选择第 2 张封面") != nil else { return }
                guard status.stringValue == review.body, taskMenuItem?.title == review.body,
                      companion?.hasTaskState(review.body) == true, approvalItem == nil,
                      (albumCall("version")["reads"] as? Int) == 2 else { nativeTestFailure("discovery switch state") }
                stage = 2
            case 2:
                guard let listView = tasksContainer, let button = nshControl(listView, "任务 进行中"),
                      button.accessibilityPerformPress() else { return }
                stage = 3
            case 3:
                guard selectedTasks[page] == other.id, status.stringValue == other.body,
                      taskMenuItem?.title == other.body, companion?.hasTaskState(other.body) == true,
                      approvalItem == nil else { return }
                oldGeneration = generation
                oldView = tasksId
                let added = albumCall("add-extra")
                guard let id = added["id"] as? String, !id.isEmpty else { nativeTestFailure("add extra") }
                addedID = id
                projectAlbums(0, selectID: other.id)
                guard cards.count == 3, cards.contains(where: { $0.id == addedID }),
                      generation != oldGeneration, selectedTasks[page] == other.id else { nativeTestFailure("added snapshot") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks[page] == other.id else { nativeTestFailure("stale after add") }
                stage = 4
            case 4:
                guard let listView = tasksContainer, nshControlCount(listView, "任务 进行中") == 2,
                      nshControl(listView, "任务 待确认") != nil, tasksSeen(tasksId) else { return }
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("remove-extra")
                projectAlbums(0, selectID: other.id)
                guard cards.count == 2, !cards.contains(where: { $0.id == addedID }),
                      generation != oldGeneration, selectedTasks[page] == other.id else { nativeTestFailure("removed snapshot") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks[page] == other.id else { nativeTestFailure("stale after remove") }
                stage = 5
            case 5:
                guard let listView = tasksContainer, nshControlCount(listView, "任务 进行中") == 1,
                      nshControl(listView, "任务 待确认") != nil else { return }
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("remove-other")
                projectAlbums(0)
                guard cards.count == 1, cards[0].id == review.id, selectedTasks[page] == review.id,
                      generation != oldGeneration, approvalItem == nil else { nativeTestFailure("removed selected") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks[page] == review.id else { nativeTestFailure("stale after selected removal") }
                _ = albumCall("restore-other")
                projectAlbums(0, selectID: other.id)
                guard cards.count == 2, cards.contains(where: { $0.id == other.id }),
                      selectedTasks[page] == other.id, generation != oldGeneration else { nativeTestFailure("restored selected") }
                stage = 6
            case 6:
                guard tasksSeen(tasksId), let listView = tasksContainer,
                      nshControl(listView, "任务 待确认") != nil else { return }
                _ = albumCall("prepare-review")
                projectAlbums(0, selectID: review.id)
                albumSelected = true
                updateAlbumMenu()
                guard let staleItem = approvalItem, staleItem.isEnabled, menu.index(of: staleItem) >= 0
                else { nativeTestFailure("approval item before revoke") }
                oldGeneration = generation
                oldView = tasksId
                let before = albumCall("version") as NSDictionary
                _ = albumCall("revoke-read")
                refreshDesktopTask()
                guard standaloneTaskState == "denied", cards.isEmpty, selectedTasks.isEmpty,
                      approvalItem == nil, !menu.items.contains(staleItem),
                      status.stringValue == "无权查看任务", taskMenuItem?.title == "无权查看任务",
                      companion?.hasTaskState("无权查看任务") == true else { nativeTestFailure("revoked with approval item") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks.isEmpty else { nativeTestFailure("stale after revoke") }
                guard let action = staleItem.action, NSApp.sendAction(action, to: staleItem.target, from: staleItem),
                      approvalResults.last == false, before.isEqual(to: albumCall("version"))
                else { nativeTestFailure("stale approval after revoke") }
                let rebindBefore = albumCall("version") as NSDictionary
                _ = albumCall("snapshot-bind")
                refreshDesktopTask()
                guard standaloneTaskState == "denied", cards.isEmpty, selectedTasks.isEmpty,
                      approvalItem == nil, rebindBefore.isEqual(to: albumCall("version"))
                else { nativeTestFailure("revoked rebind") }
                let allBefore = albumCall("version") as NSDictionary
                _ = albumCall("revoke-all-read")
                _ = albumCall("snapshot-bind")
                refreshDesktopTask()
                guard standaloneTaskState == "denied", cards.isEmpty, selectedTasks.isEmpty,
                      approvalItem == nil, allBefore.isEqual(to: albumCall("version"))
                else { nativeTestFailure("all revoked rebind") }
                _ = albumCall("renew-read")
                projectAlbums(0)
                guard cards.count == 2, generation != oldGeneration,
                      cards.contains(where: { $0.id == review.id }), cards.contains(where: { $0.id == other.id })
                else { nativeTestFailure("regrant snapshot") }
                stage = 7
            case 7:
                guard tasksSeen(tasksId), let listView = tasksContainer,
                      nshControl(listView, "任务 待确认") != nil else { return }
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("arm-atomic")
                refreshDesktopTask()
                guard standaloneTaskState == "unavailable", cards.isEmpty, selectedTasks.isEmpty,
                      status.stringValue == "任务暂不可用", taskMenuItem?.title == "任务暂不可用",
                      companion?.hasTaskState("任务暂不可用") == true else { nativeTestFailure("atomic snapshot") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks.isEmpty else { nativeTestFailure("stale after atomic") }
                projectAlbums(0)
                guard cards.count == 2, generation != oldGeneration else { nativeTestFailure("atomic recovery") }
                stage = 8
            case 8:
                guard tasksSeen(tasksId), let listView = tasksContainer,
                      nshControl(listView, "任务 待确认") != nil else { return }
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("arm-second")
                refreshDesktopTask()
                guard standaloneTaskState == "unavailable", cards.isEmpty, selectedTasks.isEmpty,
                      status.stringValue == "任务暂不可用" else { nativeTestFailure("second-read evidence change") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks.isEmpty else { nativeTestFailure("stale after second-read change") }
                projectAlbums(0)
                guard cards.count == 2, generation != oldGeneration else { nativeTestFailure("second-read recovery") }
                stage = 9
            case 9:
                guard tasksSeen(tasksId), let listView = tasksContainer,
                      nshControl(listView, "任务 待确认") != nil else { return }
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("arm-revoke")
                refreshDesktopTask()
                guard standaloneTaskState == "denied", cards.isEmpty,
                      status.stringValue == "无权查看任务" else { nativeTestFailure("mid-read revocation") }
                let currentView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == currentView, selectedTasks.isEmpty else { nativeTestFailure("stale after mid-read") }
                _ = albumCall("renew-read")
                projectAlbums(0)
                guard cards.count == 2 else { nativeTestFailure("mid-read recovery") }
                let beforeEmpty = albumCall("version") as NSDictionary
                oldGeneration = generation
                oldView = tasksId
                _ = albumCall("empty-manifest")
                _ = albumCall("arm-empty")
                refreshDesktopTask()
                guard standaloneTaskState == "unavailable", cards.isEmpty, selectedTasks.isEmpty,
                      approvalItem == nil, status.stringValue == "任务暂不可用",
                      taskMenuItem?.title == "任务暂不可用",
                      companion?.hasTaskState("任务暂不可用") == true
                else { nativeTestFailure("empty snapshot change") }
                let emptyView = tasksId
                tasksSelect(oldView, "select,\(oldGeneration),0")
                guard tasksId == emptyView, selectedTasks.isEmpty else { nativeTestFailure("stale after empty change") }
                let afterEmpty = albumCall("version") as NSDictionary
                guard beforeEmpty["reads"] as? Int == afterEmpty["reads"] as? Int,
                      beforeEmpty["writes"] as? Int == afterEmpty["writes"] as? Int,
                      beforeEmpty["head"] as? Int == afterEmpty["head"] as? Int,
                      beforeEmpty["other"] as? Int == afterEmpty["other"] as? Int
                else { nativeTestFailure("empty snapshot access") }
                _ = albumCall("restore-manifest")
                projectAlbums(0)
                guard cards.count == 2, generation != oldGeneration else { nativeTestFailure("empty recovery") }
                let stats = albumCall("version")
                guard stats["writes"] as? Int == 0, stats["head"] as? Int == 3,
                      stats["other"] as? Int == 2, stats["discovery"] as? Int == 9
                else { nativeTestFailure("discovery counts") }
                print("NATIVE_M02_DISCOVERY_PASS: discovered=2 add=3 remove=2 selected=1 revoke=denied atomic=unavailable second=unavailable stale=rejected")
                fflush(stdout); NSApp.terminate(nil)
            default: nativeTestFailure("discovery driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3, execute: poll)
    }

    // P01 service catalog and P02 dependency lifecycle, test build only.
    private func servicesControl(_ op: String) -> [String: Any] {
        var buffer = [UInt8](repeating: 0, count: 8192)
        let length = buffer.withUnsafeMutableBufferPointer { bytes in
            op.withCString { servicesTestCall($0, bytes.baseAddress, bytes.count) }
        }
        guard length > 0, length <= buffer.count,
              let value = (try? JSONSerialization.jsonObject(with: Data(buffer.prefix(length)))) as? [String: Any]
        else { nativeTestFailure("services op \(op)") }
        return value
    }
    private func readServicesSnapshot() -> (String, [String: Any]) {
        var buffer = [UInt8](repeating: 0, count: 65536)
        let length = buffer.withUnsafeMutableBufferPointer { servicesReadJSON($0.baseAddress, $0.count) }
        guard length > 0, length <= buffer.count,
              let text = String(bytes: buffer.prefix(length), encoding: .utf8),
              let value = (try? JSONSerialization.jsonObject(with: Data(buffer.prefix(length)))) as? [String: Any]
        else { nativeTestFailure("services snapshot") }
        let rootKeys: Set<String> = ["state", "generation", "view", "view_label", "observation_mode", "entries", "lifecycle", "stats", "isolation"]
        let entryKeys: Set<String> = ["id", "label", "package", "capability", "interface", "package_version", "source", "location", "location_kind", "device", "installed_locally", "enabled", "compatible", "availability", "required", "optional", "selected", "actual", "status", "status_label", "observation"]
        let depKeys: Set<String> = ["name", "version"]
        let lifecycleKeys: Set<String> = ["id", "package", "state", "state_label", "starts"]
        let statsKeys: Set<String> = ["spawns", "stops", "grants", "installs", "dynamic_loads", "reads", "lifecycle_grants"]
        let isolationKeys: Set<String> = ["selected", "effective", "blocked", "gate_label", "revision", "faults", "decisions_label", "observation", "recovery_label", "attempts_label", "exit_label", "pending_task", "pending_label", "lease_token_label", "lease_resubmit_label", "service_ticket_label", "old_callback_label", "callback_count", "peer_label", "personal_label", "authorized", "starts", "fallbacks", "restores", "spawns", "stops"]
        let faultKeys: Set<String> = ["package", "kind", "label"]
        guard Set(value.keys).isSubset(of: rootKeys) else { nativeTestFailure("private fields in services") }
        for entry in value["entries"] as? [[String: Any]] ?? [] {
            guard Set(entry.keys).isSubset(of: entryKeys) else { nativeTestFailure("private fields in services") }
            for key in ["required", "optional"] {
                for dep in entry[key] as? [[String: Any]] ?? [] {
                    guard Set(dep.keys).isSubset(of: depKeys) else { nativeTestFailure("private fields in services") }
                }
            }
        }
        for item in value["lifecycle"] as? [[String: Any]] ?? [] {
            guard Set(item.keys).isSubset(of: lifecycleKeys) else { nativeTestFailure("private fields in services") }
        }
        if let iso = value["isolation"] as? [String: Any] {
            guard Set(iso.keys).isSubset(of: isolationKeys) else { nativeTestFailure("private fields in services") }
            for fault in iso["faults"] as? [[String: Any]] ?? [] {
                guard Set(fault.keys).isSubset(of: faultKeys) else { nativeTestFailure("private fields in services") }
            }
        }
        if let stats = value["stats"] as? [String: Any] {
            guard Set(stats.keys).isSubset(of: statsKeys) else { nativeTestFailure("private fields in services") }
        }
        return (text, value)
    }
    private func refreshServices() {
        let (text, value) = readServicesSnapshot()
        servicesState = value["state"] as? String ?? "unavailable"
        servicesPayload = text
        if servicesId != 0, !text.withCString({ servicesUpdate(servicesId, $0) }) { nativeTestFailure("services update") }
    }
    private func openServicesPage() {
        navigationButtons[servicesPage].performClick(nil)
        guard page == servicesPage, servicesId != 0 else { nativeTestFailure("services mount") }
    }
    private func testServicesRead() {
        openServicesPage()
        let deadline = Date().addingTimeInterval(24)
        let initial = [
            "清单代次：", "观测来源：未观测", "当前查看：画册（本机）",
            "画册（本机） 来源：built-in 位置：本机 版本：1.0.0 接口：1",
            "画册（本机） 依赖：必需 album.auth@1 可选 album.notes@1",
            "画册（本机） 选择：已选 实际状态：未观测 观测：未观测 本机安装：是",
            "紧凑（本机） 来源：built-in 位置：本机 版本：1.0.0 接口：1",
            "紧凑（本机） 依赖：必需 无 可选 无",
            "紧凑（本机） 选择：未选 实际状态：已停用 观测：未观测 本机安装：是",
            "画册（远端 remote-mac） 来源：built-in 位置：远端 remote-mac 版本：1.0.0 接口：1",
            "画册（远端 remote-mac） 依赖：必需 album.auth@1 可选 album.notes@1",
            "画册（远端 remote-mac） 选择：未选 实际状态：仅远端可用 观测：远端主机报告已生效 本机安装：否",
            "紧凑（远端 legacy-platform） 来源：built-in 位置：远端 legacy-platform 版本：1.0.0 接口：1",
            "紧凑（远端 legacy-platform） 依赖：必需 无 可选 无",
            "紧凑（远端 legacy-platform） 选择：未选 实际状态：平台不兼容 观测：远端未观测 本机安装：否",
            "依赖组合 画册依赖：等待本机依赖 album.auth@1 · 启动 0",
            "依赖组合 紧凑独立：运行中 · 启动 1",
            "依赖组合 画册循环：依赖成环 album.export@1 · 启动 0",
            "依赖组合 紧凑远端：等待远端依赖 remote-mac:album.export@1（unknown） · 启动 0",
            "服务统计 启动进程：0 停止：0 授权：0 安装：0 动态加载：0"
        ]
        var stage = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("services read stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            guard let root = servicesContainer, servicesSeen(servicesId) else { return }
            switch stage {
            case 0:
                guard servicesState == "present", initial.allSatisfy({ containsCaption(root, $0) }) else { return }
                stage = 1
                guard let row = nshControl(root, "服务 紧凑（本机）"), row.accessibilityPerformPress()
                else { nativeTestFailure("services switch control") }
            case 1:
                guard containsCaption(root, "当前查看：紧凑（本机）"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：未观测"),
                      containsCaption(root, "服务统计 启动进程：0 停止：0 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 2
                guard let row = nshControl(root, "服务 画册（本机）"), row.accessibilityPerformPress()
                else { nativeTestFailure("services switch back") }
            case 2:
                guard containsCaption(root, "当前查看：画册（本机）"),
                      containsCaption(root, "服务统计 启动进程：0 停止：0 授权：0 安装：0 动态加载：0")
                else { return }
                print("NATIVE_SERVICES_READ_PASS: entries=4 builtin=1 disabled=1 incompatible=1 remote=1 switch=no-spawn spawns=0 stops=0 grants=0 installs=0 dynamic=0")
                fflush(stdout)
                _ = servicesControl("shutdown")
                NSApp.terminate(nil)
            default: nativeTestFailure("services read driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: poll)
    }
    private func testServicesObserve() {
        openServicesPage()
        let deadline = Date().addingTimeInterval(45)
        let initial = [
            "观测来源：未观测", "当前查看：画册（本机）",
            "画册（本机） 选择：已选 实际状态：未观测 观测：未观测 本机安装：是",
            "紧凑（本机） 选择：未选 实际状态：已停用 观测：未观测 本机安装：是",
            "画册（远端 remote-mac） 选择：未选 实际状态：仅远端可用 观测：远端主机报告已生效 本机安装：否",
            "紧凑（远端 legacy-platform） 选择：未选 实际状态：平台不兼容 观测：远端未观测 本机安装：否",
            "依赖组合 画册依赖：等待本机依赖 album.auth@1 · 启动 0",
            "依赖组合 紧凑独立：运行中 · 启动 1",
            "依赖组合 画册循环：依赖成环 album.export@1 · 启动 0",
            "依赖组合 紧凑远端：等待远端依赖 remote-mac:album.export@1（unknown） · 启动 0",
            "服务统计 启动进程：0 停止：0 授权：0 安装：0 动态加载：0"
        ]
        var stage = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("services observe stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            guard let root = servicesContainer, servicesSeen(servicesId) else { return }
            switch stage {
            case 0:
                guard servicesState == "present", initial.allSatisfy({ containsCaption(root, $0) }) else { return }
                print("NATIVE_SERVICES_CATALOG_PASS: entries=4 builtin=1 disabled=1 incompatible=1 remote=1 local_install=3 remote_local=0")
                fflush(stdout)
                stage = 1
                _ = servicesControl("observe-probe")
                refreshServices()
            case 1:
                guard containsCaption(root, "观测来源：宿主健康检查"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已选未运行 观测：受监管进程未生效 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：0 停止：0 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 2
                _ = servicesControl("observe-start:画册")
                refreshServices()
            case 2:
                guard containsCaption(root, "观测来源：受监管本机进程"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已观测生效 观测：受监管本机进程 本机安装：是"),
                      containsCaption(root, "紧凑（本机） 选择：未选 实际状态：已停用 观测：受监管进程未生效 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：1 停止：0 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 3
                guard let row = nshControl(root, "服务 紧凑（本机）"), row.accessibilityPerformPress()
                else { nativeTestFailure("services observe switch") }
            case 3:
                guard containsCaption(root, "当前查看：紧凑（本机）"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已观测生效"),
                      containsCaption(root, "服务统计 启动进程：1 停止：0 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 4
                _ = servicesControl("observe-stop")
                refreshServices()
            case 4:
                guard containsCaption(root, "观测来源：宿主健康检查"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已选未运行 观测：受监管进程未生效 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：1 停止：1 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 5
                _ = servicesControl("observe-start:画册")
                refreshServices()
            case 5:
                guard containsCaption(root, "观测来源：受监管本机进程"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已观测生效 观测：受监管本机进程 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：2 停止：1 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 6
                _ = servicesControl("disable-builtin")
                refreshServices()
            case 6:
                guard containsCaption(root, "画册（本机） 选择：已选 实际状态：已停用 观测：受监管进程未生效 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：2 停止：1 授权：0 安装：0 动态加载：0")
                else { return }
                stage = 7
                _ = servicesControl("restore-builtin")
                refreshServices()
            case 7:
                guard containsCaption(root, "画册（本机） 选择：已选 实际状态：已观测生效 观测：受监管本机进程 本机安装：是") else { return }
                print("NATIVE_SERVICES_OBSERVE_PASS: unobserved->health_check_absent->observed->switched->selected_not_running->observed->disabled->observed spawns=2 stops=1 grants=0")
                fflush(stdout)
                stage = 8
                _ = servicesControl("dep-register")
                refreshServices()
            case 8:
                guard containsCaption(root, "依赖组合 画册依赖：等待本机依赖 album.auth@1 · 启动 0"),
                      containsCaption(root, "依赖组合 紧凑独立：运行中 · 启动 1"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已观测生效")
                else { return }
                stage = 9
                _ = servicesControl("dep-active")
                refreshServices()
            case 9:
                guard containsCaption(root, "依赖组合 画册依赖：运行中 · 启动 1") else { return }
                stage = 10
                _ = servicesControl("dep-refresh")
                refreshServices()
            case 10:
                guard containsCaption(root, "依赖组合 画册依赖：运行中 · 启动 1"),
                      containsCaption(root, "依赖组合 紧凑独立：运行中 · 启动 1")
                else { return }
                stage = 11
                _ = servicesControl("dep-optional-remove")
                refreshServices()
            case 11:
                guard containsCaption(root, "依赖组合 画册依赖：运行中 · 启动 1") else { return }
                stage = 12
                _ = servicesControl("dep-optional-add")
                refreshServices()
            case 12:
                guard containsCaption(root, "依赖组合 画册依赖：运行中 · 启动 1"),
                      containsCaption(root, "依赖组合 画册循环：依赖成环 album.export@1 · 启动 0"),
                      containsCaption(root, "依赖组合 紧凑独立：运行中 · 启动 1")
                else { return }
                stage = 13
                _ = servicesControl("dep-remote-online")
                refreshServices()
            case 13:
                guard containsCaption(root, "依赖组合 紧凑远端：等待远端依赖 remote-mac:album.export@1（online） · 启动 0"),
                      containsCaption(root, "依赖组合 紧凑独立：运行中 · 启动 1"),
                      containsCaption(root, "依赖组合 画册循环：依赖成环 album.export@1 · 启动 0")
                else { return }
                print("NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online")
                fflush(stdout)
                stage = 14
                _ = servicesControl("arm-change-during-read")
                refreshServices()
            case 14:
                guard servicesState == "unavailable",
                      containsCaption(root, "服务清单暂不可用"),
                      !containsCaption(root, "画册（本机） 选择：")
                else { return }
                stage = 15
                refreshServices()
            case 15:
                guard servicesState == "present",
                      containsCaption(root, "观测来源：宿主健康检查"),
                      containsCaption(root, "画册（本机） 选择：已选 实际状态：已选未运行 观测：受监管进程未生效 本机安装：是"),
                      containsCaption(root, "服务统计 启动进程：2 停止：2 授权：0 安装：0 动态加载：0")
                else { return }
                print("NATIVE_SERVICES_READ_WINDOW_PASS: changed=unavailable display=cleared recovery=selected_not_running spawns=2 stops=2")
                fflush(stdout)
                _ = servicesControl("shutdown")
                NSApp.terminate(nil)
            default: nativeTestFailure("services observe driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: poll)
    }

    private func testServicesFaultCrash() {
        openServicesPage()
        let deadline = Date().addingTimeInterval(50)
        var stage = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("services fault crash stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            guard let root = servicesContainer, servicesSeen(servicesId) else { return }
            switch stage {
            case 0:
                guard servicesState == "present" else { return }
                _ = servicesControl("fault-setup")
                refreshServices()
                stage = 1
            case 1:
                guard servicesState == "present",
                      containsCaption(root, "故障定位 选中：画册 · 生效：画册 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "授权：已授权"),
                      containsCaption(root, "故障项：无"),
                      containsCaption(root, "观测：受监管本机进程 · 最近退出：无 · 恢复状态：运行中 · 尝试：无 · 启动：1 回退：0 重开：0"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：有效 · 重派检查：未测试"),
                      containsCaption(root, "服务票据：有效 · 旧回调：已接受（执行 1 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                stage = 2
                _ = servicesControl("fault-crash-child")
            case 2:
                _ = servicesControl("fault-poll")
                refreshServices()
                guard containsCaption(root, "故障定位 选中：画册 · 生效：紧凑 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）"),
                      containsCaption(root, "观测：受监管本机进程 · 最近退出：73 · 恢复状态：已回退到 紧凑 · 尝试：画册、紧凑 · 启动：2 回退：1 重开：0"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：有效 · 重派检查：Pending（不重派）"),
                      containsCaption(root, "服务票据：已失效 · 旧回调：已拒绝（执行 1 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                print("NATIVE_P10_CRASH_PASS: exit=73 fault=画册:restart_failed fallback=紧凑 old_ticket=invalid old_callback=rejected pending=not_redispatched peer=running personal=preserved")
                fflush(stdout)
                stage = 3
                _ = servicesControl("fault-disable-compact")
                refreshServices()
            case 3:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：已停用 紧凑 · 尝试：无 · 启动：2 回退：1 重开：0"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：有效 · 重派检查：Pending（不重派）"),
                      containsCaption(root, "服务票据：已失效 · 旧回调：已拒绝（执行 1 次）")
                else { return }
                print("NATIVE_P10_DISABLE_PASS: disabled=紧凑:disabled_by_user effective=none faults=retained")
                fflush(stdout)
                _ = servicesControl("shutdown")
                NSApp.terminate(nil)
            default: nativeTestFailure("services fault crash driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: poll)
    }
    private func testServicesFaultRecover() {
        openServicesPage()
        let deadline = Date().addingTimeInterval(70)
        var stage = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("services fault recover stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            if stage == 3 {
                guard page == 0, servicesId == 0 else { return }
                openServicesPage()
                stage = 4
                return
            }
            guard let root = servicesContainer, servicesSeen(servicesId) else { return }
            switch stage {
            case 0:
                guard servicesState == "present" else { return }
                _ = servicesControl("fault-restore")
                refreshServices()
                stage = 1
            case 1:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：是 · 门禁：需确认旧进程已停止 · 修订："),
                      containsCaption(root, "授权：未授权"),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：重开待确认 · 尝试：无 · 启动：2 回退：1 重开：1"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：Stale（已拒绝） · 重派检查：Pending（不重派）"),
                      containsCaption(root, "服务票据：未激活 · 旧回调：未注册（执行 0 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                print("NATIVE_P10_REOPEN_PASS: retained=fault+disabled blocked=1 lease_old=stale pending=not_redispatched")
                fflush(stdout)
                guard let close = nshControl(root, "故障操作 关闭故障项 画册"), close.accessibilityPerformPress()
                else { nativeTestFailure("p10 blocked enable control") }
                stage = 2
            case 2:
                guard containsCaption(root, "故障操作已失效"),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：是 · 门禁：需确认旧进程已停止")
                else { return }
                navigationButtons[0].performClick(nil)
                stage = 3
            case 4:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：是 · 门禁：需确认旧进程已停止 · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：Stale（已拒绝） · 重派检查：Pending（不重派）")
                else { return }
                let blockedStart = servicesControl("fault-start")
                guard blockedStart["recovery_label"] as? String == "启动被阻断",
                      blockedStart["gate_label"] as? String == "需确认旧进程已停止",
                      blockedStart["attempts_label"] as? String == "无",
                      blockedStart["blocked"] as? Bool == true,
                      blockedStart["effective"] as? String == "无",
                      blockedStart["decisions_label"] as? String == "画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"
                else { nativeTestFailure("p10 start before ack") }
                refreshServices()
                stage = 5
            case 5:
                guard containsCaption(root, "阻塞：是 · 门禁：需确认旧进程已停止 · 修订："),
                      containsCaption(root, "恢复状态：启动被阻断 · 尝试：无"),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）")
                else { return }
                guard let ack = nshControl(root, "故障操作 确认旧进程已停止"), ack.accessibilityPerformPress()
                else { nativeTestFailure("p10 ack control") }
                stage = 6
            case 6:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "恢复状态：已确认旧进程停止 · 尝试：无")
                else { return }
                let quarantinedStart = servicesControl("fault-start")
                guard quarantinedStart["recovery_label"] as? String == "启动被阻断",
                      quarantinedStart["gate_label"] as? String == "需显式启用",
                      quarantinedStart["attempts_label"] as? String == "无",
                      quarantinedStart["blocked"] as? Bool == false,
                      quarantinedStart["decisions_label"] as? String == "画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"
                else { nativeTestFailure("p10 start while quarantined") }
                refreshServices()
                stage = 7
            case 7:
                guard containsCaption(root, "门禁：需显式启用 · 修订："),
                      containsCaption(root, "恢复状态：启动被阻断 · 尝试：无"),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）")
                else { return }
                guard let close = nshControl(root, "故障操作 关闭故障项 画册"), close.accessibilityPerformPress()
                else { nativeTestFailure("p10 enable control") }
                stage = 8
            case 8:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "故障项：紧凑：用户停用（已隔离）"),
                      !containsCaption(root, "故障项：画册：重启失败")
                else { return }
                let unauthorized = servicesControl("fault-start")
                guard unauthorized["recovery_label"] as? String == "启动被阻断",
                      unauthorized["gate_label"] as? String == "需授权",
                      unauthorized["attempts_label"] as? String == "无",
                      unauthorized["blocked"] as? Bool == true,
                      unauthorized["authorized"] as? Bool == false,
                      unauthorized["decisions_label"] as? String == "紧凑：用户停用（已隔离）"
                else { nativeTestFailure("p10 start without authorization") }
                refreshServices()
                stage = 9
            case 9:
                guard containsCaption(root, "阻塞：是 · 门禁：需授权 · 修订："),
                      containsCaption(root, "授权：未授权"),
                      containsCaption(root, "恢复状态：启动被阻断 · 尝试：无"),
                      containsCaption(root, "故障项：紧凑：用户停用（已隔离）")
                else { return }
                guard let ack = nshControl(root, "故障操作 确认旧进程已停止"), ack.accessibilityPerformPress()
                else { nativeTestFailure("p10 second ack control") }
                stage = 10
            case 10:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "恢复状态：已确认旧进程停止 · 尝试：无")
                else { return }
                let grant = servicesControl("fault-grant")
                guard grant["authorized"] as? Bool == true,
                      grant["service_ticket_label"] as? String == "有效",
                      grant["old_callback_label"] as? String == "已接受",
                      grant["callback_count"] as? Int == 1
                else { nativeTestFailure("p10 grant") }
                refreshServices()
                stage = 11
            case 11:
                guard containsCaption(root, "授权：已授权"),
                      containsCaption(root, "服务票据：有效 · 旧回调：已接受（执行 1 次）"),
                      containsCaption(root, "故障项：紧凑：用户停用（已隔离）")
                else { return }
                let failed = servicesControl("fault-start-fail")
                guard failed["recovery_label"] as? String == "已阻断（无回退）",
                      failed["gate_label"] as? String == "隔离中（无回退）",
                      failed["attempts_label"] as? String == "画册",
                      failed["effective"] as? String == "无",
                      failed["blocked"] as? Bool == false,
                      failed["decisions_label"] as? String == "画册：重启失败（已隔离）；紧凑：用户停用（已隔离）",
                      failed["service_ticket_label"] as? String == "已失效",
                      failed["old_callback_label"] as? String == "已拒绝",
                      failed["callback_count"] as? Int == 1
                else { nativeTestFailure("p10 start fail again") }
                refreshServices()
                stage = 12
            case 12:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：隔离中（无回退） · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：已阻断（无回退） · 尝试：画册 · 启动：2 回退：1 重开：1"),
                      containsCaption(root, "服务票据：已失效 · 旧回调：已拒绝（执行 1 次）")
                else { return }
                guard let close = nshControl(root, "故障操作 关闭故障项 画册"), close.accessibilityPerformPress()
                else { nativeTestFailure("p10 second enable control") }
                stage = 13
            case 13:
                guard containsCaption(root, "故障项：紧凑：用户停用（已隔离）"),
                      containsCaption(root, "门禁：无 · 修订："),
                      !containsCaption(root, "故障项：画册：重启失败")
                else { return }
                guard let start = nshControl(root, "故障操作 启动 画册"), start.accessibilityPerformPress()
                else { nativeTestFailure("p10 start control") }
                stage = 14
            case 14:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：画册 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "故障项：紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：受监管本机进程 · 最近退出：73 · 恢复状态：已恢复到 画册 · 尝试：画册 · 启动：3 回退：1 重开：1"),
                      containsCaption(root, "服务票据：已失效 · 旧回调：已拒绝（执行 1 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                _ = servicesControl("fault-crash-child")
                stage = 15
            case 15:
                _ = servicesControl("fault-poll")
                refreshServices()
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：是 · 门禁：隔离中（无回退） · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：已阻断（无回退） · 尝试：画册 · 启动：3 回退：1 重开：1"),
                      containsCaption(root, "服务票据：已失效 · 旧回调：已拒绝（执行 1 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                print("NATIVE_P10_RECOVER_PASS: enable=auth=explicit recovered=画册 start_fail_isolated=1 second_crash_blocked=1 no_fallback=1 old_ticket=invalid")
                fflush(stdout)
                _ = servicesControl("shutdown")
                NSApp.terminate(nil)
            default: nativeTestFailure("services fault recover driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: poll)
    }
    private func testServicesFaultRestart() {
        openServicesPage()
        let deadline = Date().addingTimeInterval(50)
        var stage = 0
        func poll() {
            guard Date() < deadline else { nativeTestFailure("services fault restart stage \(stage)") }
            defer { DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: poll) }
            guard let root = servicesContainer, servicesSeen(servicesId) else { return }
            switch stage {
            case 0:
                guard servicesState == "present" else { return }
                _ = servicesControl("fault-restore")
                refreshServices()
                stage = 1
            case 1:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：是 · 门禁：需确认旧进程已停止 · 修订："),
                      containsCaption(root, "授权：未授权"),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：重开待确认 · 尝试：无 · 启动：3 回退：1 重开：2"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：Stale（已拒绝） · 重派检查：Pending（不重派）"),
                      containsCaption(root, "服务票据：未激活 · 旧回调：未注册（执行 0 次）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                let blockedStart = servicesControl("fault-start")
                guard blockedStart["recovery_label"] as? String == "启动被阻断",
                      blockedStart["gate_label"] as? String == "需确认旧进程已停止",
                      blockedStart["attempts_label"] as? String == "无",
                      blockedStart["blocked"] as? Bool == true,
                      blockedStart["effective"] as? String == "无",
                      blockedStart["decisions_label"] as? String == "画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"
                else { nativeTestFailure("p10 restart start before ack") }
                refreshServices()
                stage = 2
            case 2:
                guard containsCaption(root, "阻塞：是 · 门禁：需确认旧进程已停止 · 修订："),
                      containsCaption(root, "恢复状态：启动被阻断 · 尝试：无")
                else { return }
                guard let ack = nshControl(root, "故障操作 确认旧进程已停止"), ack.accessibilityPerformPress()
                else { nativeTestFailure("p10 restart ack control") }
                stage = 3
            case 3:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：无 · 修订："),
                      containsCaption(root, "恢复状态：已确认旧进程停止 · 尝试：无")
                else { return }
                let quarantined = servicesControl("fault-start")
                guard quarantined["recovery_label"] as? String == "启动被阻断",
                      quarantined["gate_label"] as? String == "需显式启用",
                      quarantined["attempts_label"] as? String == "无",
                      quarantined["blocked"] as? Bool == false,
                      quarantined["effective"] as? String == "无",
                      quarantined["authorized"] as? Bool == false,
                      quarantined["decisions_label"] as? String == "画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"
                else { nativeTestFailure("p10 restart quarantined start") }
                refreshServices()
                stage = 4
            case 4:
                guard containsCaption(root, "故障定位 选中：画册 · 生效：无 · 阻塞：否 · 门禁：需显式启用 · 修订："),
                      containsCaption(root, "故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）"),
                      containsCaption(root, "观测：宿主健康检查 · 最近退出：73 · 恢复状态：启动被阻断 · 尝试：无 · 启动：3 回退：1 重开：2"),
                      containsCaption(root, "待确认任务 p10-task：已提交待确认（未重派） · 任务票据：Stale（已拒绝） · 重派检查：Pending（不重派）"),
                      containsCaption(root, "无关任务 运行中 · 个人数据：完整")
                else { return }
                print("NATIVE_P10_RESTART_PASS: faults=retained disabled=retained blocked_before_ack=1 start_blocked=1 no_fallback=1 personal_data=preserved")
                fflush(stdout)
                _ = servicesControl("shutdown")
                NSApp.terminate(nil)
            default: nativeTestFailure("services fault restart driver")
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: poll)
    }

    private func containsCaption(_ root: NSView, _ caption: String) -> Bool {
        root.accessibilityLabel()?.contains(caption) == true ||
        String(describing: root.accessibilityValue() ?? "").contains(caption) ||
        root.subviews.contains { containsCaption($0, caption) }
    }

    private let nativeTestPhotos = [
        Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC")!,
        Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC")!
    ]
    private var nativeTestDone = false
    private var nativeTestRejected = false
    private var nativePanelCancelled = false
    private func nativeTestFailure(_ message: String) -> Never {
        fputs("NATIVE_TEST_FAILED: \(message)\n", stderr); exit(1)
    }
    private func nativeTestSnapshot(_ cover: Int, _ revision: Int) {
        let snapshot: [String: Any] = ["snapshot": ["task_id":"fixture", "owner_id":"test-user", "executing_device":"test-device", "term":1, "revision":revision, "view_id":"test-view", "status":"review", "cover":cover, "count":2, "confirmed":false, "receipt":NSNull()]]
        guard let data = try? JSONSerialization.data(withJSONObject: snapshot), let json = String(data: data, encoding: .utf8), json.withCString({ nshUpdate(nshId, $0) }) else { nativeTestFailure("snapshot") }
    }
    private func nativeTestIntent(_ view: UInt64, _ request: UInt64, _ text: String) {
        guard !nativeTestDone, text == "select|fixture|1|1|test-view|2" else {
            if nativeTestDone && text == "confirm|fixture|1|2|test-view|0" { nativeTestRejected = true }
            nshReply(view, request, false); return
        }
        for package in [UInt32(1), UInt32(2)] {
            var binding = PawkoBinding()
            guard pawko_album_binding(package, &binding) == 0, binding.package == package, binding.interface_version > 0,
                  let rendered = NativeAlbum.render(nativeTestPhotos, cover: 2, package: package), let html = String(data: rendered, encoding: .utf8),
                  let first = html.range(of: nativeTestPhotos[1].base64EncodedString()), let second = html.range(of: nativeTestPhotos[0].base64EncodedString()), first.lowerBound < second.lowerBound,
                  html.contains(package == 1 ? "<figcaption>旅行 · 2</figcaption>" : "<small>#2</small>"),
                  NativeAlbum.render(nativeTestPhotos, cover: 2, package: package, version: binding.interface_version + 1) == nil else { nativeTestFailure("render or version") }
        }
        var unknown = PawkoBinding()
        guard pawko_album_binding(3, &unknown) == 1,
              NativeAlbum.render(Array(repeating: nativeTestPhotos[0], count: 61), cover: 1, package: 1) == nil else { nativeTestFailure("binding or count") }
        var tooLarge = Data(count: 6 * 1024 * 1024 + 1)
        tooLarge.replaceSubrange(0..<8, with: [137,80,78,71,13,10,26,10])
        guard NativeAlbum.render([Data(tooLarge.prefix(6 * 1024 * 1024))], cover: 1, package: 1) != nil else { nativeTestFailure("length boundary") }
        var output = PawkoBuffer()
        let denied = tooLarge.withUnsafeBytes { raw -> UInt32 in
            var photo = PawkoPhoto(data: raw.baseAddress?.assumingMemoryBound(to: UInt8.self), len: raw.count)
            return pawko_album_render(&photo, 1, 1, 1, 1, &output)
        }
        guard denied == 1, output.data == nil, NativeAlbum.testFrees == 3 else { nativeTestFailure("length or buffer release") }
        nativeTestDone = true; nativeTestSnapshot(2, 2); nshReply(view, request, true)
        let deadline = Date().addingTimeInterval(20)
        func contains(_ view: NSView) -> Bool {
            if (view.accessibilityLabel() ?? "").contains("当前封面：第 2 张") || String(describing: view.accessibilityValue() ?? "").contains("当前封面：第 2 张") { return true }
            return view.subviews.contains(where: contains)
        }
        func press(_ view: NSView) -> Bool {
            if view.accessibilityLabel() == "确认导出" && view.accessibilityPerformPress() { return true }
            return view.subviews.contains(where: press)
        }
        var pressed = false
        func verify() {
            if nativeTestRejected {
                print("NATIVE_NSH_RENDER_PASS: second cover, both bindings, version and length boundary, confirmation denied")
                if ProcessInfo.processInfo.environment["PAWKO_SKIP_PANEL"] == "1" {
                    print("NATIVE_PANEL_SKIPPED: no system picker requested")
                    fflush(stdout); NSApp.terminate(nil); return
                }
                testPanelCancellation(); return
            }
            if Date() >= deadline { nativeTestFailure("updated state or denied confirmation") }
            if !pressed, nshContainer.map(contains) == true { pressed = nshContainer.map(press) == true }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: verify)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: verify)
    }
    private func testPanelCancellation() {
        let deadline = Date().addingTimeInterval(20)
        var pressed = false, cancelled = false
        func press(_ view: NSView) -> Bool {
            if view.accessibilityLabel() == "选择相册图片" && view.accessibilityPerformPress() { return true }
            return view.subviews.contains(where: press)
        }
        func retry() {
            if nativePanelCancelled {
                guard photoPanel == nil, photoRequest == nil else { nativeTestFailure("panel resource") }
                print("NATIVE_PANEL_CANCEL_PASS: NSH control opened system panel, cancellation completed")
                let view = nshId
                photoRequest = (view, 9001, contextId)
                update("contextId", "other-test-session")
                completePhotoPanel(view, 9001, .OK)
                guard photoPanel == nil, photoRequest == nil else { nativeTestFailure("old session") }
                photoRequest = (view, 9002, contextId)
                render()
                completePhotoPanel(view, 9002, .OK)
                guard photoPanel == nil, photoRequest == nil else { nativeTestFailure("old view") }
                print("NATIVE_PANEL_STALE_PASS: simulated session and view callbacks denied")
                fflush(stdout); NSApp.terminate(nil); return
            }
            if Date() >= deadline { nativeTestFailure("system panel cancellation") }
            if !pressed { pressed = nshContainer.map(press) == true }
            if !cancelled, let panel = photoPanel, let current = photoRequest {
                choosePhotos(current.view, current.request + 1)
                guard photoRequest?.request == current.request else { nativeTestFailure("duplicate panel") }
                cancelled = true; panel.cancel(nil)
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: retry)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: retry)
    }
    private func beginNativeTest() {
        guard window.isVisible, page == 0, companion == nil, cards.isEmpty, split.arrangedSubviews.count == 3,
              input.superview == nil, send.superview == nil, status.stringValue == NativeAvailability.locked,
              let menu = statusItem?.menu, menu.items.count >= 2,
              menu.items.contains(where: { $0.title == "语音服务暂不可用" && !$0.isEnabled }),
              menu.items.contains(where: { $0.title == NativeAvailability.locked && !$0.isEnabled }) else { nativeTestFailure("locked startup") }
        window.performClose(nil)
        guard !window.isVisible else { nativeTestFailure("hide") }
        menu.performActionForItem(at: 0)
        guard window.isVisible else { nativeTestFailure("menu reopen") }
        menu.performActionForItem(at: 1)
        guard companion?.isShowing == true, companion?.hasLockedPresentation == true else { nativeTestFailure("companion") }
        if let phase = ProcessInfo.processInfo.environment["PAWKO_SERVICES_PHASE"] {
            if phase == "read" { testServicesRead(); return }
            if phase == "observe" { testServicesObserve(); return }
            if phase == "fault-crash" { testServicesFaultCrash(); return }
            if phase == "fault-recover" { testServicesFaultRecover(); return }
            if phase == "fault-restart" { testServicesFaultRestart(); return }
            nativeTestFailure("services phase")
        }
        if let phase = albumPhase { testAlbumEntries(phase); return }
        let phase = ProcessInfo.processInfo.environment["PAWKO_M03_PHASE"]
        if phase == "reopen" || phase == "verify" { testRestoredChat(phase == "verify"); return }
        guard let phase else { nativeTestFailure("missing phase") }
        if phase != "create" {
            guard !desktopChatTest(0), !syncChat(), !editable, !input.isEnabled,
                  chatPayload.isEmpty, history.isEmpty, companion?.hasLockedPresentation == true,
                  !desktopChatTest(2), !syncChat("draft", "旧草稿", ticket: "1") else {
                nativeTestFailure("untrusted restore")
            }
            print("NATIVE_M03_DENIED: no private projection or edit")
            fflush(stdout); NSApp.terminate(nil); return
        }
        testDesktopChat()
    }
    private func nshControl(_ view: NSView, _ label: String) -> NSView? {
        if view.accessibilityLabel() == label { return view }
        for child in view.subviews { if let result = nshControl(child, label) { return result } }
        return nil
    }
    private func nshControlCount(_ view: NSView, _ label: String) -> Int {
        (view.accessibilityLabel() == label ? 1 : 0) + view.subviews.reduce(0) { $0 + nshControlCount($1, label) }
    }
    private func testRestoredChat(_ verify: Bool) {
        guard let side = companion, desktopChatTest(0) else { nativeTestFailure("reopen chat") }
        navigationButtons[1].performClick(nil)
        let delivered = verify ? "\n第二份子草稿" : ""
        let main = "拆出合成相册\n第二句合成安排\n合成迟到转写"
        let rows = [
            ("sub-2", verify ? "" : "第二份子草稿", "主对话原话：第二句合成安排\n子对话追加" + delivered, "会话 子任务 1"),
            ("sub-1", "第一份子草稿", "主对话原话：拆出合成相册", "会话 主对话"),
            ("main", "主草稿末次编辑", main, "会话 子任务 2")
        ]
        let deadline = Date().addingTimeInterval(15)
        func visit(_ i: Int) {
            guard Date() < deadline else { nativeTestFailure("resume NSH timeout \(i)") }
            let (id, draft, text, control) = rows[i % rows.count]
            guard let root = chatContainer, let button = nshControl(root, control),
                  chatSeen(chatId), contextId == id else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { visit(i) }
                return
            }
            guard chatId != 0, !chatUnavailable, input.stringValue == draft, side.testDraft == draft,
                  history == text, side.testHistory == text, !chatPayload.contains("第一份子草稿"),
                  !chatPayload.contains("第二份子草稿") || (verify && id == "sub-2"),
                  !chatPayload.contains("迟到转写") || id == "main",
                  !text.contains("旧消息") else { nativeTestFailure("restored origin/draft \(i)") }
            if i == 0 {
                guard desktopChatTest(7), syncChat(), contextId == id, input.stringValue == draft,
                      history == text else { nativeTestFailure("previous process events") }
            }
            if i < 3 {
                guard button.accessibilityPerformPress() else { nativeTestFailure("reopen NSH selection") }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { visit(i+1) }
                return
            }
            if !verify {
                let beforeSend = chatGeneration
                side.sendForTest()
                guard input.stringValue.isEmpty, side.testDraft.isEmpty,
                      history == text + "\n" + draft, side.testHistory == history,
                      !syncChat("send", draft, ticket: beforeSend) else { nativeTestFailure("send and clear") }
            }
            guard desktopChatTest(8) else { nativeTestFailure("freeze changes") }
            testInvalidChatEvents(side)
            guard chatId == 0, !editable, side.hasLockedPresentation else { nativeTestFailure("session stayed visible") }
            print("NATIVE_M03_REOPEN_PASS: original references, B/C drafts, main-only synthetic transcript, old tickets rejected")
            if verify {
                navigationButtons[0].performClick(nil)
                testNativeTaskStates()
            } else { fflush(stdout); NSApp.terminate(nil) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { visit(0) }
    }
    private func testDesktopChat() {
        guard let side = companion, desktopChatTest(0) else { nativeTestFailure("chat fixture") }
        navigationButtons[1].performClick(nil)
        guard chatId != 0, editable, input.isEnabled, send.isEnabled else { nativeTestFailure("chat mount") }
        func edit(_ value: String) {
            input.stringValue = value
            controlTextDidChange(Notification(name: NSControl.textDidChangeNotification, object: input))
        }
        let limit = Date().addingTimeInterval(20)
        func step(_ index: Int) {
            guard Date() < limit else { nativeTestFailure("chat step timeout \(index)") }
            let controls = ["会话 主对话", "从最后一句拆出任务", "会话 主对话", "从最后一句拆出任务", "会话 子任务 1", "会话 主对话", "会话 子任务 2"]
            guard let root = chatContainer, nshControl(root, controls[index]) != nil else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { step(index) }
                return
            }
            func press() {
                // The action can replace its own AppView. Resolve the current control after the new frame.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.22) {
                    guard let live = self.chatContainer, let control = self.nshControl(live, controls[index]),
                          control.accessibilityPerformPress() else { self.nativeTestFailure("NSH chat press \(index)") }
                }
            }
            switch index {
            case 0:
                edit("拆出合成相册")
                guard side.testDraft == "拆出合成相册" else { nativeTestFailure("B to C") }
                send.performClick(nil)
                guard history == "拆出合成相册", input.stringValue.isEmpty else { nativeTestFailure("main transcript") }
            case 1:
                edit("主草稿一")
                window.performClose(nil)
                side.editForTest("主草稿末次编辑")
                statusItem?.menu?.performActionForItem(at: 0)
                guard window.isVisible else { nativeTestFailure("B restore") }
                guard input.stringValue == "主草稿末次编辑", desktopChatTest(1) else { nativeTestFailure("C to B") }
                press()
            case 2:
                guard contextId == "sub-1", history == "主对话原话：拆出合成相册", input.stringValue.isEmpty else { nativeTestFailure("origin") }
                edit("第一份子草稿")
                side.closeForTest()
                guard !side.isShowing else { nativeTestFailure("C hide") }
                statusItem?.menu?.performActionForItem(at: 1)
                guard side.isShowing, companion === side else { nativeTestFailure("C reopen") }
                side.openMainForTest()
                guard side.testDraft == "第一份子草稿", desktopChatTest(2), !desktopChatTest(2), syncChat(),
                      !history.contains("合成迟到转写"), side.testDraft == "第一份子草稿" else { nativeTestFailure("late transcript routing") }
                press()
            case 3:
                guard contextId == "main", history == "拆出合成相册\n合成迟到转写", input.stringValue == "主草稿末次编辑" else { nativeTestFailure("main recovery") }
                // Split the second task from its own original message, not a transcript ID.
                edit("第二句合成安排")
                send.performClick(nil)
                edit("主草稿末次编辑")
                guard history == "拆出合成相册\n第二句合成安排\n合成迟到转写" else { nativeTestFailure("message order") }
                press()
            case 4:
                guard contextId == "sub-2", history == "主对话原话：第二句合成安排", side.testDraft.isEmpty else { nativeTestFailure("second origin") }
                side.editForTest("子对话追加"); side.sendForTest()
                guard history == "主对话原话：第二句合成安排\n子对话追加", input.stringValue.isEmpty else { nativeTestFailure("sub send") }
                side.editForTest("第二份子草稿")
                press()
            case 5:
                guard contextId == "sub-1", input.stringValue == "第一份子草稿", side.testDraft == input.stringValue,
                      !history.contains("子对话追加") else { nativeTestFailure("sub isolation") }
                press()
            default:
                guard contextId == "main", input.stringValue == "主草稿末次编辑" else { nativeTestFailure("main draft") }
                press()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.65) {
                    guard self.contextId == "sub-2", self.input.stringValue == "第二份子草稿", side.testDraft == self.input.stringValue else { self.nativeTestFailure("second draft") }
                    let previous = self.chatId, old = self.chatGeneration
                    self.navigationButtons[2].performClick(nil)
                    self.chatSelect(previous, old + "|main")
                    self.navigationButtons[1].performClick(nil)
                    guard self.contextId == "sub-2", self.input.stringValue == "第二份子草稿" else { self.nativeTestFailure("task browse") }
                    guard desktopChatTest(1), desktopChatTest(6) else { self.nativeTestFailure("park previous tickets") }
                    print("NATIVE_M03_SAVED: closed with second child selected and speech callback pending")
                    fflush(stdout); NSApp.terminate(nil)
                }
                return
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.65) { step(index + 1) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { step(0) }
    }
    private func testInvalidChatEvents(_ side: Companion) {
        for event: UInt32 in [4, 3, 5] {
            let view = chatId, ticket = chatGeneration
            guard desktopChatTest(1) else { nativeTestFailure("pending callback") }
            if event == 5 { standaloneSessionResigned(Notification(name: NSWorkspace.sessionDidResignActiveNotification)) }
            else { guard desktopChatTest(event) else { nativeTestFailure("change session") } }
            guard !desktopChatTest(2), !syncChat("draft", "旧草稿", ticket: ticket) else { nativeTestFailure("old callback accepted") }
            chatSelect(view, ticket + "|sub-1")
            sideEvent("send", ticket + "\t旧消息")
            guard history.isEmpty, input.stringValue.isEmpty, side.testHistory.isEmpty, side.testDraft.isEmpty,
                  chatId == 0, chatPayload.isEmpty, !editable, side.hasLockedPresentation else { nativeTestFailure("old display") }
            if event != 5 {
                guard desktopChatTest(0), syncChat(), ticket != chatGeneration else { nativeTestFailure("new session") }
                let projection = chatPayload, draft = input.stringValue
                chatSelect(view, ticket + "|main")
                sideEvent("draft", ticket + "\t旧草稿")
                guard !syncChat("view", ticket: ticket), syncChat(), !syncChat("draft", "旧草稿", ticket: ticket),
                      input.stringValue == draft, chatPayload == projection else { nativeTestFailure("stale after rebind") }
            }
        }
        guard chatId == 0, !editable, side.hasLockedPresentation else { nativeTestFailure("chat remained after lock") }
        print("NATIVE_M03_PASS: NSH split and switch, B/C drafts, transcript origin, stale events refused")
    }
    private func testNativeTaskStates() {
        guard !syncChat(), !editable else { nativeTestFailure("locked chat") }
        let cases: [(UInt32, String, Bool)] = [
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (0, NativeAvailability.locked, false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (1, "无权查看任务", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (2, "任务暂不可用", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (3, "暂无任务", false),
            (8, "进行中 · 进度 2/2 · 封面第 2 张", true),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (5, NativeAvailability.locked, false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (6, "无权查看任务", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (7, "无权查看任务", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (9, "任务暂不可用", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (10, "任务暂不可用", false),
            (4, "待确认 · 进度 2/2 · 封面第 2 张", true), (11, "任务暂不可用", false)
        ]
        for (which, expected, present) in cases {
            guard desktopTestCase(which) else { nativeTestFailure("projection fixture") }
            #if PAWKO_NSH_TASKS
            let oldView = tasksId
            #endif
            refreshDesktopTask()
            guard !syncChat(), !editable, chatPayload.isEmpty else { nativeTestFailure("task scope exposed chat") }
            if which == 0 || which == 1 { guard desktopTestReads() == 0 else { nativeTestFailure("unauthorized index read") } }
            guard status.stringValue == expected, taskMenuItem?.title == expected, companion?.hasTaskState(expected) == true,
                  (cards.first?.id == "01234567-89ab-cdef-0123-456789abcdef") == present, present || cards.isEmpty else { nativeTestFailure("three-entry task projection") }
            #if PAWKO_NSH_TASKS
            if !present { tasksSelect(oldView, "select,4,0"); guard cards.isEmpty else { nativeTestFailure("stale task callback") } }
            #endif
        }
        #if PAWKO_NSH_TASKS
        guard desktopTestCase(8) else { nativeTestFailure("projection fixture") }; refreshDesktopTask()
        let deadline = Date().addingTimeInterval(20)
        func selectAndCheck(_ label: String, afterPress: UInt64? = nil) {
            guard Date() < deadline else { nativeTestFailure("task control timeout \(label)") }
            guard afterPress != tasksId, let root = tasksContainer, let button = nshControl(root, "任务 " + label),
                  detailTasksContainer != nil, tasksSeen(detailTasksId) else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { selectAndCheck(label, afterPress: afterPress) }
                return
            }
            if afterPress == nil {
                let current = tasksId
                guard button.accessibilityPerformPress() else { nativeTestFailure("NSH task press") }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { selectAndCheck(label, afterPress: current) }
                return
            }
            let expected = label + " · 进度 2/2 · 封面第 2 张"
            guard let side = companion, let menu = statusItem?.menu,
                  selectedTasks[0] == cards.first?.id, cards.count == 1, cards[0].body == expected,
                  cards[0].actions.isEmpty, status.stringValue == expected, input.superview == nil,
                  send.superview == nil, split.arrangedSubviews.allSatisfy({ !$0.isHidden && $0.frame.width > 0 })
            else { nativeTestFailure("selected detail") }
            side.closeForTest()
            window.performClose(nil)
            menu.update()
            guard !window.isVisible, !side.isShowing, taskMenuItem?.title == expected,
                  taskMenuItem?.isEnabled == false else { nativeTestFailure("hidden summary") }
            menu.performActionForItem(at: 1)
            guard !window.isVisible, side.isShowing, side.hasTaskState(expected) else { nativeTestFailure("A to C") }
            let selectedView = tasksId
            side.openMainForTest()
            guard window.isVisible, page == 0, tasksId == selectedView, status.stringValue == expected,
                  selectedTasks[0] == cards[0].id else { nativeTestFailure("C to B") }
            if label == "进行中" {
                guard desktopTestCase(4) else { nativeTestFailure("review fixture") }
                refreshDesktopTask()
                let newView = tasksId
                tasksSelect(selectedView, "select,\(generation),0")
                guard tasksId == newView else { nativeTestFailure("old callback replaced current task") }
                selectAndCheck("待确认")
                return
            }
            let selectedGeneration = generation
            window.performClose(nil)
            standaloneSessionResigned(Notification(name: NSWorkspace.sessionDidResignActiveNotification))
            let lockedView = tasksId
            tasksSelect(selectedView, "select,\(selectedGeneration),0")
            menu.performActionForItem(at: 0)
            guard window.isVisible, tasksId == lockedView, cards.isEmpty, selectedTasks.isEmpty,
                  status.stringValue == NativeAvailability.locked, taskMenuItem?.title == NativeAvailability.locked,
                  side.hasLockedPresentation, detailTasksContainer == nil else { nativeTestFailure("stale after hide") }
            print("NATIVE_ENTRIES_PASS: NSH select, hide B, A summary, reopen C, C to B, invalidate hidden B")
            print("NATIVE_TASK_VIEW_NSH_PASS: running and review projections rendered")
            continueNativeTestAfterTaskProjection()
        }
        selectAndCheck("进行中")
        #else
        continueNativeTestAfterTaskProjection()
        #endif
    }
    private func continueNativeTestAfterTaskProjection() {
        standaloneSessionResigned(Notification(name: NSWorkspace.sessionDidResignActiveNotification))
        guard status.stringValue == NativeAvailability.locked else { nativeTestFailure("locked reset") }
        print("NATIVE_TASK_VIEW_PASS: five states and stale projections across three entries")
        cards = [Card(title: "test-private-task", body: "test-private-body", kind: "测试", id: "test-task", actions: [])]
        contextId = "test-session"; history = "test-private-history"; input.stringValue = "test-private-draft"; editable = true
        #if PAWKO_NSH_CHAT
        chatPayload = "test-private-chat"; chatGeneration = "2"; chatMounted = true
        #endif
        companion?.seedLockFixture()
        standaloneSessionResigned(Notification(name: NSWorkspace.sessionDidResignActiveNotification))
        guard cards.isEmpty, contextId.isEmpty, history.isEmpty, input.stringValue.isEmpty, !input.isEnabled, !send.isEnabled,
              status.stringValue == NativeAvailability.locked, companion?.hasLockedPresentation == true else { nativeTestFailure("session invalidation") }
        #if PAWKO_NSH
        guard nshId == 0 else { nativeTestFailure("old album view") }
        #endif
        #if PAWKO_NSH_CHAT
        guard chatPayload.isEmpty, chatGeneration.isEmpty else { nativeTestFailure("chat invalidation") }
        #endif
        print("NATIVE_LOCKED_SESSION_PASS: main, menu, companion and synthetic invalidation")
        print("NATIVE_WINDOW_PASS: main, menu and companion")
        cards = [Card(title: "隔离相册", body: "", kind: "相册", id: "fixture", actions: [])]
        page = 2; generation = "1"; render()
        guard nshId != 0 else { nativeTestFailure("NSH create") }
        let deadline = Date().addingTimeInterval(25)
        #if PAWKO_NSH_TASKS
        let initialView = tasksId
        var pressedAlbum = false
        #endif
        var publishedAlbum = false
        func retry() {
            if nativeTestDone { return }
            if Date() >= deadline { nativeTestFailure("NSH button timeout") }
            #if PAWKO_NSH_TASKS
            guard let root = tasksContainer, let album = nshControl(root, "任务 隔离相册") else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: retry); return
            }
            if !pressedAlbum {
                pressedAlbum = true
                guard album.accessibilityPerformPress() else { nativeTestFailure("album list selection") }
            }
            guard initialView != tasksId, selectedTasks[page] == "fixture", nshId != 0 else {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: retry); return
            }
            #endif
            if !publishedAlbum {
                publishedAlbum = true
                nativeTestSnapshot(1, 1)
                print("NATIVE_ALBUM_SELECT_PASS: NSH task list to album detail")
            }
            if let view = nshContainer, nshControl(view, "选择第 2 张封面")?.accessibilityPerformPress() == true { return }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: retry)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: retry)
    }
    #endif
    #if PAWKO_NSH_PERSONAL_TEST
    func applicationWillTerminate(_ notification: Notification) {
        if personalId != 0 { personalDestroy(personalId); personalId = 0 }
    }
    #endif
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        #if PAWKO_NSH
        cancelPhotoPanel()
        #endif
        window.orderOut(nil); emit("hide", ""); return false
    }
}
#if !PAWKO_NATIVE_STANDALONE
@main
struct MainEntrypoint {
    static func main() {
        let app = NSApplication.shared
        let delegate = MainWindow(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
    }
}
#endif
