import Foundation

@_silgen_name("pawko_desktop_chat_test") func desktopChatTest(_ event: UInt32) -> Bool
@_silgen_name("pawko_desktop_chat") func desktopChat(_ op: UnsafePointer<CChar>?, _ generation: UInt64, _ value: UnsafePointer<CChar>?, _ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_desktop_task_read") func desktopTaskRead(_ out: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> Int
@_silgen_name("pawko_desktop_task_invalidate") func desktopTaskInvalidate()

func line(_ text: String) {
    FileHandle.standardOutput.write(Data((text + "\n").utf8))
    fflush(stdout)
}

var firstGeneration: UInt64 = 0
var lastGeneration: UInt64 = 0

func record(_ result: String) {
    guard let data = result.data(using: .utf8),
          let object = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
          let raw = object["generation"] as? String,
          let generation = UInt64(raw) else { return }
    if firstGeneration == 0 { firstGeneration = generation }
    lastGeneration = generation
}

let script = ProcessInfo.processInfo.environment["PAWKO_PROBE_SCRIPT"] ?? ""
for raw in script.split(separator: "\n") {
    let parts = raw.split(separator: "\t", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
    guard parts.count == 3 else {
        line("ERR\tbad-command")
        continue
    }
    if parts[0] == "test" {
        let event = UInt32(parts[1]) ?? 999
        line("RESULT\t\(desktopChatTest(event) ? "true" : "false")")
    } else if parts[0] == "task" {
        var buffer = [UInt8](repeating: 0, count: 16384)
        let count = desktopTaskRead(&buffer, buffer.count)
        line("RESULT\t" + (count > 0 ? String(bytes: buffer[0..<count], encoding: .utf8) ?? "" : ""))
    } else if parts[0] == "invalidate" {
        desktopTaskInvalidate()
        line("RESULT\tok")
    } else {
        let generation: UInt64
        switch parts[1] {
        case "@last": generation = lastGeneration
        case "@first": generation = firstGeneration
        default: generation = UInt64(parts[1]) ?? 0
        }
        let capacity = parts[0] == "overflow" ? 16 : 65536
        let op = parts[0] == "overflow" ? "draft" : parts[0]
        var buffer = [UInt8](repeating: 0, count: capacity)
        let count = op.withCString { opPtr in
            parts[2].withCString { payload in desktopChat(opPtr, generation, payload, &buffer, capacity) }
        }
        let result = count > 0 && count <= capacity ? String(bytes: buffer[0..<count], encoding: .utf8) ?? "" : ""
        record(result)
        line("RESULT\t" + result)
    }
}
