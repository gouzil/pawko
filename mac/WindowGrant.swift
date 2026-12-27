import AppKit
import ScreenCaptureKit

// A grant lives in a short-lived helper. No image, title or window identifier crosses its stdout.
@MainActor final class WindowGrant {
    private var source: SCWindow?
    private var started = false

    init?(_ filter: SCContentFilter) {
        guard filter.style == .window, filter.includedWindows.count == 1,
              let window = filter.includedWindows.first, window.isOnScreen else { return nil }
        source = window
    }

    static var active: Bool {
        guard CGDisplayIsAsleep(CGMainDisplayID()) == 0,
              let session = CGSessionCopyCurrentDictionary() as? [String:Any],
              session[kCGSessionOnConsoleKey as String] as? Bool == true else { return false }
        return session["CGSSessionScreenIsLocked"] as? Bool != true
    }
    func stop() { source = nil }

    private func valid(_ selection: SCWindow) -> Bool {
        guard CGPreflightScreenCaptureAccess(), let window = source,
              selection.windowID == window.windowID, let app = window.owningApplication,
              let info = CGWindowListCopyWindowInfo(.optionIncludingWindow, window.windowID) as? [[String: Any]],
              info.count == 1, let row = info.first,
              row[kCGWindowOwnerPID as String] as? pid_t == app.processID,
              row[kCGWindowIsOnscreen as String] as? Bool == true else { return false }
        return row[kCGWindowName as String] as? String == window.title
    }

    func take(_ selection: SCContentFilter) -> SCWindow? {
        guard !started, selection.style == .window, selection.includedWindows.count == 1,
              let target = selection.includedWindows.first, valid(target) else { stop(); return nil }
        started = true
        return target
    }

    func read(_ selection: SCContentFilter) async throws -> CGImage? {
        defer { stop() }
        guard Self.active, let target = take(selection) else { return nil }
        let config = SCStreamConfiguration()
        config.showsCursor = false
        config.ignoreShadowsSingleWindow = true
        config.includeChildWindows = false
        config.capturesAudio = false
        let scale = min(1, 1280 / max(target.frame.width, target.frame.height))
        config.width = max(1, Int(target.frame.width * scale))
        config.height = max(1, Int(target.frame.height * scale))
        let image = try await SCScreenshotManager.captureImage(contentFilter:selection,configuration:config)
        return Self.active && valid(target) ? image : nil
    }
}

#if !CONTROLLED_WINDOWS
@MainActor final class Picker: NSObject, SCContentSharingPickerObserver {
    private var grant: WindowGrant?
    func present() {
        guard WindowGrant.active else { exit(5) }
        guard CGPreflightScreenCaptureAccess() else { exit(3) }
        for event in [NSWorkspace.sessionDidResignActiveNotification, NSWorkspace.screensDidSleepNotification] {
            NSWorkspace.shared.notificationCenter.addObserver(forName:event, object:nil, queue:.main) { _ in exit(5) }
        }
        let picker = SCContentSharingPicker.shared
        var config = SCContentSharingPickerConfiguration()
        config.allowedPickerModes = [.singleWindow]
        config.allowsChangingSelectedContent = false
        picker.defaultConfiguration = config
        picker.add(self)
        picker.isActive = true
        picker.present()
    }

    nonisolated func contentSharingPicker(_ picker: SCContentSharingPicker, didCancelFor stream: SCStream?) {
        exit(2)
    }

    nonisolated func contentSharingPickerStartDidFailWithError(_ error: Error) { exit(4) }

    nonisolated func contentSharingPicker(_ picker: SCContentSharingPicker, didUpdateWith filter: SCContentFilter, for stream: SCStream?) {
        Task { @MainActor in
            guard self.grant == nil, stream == nil, let single = WindowGrant(filter) else {
                self.grant?.stop()
                exit(8)
            }
            self.grant = single
            do {
                guard let image = try await single.read(filter) else { exit(8) }
                print("\(image.width) × \(image.height)")
                exit(0)
            } catch {
                exit((error as NSError).code == -3817 ? 6 : 9)
            }
        }
    }
}

@main struct Main {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let picker = Picker()
        DispatchQueue.main.async { picker.present() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 60) { exit(7) }
        withExtendedLifetime(picker) { app.run() }
    }
}
#endif
