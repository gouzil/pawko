import AppKit
@_silgen_name("p06_create") func create(_ parent:UnsafeMutableRawPointer,_ dir:UnsafePointer<CChar>)->Bool
@_silgen_name("p06_ack_capture") func ackCapture()->Bool
@_silgen_name("p06_ack_playback") func ackPlayback()->Bool
@_silgen_name("p06_close") func closeView()->Bool
@_silgen_name("p06_interrupt") func interrupt()->Bool
@_silgen_name("p06_mute") func mute()->Bool
@_silgen_name("p06_stop") func stop()->Bool
@_silgen_name("p06_reopen") func reopen(_ dir:UnsafePointer<CChar>)->Bool
@_silgen_name("p06_race") func race(_ dir:UnsafePointer<CChar>)->Int32
final class Driver:NSObject {
 let dir:String;var window:NSWindow!;var content:NSView!;var status:NSStatusItem!;var results=[Bool]()
 init(_ d:String){dir=d}
 @objc func menuInterrupt(_ sender:Any?){results.append(interrupt())}
 @objc func menuMute(_ sender:Any?){results.append(mute())}
 @objc func menuStop(_ sender:Any?){results.append(stop())}
 func begin(){
  let app=NSApplication.shared;app.setActivationPolicy(.regular)
  window=NSWindow(contentRect:NSRect(x:0,y:0,width:520,height:420),styleMask:[.titled,.closable],backing:.buffered,defer:false)
  content=NSView(frame:window.contentView!.bounds);window.contentView=content;window.makeKeyAndOrderFront(nil);app.activate(ignoringOtherApps:true)
  status=NSStatusBar.system.statusItem(withLength:NSStatusItem.variableLength);status.button?.title="Synthetic"
  let menu=NSMenu();for (title,action) in [("打断",#selector(menuInterrupt(_:))),("静音",#selector(menuMute(_:))),("停止",#selector(menuStop(_:)))] {let item=NSMenuItem(title:title,action:action,keyEquivalent:"");item.target=self;menu.addItem(item)};status.menu=menu
  guard dir.withCString({create(Unmanaged.passUnretained(content).toOpaque(),$0)}) else{exit(3)}
  let deadline=Date().addingTimeInterval(30);var phase=0
  func press(_ v:NSView)->Bool{if v.accessibilityLabel()=="切换交互方式" && v.accessibilityPerformPress(){return true};return v.subviews.contains(where:press)}
  func contains(_ v:NSView,_ text:String)->Bool {if (v.accessibilityLabel() ?? "").contains(text) || String(describing:v.accessibilityValue() ?? "").contains(text){return true};return v.subviews.contains{contains($0,text)}}
  func poll(){
   if Date()>deadline {fputs("UI_TIMEOUT_PHASE_\(phase)\n",stderr);exit(4)}
   if phase==0 && contains(content,"direct 已生效") {if press(content){phase=1}}
   else if phase==1 && contains(content,"等待收音与播报停止后生效") {guard ackCapture() else{exit(5)};phase=2}
   else if phase==2 && contains(content,"等待播报停止后生效") {guard ackPlayback() else{exit(6)};phase=3}
   else if phase==3 && contains(content,"guided 已生效") {
    print("P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS");window.orderOut(nil);guard !window.isVisible && closeView() else{exit(7)}
    for index in 0..<3 {menu.performActionForItem(at:index)}
    guard results==[true,true,true] else{exit(8)};print("P06_CLOSED_VIEW_SYSTEM_MENU_PASS");fflush(stdout);app.terminate(nil);return
   }
   DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll)
  }
  DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll);app.run()
 }
}
@main struct Test {
 static func main(){guard CommandLine.arguments.count==3 else{exit(2)};let mode=CommandLine.arguments[1],dir=CommandLine.arguments[2]
  if mode=="reopen" {guard dir.withCString({reopen($0)}) else{exit(9)};print("P06_JOURNAL_REOPEN_DEDUP_PASS");return}
  if mode=="race" {exit(dir.withCString({race($0)}))}
  guard mode=="ui" else{exit(2)};Driver(dir).begin()
 }
}
