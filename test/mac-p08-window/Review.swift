import AppKit
import Foundation

@_silgen_name("pawko_tasks_create") private func tasksCreate(_ parent: UnsafeMutableRawPointer, _ mode: UInt32, _ callback: @escaping @convention(c) (UnsafeMutableRawPointer?, UInt64, UnsafePointer<CChar>?) -> Void, _ context: UnsafeMutableRawPointer?) -> UInt64
@_silgen_name("pawko_tasks_update") private func tasksUpdate(_ id: UInt64, _ json: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_tasks_seen") private func tasksSeen(_ id: UInt64) -> Bool

private typealias Object = [String: Any]
private func event(_ marker: String) {
    FileHandle.standardError.write(Data(("P08_WINDOW_" + marker + "\n").utf8))
}

private func refused() -> Never {
    event("REFUSED")
    exit(2)
}

private func emit(_ value: Object) -> Never {
    guard var line = try? JSONSerialization.data(withJSONObject: value, options: .sortedKeys) else { refused() }
    line.append(10)
    FileHandle.standardOutput.write(line)
    exit(0)
}

// Only the pinned receiver can validate a frame, authorize an action or touch the vault.
private struct Receiver {
    let install: String
    let root: String
    let helper: URL

    func call(_ command: Object) -> Object {
        guard var line = try? JSONSerialization.data(withJSONObject: command), line.count <= 4096 else { refused() }
        line.append(10)
        let child = Process(), input = Pipe(), output = Pipe(), diagnostics = Pipe()
        child.executableURL = helper
        child.arguments = ["mac", install]
        child.environment = ["TMPDIR": root, "PATH": "/usr/bin:/bin"]
        child.standardInput = input
        child.standardOutput = output
        child.standardError = diagnostics
        do {
            try child.run()
            try input.fileHandleForWriting.write(contentsOf: line)
            try input.fileHandleForWriting.close()
        } catch { refused() }
        child.waitUntilExit()
        let bytes = output.fileHandleForReading.readDataToEndOfFile()
        let trace = diagnostics.fileHandleForReading.readDataToEndOfFile()
        guard child.terminationReason == .exit else { refused() }
        if child.terminationStatus == 73, command["action"] as? String == "approve-loss",
           bytes.isEmpty, String(decoding: trace, as: UTF8.self).contains("write_calls=1 receipt=lost") {
            event("RESULT write_calls=1 receipt=lost")
            exit(73)
        }
        guard child.terminationStatus == 0, bytes.count <= 4097, bytes.last == 10,
              bytes.dropLast().firstIndex(of: 10) == nil,
              let result = try? JSONSerialization.jsonObject(with: bytes) as? Object else { refused() }
        return result
    }

    func checkedReview(_ request: Object) -> Object {
        // Never let a window stage a new task. The local controller already ran receive.
        let before = call(["action": "stats"])
        guard before["state"] as? String == "ready", before["confirmed"] as? Bool == false,
              before["exports"] as? Int == 0, before["cover"] as? Int == 2,
              let frame = request["frame"] as? Object, let ticket = request["review"] as? String,
              frame["install"] as? String == install else { refused() }
        let pending = call(["action": "receive", "frame": frame])
        guard pending["status"] as? String == "review", pending["review"] as? String == ticket,
              let task = pending["task"] as? String, !task.isEmpty, task == before["task"] as? String,
              let operation = pending["operation"] as? String, !operation.isEmpty,
              pending["executor"] as? String == "fixture-mac", pending["cover"] as? Int == 2,
              pending["required"] as? [String] == ["red.png","blue.png"],
              pending["write_calls"] as? Int == 0,
              (before as NSDictionary).isEqual(to: call(["action": "stats"])) else { refused() }
        var result = before
        result["operation"] = operation
        result["executor"] = pending["executor"]
        return result
    }
}

private func clicked(_ context: UnsafeMutableRawPointer?, _ id: UInt64, _ body: UnsafePointer<CChar>?) {
    guard let context, let body else { return }
    let action = String(cString: body)
    DispatchQueue.main.async {
        Unmanaged<ReviewWindow>.fromOpaque(context).takeUnretainedValue().choose(id, action)
    }
}

private final class ReviewWindow: NSObject, NSApplicationDelegate, NSWindowDelegate {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 440),
                          styleMask: [.titled, .closable], backing: .buffered, defer: false)
    let host: Receiver
    let mode: String
    let review: String
    let state: Object
    let generation = String(UInt64.random(in: 1...UInt64.max))
    var view: UInt64 = 0
    private var ready = false
    private var consumed = false

    init(_ host: Receiver, _ mode: String, _ review: String, _ state: Object) {
        self.host = host
        self.mode = mode
        self.review = review
        self.state = state
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        window.title = "合成相册接力 · 本机隔离测试"
        window.isRestorable = false
        window.delegate = self
        window.center()
        guard let root = window.contentView, let task = state["task"] as? String,
              let agent = state["agent"] as? String, let executor = state["executor"] as? String,
              let operation = state["operation"] as? String else { refused() }
        let summary = "待确认 · 手机 → 本机测试相册\n任务 \(task)\n操作 \(operation)\n执行方 \(executor) · Agent \(agent)\n合成素材 red.png、blue.png · 第二张封面\n确认后仅写入本次安装的私有相册"
        let card: Object = ["id": task, "title": "确认接收并导出相册", "group": "待确认", "body": summary,
                            "actions": ["拒绝导出", "确认导出"]]
        let payload: Object = ["generation": generation, "mode": "detail", "selected": 0, "cards": [card]]
        view = tasksCreate(Unmanaged.passUnretained(root).toOpaque(), 1, clicked, Unmanaged.passUnretained(self).toOpaque())
        guard view != 0, let bytes = try? JSONSerialization.data(withJSONObject: payload),
              let json = String(data: bytes, encoding: .utf8), json.withCString({ tasksUpdate(view, $0) }) else { refused() }
        window.makeKeyAndOrderFront(nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { self.drive() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 14) { refused() }
    }

    private func control(_ root: NSView, _ label: String) -> NSView? {
        guard !root.isHidden else { return nil }
        if root.accessibilityLabel() == label && !root.visibleRect.isEmpty { return root }
        for child in root.subviews {
            if let match = control(child, label) { return match }
        }
        return nil
    }

    private func drive() {
        guard window.isVisible, let root = window.contentView, tasksSeen(view),
              let reject = control(root, "操作 拒绝导出"), let approve = control(root, "操作 确认导出") else {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { self.drive() }
            return
        }
        ready = true
        event("READY")
        if mode == "manual" { return }
        if mode == "close" { window.performClose(nil); return }
        if mode == "inspect" {
            event("RESULT write_calls=0")
            emit(["status":"review","write_calls":0])
        }
        // Allow the controller to check the staged state while both controls are mounted.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            let button = self.mode == "reject" ? reject : approve
            guard !self.consumed, self.window.isVisible, button.window === self.window,
                  button.accessibilityPerformPress() else { refused() }
        }
    }

    func choose(_ id: UInt64, _ text: String) {
        guard ready, !consumed, window.isVisible, id == view else { refused() }
        let approve: Bool
        switch text {
        case "action,\(generation),0,0": approve = false
        case "action,\(generation),0,1": approve = true
        default: refused()
        }
        guard mode == "manual" || (mode == "reject" && !approve) ||
              (["approve", "approve-loss"].contains(mode) && approve) else { refused() }
        consumed = true
        event(approve ? "PRESS approve" : "PRESS reject")
        // Never refresh a ticket on a stale callback. The core rechecks under its own lock.
        let action = approve ? (mode == "approve-loss" ? "approve-loss" : "approve") : "reject"
        let response = host.call(["action": action, "review": review])
        let expected = approve ? "written" : "denied"
        guard response["status"] as? String == expected,
              response["write_calls"] as? Int == (approve ? 1 : 0) else { refused() }
        event(approve ? "RESULT write_calls=1" : "RESULT write_calls=0")
        emit(response)
    }

    func windowWillClose(_ notification: Notification) { refused() }
}

