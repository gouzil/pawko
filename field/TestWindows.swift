import AppKit

// The selector runs in a different process so macOS can offer these two windows.
@main @MainActor final class TestWindows: NSObject {
    let status = NSTextField(labelWithString: "准备就绪 · 尚未读取")
    var child: Process?
    var target: NSWindow!
    var neighbor: NSWindow!

    func window(_ x: CGFloat, _ title: String, _ color: NSColor) -> NSWindow {
        let area = NSScreen.main!.visibleFrame
        let box = NSWindow(contentRect:NSRect(x:area.midX+x, y:area.midY-130, width:380, height:260),
                           styleMask:[.titled], backing:.buffered, defer:false)
        box.backgroundColor = color
        box.title = title
        box.isReleasedWhenClosed = false
        let name = NSTextField(labelWithString:title)
        name.font = .boldSystemFont(ofSize:26)
        name.textColor = .white
        name.frame = NSRect(x:22,y:180,width:340,height:40)
        box.contentView!.addSubview(name)
        box.orderFrontRegardless()
        return box
    }
    func show() {
        target = window(-370,"Pawko 蓝窗 A · 731",.blue)
        neighbor = window(-14,"Pawko 邻窗 B · 946",.magenta)
        let stopOnly = CommandLine.arguments.contains("--stop-only")
        if stopOnly { status.stringValue = "请点中间「验证停止共享」" }
        status.textColor = .white
        status.frame = NSRect(x:22,y:117,width:320,height:50)
        status.maximumNumberOfLines = 2
        target.contentView!.addSubview(status)
        for (i, title) in ["单次选窗","验证停止共享","结束测试"].enumerated() {
            let b = NSButton(title:title,target:self,action:#selector(click(_:)))
            b.tag = i
            b.isEnabled = !stopOnly || i != 0
            b.frame = NSRect(x:10+CGFloat(i*115),y:44,width:115,height:34)
            target.contentView!.addSubview(b)
        }
        print("A04 windows ready"); fflush(stdout)
    }
    @objc func click(_ sender:NSButton) {
        if sender.tag == 2 { print("A04 operator exit"); fflush(stdout); child?.terminate(); exit(0) }
        guard child == nil else { return }
        let p = Process()
        p.executableURL = URL(fileURLWithPath:CommandLine.arguments[1])
        p.arguments = [String(getpid()), String(target.windowNumber), String(sender.tag)]
        let pipe = Pipe()
        p.standardOutput = pipe
        let mode = sender.tag
        p.terminationHandler = { process in
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            let log = String(decoding:data,as:UTF8.self)
            print(log,terminator:""); fflush(stdout)
            DispatchQueue.main.async {
                var code = process.terminationStatus
                if code == 0 && (mode != 0 || !log.contains("reuse blocked") || !log.contains("one frame")) { code = 11 }
                if code == 6 && (mode != 1 || !log.contains("stream stopped") || !log.contains("one frame")) { code = 11 }
                self.child = nil
                self.status.stringValue = [0:"单窗读取通过 · 已释放",2:"已取消选窗",3:"权限预检未通过",
                    4:"系统选窗器启动失败",5:"会话失效，已停止",6:"系统已停止共享",7:"已超时，已停止",
                    8:"选错窗口或来源失效，已停止",9:"系统取帧失败，已停止",10:"已取帧，颜色标记校验失败",
                    11:"释放或回调记录未确认"][code] ?? "助手异常退出，已停止"
                print("A04 selector exit",code); fflush(stdout)
            }
        }
        do {
            try p.run()
            print("A04 picker launched",mode); fflush(stdout)
            child = p
            status.stringValue = sender.tag == 0 ? "只选蓝窗 A · 731" : "只选蓝窗 A，再从菜单栏停止共享"
        } catch { status.stringValue = "选窗助手启动失败" }
    }
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let test = TestWindows()
        test.show()
        DispatchQueue.main.asyncAfter(deadline:.now()+5400) {
            print("A04 fixture expired"); fflush(stdout)
            test.child?.terminate()
            exit(0)
        }
        withExtendedLifetime(test) { app.run() }
    }
}
