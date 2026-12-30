import AppKit

// The standalone host has no authenticated session provider yet.
enum NativeAvailability { static let locked = "尚无可用会话，任务与对话已锁定" }

#if PAWKO_NATIVE_TESTING
@_silgen_name("pawko_m05_executor") private func interviewExecutor() -> Int32
#endif

@main
struct NativeEntrypoint {
    static func main() {
        #if PAWKO_NATIVE_TESTING
        if CommandLine.arguments.count == 2, CommandLine.arguments[1] == "--m05-executor" {
            exit(interviewExecutor())
        }
        #endif
        let app = NSApplication.shared
        let delegate = MainWindow()
        app.delegate = delegate
        app.setActivationPolicy(.regular)
        app.run()
    }
}