@main
struct Review {
    static func main() {
        let args = CommandLine.arguments
        guard args.count == 3, args[1].utf8.count == 32,
              args[1].utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }), ["reject", "approve", "approve-loss", "inspect", "close", "manual"].contains(args[2]),
              let tmp = ProcessInfo.processInfo.environment["TMPDIR"], tmp.hasPrefix("/"),
              let bin = Bundle.main.executableURL else { refused() }
        var info = stat()
        let installation = (tmp as NSString).appendingPathComponent("pawko-p08-mac-" + args[1])
        for folder in [tmp, installation] {
            guard lstat(folder, &info) == 0, info.st_uid == geteuid(), info.st_mode & S_IFMT == S_IFDIR,
                  info.st_mode & 0o777 == 0o700 else { refused() }
        }
        var line = Data()
        while line.count <= 4096 {
            guard let b = try? FileHandle.standardInput.read(upToCount: 1)?.first else { refused() }
            if b == 10 { break }
            line.append(b)
        }
        guard line.count < 4096, let request = try? JSONSerialization.jsonObject(with: line) as? Object,
              Set(request.keys) == ["action","frame","review"], request["action"] as? String == "receive" else { refused() }
        let host = Receiver(install: args[1], root: tmp, helper: bin.deletingLastPathComponent()
                              .deletingLastPathComponent().appendingPathComponent("Helpers/p08-isolated"))
        let state = host.checkedReview(request)
        let app = NSApplication.shared
        guard let review = request["review"] as? String else { refused() }
        let delegate = ReviewWindow(host, args[2], review, state)
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        app.run()
        withExtendedLifetime(delegate) {}
    }
}
