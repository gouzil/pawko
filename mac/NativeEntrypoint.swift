import AppKit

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
