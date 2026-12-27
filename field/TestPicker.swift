import AppKit
import ScreenCaptureKit
import CoreImage

@main @MainActor final class TestPicker: NSObject, SCContentSharingPickerObserver, SCStreamDelegate, SCStreamOutput {
    private let owner = pid_t(CommandLine.arguments[1])!
    private let target = CGWindowID(CommandLine.arguments[2])!
    private var grant: WindowGrant?
    private var selected: SCContentFilter?
    private var stream: SCStream?
    private var frames = 0
    private var inspected = false
    private var stopped = false

    static func main() {
        guard WindowGrant.active else { exit(5) }
        guard CGPreflightScreenCaptureAccess() else { exit(3) }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let test = TestPicker()
        let picker = SCContentSharingPicker.shared
        var config = SCContentSharingPickerConfiguration()
        config.allowedPickerModes = [.singleWindow]
        config.allowsChangingSelectedContent = false
        picker.defaultConfiguration = config
        picker.add(test)
        picker.isActive = true
        DispatchQueue.main.async { picker.present() }
        Timer.scheduledTimer(withTimeInterval:0.5, repeats:true) { _ in
            Task { @MainActor in
                if !WindowGrant.active || getppid() != test.owner { exit(5) }
            }
        }
        DispatchQueue.main.asyncAfter(deadline:.now()+120) { exit(7) }
        withExtendedLifetime(test) { app.run() }
    }
    nonisolated func contentSharingPicker(_ picker:SCContentSharingPicker, didCancelFor stream:SCStream?) {
        print("A04 picker cancelled"); exit(2)
    }
    nonisolated func contentSharingPickerStartDidFailWithError(_ error:Error) {
        print("A04 picker start error",(error as NSError).code); exit(4)
    }
    nonisolated func contentSharingPicker(_ picker:SCContentSharingPicker, didUpdateWith filter:SCContentFilter, for stream:SCStream?) {
        Task { @MainActor in
            guard self.grant == nil, stream == nil, filter.style == .window, filter.includedWindows.count == 1,
                  let item = filter.includedWindows.first, item.windowID == self.target,
                  item.owningApplication?.processID == self.owner, getppid() == self.owner,
                  let grant = WindowGrant(filter) else { print("A04 wrong or expired source"); exit(8) }
            self.grant = grant
            print("A04 manual system picker · target verified"); fflush(stdout)
            do {
                if CommandLine.arguments[3] == "0" {
                    guard let image = try await grant.read(filter) else { print("A04 source expired"); exit(8) }
                    guard grant.take(filter) == nil else { print("A04 reuse failure"); exit(11) }
                    self.inspect(image)
                    print("A04 reuse blocked")
                    exit(0)
                }
                // Inspect only the first frame of this separate Stop Sharing test.
                guard WindowGrant.active, grant.take(filter) != nil else { exit(5) }
                self.selected = filter
                let c = SCStreamConfiguration()
                c.width = Int(item.frame.width); c.height = Int(item.frame.height)
                c.ignoreShadowsSingleWindow = true
                c.includeChildWindows = false; c.showsCursor = false; c.capturesAudio = false
                c.minimumFrameInterval = CMTime(value:1, timescale:2)
                let live = SCStream(filter:filter, configuration:c, delegate:self)
                self.stream = live
                try live.addStreamOutput(self, type:.screen, sampleHandlerQueue:.main)
                try await live.startCapture()
                print("A04 system stop test active"); fflush(stdout)
            } catch { print("A04 capture error",(error as NSError).code); exit(9) }
        }
    }
    private func inspect(_ image:CGImage) {
        guard let colors = WindowColors(image) else { print("A04 invalid pixel format"); exit(9) }
        print("A04 one frame",colors.count,"blue",colors.blue,"neighbor",colors.neighbor)
        fflush(stdout)
        guard colors.valid else { print("A04 marker check failed"); exit(10) }
        inspected = true
    }
    nonisolated func stream(_ stream:SCStream, didOutputSampleBuffer buffer:CMSampleBuffer, of type:SCStreamOutputType) {
        MainActor.assumeIsolated {
            frames += 1
            guard !stopped, !inspected, type == .screen, let raw = buffer.imageBuffer else { return }
            let image = CIImage(cvPixelBuffer:raw)
            guard let frame = CIContext().createCGImage(image,from:image.extent) else { exit(9) }
            inspect(frame)
        }
    }
    nonisolated func stream(_ stream:SCStream, didStopWithError error:Error) {
        Task { @MainActor in
            self.stopped = true
            self.grant?.stop()
            guard let selected = self.selected, self.grant?.take(selected) == nil else { exit(11) }
            print("A04 reuse blocked")
            let code = (error as NSError).code, count = self.frames
            try? await Task.sleep(nanoseconds:1_500_000_000)
            print("A04 stream stopped",code,"callbacks",count,"after",self.frames-count)
            exit(code == -3817 && self.inspected && self.frames == count ? 6 : 11)
        }
    }
    nonisolated func streamDidBecomeInactive(_ stream:SCStream) { exit(5) }
}
