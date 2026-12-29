import AppKit
import Darwin
@_silgen_name("fence_create") func create(_ parent: UnsafeMutableRawPointer,_ base: UnsafePointer<CChar>,_ data: UnsafePointer<CChar>,_ fresh: Bool)->Bool
@_silgen_name("fence_open_ready") func ready()->Bool
@_silgen_name("fence_healthy") func healthy()->Bool
@_silgen_name("fence_hold") func hold()->Bool
@_silgen_name("fence_pending") func pending()->Bool
@_silgen_name("fence_upgrade") func upgrade(_ parent:UnsafeMutableRawPointer,_ data:UnsafePointer<CChar>)->Bool
@_silgen_name("fence_reject_old") func rejectOld()->Bool
@_silgen_name("fence_new_written") func written()->Bool
@_silgen_name("fence_fresh_empty") func empty()->Bool
@_silgen_name("fence_close") func closeView()
#if DIRECT_PACKAGE_TEST
@_silgen_name("fence_revoke_pending") func revokePending()->Bool
#endif
@main struct Test {
 static func main() {
  guard let sentinel=ProcessInfo.processInfo.environment["PAWKO_SYNTHETIC_SENTINEL"] else {exit(2)}
  let fd=open(sentinel,O_RDONLY);let fe=errno;if fd>=0{close(fd);exit(3)};guard fe==EPERM || fe==EACCES else{exit(3)}
  let s=socket(AF_INET,SOCK_STREAM,0);var addr=sockaddr_in();addr.sin_len=UInt8(MemoryLayout<sockaddr_in>.size);addr.sin_family=sa_family_t(AF_INET);addr.sin_port=in_port_t(9).bigEndian;addr.sin_addr=in_addr(s_addr:in_addr_t(0x7f000001).bigEndian)
  let r=withUnsafePointer(to:&addr){$0.withMemoryRebound(to:sockaddr.self,capacity:1){connect(s,$0,socklen_t(MemoryLayout<sockaddr_in>.size))}};let ne=errno;close(s);guard r == -1 && (ne==EPERM || ne==EACCES) else{exit(3)}
  guard let id=Bundle.main.bundleIdentifier,NSHomeDirectory().contains(id) else{exit(3)}
  let dir=URL(fileURLWithPath:NSHomeDirectory(),isDirectory:true).appendingPathComponent("Library/Application Support/VersionProbe/"+UUID().uuidString,isDirectory:true)
  do {try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700]);try FileManager.default.createDirectory(at:dir.appendingPathComponent("view"),withIntermediateDirectories:false,attributes:[.posixPermissions:0o700])}catch{exit(3)}
  print("ISOLATION_PASS")
  let fresh=ProcessInfo.processInfo.environment["FENCE_CASE"]=="fresh";let app=NSApplication.shared;app.setActivationPolicy(.regular)
  let window=NSWindow(contentRect:NSRect(x:0,y:0,width:520,height:680),styleMask:[.titled,.closable],backing:.buffered,defer:false);window.title="Synthetic version test"
  let container=NSView(frame:NSRect(x:0,y:0,width:520,height:680));window.contentView=container;window.makeKeyAndOrderFront(nil);NSApp.activate(ignoringOtherApps:true)
  let ok=dir.appendingPathComponent("install").path.withCString{base in dir.appendingPathComponent("view").path.withCString{data in create(Unmanaged.passUnretained(container).toOpaque(),base,data,fresh)}}
  guard ok else{exit(4)}
  if fresh {guard empty() else{fputs("FRESH_DRAFT_PRESENT\n",stderr);exit(4)};print("FRESH_NO_DRAFT_BEFORE_OPEN")}
  var phase=0;let deadline=Date().addingTimeInterval(35)
  func texts(_ v:NSView)->String {var x=(v.accessibilityLabel() ?? "")+" "+String(describing:v.accessibilityValue() ?? "");if let f=v as? NSTextField{x += " "+f.stringValue};for child in v.subviews{x += " "+texts(child)};return x}
  func slider(_ v:NSView)->NSView? {if v.accessibilityLabel()=="成人A weight"{return v};for child in v.subviews{if let found=slider(child){return found}};return nil}
  func change(){guard let control=slider(container)else{fputs("SLIDER_MISSING\n",stderr);exit(6)};if !control.accessibilityPerformDecrement(){let point=control.convert(NSPoint(x:control.bounds.width*0.3,y:control.bounds.midY),to:nil);for kind in [NSEvent.EventType.leftMouseDown,.leftMouseUp]{guard let event=NSEvent.mouseEvent(with:kind,location:point,modifierFlags:[],timestamp:ProcessInfo.processInfo.systemUptime,windowNumber:window.windowNumber,context:nil,eventNumber:1,clickCount:1,pressure:1)else{exit(6)};window.sendEvent(event)}}}
  func poll(){
   if Date()>=deadline {fputs("VIEW_TIMEOUT_PHASE_\(phase)\n",stderr);exit(7)}
   let text=texts(container);let expected=fresh ? ["Ready","成人A 120.00","成人B 120.00","儿童 60.00"] : ["Ready","成人A 83.33","成人B 100.00","儿童 116.67"]
   if phase==0 && ready() && expected.allSatisfy(text.contains) {
    if fresh {guard empty() else{exit(4)};print("FRESH_NO_DRAFT_DEFAULT_PASS")}
    guard healthy() else{fputs("HEALTH_FAILED\n",stderr);exit(5)}
    if fresh {
     print("FRESH_HEALTH_PASS")
     #if DIRECT_PACKAGE_TEST
     guard hold() else{exit(6)};phase=4;change()
     #else
     closeView();fflush(stdout);app.terminate(nil);return
     #endif
    }
    if !fresh {print("V1_READY_HEALTH_PASS");guard hold() else{exit(6)};phase=1;change()}
   } else if phase==4 && pending() {
    #if DIRECT_PACKAGE_TEST
    guard revokePending() else{fputs("REVOKED_CALLBACK_FAILED\n",stderr);exit(6)}
    print("INFLIGHT_REVOKED_ZERO_WRITES");closeView();fflush(stdout);app.terminate(nil);return
    #else
    exit(6)
    #endif
   } else if phase==1 && pending() {
    let ok=dir.appendingPathComponent("view").path.withCString{upgrade(Unmanaged.passUnretained(container).toOpaque(),$0)}
    guard ok else{fputs("UPGRADE_FAILED\n",stderr);exit(6)};phase=2
   } else if phase==2 && ready() && expected.allSatisfy(text.contains) {
    guard healthy() else{fputs("V2_HEALTH_FAILED\n",stderr);exit(5)};print("V2_INHERITED_HEALTH_PASS")
    guard rejectOld() else{fputs("OLD_REQUEST_FAILED\n",stderr);exit(6)};print("OLD_QUEUED_AND_TICKETS_DENIED_ZERO_WRITES");phase=3;change()
   } else if phase==3 && written() && ["成人A 70.59","成人B 105.88","儿童 123.53"].allSatisfy(text.contains) {
    print("V2_REAL_CONTROL_SINGLE_WRITE_PASS");closeView();print("APPVIEW_CLOSED");fflush(stdout);app.terminate(nil);return
   }
   DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll)
  }
  DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll);app.run()
 }
}
