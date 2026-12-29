import AppKit
import Darwin
import UniformTypeIdentifiers

@main struct Probe {
    static func main() {
        let environment = ProcessInfo.processInfo.environment
        guard let file = environment["PROBE_NEW_FILE"], let fixture = environment["PROBE_FIXTURE"] else { exit(2) }
        let fd = open(file, O_WRONLY | O_CREAT | O_EXCL, 0o600)
        if fd >= 0 { close(fd); print("EXTERNAL_CREATE_ALLOWED") }
        else { print("EXTERNAL_CREATE_DENIED=\(errno)") }
        fflush(stdout)
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 200), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "Isolated panel probe"
        window.makeKeyAndOrderFront(nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            guard ProcessInfo.processInfo.arguments.contains("--panel") else {
                print("PROBE_WINDOW"); fflush(stdout); app.terminate(nil); return
            }
            let panel = NSOpenPanel()
            panel.directoryURL = URL(fileURLWithPath: fixture, isDirectory: true)
            panel.allowedContentTypes = [.png, .jpeg]
            panel.beginSheetModal(for: window) { response in
                if response == .cancel { print("PROBE_CANCEL") }
                else if let url = panel.url, ["0.png", "1.png"].contains(where: { url == URL(fileURLWithPath: fixture, isDirectory: true).appendingPathComponent($0) }) {
                    if url.startAccessingSecurityScopedResource() {
                        url.stopAccessingSecurityScopedResource(); print("PROBE_SCOPE_STARTED_AND_RELEASED")
                    } else { print("PROBE_SCOPE_UNAVAILABLE") }
                } else { print("PROBE_OUTSIDE_FIXTURE_REJECTED") }
                fflush(stdout); app.terminate(nil)
            }
            if environment["PROBE_MANUAL"] != "1" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { panel.cancel(nil) }
            }
        }
        app.run()
    }
}
