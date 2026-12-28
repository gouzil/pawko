import CoreGraphics
import Foundation

guard CommandLine.arguments.count == 2, let pid = Int(CommandLine.arguments[1]) else { exit(2) }
let windows = CGWindowListCopyWindowInfo([.optionAll, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
for entry in windows {
    guard (entry[kCGWindowOwnerPID as String] as? Int) == pid else { continue }
    let layer = entry[kCGWindowLayer as String] as? Int ?? -999
    let visible = entry[kCGWindowIsOnscreen as String] as? Bool ?? false
    let bounds = entry[kCGWindowBounds as String] as? [String: CGFloat] ?? [:]
    let width = Int(bounds["Width"] ?? 0), height = Int(bounds["Height"] ?? 0)
    print("pid=\(pid) layer=\(layer) visible=\(visible) width=\(width) height=\(height)")
}
