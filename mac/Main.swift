import AppKit
import Foundation

@_silgen_name("pawko_route") func pawkoRoute(_ source: Int32, _ task: Int32) -> Int32
@_silgen_name("pawko_select") func pawkoSelect(_ page: UInt, _ index: UInt)
@_silgen_name("pawko_selected") func pawkoSelected(_ page: UInt, _ count: UInt) -> UInt

@_silgen_name("pawko_desktop_task_read") func desktopTaskRead(_ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_desktop_task_invalidate") func desktopTaskInvalidate()
@_silgen_name("pawko_desktop_chat") func desktopChat(_ op: UnsafePointer<CChar>?, _ generation: UInt64, _ value: UnsafePointer<CChar>?, _ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
#if PAWKO_TESTING && PAWKO_DESKTOP_TEST
@_silgen_name("pawko_desktop_test_case") func desktopTestCase(_ which: UInt32) -> Bool
@_silgen_name("pawko_desktop_test_reads") func desktopTestReads() -> Int
@_silgen_name("pawko_desktop_chat_test") func desktopChatTest(_ event: UInt32) -> Bool
@_silgen_name("pawko_desktop_session_control") func desktopSessionControl(_ op: UInt32) -> Bool
@_silgen_name("pawko_test_album_entries") func albumTestCall(_ op: UnsafePointer<CChar>?, _ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_m05_executor") func desktopExecutor() -> Int32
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
@_silgen_name("pawko_nsh_confirm") func nshConfirm(_ id: UInt64) -> Bool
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
        guard parts.count == 2, String(parts[0]) == chatGeneration else { return }
        guard (page == 1 && view == chatId) || view == companionChatId else { return }
        emit("chat-select", text)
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
        if companionChatId != 0, !chatPayload.isEmpty {
            _ = chatPayload.withCString { chatUpdate(companionChatId, $0) }
        }
    }
    private func ensureCompanionChat() {
        guard companionChatId == 0, let host = companionContent?.chatHost else { return }
        let view = NSView()
        view.translatesAutoresizingMaskIntoConstraints = false
        host.addSubview(view)
        NSLayoutConstraint.activate([
            view.leadingAnchor.constraint(equalTo: host.leadingAnchor),
            view.trailingAnchor.constraint(equalTo: host.trailingAnchor),
            view.topAnchor.constraint(equalTo: host.topAnchor),
            view.bottomAnchor.constraint(equalTo: host.bottomAnchor)
        ])
        companionChatHost = view
        companionChatId = chatCreate(Unmanaged.passUnretained(view).toOpaque(), chatCallback, Unmanaged.passUnretained(self).toOpaque())
        if companionChatId == 0 {
            view.removeFromSuperview()
            companionChatHost = nil
        } else if !chatPayload.isEmpty {
            _ = chatPayload.withCString { chatUpdate(companionChatId, $0) }
        }
    }
    private func refreshLegacyChat() {
        guard chatPayload.isEmpty else { return }
        let title = contextLabel.isEmpty ? "主对话" : contextLabel
        let payload: [String: Any] = [
            "generation": "1", "current": "", "title": title, "history": history,
            "sessions": [["id": "", "title": title]]
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let json = String(data: data, encoding: .utf8) else { return }
        chatPayload = json
        chatGeneration = "1"
        updateChat()
    }
    @objc private func fallbackChatSelect(_ sender: NSButton) {
        guard let data = chatPayload.data(using: .utf8), let state = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let sessions = state["sessions"] as? [[String: String]], sessions.indices.contains(sender.tag), let id = sessions[sender.tag]["id"] else { return }
        emit("chat-select", chatGeneration + "|" + id)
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
        if parts[0] == "select", parts.count == 3 {
            if view == menuTasksId {
                pawkoSelect(0, UInt(index))
                if page != 0 { navigateTo(0) } else { render() }
                showMain()
            } else if view == tasksId {
                pawkoSelect(UInt(page), UInt(index)); render()
            }
        } else if parts[0] == "action", view == detailTasksId, parts.count == 4,
                  index == Int(pawkoSelected(UInt(page), UInt(cards.count))), let action = Int(parts[3]), cards[index].actions.indices.contains(action) {
            #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
            if hostAlbumMode, cards[index].actions[action] == "回读受保护结果" {
                hostAlbumResult(index: index)
                return
            }
            #endif
            emit("action", "\(generation),\(index),\(action)")
        }
    }
    #endif
    private var nshId: UInt64 = 0
    private weak var nshContainer: NSView?
    private var albumPayloads: [String: String] = [:]
    private var hostAlbumMode: Bool {
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        return !(ProcessInfo.processInfo.environment["PAWKO_M02_PHASE"] ?? "").isEmpty
        #else
        return false
        #endif
    }
    func nshIntent(_ view: UInt64, _ request: UInt64, _ text: String) {
        guard view == nshId else { return }
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        if hostAlbumMode { hostAlbumIntent(view, request, text); return }
        #endif
        emit("nsh-action", "\(request)|\(text)")
    }
    #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
    private var hostRevisions: [String: Int] = [:]
    private func hostAlbumCall(_ op: String) -> [String: Any]? {
        var buffer = [UInt8](repeating: 0, count: 8192)
        let count = op.withCString { albumTestCall($0, &buffer, buffer.count) }
        guard count > 0, count <= buffer.count, let object = try? JSONSerialization.jsonObject(with: Data(buffer[0..<count])) as? [String: Any] else { return nil }
        return object
    }
    private func hostAlbumJSON(_ object: [String: Any]) -> String? {
        (try? JSONSerialization.data(withJSONObject: object)).flatMap { String(data: $0, encoding: .utf8) }
    }
    private func hostAlbumIntent(_ view: UInt64, _ request: UInt64, _ text: String) {
        let index = Int(pawkoSelected(0, UInt(cards.count)))
        let key = "\(generation),\(index)"
        guard let payload = albumPayloads[key], let snapshot = (try? JSONSerialization.jsonObject(with: Data(payload.utf8))) as? [String: Any],
              let state = snapshot["snapshot"] as? [String: Any] else { nshReply(view, request, false); return }
        let fields = text.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard fields.count == 6, fields[1] == state["task_id"] as? String,
              fields[2] == String(state["term"] as? Int ?? -1), fields[3] == String(state["revision"] as? Int ?? -1),
              fields[4] == state["view_id"] as? String else { nshReply(view, request, false); return }
        switch fields[0] {
        case "select":
            guard fields[5] == "2", let result = hostAlbumCall(text) else { nshReply(view, request, false); return }
            nshReply(view, request, result["ok"] as? Bool == true)
            DispatchQueue.main.async { [weak self] in self?.refreshHostAlbum() }
        case "confirm":
            guard let bound = hostAlbumCall("bind"), let ticket = (bound["ticket"] as? NSNumber)?.intValue,
                  let approval = hostAlbumCall("approve:\(ticket)") else { nshReply(view, request, false); return }
            nshReply(view, request, true)
            if approval["unknown"] as? Bool == true { status.stringValue = "导出结果未知 · 只可核对" }
            emit("host-approve", hostAlbumJSON(approval) ?? "{}")
            DispatchQueue.main.async { [weak self] in self?.refreshHostAlbum() }
        default:
            nshReply(view, request, false)
        }
    }
    private func refreshHostAlbum() {
        let text = readDesktopTask()
        emit("desktop-task", text)
        guard let (hostGeneration, projected) = desktopCards(from: text) else { return }
        hostDriven = true
        cards = projected
        if !hostGeneration.isEmpty { generation = hostGeneration }
        pending = []
        render()
        applyVoice()
    }
    private func hostAlbumResult(index: Int) {
        guard cards.indices.contains(index), hostAlbumCall("grant-result")?["ok"] as? Bool == true,
              let result = hostAlbumCall("result"), let json = hostAlbumJSON(result) else {
            emit("host-result", "failed")
            return
        }
        albumPayloads["\(generation),\(index)"] = json
        let card = cards[index]
        cards[index] = Card(title: card.title, body: card.body, kind: "相册", id: card.id, actions: [])
        render()
        emit("host-result", json)
    }
    #endif
    #endif
    private var window: PawkoMainWindow!
    private let list = PawkoFlippedStackView(), detail = PawkoFlippedStackView()
    private let cover = NSImageView()
    private var navView: PawkoNavView!
    private var topBar: PawkoTopBarView!
    private var bottomBar: PawkoBottomBar!
    private var shelf: NSView!
    private var bodyView: NSView!
    private var detailContainer: NSView!
    private var bottomHeight: NSLayoutConstraint!
    private var detailBottomToBar: NSLayoutConstraint!
    private var detailBottomToChat: NSLayoutConstraint!
    private var detailLeadingToShelf: NSLayoutConstraint!
    private var detailLeadingFull: NSLayoutConstraint!
    private var emptyStateText = ""
    private var statusItem: NSStatusItem?
    private var menuPanel: PawkoFloatingPanel!
    private var menuContent: PawkoMenuContentView!
    private var companionPanel: PawkoFloatingPanel!
    private var companionContent: PawkoCompanionContentView!
    private var menuTasksId: UInt64 = 0
    private var menuTaskPayloadJSON = ""
    private var companionChatId: UInt64 = 0
    private weak var companionChatHost: NSView?
    private var voice = PawkoVoiceState()
    private var voiceBars: [PawkoVoiceBar] = []
    private var showingCompanion = false
    private var compact = false
    private let status = NSTextField(wrappingLabelWithString: "")
    private let chatInput = PawkoInputBar()
    private var input: NSTextField { chatInput.field }
    private var send: NSButton { chatInput.sendButton }
    private var companionInput: NSTextField { companionContent.inputBar.field }
    private var contextId = "", contextLabel = "主对话", history = ""
    private var cards: [Card] = [], pending: [Card] = []
    private var hostDriven = false
    private var selectedTasks: [Int: String] = [:]
    private var page = 0, generation = "", pendingGeneration = ""
    private var updating = false, editable = true, sendPending = ""
    private var sendSequence: UInt64 = 0
    private let pages = ["首页", "主对话", "任务记录", "记录", "设备", "自动化", "我的"]
    #if PAWKO_TESTING
    private var forceShellFallback = false
    #endif

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = PawkoMainWindow(contentRect: NSRect(x: 0, y: 0, width: 1080, height: 720),
                                 styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                                 backing: .buffered, defer: false)
        window.title = "Pawko"; window.minSize = NSSize(width: 760, height: 520); window.delegate = self
        window.titlebarAppearsTransparent = true; window.titleVisibility = .hidden
        window.backgroundColor = PawkoTheme.paper; window.appearance = NSAppearance(named: .darkAqua)
        let root = NSView()
        root.wantsLayer = true
        root.layer?.backgroundColor = PawkoTheme.paper.cgColor
        window.contentView = root

        navView = PawkoNavView()
        navView.onSelect = { [weak self] value in self?.navigateTo(value) }
        navView.onProfile = { [weak self] in self?.navigateTo(6) }
        topBar = PawkoTopBarView()
        topBar.onChat = { [weak self] in self?.navigateTo(1) }
        topBar.onToggleCompanion = { [weak self] in self?.toggleCompanion() }
        bottomBar = PawkoBottomBar()
        bottomBar.onSupplement = { [weak self] in self?.showCompanion() }
        bottomBar.onPrimary = { [weak self] in self?.performPrimaryAction() }
        wireVoiceBar(topBar.voiceBar)

        for stack in [list, detail] {
            stack.orientation = .vertical
            stack.alignment = .leading
            stack.spacing = 8
            stack.edgeInsets = NSEdgeInsets(top: 14, left: 14, bottom: 14, right: 14)
        }
        detail.edgeInsets = NSEdgeInsets(top: 0, left: 0, bottom: 0, right: 0)
        shelf = PawkoRoundedView(background: PawkoTheme.panel, radius: 0, border: PawkoTheme.line)
        shelf.layer?.borderWidth = 0
        let shelfDivider = NSView()
        shelfDivider.wantsLayer = true
        shelfDivider.layer?.backgroundColor = PawkoTheme.line.cgColor
        shelfDivider.translatesAutoresizingMaskIntoConstraints = false
        shelf.addSubview(shelfDivider)
        let shelfScroll = makeScrollView(list)
        shelf.addSubview(shelfScroll)
        detailContainer = PawkoRoundedView(background: PawkoTheme.main, radius: 0)
        let detailScroll = makeScrollView(detail)
        detailContainer.addSubview(detailScroll)
        detailContainer.addSubview(bottomBar)
        detailContainer.addSubview(chatInput)
        chatInput.isHidden = true
        bottomHeight = bottomBar.heightAnchor.constraint(equalToConstant: 0)
        bottomHeight.isActive = true
        bottomBar.isHidden = true

        let body = NSView()
        body.translatesAutoresizingMaskIntoConstraints = false
        bodyView = body
        body.addSubview(shelf)
        body.addSubview(detailContainer)
        let content = NSView()
        content.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(topBar)
        content.addSubview(body)
        root.addSubview(navView)
        root.addSubview(content)
        NSLayoutConstraint.activate([
            navView.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            navView.topAnchor.constraint(equalTo: root.topAnchor),
            navView.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            content.leadingAnchor.constraint(equalTo: navView.trailingAnchor),
            content.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            content.topAnchor.constraint(equalTo: root.topAnchor),
            content.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            topBar.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            topBar.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            topBar.topAnchor.constraint(equalTo: content.topAnchor),
            body.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            body.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            body.topAnchor.constraint(equalTo: topBar.bottomAnchor),
            body.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            shelf.leadingAnchor.constraint(equalTo: body.leadingAnchor),
            shelf.topAnchor.constraint(equalTo: body.topAnchor),
            shelf.bottomAnchor.constraint(equalTo: body.bottomAnchor),
            shelf.widthAnchor.constraint(equalToConstant: 292),
            detailContainer.trailingAnchor.constraint(equalTo: body.trailingAnchor),
            detailContainer.topAnchor.constraint(equalTo: body.topAnchor),
            detailContainer.bottomAnchor.constraint(equalTo: body.bottomAnchor),
            shelfDivider.trailingAnchor.constraint(equalTo: shelf.trailingAnchor),
            shelfDivider.topAnchor.constraint(equalTo: shelf.topAnchor),
            shelfDivider.bottomAnchor.constraint(equalTo: shelf.bottomAnchor),
            shelfDivider.widthAnchor.constraint(equalToConstant: 1),
            shelfScroll.leadingAnchor.constraint(equalTo: shelf.leadingAnchor),
            shelfScroll.trailingAnchor.constraint(equalTo: shelfDivider.leadingAnchor),
            shelfScroll.topAnchor.constraint(equalTo: shelf.topAnchor),
            shelfScroll.bottomAnchor.constraint(equalTo: shelf.bottomAnchor),
            detailScroll.leadingAnchor.constraint(equalTo: detailContainer.leadingAnchor),
            detailScroll.trailingAnchor.constraint(equalTo: detailContainer.trailingAnchor),
            detailScroll.topAnchor.constraint(equalTo: detailContainer.topAnchor),
            bottomBar.leadingAnchor.constraint(equalTo: detailContainer.leadingAnchor),
            bottomBar.trailingAnchor.constraint(equalTo: detailContainer.trailingAnchor),
            bottomBar.bottomAnchor.constraint(equalTo: detailContainer.bottomAnchor),
            chatInput.leadingAnchor.constraint(equalTo: detailContainer.leadingAnchor, constant: 16),
            chatInput.trailingAnchor.constraint(equalTo: detailContainer.trailingAnchor, constant: -16),
            chatInput.bottomAnchor.constraint(equalTo: detailContainer.bottomAnchor, constant: -15)
        ])
        detailLeadingToShelf = detailContainer.leadingAnchor.constraint(equalTo: shelf.trailingAnchor)
        detailLeadingFull = detailContainer.leadingAnchor.constraint(equalTo: body.leadingAnchor)
        detailLeadingToShelf.isActive = true
        detailBottomToBar = detailScroll.bottomAnchor.constraint(equalTo: bottomBar.topAnchor)
        detailBottomToChat = detailScroll.bottomAnchor.constraint(equalTo: chatInput.topAnchor, constant: -8)
        detailBottomToBar.isActive = true

        cover.imageScaling = .scaleProportionallyDown
        cover.setAccessibilityLabel("当前任务封面预览")
        cover.wantsLayer = true
        cover.layer?.cornerRadius = PawkoTheme.coverRadius
        cover.layer?.masksToBounds = true
        chatInput.field.delegate = self
        chatInput.field.target = self; chatInput.field.action = #selector(sendText)
        chatInput.sendButton.target = self; chatInput.sendButton.action = #selector(sendText)
        setupStatusItem()
        setupCompanionPanel()
        window.onFirstResponderChange = { [weak self] in self?.syncInputFocus() }
        companionPanel.onFirstResponderChange = { [weak self] in self?.syncInputFocus() }
        navView.setSelected(0)
        updateTopBar()
        applyVoice()
        window.center()
        #if PAWKO_COMPANION_ENTRY
        window.orderOut(nil)
        showCompanion()
        #else
        window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        #endif
        DispatchQueue.global(qos: .userInitiated).async {
            while let line = readLine() {
                let fields = line.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false)
                guard fields.count == 2, let data = Data(base64Encoded: String(fields[1])), let value = String(data: data, encoding: .utf8) else { continue }
                DispatchQueue.main.async { self.update(String(fields[0]), value) }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(sessionDidResign), name: NSWorkspace.sessionDidResignActiveNotification, object: nil)
        emitDesktopTask()
        emit("ready", "")
    }

    private func makeScrollView(_ stack: NSStackView) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.backgroundColor = .clear
        scroll.borderType = .noBorder
        scroll.translatesAutoresizingMaskIntoConstraints = false
        let document = PawkoFlippedView()
        document.translatesAutoresizingMaskIntoConstraints = false
        scroll.documentView = document
        stack.translatesAutoresizingMaskIntoConstraints = false
        document.addSubview(stack)
        NSLayoutConstraint.activate([
            document.leadingAnchor.constraint(equalTo: scroll.contentView.leadingAnchor),
            document.trailingAnchor.constraint(equalTo: scroll.contentView.trailingAnchor),
            document.topAnchor.constraint(equalTo: scroll.contentView.topAnchor),
            document.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor),
            document.heightAnchor.constraint(greaterThanOrEqualTo: scroll.contentView.heightAnchor),
            stack.leadingAnchor.constraint(equalTo: document.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: document.trailingAnchor),
            stack.topAnchor.constraint(equalTo: document.topAnchor),
            stack.bottomAnchor.constraint(equalTo: document.bottomAnchor)
        ])
        return scroll
    }

    private func wireVoiceBar(_ bar: PawkoVoiceBar) {
        voiceBars.append(bar)
        bar.onOpenChat = { [weak self] in self?.navigateTo(1) }
        bar.onInterrupt = { [weak self] in self?.voiceAction("interrupt") }
        bar.onMute = { [weak self] in self?.voiceAction(self?.voice.mode == .muted ? "resume" : "mute") }
        bar.onEnd = { [weak self] in self?.voiceAction("end") }
        bar.onEnable = { [weak self] in self?.voiceAction("enable") }
    }

    private func setupStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = item.button {
            button.image = pawkoSymbol("pawprint.fill", size: 15, weight: .semibold)
            button.imagePosition = .imageLeading
            button.target = self
            button.action = #selector(toggleMenuPanel(_:))
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
            button.setAccessibilityLabel("Pawko 菜单栏")
        }
        statusItem = item

        menuContent = PawkoMenuContentView()
        menuContent.onChat = { [weak self] in self?.navigateTo(1); self?.showMain() }
        menuContent.onExpand = { [weak self] in self?.showMain() }
        menuContent.onClose = { [weak self] in self?.menuPanel.orderOut(nil) }
        menuContent.onHome = { [weak self] in self?.navigateTo(0); self?.showMain() }
        wireVoiceBar(menuContent.voiceBar)
        let container = NSView()
        container.autoresizingMask = [.width, .height]
        container.addSubview(menuContent)
        NSLayoutConstraint.activate([
            menuContent.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            menuContent.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            menuContent.topAnchor.constraint(equalTo: container.topAnchor),
            menuContent.bottomAnchor.constraint(equalTo: container.bottomAnchor)
        ])
        menuPanel = PawkoFloatingPanel(contentRect: NSRect(x: 0, y: 0, width: 354, height: 470),
                                       styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        menuPanel.isOpaque = false
        menuPanel.backgroundColor = .clear
        menuPanel.hasShadow = true
        menuPanel.level = .statusBar
        menuPanel.isFloatingPanel = true
        menuPanel.collectionBehavior = [.transient, .ignoresCycle]
        menuPanel.hidesOnDeactivate = true
        menuPanel.contentView = container
    }

    private func setupCompanionPanel() {
        companionContent = PawkoCompanionContentView()
        companionContent.onExpand = { [weak self] in self?.showMain() }
        companionContent.onClose = { [weak self] in self?.hideCompanion() }
        companionContent.onSplit = { [weak self] in self?.navigateTo(1); self?.showMain() }
        companionContent.onSearch = { [weak self] in self?.showMain() }
        wireVoiceBar(companionContent.voiceBar)
        companionContent.inputBar.field.delegate = self
        companionContent.inputBar.sendButton.target = self
        companionContent.inputBar.sendButton.action = #selector(sendText)
        let container = NSView()
        container.autoresizingMask = [.width, .height]
        container.addSubview(companionContent)
        NSLayoutConstraint.activate([
            companionContent.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            companionContent.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            companionContent.topAnchor.constraint(equalTo: container.topAnchor),
            companionContent.bottomAnchor.constraint(equalTo: container.bottomAnchor)
        ])
        companionPanel = PawkoFloatingPanel(contentRect: NSRect(x: 0, y: 0, width: 354, height: 560),
                                            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        companionPanel.isOpaque = false
        companionPanel.backgroundColor = .clear
        companionPanel.hasShadow = true
        companionPanel.level = .floating
        companionPanel.isFloatingPanel = true
        companionPanel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        companionPanel.hidesOnDeactivate = false
        companionPanel.contentView = container
    }
    private func emit(_ kind: String, _ value: String) {
        FileHandle.standardOutput.write(Data("\(kind)\t\(Data(value.utf8).base64EncodedString())\n".utf8))
    }
    private func readDesktopTask() -> String {
        var buffer = [UInt8](repeating: 0, count: 16384)
        let count = desktopTaskRead(&buffer, buffer.count)
        guard count > 0, count <= buffer.count, let text = String(bytes: buffer[0..<count], encoding: .utf8),
              let data = text.data(using: .utf8), (try? JSONSerialization.jsonObject(with: data)) != nil else {
            return "{\"state\":\"unavailable\"}"
        }
        return text
    }
    private func desktopCards(from text: String) -> (String, [Card])? {
        guard let data = text.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              object["state"] as? String == "present",
              let tasks = object["tasks"] as? [[String: Any]] else { return nil }
        #if PAWKO_NSH
        let albumMode = hostAlbumMode
        #else
        let albumMode = false
        #endif
        var revisions: [String: Int] = [:]
        let cards = tasks.compactMap { task -> Card? in
            guard let id = task["id"] as? String, let status = task["status"] as? String else { return nil }
            let progress = task["progress"] as? Int ?? 0
            let count = task["count"] as? Int ?? 0
            let cover = task["cover"] as? Int ?? 0
            if let revision = task["revision"] as? Int { revisions[id] = revision }
            if albumMode {
                let label = status == "review" ? "待确认" : status == "running" ? "执行中" : status == "done" ? "已完成" : status
                let kind = status == "review" ? "相册" : "任务"
                let actions = status == "done" ? ["回读受保护结果"] : []
                return Card(title: "\(label) · 进度 \(progress)/\(count) · 封面第 \(cover) 张", body: id, kind: kind, id: id, actions: actions)
            }
            let label = status == "review" ? "待确认" : status == "running" ? "执行中" : status
            return Card(title: "\(label) · 进度 \(progress)/\(count) · 封面第 \(cover) 张", body: id, kind: "task", id: id, actions: [])
        }
        #if PAWKO_NSH
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        hostRevisions = revisions
        #endif
        #endif
        return (object["generation"] as? String ?? "", cards)
    }
    private func emitDesktopTask() {
        let text = readDesktopTask()
        emit("desktop-task", text)
        if let (hostGeneration, projected) = desktopCards(from: text) {
            hostDriven = true
            cards = projected
            if !hostGeneration.isEmpty { generation = hostGeneration }
            pending = []
            render()
            applyVoice()
        } else if hostDriven {
            hostDriven = false
            cards = []
            generation = ""
            pending = []
            render()
            applyVoice()
        }
    }
    private func desktopSessionResigned() {
        desktopTaskInvalidate()
        emitDesktopTask()
    }
    @objc private func sessionDidResign(_ notification: Notification) { desktopSessionResigned() }

    private func parseVoice(_ value: String) {
        if let data = value.data(using: .utf8),
           let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            if let raw = (object["mode"] as? String) ?? (object["state"] as? String),
               let mode = PawkoVoiceMode(rawValue: raw) { voice.mode = mode }
            if let elapsed = object["elapsed"] as? String { voice.elapsed = elapsed }
            if let waiting = object["waiting"] as? Int, waiting >= 0 { voice.waiting = waiting }
            if let controls = object["controls"] as? Bool { voice.controlsEnabled = controls }
            if voice.mode == .off { voice.elapsed = "" }
            return
        }
        let parts = value.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        if let raw = parts.first, let mode = PawkoVoiceMode(rawValue: raw) { voice.mode = mode }
        if parts.count > 1 { voice.elapsed = parts[1] } else if voice.mode == .off { voice.elapsed = "" }
        if parts.count > 2, let waiting = Int(parts[2]) { voice.waiting = max(0, waiting) }
        if parts.count > 3 { voice.controlsEnabled = parts[3] != "0" }
        if voice.mode == .off { voice.elapsed = "" }
    }

    private func taskGroup(_ card: Card) -> String {
        if card.title.contains("待确认") || card.title.contains("待核实") || card.title.contains("待接收") ||
            card.body.contains("选择封面") || card.body.contains("选择保存位置") ||
            card.actions.contains("确认导出") || card.actions.contains("确认保存") {
            return "等你确认"
        }
        if card.title.contains("执行中") || card.actions.contains("暂停任务") { return "正在做" }
        if card.title.contains("已暂停") || card.actions.contains("继续任务") { return "已暂停" }
        return "开始"
    }

    private func isWaiting(_ card: Card) -> Bool {
        taskGroup(card) == "等你确认"
    }

    private var waitingCount: Int { cards.filter(isWaiting).count }

    private func applyVoice() {
        voiceBars.forEach { $0.apply(voice) }
        if let button = statusItem?.button {
            let count = waitingCount
            button.title = count > 0 ? String(count) : ""
            button.image = pawkoSymbol("pawprint.fill", size: 15, weight: .semibold)
            button.imagePosition = .imageLeading
            button.font = .systemFont(ofSize: 11, weight: .semibold)
        }
        navView?.setWaiting(waitingCount)
        menuContent?.setWaiting(waitingCount)
        companionContent?.setWaiting(waitingCount)
    }

    private func updateSendState() {
        let canSend = editable && sendPending.isEmpty
        input.isEnabled = editable
        send.isEnabled = canSend
        companionInput.isEnabled = editable
        companionContent.inputBar.sendButton.isEnabled = canSend
        send.alphaValue = canSend ? 1 : 0.42
        companionContent.inputBar.sendButton.alphaValue = canSend ? 1 : 0.42
    }

    private func updateTopBar() {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "zh_CN")
        formatter.dateFormat = "M 月 d 日 EEE"
        topBar?.setTitle(pages[page], date: formatter.string(from: Date()), chatVisible: page != 1)
    }

    private func voiceAction(_ action: String) {
        switch action {
        case "mute": emit("mute", "mute")
        case "resume": emit("mute", "resume")
        case "end": emit("end", "")
        case "interrupt": emit("interrupt", "")
        case "enable": emit("voice", "enable")
        default: return
        }
    }

    private func navigateTo(_ target: Int) {
        guard pages.indices.contains(target) else { return }
        page = target
        navView.setSelected(target)
        updateTopBar()
        emit("nav", String(target))
        render()
    }

    private func showMain() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        menuPanel?.orderOut(nil)
    }

    @objc private func toggleMenuPanel(_ sender: Any?) {
        guard let panel = menuPanel else { return }
        if panel.isVisible {
            panel.orderOut(nil)
            return
        }
        positionMenuPanel()
        panel.orderFrontRegardless()
        panel.makeKey()
    }

    private func positionMenuPanel(attempt: Int = 0) {
        if attempt > 0, !menuPanel.isVisible { return }
        let size = menuPanel.frame.size
        let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        var origin = NSPoint(x: screen.maxX - size.width - 18, y: screen.maxY - size.height - 8)
        if let button = statusItem?.button, let hostWindow = button.window {
            if hostWindow.frame.height > 0 {
                let rect = hostWindow.convertToScreen(button.bounds)
                origin = NSPoint(x: rect.maxX - size.width + 18, y: rect.minY - size.height - 4)
            } else if attempt < 20 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
                    self?.positionMenuPanel(attempt: attempt + 1)
                }
                return
            }
        }
        origin.x = min(max(origin.x, screen.minX + 8), screen.maxX - size.width - 8)
        origin.y = min(max(origin.y, screen.minY + 8), screen.maxY - size.height - 8)
        menuPanel.setFrameOrigin(origin)
    }

    private func showCompanion() {
        ensureCompanionChat()
        positionCompanionPanel()
        companionPanel.orderFrontRegardless()
        companionPanel.makeKey()
        showingCompanion = true
    }

    private func hideCompanion() {
        companionPanel?.orderOut(nil)
        showingCompanion = false
    }

    private func toggleCompanion() {
        if showingCompanion { hideCompanion() } else { showCompanion() }
    }

    private func positionCompanionPanel() {
        let size = companionPanel.frame.size
        let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        var origin = NSPoint(x: screen.maxX - size.width - 16, y: screen.maxY - size.height - 70)
        if window.isVisible {
            let frame = window.frame
            let right = frame.maxX + 12
            origin = NSPoint(x: right + size.width <= screen.maxX ? right : max(screen.minX + 8, frame.minX - size.width - 12),
                             y: min(max(frame.maxY - size.height, screen.minY + 8), screen.maxY - size.height - 8))
        }
        origin.x = min(max(origin.x, screen.minX + 8), screen.maxX - size.width - 8)
        companionPanel.setFrameOrigin(origin)
    }

    private func performPrimaryAction() {
        guard page == 0, !cards.isEmpty else { return }
        let index = Int(pawkoSelected(0, UInt(cards.count)))
        guard cards.indices.contains(index) else { return }
        let card = cards[index]
        #if PAWKO_NSH
        if card.kind == "相册" {
            guard nshId != 0, nshConfirm(nshId) else { return }
            return
        }
        #endif
        guard let action = card.actions.firstIndex(of: "确认导出") else { return }
        emit("action", "\(generation),\(index),\(action)")
    }
    private func update(_ kind: String, _ value: String) {
        switch kind {
        case "begin": pending = []; pendingGeneration = value
        case "card":
            let parts = value.split(separator: "|", omittingEmptySubsequences: false).compactMap { Data(base64Encoded: String($0)).flatMap { String(data: $0, encoding: .utf8) } }
            if parts.count >= 4 { pending.append(Card(title: parts[0], body: parts[1], kind: parts[2], id: parts[3], actions: Array(parts.dropFirst(4)))) }
        case "end":
            #if PAWKO_NSH
            if generation != pendingGeneration { albumPayloads.removeAll() }
            #endif
            cards = pending; generation = pendingGeneration
            hostDriven = false
            if let id = selectedTasks[page] {
                if let index = cards.firstIndex(where: { $0.id == id }) { pawkoSelect(UInt(page), UInt(index)) }
                else { selectedTasks.removeValue(forKey: page); pawkoSelect(UInt(page), 0) }
            }
            render()
            applyVoice()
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
                let key = String(parts[0])
                let payload = String(parts[1])
                albumPayloads[key] = payload
                let target = parts[0].split(separator: ",")
                if target.count == 2, String(target[0]) == generation, Int(target[1]) == Int(pawkoSelected(UInt(page), UInt(cards.count))), nshId != 0 {
                    _ = payload.withCString { nshUpdate(nshId, $0) }
                }
            }
        case "nsh-reply":
            let parts = value.split(separator: ","); if parts.count == 2, let request = UInt64(parts[0]), nshId != 0 { nshReply(nshId, request, parts[1] == "1") }
        #endif
        case "status": status.stringValue = value
        case "voice":
            parseVoice(value)
            applyVoice()
        case "voicecontrols":
            voice.controlsEnabled = value == "1"
            applyVoice()
        case "contextId":
            contextId = value; sendPending = ""
            input.isEnabled = false; send.isEnabled = false
            companionInput.isEnabled = false; companionContent.inputBar.sendButton.isEnabled = false
        case "context":
            contextLabel = value
            refreshLegacyChat()
        case "history":
            history = value
            refreshLegacyChat()
        #if PAWKO_NSH_CHAT
        case "chat-state":
            if let data = value.data(using: .utf8), let state = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any], let gen = state["generation"] as? String {
                chatPayload = value; chatGeneration = gen; updateChat()
            }
        #endif
        case "send-complete":
            if value == sendPending {
                sendPending = ""
                updateSendState()
            }
        case "editable":
            editable = value == "1"
            updateSendState()
        case "draft":
            if input.stringValue != value { updating = true; input.stringValue = value; companionInput.stringValue = value; updating = false }
            updateSendState()
        case "page":
            if let n = Int(value), pages.indices.contains(n) {
                page = n
                navView.setSelected(page)
                updateTopBar()
                render()
            }
        case "show":
            #if PAWKO_COMPANION_ENTRY
            showCompanion()
            #else
            showMain()
            #endif
        case "open": showMain()
        case "companion": showCompanion()
        case "result": status.stringValue = value
        case "yield":
            emit("draft", contextId + "\t" + (companionInput.stringValue.isEmpty ? input.stringValue : companionInput.stringValue))
            editable = false
            updateSendState()
            emit("yielded", value)
        case "desktop-task": emitDesktopTask()
        case "desktop-invalidate": desktopSessionResigned()
        case "desktop-chat":
            let parts = value.split(separator: "\t", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
            if parts.count == 3, let generation = UInt64(parts[1]) {
                var buffer = [UInt8](repeating: 0, count: 65536)
                let count = parts[0].withCString { op in
                    parts[2].withCString { payload in desktopChat(op, generation, payload, &buffer, buffer.count) }
                }
                if count > 0, count <= buffer.count, let text = String(bytes: buffer[0..<count], encoding: .utf8) {
                    emit("desktop-chat", text)
                } else {
                    emit("desktop-chat", "")
                }
            }
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        case "test-desktop-case":
            let which = UInt32(value) ?? 999
            let ok = desktopTestCase(which)
            emitDesktopTask()
            emit("test-report", ok ? "desktop-case-ok" : "desktop-case-failed")
        case "test-desktop-reads": emit("test-report", "desktop-reads:\(desktopTestReads())")
        case "test-desktop-chat-test":
            let event = UInt32(value) ?? 999
            let ok = desktopChatTest(event)
            emit("test-report", ok ? "desktop-chat-ok" : "desktop-chat-failed")
        case "test-desktop-resign":
            NSWorkspace.shared.notificationCenter.post(name: NSWorkspace.sessionDidResignActiveNotification, object: nil)
        case "test-host-session":
            let op = UInt32(value) ?? 99
            let ok = desktopSessionControl(op)
            if ok { emitDesktopTask() }
            emit("test-report", ok ? "host-session-ok" : "host-session-failed")
        case "test-host-album":
            if let result = hostAlbumCall(value), let json = hostAlbumJSON(result) {
                emit("host-album", json)
            } else {
                emit("host-album", "failed")
            }
        case "test-host-status":
            emit("test-report", status.stringValue)
        #endif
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
        case "test-click-status": statusItem?.button?.performClick(nil)
        case "test-show-a": toggleMenuPanel(nil)
        case "test-show-b": showMain()
        case "test-show-c": showCompanion()
        case "test-hide-c": hideCompanion()
        case "test-voice-state": emit("test-report", "\(voice.mode.rawValue)|\(voice.elapsed)|\(waitingCount)|\(cards.count)|\(generation)")
        #if PAWKO_NSH
        case "test-nsh-pages":
            var tasks = 0, detail = 0, chat = 0, album = 0
            #if PAWKO_NSH_TASKS
            if tasksId != 0, tasksSeen(tasksId), tasksContainer?.window != nil { tasks = 1 }
            if detailTasksId != 0, tasksSeen(detailTasksId), detailTasksContainer?.window != nil { detail = 1 }
            #endif
            #if PAWKO_NSH_CHAT
            if chatId != 0, chatSeen(chatId), chatContainer?.window != nil { chat = 1 }
            #endif
            if nshId != 0, nshSeen(nshId), nshContainer?.window != nil { album = 1 }
            emit("test-report", "tasks:\(tasks)|detail:\(detail)|chat:\(chat)|album:\(album)|fallback:\(forceShellFallback ? 1 : 0)")
        #endif
        case "test-avatar-state":
            func scan(_ view: NSView) -> (Int, Int, Int) {
                var cats = view is PawkoCatAvatarView ? 1 : 0
                var users = view is PawkoUserAvatarView ? 1 : 0
                var placeholders = (view as? NSTextField)?.stringValue == "我" ? 1 : 0
                for child in view.subviews {
                    let result = scan(child)
                    cats += result.0
                    users += result.1
                    placeholders += result.2
                }
                return (cats, users, placeholders)
            }
            func profileState(_ view: NSView) -> Bool? {
                if let button = view as? PawkoButton, button.accessibilityLabel() == "我的" {
                    let result = scan(button)
                    return result.0 == 0 && result.1 == 1
                }
                for child in view.subviews {
                    if let found = profileState(child) { return found }
                }
                return nil
            }
            var cats = 0, users = 0, placeholders = 0
            for root in [window.contentView, menuPanel.contentView, companionPanel.contentView].compactMap({ $0 }) {
                let result = scan(root)
                cats += result.0
                users += result.1
                placeholders += result.2
            }
            let profileOK = window.contentView.flatMap(profileState) == true
            emit("test-report", "\(cats)|\(users)|\(placeholders)|\(profileOK ? 1 : 0)")
        case "test-bordered-buttons":
            func borderedCount(_ view: NSView) -> Int {
                if view.isHidden { return 0 }
                let own = (view as? NSButton)?.isBordered == true ? 1 : 0
                return own + view.subviews.reduce(0) { $0 + borderedCount($1) }
            }
            var count = 0
            for root in [window.contentView, menuPanel.contentView, companionPanel.contentView].compactMap({ $0 }) {
                count += borderedCount(root)
            }
            emit("test-report", String(count))
        case "test-button-style":
            func findButton(_ view: NSView, _ label: String) -> PawkoButton? {
                if let button = view as? PawkoButton, button.accessibilityLabel() == label { return button }
                for child in view.subviews {
                    if let found = findButton(child, label) { return found }
                }
                return nil
            }
            func findVoice(_ view: NSView) -> PawkoVoiceBar? {
                if let bar = view as? PawkoVoiceBar { return bar }
                for child in view.subviews {
                    if let found = findVoice(child) { return found }
                }
                return nil
            }
            let chat = findButton(topBar, "打开主对话")
            let bordered = chat?.isBordered ?? true
            let chatFill = chat?.layer?.backgroundColor == PawkoTheme.soft.cgColor
            chat?.highlight(true)
            let pressed = chat?.layer?.backgroundColor == PawkoTheme.sel.cgColor
            chat?.highlight(false)
            chat?.setHoveringForTesting(true)
            let hover = chat?.layer?.backgroundColor == PawkoTheme.hover.cgColor
            chat?.setHoveringForTesting(false)
            let voiceBar = findVoice(topBar)
            let voiceFill = voiceBar?.layer?.backgroundColor == PawkoTheme.soft.cgColor
            let voiceRadius = voiceBar?.layer?.cornerRadius ?? 0
            let voiceBorder = voiceBar?.layer?.borderWidth ?? 0
            emit("test-report", "\(bordered)|\(Int((chat?.layer?.cornerRadius ?? 0) * 2))|\(chatFill ? 1 : 0)|\(pressed ? 1 : 0)|\(hover ? 1 : 0)|\(Int(voiceRadius))|\(voiceFill ? 1 : 0)|\(Int(voiceBorder))")
        case "test-voice-bars":
            emit("test-report", voiceBars.map { "\($0.currentState.mode.rawValue)|\($0.currentState.elapsed)" }.joined(separator: ";"))
        case "test-window-ids": emit("test-report", "A:\(menuPanel.isVisible ? menuPanel.windowNumber : 0)|B:\(window.isVisible ? window.windowNumber : 0)|C:\(companionPanel.isVisible ? companionPanel.windowNumber : 0)|S:\(statusItem?.button?.window?.windowNumber ?? 0)")
        case "test-menu-frame":
            if let button = statusItem?.button, let buttonWindow = button.window, menuPanel.isVisible {
                let statusRect = buttonWindow.convertToScreen(button.bounds)
                let union = statusRect.union(menuPanel.frame)
                let screen = NSScreen.screens.first
                let screenHeight = screen?.frame.maxY ?? union.maxY
                let scale = screen?.backingScaleFactor ?? 1
                emit("test-report", "\(Int(union.minX * scale)),\(Int((screenHeight - union.maxY) * scale)),\(Int(union.width * scale)),\(Int(union.height * scale))")
            }
        case "test-frame-debug":
            let screens = NSScreen.screens.map { "\($0.frame)" }.joined(separator: ";")
            let statusRect = statusItem?.button?.window.map { $0.convertToScreen(statusItem!.button!.bounds) } ?? .zero
            emit("test-report", "screens=\(screens)|panel=\(menuPanel.frame)|status=\(statusRect)")
        case "test-mute": voiceAction("mute")
        case "test-resume": voiceAction("resume")
        case "test-enable-voice": voiceAction("enable")
        case "test-menu-payload": emit("test-report", menuTaskPayloadJSON)
        case "test-menu-select":
            guard let index = Int(value), menuTasksId != 0, cards.indices.contains(index) else { break }
            if !menuPanel.isVisible { toggleMenuPanel(nil) }
            let title = cards[index].title
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                var visited = Set<ObjectIdentifier>()
                let views = self.accessibilityViews(self.menuContent.taskHost, visited: &visited)
                let row = views.first { $0.accessibilityLabel() == "任务 \(title)" }
                var found = false, posted = false
                if let row {
                    let screen = row.accessibilityFrame()
                    if screen.width > 0, screen.height > 0 {
                        found = true
                        self.postClick(window: self.menuPanel, screenPoint: NSPoint(x: screen.midX, y: screen.midY))
                        posted = true
                    }
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                    let selected = Int(pawkoSelected(0, UInt(self.cards.count)))
                    self.emit("test-report", "click:\(found ? 1 : 0)|posted:\(posted ? 1 : 0)|selected:\(selected)|page:\(self.page)|menu:\(self.menuPanel.isVisible ? 1 : 0)")
                }
            }
        case "test-selection":
            emit("test-report", "\(pawkoSelected(0, UInt(cards.count)))|\(pawkoSelected(2, UInt(cards.count)))|\(page)")
        case "test-confirm-entries":
            func visibleConfirmCount(_ view: NSView) -> Int {
                if view.isHidden { return 0 }
                let own = view.accessibilityLabel() == "确认导出" ? 1 : 0
                return own + view.subviews.reduce(0) { $0 + visibleConfirmCount($1) }
            }
            emit("test-report", String(window.contentView.map(visibleConfirmCount) ?? 0))
        case "test-primary-action": performPrimaryAction()
        case "test-force-fallback":
            forceShellFallback = true
            tasksUnavailable = true
            render()
            emit("test-report", "fallback")
        case "test-theme-applied":
            let button = list.arrangedSubviews.compactMap { $0 as? NSButton }.first(where: { $0.title == cards.first?.title })
            let title = detail.arrangedSubviews.compactMap { $0 as? NSTextField }.first(where: { $0.stringValue == cards.first?.title })
            let height = button?.constraints.first(where: { $0.firstAttribute == .height })?.constant ?? 0
            emit("test-report", "\(Int(button?.font?.pointSize ?? 0))|\(Int(title?.font?.pointSize ?? 0))|\(Int(height))|\(Int(cover.layer?.cornerRadius ?? 0))")
        case "test-companion-input": if editable { companionInput.stringValue = value; controlTextDidChange(Notification(name: NSControl.textDidChangeNotification, object: companionInput)) }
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
        case "test-input-visible": emit("test-report", chatInput.isHidden ? "input-hidden" : "input-visible")
        case "test-page-layout":
            window.layoutIfNeeded()
            let detailRect = detailContainer.convert(detailContainer.bounds, to: nil)
            let bodyRect = bodyView.convert(bodyView.bounds, to: nil)
            let full = abs(detailRect.minX - bodyRect.minX) < 1
            #if PAWKO_NSH_TASKS
            let tasks = tasksId != 0 ? 1 : 0, detailTasks = detailTasksId != 0 ? 1 : 0
            #else
            let tasks = 0, detailTasks = 0
            #endif
            emit("test-report", "page:\(page)|shelf:\(shelf.isHidden ? 0 : 1)|full:\(full ? 1 : 0)|empty:\(emptyStateText)|list:\(list.arrangedSubviews.count)|tasks:\(tasks)|detailTasks:\(detailTasks)")
        case "test-input-focus":
            showMain()
            window.layoutIfNeeded()
            let mainHotBefore = chatInput.layer?.borderColor == PawkoTheme.hot.cgColor
            let mainScreen = chatInput.field.accessibilityFrame()
            postClick(window: window, screenPoint: NSPoint(x: mainScreen.midX, y: mainScreen.midY))
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                let mainHot = self.chatInput.layer?.borderColor == PawkoTheme.hot.cgColor
                _ = self.window.makeFirstResponder(nil)
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
                    let mainLine = self.chatInput.layer?.borderColor == PawkoTheme.line.cgColor
                    self.showCompanion()
                    self.companionPanel.layoutIfNeeded()
                    let companionHotBefore = self.companionContent.inputBar.layer?.borderColor == PawkoTheme.hot.cgColor
                    let companionScreen = self.companionPanel.convertToScreen(self.companionInput.convert(self.companionInput.bounds, to: nil))
                    self.postClick(window: self.companionPanel, screenPoint: NSPoint(x: companionScreen.midX, y: companionScreen.midY))
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                        let companionHot = self.companionContent.inputBar.layer?.borderColor == PawkoTheme.hot.cgColor
                        _ = self.companionPanel.makeFirstResponder(nil)
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
                            let companionLine = self.companionContent.inputBar.layer?.borderColor == PawkoTheme.line.cgColor
                            self.hideCompanion()
                            self.showMain()
                            self.emit("test-report", "main:\(mainHotBefore ? 1 : 0):\(mainHot ? 1 : 0):\(mainLine ? 1 : 0)|companion:\(companionHotBefore ? 1 : 0):\(companionHot ? 1 : 0):\(companionLine ? 1 : 0)")
                        }
                    }
                }
            }
        case "test-primary-style":
            let button = chatInput.sendButton
            button.setHoveringForTesting(false)
            button.highlight(false)
            let base = button.layer?.backgroundColor == PawkoTheme.accent.cgColor
            button.setHoveringForTesting(true)
            let hover = button.layer?.backgroundColor == PawkoTheme.primaryHover.cgColor
            button.setHoveringForTesting(false)
            button.highlight(true)
            let pressed = button.layer?.backgroundColor == PawkoTheme.primaryPressed.cgColor
            button.highlight(false)
            emit("test-report", "base:\(base ? 1 : 0)|hover:\(hover ? 1 : 0)|pressed:\(pressed ? 1 : 0)")
        case "test-chat-input-layout":
            window.layoutIfNeeded()
            func rect(_ view: NSView) -> NSRect { view.convert(view.bounds, to: nil) }
            let row = rect(chatInput), field = rect(input), button = rect(send)
            let visible = !chatInput.isHidden && chatInput.window != nil
            let placeholder = input.placeholderString ?? input.placeholderAttributedString?.string ?? ""
            emit("test-report", "visible:\(visible ? 1 : 0)|placeholder:\(placeholder)|row:\(row.minX),\(row.minY),\(row.width),\(row.height)|field:\(field.minX),\(field.minY),\(field.width),\(field.height)|button:\(button.minX),\(button.minY),\(button.width),\(button.height)")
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
    #if PAWKO_TESTING
    private func postClick(window: NSWindow, screenPoint: NSPoint) {
        let point = window.convertPoint(fromScreen: screenPoint)
        let stamp = ProcessInfo.processInfo.systemUptime
        if let down = NSEvent.mouseEvent(with: .leftMouseDown, location: point, modifierFlags: [], timestamp: stamp,
                                         windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1),
           let up = NSEvent.mouseEvent(with: .leftMouseUp, location: point, modifierFlags: [], timestamp: stamp + 0.01,
                                       windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 0) {
            NSApp.postEvent(down, atStart: false)
            NSApp.postEvent(up, atStart: false)
        }
    }
    private func accessibilityViews(_ root: Any, visited: inout Set<ObjectIdentifier>) -> [NSView] {
        guard let view = root as? NSView else { return [] }
        let id = ObjectIdentifier(view)
        guard visited.insert(id).inserted else { return [] }
        var result = [view]
        for child in view.accessibilityChildren() ?? [] {
            result.append(contentsOf: accessibilityViews(child, visited: &visited))
        }
        return result
    }
    #endif
    private func taskPayload(mode: String, selected: Int, groups: [String]) -> [String: Any] {
        ["generation": generation, "mode": mode, "selected": selected,
         "cards": cards.enumerated().map { item in
             ["id": item.element.id, "title": item.element.title, "group": groups[item.offset],
              "body": mode == "detail" && item.offset == selected ? item.element.body : "",
              "actions": mode == "detail" && item.offset == selected ? item.element.actions : [String]()] as [String: Any]
         }]
    }
    private func renderMenuTasks(groups: [String]) {
        #if PAWKO_NSH_TASKS
        menuTaskPayloadJSON = ""
        if menuTasksId != 0 { tasksDestroy(menuTasksId); menuTasksId = 0 }
        menuContent.taskHost.subviews.forEach { $0.removeFromSuperview() }
        guard !cards.isEmpty, !tasksUnavailable, cards.count <= 512 else {
            let label = NSTextField(labelWithString: cards.isEmpty ? "暂无待处理任务" : "任务暂不可用")
            label.font = PawkoTheme.bodyFont
            label.textColor = PawkoTheme.sub
            label.alignment = .center
            label.translatesAutoresizingMaskIntoConstraints = false
            menuContent.taskHost.addSubview(label)
            NSLayoutConstraint.activate([
                label.centerXAnchor.constraint(equalTo: menuContent.taskHost.centerXAnchor),
                label.centerYAnchor.constraint(equalTo: menuContent.taskHost.centerYAnchor)
            ])
            return
        }
        let host = NSView()
        host.translatesAutoresizingMaskIntoConstraints = false
        menuContent.taskHost.addSubview(host)
        NSLayoutConstraint.activate([
            host.leadingAnchor.constraint(equalTo: menuContent.taskHost.leadingAnchor),
            host.trailingAnchor.constraint(equalTo: menuContent.taskHost.trailingAnchor),
            host.topAnchor.constraint(equalTo: menuContent.taskHost.topAnchor),
            host.bottomAnchor.constraint(equalTo: menuContent.taskHost.bottomAnchor)
        ])
        menuTasksId = tasksCreate(Unmanaged.passUnretained(host).toOpaque(), 0, tasksCallback, Unmanaged.passUnretained(self).toOpaque())
        let payload = taskPayload(mode: "list", selected: Int(pawkoSelected(0, UInt(cards.count))), groups: groups)
        let json = (try? JSONSerialization.data(withJSONObject: payload)).flatMap { String(data: $0, encoding: .utf8) }
        if menuTasksId != 0, let json {
            menuTaskPayloadJSON = json
        }
        if menuTasksId == 0 || menuTaskPayloadJSON.isEmpty || !menuTaskPayloadJSON.withCString({ tasksUpdate(menuTasksId, $0) }) {
            if menuTasksId != 0 { tasksDestroy(menuTasksId); menuTasksId = 0 }
            menuTaskPayloadJSON = ""
            host.removeFromSuperview()
        }
        #endif
    }
    private func setBottomAction(_ title: String?) {
        bottomBar.isHidden = title == nil
        bottomHeight.constant = title == nil ? 0 : 58
        if let title { bottomBar.setPrimary(title) }
    }
    private func emptyPageText(_ page: Int) -> String {
        switch page {
        case 2: return "暂无成果与运行日志"
        case 3: return "暂无记录"
        case 4: return "暂无设备"
        case 5: return "暂无自动化规则"
        case 6: return "暂无账户资料"
        default: return "暂无内容"
        }
    }
    private func renderEmptyState(_ text: String) {
        emptyStateText = text
        let wrap = NSView()
        wrap.translatesAutoresizingMaskIntoConstraints = false
        detail.addArrangedSubview(wrap)
        wrap.widthAnchor.constraint(equalTo: detail.widthAnchor).isActive = true
        let column = NSStackView()
        column.orientation = .vertical
        column.alignment = .leading
        column.translatesAutoresizingMaskIntoConstraints = false
        let label = NSTextField(wrappingLabelWithString: text)
        label.font = PawkoTheme.bodyFont
        label.textColor = PawkoTheme.sub
        label.translatesAutoresizingMaskIntoConstraints = false
        column.addArrangedSubview(label)
        wrap.addSubview(column)
        let columnWidth = column.widthAnchor.constraint(equalToConstant: 720)
        columnWidth.priority = .defaultHigh
        NSLayoutConstraint.activate([
            column.topAnchor.constraint(equalTo: wrap.topAnchor, constant: 20),
            column.bottomAnchor.constraint(equalTo: wrap.bottomAnchor, constant: -20),
            column.centerXAnchor.constraint(equalTo: wrap.centerXAnchor),
            column.leadingAnchor.constraint(greaterThanOrEqualTo: wrap.leadingAnchor, constant: 20),
            column.trailingAnchor.constraint(lessThanOrEqualTo: wrap.trailingAnchor, constant: -20),
            columnWidth
        ])
    }
    private func render() {
        navView.setSelected(page)
        updateTopBar()
        let homePage = page == 0
        shelf.isHidden = !homePage
        detailLeadingToShelf.isActive = false
        detailLeadingFull.isActive = false
        if homePage { detailLeadingToShelf.isActive = true } else { detailLeadingFull.isActive = true }
        emptyStateText = ""
        let chatPage = page == 1
        chatInput.isHidden = !chatPage
        detailBottomToBar.isActive = false
        detailBottomToChat.isActive = false
        if chatPage { detailBottomToChat.isActive = true } else { detailBottomToBar.isActive = true }
        #if PAWKO_NSH
        if nshId != 0 { nshDestroy(nshId); nshId = 0 }; nshContainer = nil
        #endif
        #if PAWKO_NSH_TASKS
        if tasksId != 0 { tasksDestroy(tasksId); tasksId = 0 }; tasksContainer = nil
        if detailTasksId != 0 { tasksDestroy(detailTasksId); detailTasksId = 0 }; detailTasksContainer = nil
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
        setBottomAction(nil)
        var groups: [String] = [], group = ""
        for card in cards {
            let next = taskGroup(card)
            groups.append(next != group ? next : ""); group = next
        }
        renderMenuTasks(groups: groups)
        if homePage {
            var listRendered = false
            #if PAWKO_NSH_TASKS
            if !tasksUnavailable, cards.count <= 512 {
                let host = NSView(); list.addArrangedSubview(host)
                host.widthAnchor.constraint(equalTo: list.widthAnchor, constant: -32).isActive = true
                host.heightAnchor.constraint(equalToConstant: CGFloat(max(220, cards.count * 68 + 70))).isActive = true
                tasksId = tasksCreate(Unmanaged.passUnretained(host).toOpaque(), 0, tasksCallback, Unmanaged.passUnretained(self).toOpaque())
                let payload = taskPayload(mode: "list", selected: Int(pawkoSelected(UInt(page), UInt(cards.count))), groups: groups)
                if tasksId != 0, let data = try? JSONSerialization.data(withJSONObject: payload), let json = String(data: data, encoding: .utf8), json.withCString({ tasksUpdate(tasksId, $0) }) {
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
                    let b = NSButton(title: card.title, target: self, action: #selector(selectCard(_:)))
                    b.tag = i
                    b.font = PawkoTheme.taskFont
                    b.translatesAutoresizingMaskIntoConstraints = false
                    b.heightAnchor.constraint(equalToConstant: PawkoTheme.rowHeight).isActive = true
                    list.addArrangedSubview(b)
                }
            }
        }
        if page == 1 {
            setBottomAction(nil)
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
            }
            updateChat(); return
            #else
            detail.addArrangedSubview(NSTextField(labelWithString: contextLabel + " · 语音属于主对话"))
            detail.addArrangedSubview(NSTextField(wrappingLabelWithString: history))
            return
            #endif
        }
        if page != 0 {
            renderEmptyState(emptyPageText(page))
            return
        }
        guard !cards.isEmpty else { detail.addArrangedSubview(NSTextField(wrappingLabelWithString: "暂无内容")); return }
        let index = Int(pawkoSelected(UInt(page), UInt(cards.count))), card = cards[index]
        if card.id.isEmpty { selectedTasks.removeValue(forKey: page) } else { selectedTasks[page] = card.id }
        #if PAWKO_NSH
        if card.kind == "相册" {
            #if PAWKO_TESTING
            let useNSH = !forceShellFallback
            #else
            let useNSH = true
            #endif
            if useNSH {
                #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
                if hostAlbumMode {
                    let key = "\(generation),\(index)"
                    if let review = hostAlbumCall("review"), let snapshot = review["snapshot"] as? [String: Any],
                       snapshot["task_id"] as? String == card.id, let revision = snapshot["revision"] as? Int,
                       hostRevisions[card.id] == revision, let json = hostAlbumJSON(review) {
                        albumPayloads[key] = json
                    }
                }
                #endif
                let host = NSView(); detail.addArrangedSubview(host)
                host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
                host.heightAnchor.constraint(equalToConstant: 520).isActive = true
                nshId = nshCreate(Unmanaged.passUnretained(host).toOpaque(), nshCallback, Unmanaged.passUnretained(self).toOpaque())
                if nshId != 0 {
                    if let payload = albumPayloads["\(generation),\(index)"] {
                        _ = payload.withCString { nshUpdate(nshId, $0) }
                    }
                    setBottomAction("确认导出")
                    nshContainer = host
                    for (i, action) in card.actions.enumerated() where !["选第一张封面", "选第二张封面", "确认导出"].contains(action) {
                        let button = NSButton(title: action, target: self, action: #selector(performAction(_:)))
                        button.tag = i; detail.addArrangedSubview(button)
                    }
                    emit("select", "\(generation),\(index)"); return
                }
                detail.removeArrangedSubview(host); host.removeFromSuperview()
            }
        }
        #endif
        #if PAWKO_NSH_TASKS
        if !tasksUnavailable, cards.count <= 512 {
            let host = NSView(); detail.addArrangedSubview(host)
            host.widthAnchor.constraint(equalTo: detail.widthAnchor, constant: -32).isActive = true
            host.heightAnchor.constraint(equalToConstant: CGFloat(min(4000, max(180, 100 + card.body.count / 20 * 20 + card.actions.count * 55)))).isActive = true
            detailTasksId = tasksCreate(Unmanaged.passUnretained(host).toOpaque(), 1, tasksCallback, Unmanaged.passUnretained(self).toOpaque())
            let payload = taskPayload(mode: "detail", selected: index, groups: groups)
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
        let title = NSTextField(wrappingLabelWithString: card.title)
        title.font = card.kind == "相册" ? PawkoTheme.photoFont : PawkoTheme.taskFont
        detail.addArrangedSubview(title)
        cover.image = nil; cover.isHidden = true; detail.addArrangedSubview(cover)
        cover.wantsLayer = true
        cover.layer?.cornerRadius = PawkoTheme.coverRadius
        cover.layer?.masksToBounds = true
        cover.widthAnchor.constraint(lessThanOrEqualTo: detail.widthAnchor, constant: -32).isActive = true
        cover.heightAnchor.constraint(lessThanOrEqualToConstant: 220).isActive = true
        let body = NSTextField(wrappingLabelWithString: card.body); detail.addArrangedSubview(body)
        body.widthAnchor.constraint(lessThanOrEqualTo: detail.widthAnchor, constant: -32).isActive = true
        for (i, action) in card.actions.enumerated() {
            if card.kind == "相册" && ["选第一张封面", "选第二张封面", "确认导出"].contains(action) { continue }
            let b = NSButton(title: action, target: self, action: #selector(performAction(_:))); b.tag = i; detail.addArrangedSubview(b)
        }
        emit("select", "\(generation),\(index)")
    }
    @objc private func navigate(_ sender: NSButton) { navigateTo(sender.tag) }
    @objc private func selectCard(_ sender: NSButton) { pawkoSelect(UInt(page), UInt(sender.tag)); render() }
    @objc private func performAction(_ sender: NSButton) {
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        let selectedIndex = Int(pawkoSelected(UInt(page), UInt(cards.count)))
        if hostAlbumMode, page == 0, cards.indices.contains(selectedIndex), cards[selectedIndex].actions.indices.contains(sender.tag),
           cards[selectedIndex].actions[sender.tag] == "回读受保护结果" {
            hostAlbumResult(index: selectedIndex)
            return
        }
        #endif
        emit("action", "\(generation),\(pawkoSelected(UInt(page), UInt(cards.count))),\(sender.tag)")
    }
    @objc private func openCompanion() { showCompanion() }
    @objc private func sendText() {
        let field = companionInput.currentEditor() != nil || (companionPanel?.isVisible == true && companionPanel.isKeyWindow)
            ? companionInput : input
        guard editable, sendPending.isEmpty, !field.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              pawkoRoute(0, contextId.isEmpty ? 0 : 1) == 1 else { return }
        sendSequence &+= 1; sendPending = String(sendSequence)
        input.isEnabled = false; companionInput.isEnabled = false
        send.isEnabled = false; companionContent.inputBar.sendButton.isEnabled = false
        emit("send", contextId + "\t" + sendPending + "\t" + field.stringValue)
    }
    func controlTextDidChange(_ notification: Notification) {
        let field = notification.object as? NSTextField
        let value = field?.stringValue ?? input.stringValue
        if field === companionInput {
            if input.stringValue != value { updating = true; input.stringValue = value; updating = false }
        } else if companionInput.stringValue != value {
            updating = true; companionInput.stringValue = value; updating = false
        }
        if !updating { emit("draft", contextId + "\t" + value) }
    }
    private func syncInputFocus() {
        let mainEditor = chatInput.field.currentEditor()
        chatInput.setFocused(mainEditor != nil && window.firstResponder === mainEditor)
        guard companionPanel != nil, companionContent != nil else { return }
        let companionEditor = companionInput.currentEditor()
        companionContent.inputBar.setFocused(companionEditor != nil && companionPanel.firstResponder === companionEditor)
    }
    func windowDidResize(_ notification: Notification) {
        compact = window.frame.width < 800
    }
    #if PAWKO_NSH_PERSONAL_TEST
    func applicationWillTerminate(_ notification: Notification) {
        if personalId != 0 { personalDestroy(personalId); personalId = 0 }
    }
    #endif
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        window.orderOut(nil)
        emit("hide", "")
        return false
    }
}
@main
struct PawkoMainEntry {
    static func main() {
        #if PAWKO_TESTING && PAWKO_DESKTOP_TEST
        if CommandLine.arguments.count == 2, CommandLine.arguments[1] == "--m05-executor" {
            exit(desktopExecutor())
        }
        #endif
        let app = NSApplication.shared
        let delegate = MainWindow()
        app.delegate = delegate
        app.setActivationPolicy(.regular)
        app.run()
    }
}
