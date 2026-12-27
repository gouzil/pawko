import AppKit
import ScreenCaptureKit

private final class Fill: NSView {
    var color = NSColor.clear
    var sentinel = false
    override func draw(_ rect: NSRect) {
        color.setFill()
        rect.fill()
        if sentinel {
            NSColor.magenta.setFill()
            NSRect(x:20,y:20,width:24,height:24).fill()
        }
    }
}

@main struct Fixtures {
    @MainActor static func main() {
        let app=NSApplication.shared
        app.setActivationPolicy(.accessory)
        Task { @MainActor in
            do { try await verify(); exit(0) }
            catch { print("A04 error", (error as NSError).code); exit(4) }
        }
        app.run()
    }
    @MainActor static func verify() async throws {
        NSApplication.shared.activate(ignoringOtherApps:false)
        guard CGPreflightScreenCaptureAccess() else {
            print("A04 SKIP · no pre-existing screen permission")
            exit(3)
        }
        func window(_ x: CGFloat, _ color: NSColor) -> NSWindow {
            let box = NSWindow(contentRect: NSRect(x:x, y:100, width:300, height:180),
                styleMask:.borderless, backing:.buffered, defer:false)
            box.level = .floating
            box.isReleasedWhenClosed = false
            box.sharingType = .readOnly
            box.title = UUID().uuidString
            box.isOpaque = true
            box.hasShadow = false
            let fill = Fill(frame:box.contentView!.bounds)
            fill.color = color
            box.contentView = fill
            box.backgroundColor = color
            box.makeKeyAndOrderFront(nil)
            box.display()
            return box
        }
        let target = window(80, NSColor(srgbRed:0,green:0,blue:1,alpha:1))
        let neighbor = window(260, NSColor(srgbRed:1,green:0,blue:1,alpha:1))
        let marker = NSTextField(labelWithString:neighbor.title)
        marker.frame = NSRect(x:4,y:36,width:260,height:30)
        neighbor.contentView?.addSubview(marker)
        defer { target.close(); neighbor.close() }
        try await Task.sleep(nanoseconds: 350_000_000)
        let candidates = try await SCShareableContent.currentProcess
        func filter(_ box: NSWindow) -> SCContentFilter {
            guard let item = candidates.windows.first(where: { $0.windowID == CGWindowID(box.windowNumber) }) else {
                print("A04 fixture unavailable"); exit(4)
            }
            precondition(item.owningApplication?.processID == ProcessInfo.processInfo.processIdentifier)
            return SCContentFilter(desktopIndependentWindow: item)
        }
        let a = filter(target), b = filter(neighbor)
        let once = WindowGrant(a)!
        guard once.take(a) != nil, once.take(a) == nil else { print("A04 single-grant failure"); exit(4) }
        let swapped = WindowGrant(a)!
        let different = swapped.take(b)
        let restored = swapped.take(a)
        let revoked = WindowGrant(a)!
        revoked.stop()
        let canceled = revoked.take(a)
        let hidden = WindowGrant(b)!
        neighbor.orderOut(nil)
        try await Task.sleep(nanoseconds: 250_000_000)
        let invalid = hidden.take(b)
        precondition([different,restored,canceled,invalid].allSatisfy { $0 == nil })
        print("A04 single use / changed / restored / revoked / off-screen rejected · PASS")
        neighbor.orderFront(nil)
        try await Task.sleep(nanoseconds: 300_000_000)
        func inspect(_ bytes: NSBitmapImageRep, _ label: String) {
            let count = bytes.pixelsWide * bytes.pixelsHigh
            var blue = 0, forbidden = 0
            for y in 0..<bytes.pixelsHigh {
                for x in 0..<bytes.pixelsWide {
                    let pixel = bytes.colorAt(x:x, y:y)!.usingColorSpace(.sRGB)!
                    if pixel.blueComponent > 0.8 && pixel.redComponent < 0.4 && pixel.greenComponent < 0.4 { blue += 1 }
                    if pixel.blueComponent > 0.7 && pixel.redComponent > 0.7 { forbidden += 1 }
                }
            }

            print("A04 \(label) · pixels \(count) blue \(blue) neighbor \(forbidden)")
            guard blue > count*75/100 && forbidden == 0 else {exit(5)}
        }
        // Separate AppKit control experiment. The product never substitutes it for a failed system capture.
        let view = target.contentView!
        let rendered = view.bitmapImageRepForCachingDisplay(in:view.bounds)!
        view.cacheDisplay(in:view.bounds, to:rendered)
        inspect(rendered, "AppKit owned content")
        let grant = WindowGrant(a)!
        if !WindowGrant.active {
            let denied = try await grant.read(a)
            precondition(denied == nil)
            print("A04 ScreenCaptureKit SKIP · session unavailable or screen asleep · read blocked")
            exit(3)
        }
        do {
            guard let image = try await grant.read(a) else { print("A04 source unavailable"); exit(4) }
            inspect(NSBitmapImageRep(cgImage:image), "ScreenCaptureKit owned window")
        } catch {
            let repeated = try await grant.read(a)
            precondition(repeated == nil)
            print("A04 ScreenCaptureKit capture failed", (error as NSError).code, "· reuse blocked")
            exit(4)
        }
        let repeated = try await grant.read(a)
        precondition(repeated == nil)
        print("A04 single use · PASS")
        // Simulate tint on our own target, then deliberately draw a forbidden marker on that target.
        let fill = view as! Fill
        fill.color = NSColor(srgbRed:77/255,green:62/255,blue:245/255,alpha:1)
        for bad in [false,true] {
            fill.sentinel = bad
            fill.display()
            try await Task.sleep(nanoseconds:300_000_000)
            guard let fresh = WindowGrant(a), let image = try await fresh.read(a),
                  fresh.take(a) == nil, let result = WindowColors(image),
                  result.valid == !bad, (result.neighbor > 0) == bad else { exit(5) }
            print("A04 tinted target · blue",result.blue,"neighbor",result.neighbor,"accepted",result.valid)
        }
    }
}
