import AppKit
import Foundation

@_silgen_name("pawko_select") func pawkoSelect(_ page: UInt, _ index: UInt)
@_silgen_name("pawko_selected") func pawkoSelected(_ page: UInt, _ count: UInt) -> UInt

struct Card { let title: String; let body: String; let actions: [String] }
final class MainWindow: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextFieldDelegate {
    private var window: NSWindow!
    private let navigation = NSStackView(), list = NSStackView(), detail = NSStackView()
    private let status = NSTextField(wrappingLabelWithString: "")
    private let input = NSTextField(string: "")
    private var cards: [Card] = [], pending: [Card] = []
    private var page = 0, generation = "", pendingGeneration = ""
    private var updating = false
    private let pages = ["首页", "主对话", "任务", "设备", "隐私", "技能"]

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1080, height: 720), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = "Pawko"; window.minSize = NSSize(width: 650, height: 440); window.delegate = self
        let split = NSSplitView(); split.isVertical = true; split.dividerStyle = .thin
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
            button.setAccessibilityLabel(name); navigation.addArrangedSubview(button)
        }
        let companion = NSButton(title: "伴随侧栏", target: self, action: #selector(openCompanion))
        navigation.addArrangedSubview(companion); navigation.addArrangedSubview(status)
        input.placeholderString = "主对话"; input.delegate = self
        window.center(); window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.global(qos: .userInitiated).async {
            while let line = readLine() {
                let fields = line.split(separator: "\t", maxSplits: 1, omittingEmptySubsequences: false)
                guard fields.count == 2, let data = Data(base64Encoded: String(fields[1])), let value = String(data: data, encoding: .utf8) else { continue }
                DispatchQueue.main.async { self.update(String(fields[0]), value) }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
        emit("ready", "")
    }
    private func emit(_ kind: String, _ value: String) {
        FileHandle.standardOutput.write(Data("\(kind)\t\(Data(value.utf8).base64EncodedString())\n".utf8))
    }
    private func update(_ kind: String, _ value: String) {
        switch kind {
        case "begin": pending = []; pendingGeneration = value
        case "card":
            let parts = value.split(separator: "|", omittingEmptySubsequences: false).compactMap { Data(base64Encoded: String($0)).flatMap { String(data: $0, encoding: .utf8) } }
            if parts.count >= 2 { pending.append(Card(title: parts[0], body: parts[1], actions: Array(parts.dropFirst(2)))) }
        case "end": cards = pending; generation = pendingGeneration; render()
        case "status": status.stringValue = value
        case "draft": if input.stringValue != value { updating = true; input.stringValue = value; updating = false }
        case "page": if let n = Int(value), pages.indices.contains(n) { page = n; render() }
        case "show": window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        #if PAWKO_TESTING
        case "test-nav": if let n = Int(value), pages.indices.contains(n) { let b = NSButton(); b.tag = n; navigate(b) }
        case "test-action":
            if let i = cards.firstIndex(where: { $0.actions.contains(value) }), let j = cards[i].actions.firstIndex(of: value) {
                pawkoSelect(UInt(page), UInt(i)); let b = NSButton(); b.tag = j; performAction(b)
            }
        #endif
        default: break
        }
    }
    private func clear(_ stack: NSStackView) { for view in stack.arrangedSubviews { stack.removeArrangedSubview(view); view.removeFromSuperview() } }
    private func render() {
        clear(list); clear(detail)
        let heading = NSTextField(labelWithString: pages[page]); heading.font = .boldSystemFont(ofSize: 20); list.addArrangedSubview(heading)
        for (i, card) in cards.enumerated() {
            let b = NSButton(title: card.title, target: self, action: #selector(selectCard(_:))); b.tag = i; list.addArrangedSubview(b)
        }
        if page == 1 {
            detail.addArrangedSubview(input)
            detail.addArrangedSubview(NSButton(title: "发送", target: self, action: #selector(sendText)))
        }
        guard !cards.isEmpty else { detail.addArrangedSubview(NSTextField(wrappingLabelWithString: "暂无内容")); return }
        let index = Int(pawkoSelected(UInt(page), UInt(cards.count))), card = cards[index]
        let title = NSTextField(wrappingLabelWithString: card.title); title.font = .boldSystemFont(ofSize: 18); detail.addArrangedSubview(title)
        let body = NSTextField(wrappingLabelWithString: card.body); detail.addArrangedSubview(body)
        for (i, action) in card.actions.enumerated() {
            let b = NSButton(title: action, target: self, action: #selector(performAction(_:))); b.tag = i; detail.addArrangedSubview(b)
        }
    }
    @objc private func navigate(_ sender: NSButton) { page = sender.tag; emit("nav", String(page)) }
    @objc private func selectCard(_ sender: NSButton) { pawkoSelect(UInt(page), UInt(sender.tag)); render() }
    @objc private func performAction(_ sender: NSButton) { emit("action", "\(generation),\(pawkoSelected(UInt(page), UInt(cards.count))),\(sender.tag)") }
    @objc private func openCompanion() { emit("companion", "") }
    @objc private func sendText() { emit("send", input.stringValue) }
    func controlTextDidChange(_ notification: Notification) { if !updating { emit("draft", input.stringValue) } }
    func windowShouldClose(_ sender: NSWindow) -> Bool { window.orderOut(nil); emit("hide", ""); return false }
}
let app = NSApplication.shared
let delegate = MainWindow(); app.delegate = delegate; app.setActivationPolicy(.regular); app.run()
