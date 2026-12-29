import AppKit
import Darwin
@_silgen_name("fence_create") func create(_ parent: UnsafeMutableRawPointer,_ base: UnsafePointer<CChar>,_ data: UnsafePointer<CChar>,_ fresh: Bool)->Bool
@_silgen_name("n08_check") func check(_ phase: UInt32) -> Bool
@_silgen_name("n08_rename") func renameDraft() -> Bool
@_silgen_name("n08_read_title") func readTitle(_ out: UnsafeMutablePointer<UInt8>, _ limit: Int) -> Int
func localTitle() -> String {
    var buffer = [UInt8](repeating: 0, count: 240)
    let length = buffer.withUnsafeMutableBufferPointer { readTitle($0.baseAddress!, $0.count) }
    return String(decoding: buffer.prefix(length), as: UTF8.self)
}
@_silgen_name("fence_healthy") func healthy() -> Bool
@_silgen_name("fence_close") func closeView()

final class TitleAction: NSObject {
    @objc func rename(_ button: NSButton) {
        guard renameDraft() else { exit(12) }
        button.window?.title = localTitle()
    }
}

@main struct Test {
 static func main() {
  guard let sentinel=ProcessInfo.processInfo.environment["PAWKO_SYNTHETIC_SENTINEL"] else {exit(2)}
  let fd=open(sentinel,O_RDONLY);let fe=errno;if fd>=0{close(fd);exit(3)};guard fe==EPERM || fe==EACCES else{exit(3)}
  let s=socket(AF_INET,SOCK_STREAM,0);var addr=sockaddr_in();addr.sin_len=UInt8(MemoryLayout<sockaddr_in>.size);addr.sin_family=sa_family_t(AF_INET);addr.sin_port=in_port_t(9).bigEndian;addr.sin_addr=in_addr(s_addr:in_addr_t(0x7f000001).bigEndian)
  let r=withUnsafePointer(to:&addr){$0.withMemoryRebound(to:sockaddr.self,capacity:1){connect(s,$0,socklen_t(MemoryLayout<sockaddr_in>.size))}};let ne=errno;close(s);guard r == -1 && (ne==EPERM || ne==EACCES) else{exit(3)}
  guard let id=Bundle.main.bundleIdentifier,NSHomeDirectory().contains(id) else{exit(3)}
  let env=ProcessInfo.processInfo.environment
  guard let run=env["N08_INSTALL"], run.count==32, run.allSatisfy({ $0.isHexDigit }),
        let step=env["N08_STEP"], ["first","upgrade","reopen"].contains(step) else {exit(3)}
  let dir=URL(fileURLWithPath:NSHomeDirectory(),isDirectory:true).appendingPathComponent("Library/Application Support/ModelProbe/"+run,isDirectory:true)
  let first=step=="first"
  guard FileManager.default.fileExists(atPath:dir.path) == !first else {exit(3)}
  if first { do {try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700]);try FileManager.default.createDirectory(at:dir.appendingPathComponent("view"),withIntermediateDirectories:false,attributes:[.posixPermissions:0o700])}catch{exit(3)} }
  print("ISOLATION_PASS")
  let fresh = !first;let app=NSApplication.shared;app.setActivationPolicy(.regular)
  let window=NSWindow(contentRect:NSRect(x:0,y:0,width:520,height:760),styleMask:[.titled,.closable],backing:.buffered,defer:false);window.title="合成分账测试"
  let container=NSView(frame:NSRect(x:0,y:0,width:520,height:760));window.contentView=container;window.makeKeyAndOrderFront(nil);app.activate()
  let handler=TitleAction()
  let renameButton=NSButton(title:"合成改名",target:handler,action:#selector(TitleAction.rename(_:)))
  if first {
      renameButton.frame=NSRect(x:360,y:718,width:140,height:32)
  }
  let ok=dir.appendingPathComponent("install").path.withCString{base in dir.appendingPathComponent("view").path.withCString{data in create(Unmanaged.passUnretained(container).toOpaque(),base,data,fresh)}}
  guard ok, window.isVisible else { exit(4) }
  if first { container.addSubview(renameButton) }
  var phase: UInt32 = first ? 0 : (step == "upgrade" ? 2 : 4)
  let deadline=Date().addingTimeInterval(35)
  func texts(_ v:NSView)->String {
      var x=(v.accessibilityLabel() ?? "")+" "+String(describing:v.accessibilityValue() ?? "")
      if let f=v as? NSTextField{x += " "+f.stringValue}
      for child in v.subviews{x += " "+texts(child)}
      return x
  }
  func slider(_ v:NSView,_ name:String)->NSView? {
      if v.accessibilityLabel()==name {return v}
      for child in v.subviews {if let found=slider(child,name){return found}}
      return nil
  }
  func press(_ name:String) {
      guard let item=slider(container,name),item.accessibilityPerformDecrement() else{fputs("CONTROL_DENIED\n",stderr);exit(6)}
      print("N08_CONTROL \(name) decrement")
  }
  func finish() {
      closeView()
      if step == "reopen" {
          do { try FileManager.default.removeItem(at:dir) }
          catch { exit(13) }
      }
      print("N08_PROCESS_CLOSED \(step)")
      fflush(stdout)
      app.terminate(nil)
  }
  func poll(){
      if Date()>=deadline {fputs("N08_TIMEOUT \(phase)\n",stderr);exit(7)}
      let text=texts(container)
      let unequal=phase==1 || phase==2
      let required=unequal ? ["Ready","成人A 93.10","成人B 103.45","儿童 103.45"] : ["Ready","成人A 100.00","成人B 100.00","儿童 100.00"]
      if required.allSatisfy(text.contains) && check(phase) {
          guard (slider(container,"Equal weights") != nil) == !first else { exit(8) }
          if phase==0 || phase==2 || phase==4 {
              guard healthy() else{exit(5)}
              print("N08_APPVIEW_HEALTH step=\(step) visible=true ready=true")
          }
          if fresh {
              guard !localTitle().isEmpty else { exit(12) }
              window.title=localTitle()
              guard window.title=="合成同行人分账" else { exit(12) }
          }
          switch phase {
          case 0:
              phase=1;press("成人A weight")
          case 1:
              withExtendedLifetime(handler) { renameButton.performClick(nil) }
              guard localTitle()==window.title,window.title=="合成同行人分账" else {exit(12)}
              print("N08_V1_RENAME_PASS")
              finish();return
          case 2:
              print("N08_UPGRADE_TITLE_INPUTS_PASS")
              phase=3;press("Equal weights")
          case 3:
              print("N08_EQUAL_SLIDER_PASS")
              finish();return
          default:
              print("N08_REOPEN_PASS")
              finish();return
          }
      }
      DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll)
  }
  DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll)
  app.run()
 }
}
