import AppKit
import Darwin

@_silgen_name("pawko_split_create") func splitCreate(_ parent: UnsafeMutableRawPointer, _ base: UnsafePointer<CChar>, _ data: UnsafePointer<CChar>) -> Bool
@_silgen_name("pawko_split_open_observed") func splitOpenObserved() -> Bool
@_silgen_name("pawko_split_finish_healthy") func splitFinish() -> Bool
@_silgen_name("pawko_split_hold") func splitHold() -> Bool
@_silgen_name("pawko_split_pending") func splitPending() -> Bool
@_silgen_name("pawko_split_revoke_pending") func splitRevokePending() -> Bool
@_silgen_name("pawko_split_close") func splitClose()

@main struct App {
    static func main() {
        guard let outside = ProcessInfo.processInfo.environment["PAWKO_SYNTHETIC_SENTINEL"],
              let fixture = Bundle.main.url(forResource: "verified-1", withExtension: "js") else { exit(2) }
        let fd = open(outside, O_RDONLY); let fileError = errno
        if fd >= 0 { close(fd); fputs("OUTSIDE_READ_ALLOWED\n", stderr); exit(3) }
        guard fileError == EPERM || fileError == EACCES else { exit(3) }
        let s = socket(AF_INET, SOCK_STREAM, 0)
        var address = sockaddr_in(); address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); address.sin_family = sa_family_t(AF_INET)
        address.sin_port = in_port_t(9).bigEndian; address.sin_addr = in_addr(s_addr: in_addr_t(0x7f000001).bigEndian)
        let result = withUnsafePointer(to: &address) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(s, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } }
        let networkError = errno; close(s)
        guard result == -1 && (networkError == EPERM || networkError == EACCES) else { fputs("NETWORK_NOT_DENIED\n", stderr); exit(3) }
        guard let id = Bundle.main.bundleIdentifier, NSHomeDirectory().contains(id) else { fputs("PRIVATE_HOME_UNAVAILABLE\n", stderr); exit(3) }
        setenv("PAWKO_EXPECTED_BUNDLE", fixture.path, 1)
        let dir = URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true).appendingPathComponent("Library/Application Support/SplitProbe/" + UUID().uuidString, isDirectory: true)
        do { try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700]); try FileManager.default.createDirectory(at: dir.appendingPathComponent("view"), withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700]) } catch { fputs("PRIVATE_STATE_UNAVAILABLE\n", stderr); exit(3) }
        print("ISOLATION_PASS: network and synthetic outside read denied; private home")
        let app = NSApplication.shared; app.setActivationPolicy(.regular)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 520, height: 680), styleMask: [.titled,.closable], backing: .buffered, defer: false)
        window.title = "Isolated split test"; let container = NSView(frame: NSRect(x: 0, y: 0, width: 520, height: 680)); window.contentView = container
        window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
        let started = dir.appendingPathComponent("install").path.withCString { base in dir.appendingPathComponent("view").path.withCString { data in splitCreate(Unmanaged.passUnretained(container).toOpaque(), base, data) } }
        guard started else { fputs("APPVIEW_CREATE_FAILED\n", stderr); exit(4) }
        print("APPVIEW_CREATED")
        let duplicate = dir.appendingPathComponent("install").path.withCString { base in dir.appendingPathComponent("view").path.withCString { data in splitCreate(Unmanaged.passUnretained(container).toOpaque(), base, data) } }
        guard !duplicate else { fputs("SECOND_VIEW_ALLOWED\n", stderr); exit(4) }
        print("SINGLE_VIEW_PASS")
        let mode = ProcessInfo.processInfo.environment["PAWKO_SPLIT_CASE"] ?? "controlled"
        let names = (mode == "controlled" || mode == "fresh-controlled") ? ["Alice", "Bob", "Child"] : ["成人A", "成人B", "儿童"]
        let values = mode == "model2" ? ["120.00", "120.00", "60.00"] : ["100.00", "100.00", "100.00"]
        let expected = ["Ready"] + zip(names, values).map { $0 + " " + $1 }
        let deadline = Date().addingTimeInterval(30)
        func texts(_ view: NSView) -> String {
            var text = (view.accessibilityLabel() ?? "") + " " + String(describing: view.accessibilityValue() ?? "")
            if let field = view as? NSTextField { text += " " + field.stringValue }
            for child in view.subviews { text += " " + texts(child) }
            return text
        }
        func poll() {
            let rendered = texts(container)
            if splitOpenObserved() && expected.allSatisfy(rendered.contains) {
                print("REAL_OPEN_AND_RENDER_PASS: Ready and all three expected amounts")
                guard splitFinish() else { fputs("START_RECEIPT_FAILED\n", stderr); exit(5) }
                print("SAME_SESSION_HEALTHY_RECEIPT_PASS")
                guard splitHold() else { fputs("HOLD_FAILED\n", stderr); exit(6) }
                func slider(_ view: NSView) -> NSView? {
                    if view.accessibilityLabel() == names[0] + " weight" { return view }
                    for child in view.subviews { if let found = slider(child) { return found } }
                    return nil
                }
                guard let control = slider(container) else { fputs("REAL_SLIDER_NOT_FOUND\n", stderr); exit(6) }
                if !control.accessibilityPerformDecrement() {
                    let point = control.convert(NSPoint(x: control.bounds.width * 0.45, y: control.bounds.midY), to: nil)
                    for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
                        guard let event = NSEvent.mouseEvent(with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { exit(6) }
                        window.sendEvent(event)
                    }
                }
                func waitForPending() {
                    if splitPending() {
                        guard splitRevokePending() else { fputs("REAL_PENDING_REVOKE_FAILED\n", stderr); exit(6) }
                        print("REAL_PENDING_REVOKE_PASS: actual slider callback denied, saved input unchanged")
                        splitClose(); print("APPVIEW_CLOSED"); fflush(stdout); app.terminate(nil); return
                    }
                    if Date() >= deadline { fputs("REAL_PENDING_TIMEOUT\n", stderr); exit(6) }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: waitForPending)
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: waitForPending); return
            }
            if Date() >= deadline { fputs("REAL_VIEW_READY_TIMEOUT\n", stderr); exit(7) }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: poll)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: poll)
        app.run()
    }
}
