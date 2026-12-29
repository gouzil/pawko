import AppKit

// The standalone host has no authenticated session provider yet.
enum NativeAvailability { static let locked = "尚无可用会话，任务与对话已锁定" }

@main
struct NativeEntrypoint {
    static func main() {
        let app = NSApplication.shared
        let delegate = MainWindow()
        app.delegate = delegate
        app.setActivationPolicy(.regular)
        app.run()
    }
}
