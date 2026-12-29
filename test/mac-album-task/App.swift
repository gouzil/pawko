import AppKit
@_silgen_name("fixture_create") func create(_ parent:UnsafeMutableRawPointer,_ dir:UnsafePointer<CChar>,_ crash:Bool,_ reopened:Bool)->Bool
@_silgen_name("fixture_selected") func selected()->Bool
@_silgen_name("fixture_confirm") func confirm()->Bool
@_silgen_name("fixture_close") func closeView()
@_silgen_name("fixture_recover") func recover(_ dir:UnsafePointer<CChar>)->Bool
final class Driver:NSObject {
 let dir:String;let mode:String;var window:NSWindow!;var content:NSView!;var status:NSStatusItem!;var calls=0;var ok=false
 init(_ d:String,_ m:String){dir=d;mode=m}
 @objc func menuConfirm(_ sender:Any?){calls += 1;let result=confirm();if calls==1{ok=result}else if result{exit(8)}}
 func begin(){
  let app=NSApplication.shared;app.setActivationPolicy(.regular)
  window=NSWindow(contentRect:NSRect(x:0,y:0,width:520,height:680),styleMask:[.titled,.closable],backing:.buffered,defer:false)
  content=NSView(frame:window.contentView!.bounds);window.contentView=content;window.makeKeyAndOrderFront(nil);app.activate(ignoringOtherApps:true)
  status=NSStatusBar.system.statusItem(withLength:NSStatusItem.variableLength);status.button?.title="Synthetic"
  let menu=NSMenu();let item=NSMenuItem(title:"确认相册",action:#selector(menuConfirm(_:)),keyEquivalent:"");item.target=self;menu.addItem(item);status.menu=menu
  guard dir.withCString({create(Unmanaged.passUnretained(content).toOpaque(),$0,mode=="crash",mode=="resume")}) else{exit(3)}
  let deadline=Date().addingTimeInterval(30);var pressed=false
  func press(_ v:NSView)->Bool{if v.accessibilityLabel()=="选择第 2 张封面" && v.accessibilityPerformPress(){return true};return v.subviews.contains(where:press)}
  func showsCover(_ v:NSView)->Bool {if (v.accessibilityLabel() ?? "").contains("当前封面：第 2 张") || String(describing:v.accessibilityValue() ?? "").contains("当前封面：第 2 张"){return true};return v.subviews.contains(where:showsCover)}
  func poll(){
   if Date()>deadline {fputs("UI_TIMEOUT\n",stderr);exit(4)}
   if selected() && showsCover(content){window.orderOut(nil);guard !window.isVisible else{exit(5)};if mode=="prepare" {print("INTERVIEW_REVIEW_SAVED_FOR_REOPEN");closeView();fflush(stdout);app.terminate(nil);return};menu.performActionForItem(at:0);menu.performActionForItem(at:0);guard calls==2 && ok else{exit(6)};print(mode=="resume" ? "INTERVIEW_REOPEN_MENU_A_SINGLE_EXPORT_PASS" : "NSH_B_SELECT_MENU_A_SINGLE_EXPORT_PASS");closeView();fflush(stdout);app.terminate(nil);return}
   if !pressed && mode != "resume" {pressed=press(content)};DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll)
  }
  DispatchQueue.main.asyncAfter(deadline:.now()+0.2,execute:poll);app.run()
 }
}
@main struct Test {
 static func main(){guard CommandLine.arguments.count==3 else{exit(2)};let mode=CommandLine.arguments[1],dir=CommandLine.arguments[2]
  if mode=="recover" {guard dir.withCString({recover($0)}) else{exit(7)};print("READPERMIT_RECOVERY_AND_RESULT_PASS");return}
  guard ["normal","crash","prepare","resume"].contains(mode) else{exit(2)};Driver(dir,mode).begin()
 }
}
