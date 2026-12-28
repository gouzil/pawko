package pawko;

import android.app.*;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.*;
import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import org.json.JSONObject;

/** Test-only instrumentation; never included in the normal APK. */
public final class CrossProbe extends Instrumentation {
    private PawkoActivity activity;
    private String mode,expectedCover,expectedFirst,phase="start",round,scenario;private boolean forwardOnly,reverseOnly,reconnect;private long directionDeadline=Long.MAX_VALUE;
    private Desk evidenceDesk;private String evidenceId,syntheticReview;
    private void evidence(String stage){if(evidenceDesk==null||evidenceId==null)return;Bundle b=new Bundle();b.putString("evidence",ReadEvidence.snapshot(evidenceDesk.e,evidenceId,stage,expectedCover));sendStatus(0,b);}
    private void signal(String name){Bundle b=new Bundle();b.putString("stage",name);sendStatus(0,b);}
    private File channel(String name){return new File(getTargetContext().getDataDir(),"cross-probe/"+name);}
    private String readPipe(String name) throws IOException {try(BufferedReader in=new BufferedReader(new InputStreamReader(new FileInputStream(channel(name)),StandardCharsets.UTF_8))){return in.readLine();}}
    private void writePipe(String name,String value) throws IOException {try(Writer out=new OutputStreamWriter(new FileOutputStream(channel(name)),StandardCharsets.UTF_8)){out.write(value);out.write("\n");}}
    private static void check(boolean ok,String message){if(!ok)throw new AssertionError(message);}
    private static void collect(View v,Class<?> type,List<View> out){
        if(type.isInstance(v))out.add(v);
        if(v instanceof ViewGroup){ViewGroup group=(ViewGroup)v;for(int i=0;i<group.getChildCount();i++)collect(group.getChildAt(i),type,out);}
    }
    private static List<View> views(View root,Class<?> type){List<View> out=new ArrayList<>();collect(root,type,out);return out;}
    private void click(View root,String label){
        for(View v:views(root,Button.class))if(label.contentEquals(((Button)v).getText())&&v.isShown()&&v.isEnabled()){((Button)v).performClick();return;}
        throw new AssertionError("missing button "+label);
    }
    private AlertDialog dialog() throws Exception {
        Field f=PawkoActivity.class.getDeclaredField("dialogs");f.setAccessible(true);
        @SuppressWarnings("unchecked") Set<AlertDialog> ds=(Set<AlertDialog>)f.get(activity);
        for(AlertDialog d:ds)if(d.isShowing())return d;return null;
    }
    private void waitFor(java.util.concurrent.Callable<Boolean> predicate) throws Exception {
        long end=System.currentTimeMillis()+20000;
        while(System.currentTimeMillis()<end){if(predicate.call())return;Thread.sleep(100);}throw new AssertionError("timed out waiting for control");
    }
    private void waitLong(java.util.concurrent.Callable<Boolean> predicate) throws Exception {
        long end=Math.min(System.currentTimeMillis()+260000,directionDeadline);
        while(System.currentTimeMillis()<end){if(predicate.call())return;Thread.sleep(250);}throw new AssertionError("handoff timed out");
    }
    private boolean hasButton(String label){for(View v:views(activity.getWindow().getDecorView(),Button.class))if(label.contentEquals(((Button)v).getText())&&v.isShown())return true;return false;}
    private void clickButton(String label) throws Exception {waitLong(()->hasButton(label));runOnMainSync(()->click(activity.getWindow().getDecorView(),label));}
    private AccessibilityNodeInfo node(AccessibilityNodeInfo n,String label){
        if(n==null)return null;if(label.contentEquals(n.getText()==null?"":n.getText())||label.contentEquals(n.getContentDescription()==null?"":n.getContentDescription()))return n;
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo child=node(n.getChild(i),label);if(child!=null)return child;}return null;
    }
    private void clickNsh(String label) throws Exception {
        waitLong(()->node(getUiAutomation().getRootInActiveWindow(),label)!=null);
        AccessibilityNodeInfo n=node(getUiAutomation().getRootInActiveWindow(),label);check(n!=null&&n.performAction(AccessibilityNodeInfo.ACTION_CLICK),"NSH action unavailable");
    }
    private void pickerDiagnostic(AccessibilityNodeInfo node,StringBuilder out){
        if(node==null)return;
        for(CharSequence text:new CharSequence[]{node.getText(),node.getContentDescription()})if(text!=null){String v=text.toString();
            if(v.matches("(?i)^(recent|recents|downloads|download|browse|images|image|files|show roots|文件|最近|下载|浏览|图片|pawko-cross-fixture|pawko-cross-0[12]\\.png)$"))out.append("[").append(v).append("]");}
        for(int i=0;i<node.getChildCount();i++)pickerDiagnostic(node.getChild(i),out);
    }
    private AccessibilityNodeInfo contains(AccessibilityNodeInfo n,String needle){
        if(n==null)return null;String a=n.getText()==null?"":n.getText().toString(),b=n.getContentDescription()==null?"":n.getContentDescription().toString();
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo found=contains(n.getChild(i),needle);if(found!=null)return found;}
        return a.toLowerCase(java.util.Locale.ROOT).contains(needle)||b.toLowerCase(java.util.Locale.ROOT).contains(needle)?n:null;
    }
    private boolean activate(AccessibilityNodeInfo n,int action){for(int i=0;n!=null&&i<5;i++,n=n.getParent())if(n.performAction(action))return true;return false;}
    private void pickSyntheticPhotos(Desk d) throws Exception {
        String base="/sdcard/Download/pawko-cross-fixture/";
        android.media.MediaScannerConnection.scanFile(activity,new String[]{base+"pawko-cross-01.png",base+"pawko-cross-02.png"},new String[]{"image/png","image/png"},null);
        phase="picker_first";clickButton("选照片");
        Thread.sleep(1000);StringBuilder diagnostics=new StringBuilder();pickerDiagnostic(getUiAutomation().getRootInActiveWindow(),diagnostics);
        Bundle info=new Bundle();info.putString("picker_controls",diagnostics.toString());sendStatus(0,info);
        waitFor(()->{AccessibilityNodeInfo active=getUiAutomation().getRootInActiveWindow();return active!=null&&(node(active,"Show roots")!=null||node(active,"pawko-cross-fixture")!=null||contains(active,"pawko-cross-01")!=null);});
        AccessibilityNodeInfo root=getUiAutomation().getRootInActiveWindow();
        if(contains(root,"pawko-cross-01")==null){
            AccessibilityNodeInfo folder=node(root,"pawko-cross-fixture");
            if(folder==null){
                AccessibilityNodeInfo roots=node(root,"Show roots");check(roots!=null&&activate(roots,AccessibilityNodeInfo.ACTION_CLICK),"picker roots unavailable");
                phase="picker_downloads";waitFor(()->contains(getUiAutomation().getRootInActiveWindow(),"download")!=null||contains(getUiAutomation().getRootInActiveWindow(),"下载")!=null);
                AccessibilityNodeInfo downloads=contains(getUiAutomation().getRootInActiveWindow(),"download");if(downloads==null)downloads=contains(getUiAutomation().getRootInActiveWindow(),"下载");
                check(activate(downloads,AccessibilityNodeInfo.ACTION_CLICK),"downloads unavailable");
                phase="picker_folder";waitFor(()->node(getUiAutomation().getRootInActiveWindow(),"pawko-cross-fixture")!=null);folder=node(getUiAutomation().getRootInActiveWindow(),"pawko-cross-fixture");
            }
            check(activate(folder,AccessibilityNodeInfo.ACTION_CLICK),"fixture folder unavailable");
        }
        Thread.sleep(1000);java.util.List<AccessibilityNodeInfo> observed=new java.util.ArrayList<>();collectNodes(getUiAutomation().getRootInActiveWindow(),observed);int one=0,two=0;
        for(AccessibilityNodeInfo item:observed){String label=(item.getText()==null?"":item.getText().toString())+" "+(item.getContentDescription()==null?"":item.getContentDescription().toString());
            if(label.toLowerCase(java.util.Locale.ROOT).contains("pawko-cross-01"))one++;if(label.toLowerCase(java.util.Locale.ROOT).contains("pawko-cross-02"))two++;}
        Bundle listing=new Bundle();listing.putInt("picker_first_nodes",one);listing.putInt("picker_second_nodes",two);sendStatus(0,listing);
        phase="picker_first";waitFor(()->contains(getUiAutomation().getRootInActiveWindow(),"pawko-cross-01")!=null);
        phase="picker_select_all";AccessibilityNodeInfo active=getUiAutomation().getRootInActiveWindow(),menu=node(active,"More options");
        check(menu!=null&&activate(menu,AccessibilityNodeInfo.ACTION_CLICK),"picker menu unavailable");
        waitFor(()->node(getUiAutomation().getRootInActiveWindow(),"Select all")!=null||node(getUiAutomation().getRootInActiveWindow(),"全选")!=null);
        AccessibilityNodeInfo all=node(getUiAutomation().getRootInActiveWindow(),"Select all");if(all==null)all=node(getUiAutomation().getRootInActiveWindow(),"全选");
        check(activate(all,AccessibilityNodeInfo.ACTION_CLICK),"select all unavailable");signal("PICKER_SELECT_ALL_PRESSED");
        phase="picker_confirm";waitFor(()->{AccessibilityNodeInfo pickerRoot=getUiAutomation().getRootInActiveWindow();return node(pickerRoot,"选择")!=null||node(pickerRoot,"Select")!=null||node(pickerRoot,"Open")!=null||node(pickerRoot,"打开")!=null||node(pickerRoot,"Done")!=null||node(pickerRoot,"确定")!=null;});
        AccessibilityNodeInfo rootAfter=getUiAutomation().getRootInActiveWindow(),accept=null;
        for(String label:new String[]{"选择","Select","Open","打开","Done","确定"}){accept=node(rootAfter,label);if(accept!=null)break;}
        check(accept!=null&&activate(accept,AccessibilityNodeInfo.ACTION_CLICK),"picker confirmation unavailable");
        phase="picker_wait_result";waitFor(()->d.c.photos!=null);
        int count=d.c.photos.size();Bundle selection=new Bundle();selection.putInt("picker_count",count);selection.putInt("picker_callback_count",PickerCallbackEvidence.count);selection.putBoolean("picker_callback_ok",PickerCallbackEvidence.ok);sendStatus(0,selection);
        check(PickerCallbackEvidence.ok&&PickerCallbackEvidence.count==2&&count==2,"picker callback or count mismatch");phase="picker_bytes";
        boolean direct=SyntheticHash.matches(Row.bytes(d.c.photos.get(0).s("img")),expectedFirst)&&SyntheticHash.matches(Row.bytes(d.c.photos.get(1).s("img")),expectedCover);
        boolean reverse=SyntheticHash.matches(Row.bytes(d.c.photos.get(0).s("img")),expectedCover)&&SyntheticHash.matches(Row.bytes(d.c.photos.get(1).s("img")),expectedFirst);
        Bundle order=new Bundle();order.putString("picker_order",direct?"expected":reverse?"reversed":"other");sendStatus(0,order);check(direct,"picker order or bytes mismatch");
    }
    private void collectNodes(AccessibilityNodeInfo n,java.util.List<AccessibilityNodeInfo> all){if(n==null)return;all.add(n);for(int i=0;i<n.getChildCount();i++)collectNodes(n.getChild(i),all);}
    private void inspectPage(Desk d,String id) throws Exception {
        Field albumField=PawkoActivity.class.getDeclaredField("album");albumField.setAccessible(true);Object album=albumField.get(activity);
        check(album!=null,"album unavailable");Field idField=album.getClass().getDeclaredField("id"),viewField=album.getClass().getDeclaredField("view");idField.setAccessible(true);viewField.setAccessible(true);
        check(id.equals(idField.get(album))&&id.equals(d.c.focus),"wrong task view");View view=(View)viewField.get(album);
        android.graphics.Rect area=new android.graphics.Rect();runOnMainSync(()->check(view.getGlobalVisibleRect(area),"container hidden"));
        java.util.List<AccessibilityNodeInfo> nodes=new java.util.ArrayList<>();collectNodes(getUiAutomation().getRootInActiveWindow(),nodes);
        int status=0,buttons=0;String role="missing";boolean enabled=false,clickable=false;StringBuilder candidates=new StringBuilder();
        for(AccessibilityNodeInfo n:nodes){android.graphics.Rect bounds=new android.graphics.Rect();n.getBoundsInScreen(bounds);if(!area.contains(bounds)||bounds.isEmpty())continue;
            String text=n.getText()==null?"":n.getText().toString(),desc=n.getContentDescription()==null?"":n.getContentDescription().toString();
            if(ReviewSafety.line(d.e.me).equals(text)||ReviewSafety.line(d.e.me).equals(desc))status++;
            if("确认导出".equals(text)||"确认导出".equals(desc)){buttons++;role=n.getClassName()==null?"missing":n.getClassName().toString();enabled=n.isEnabled();clickable=n.isClickable();candidates.append("[").append(role).append(",enabled=").append(enabled).append(",clickable=").append(clickable).append(",desc=").append("确认导出".equals(desc)).append("]");}
        }
        Bundle evidence=new Bundle();evidence.putString("page_candidates",candidates.toString());evidence.putInt("page_status_exact",status);evidence.putInt("page_confirm_count",buttons);evidence.putString("page_confirm_role",role);evidence.putBoolean("page_confirm_enabled",enabled);evidence.putBoolean("page_confirm_clickable",clickable);sendStatus(0,evidence);
    }
    private AccessibilityNodeInfo safeReviewButton(Desk d,String task) throws Exception {
        Field albumField=PawkoActivity.class.getDeclaredField("album");albumField.setAccessible(true);Object album=albumField.get(activity);check(album!=null,"album unavailable");
        Field idField=album.getClass().getDeclaredField("id"),viewField=album.getClass().getDeclaredField("view");idField.setAccessible(true);viewField.setAccessible(true);
        String actual=(String)idField.get(album);View view=(View)viewField.get(album);android.graphics.Rect area=new android.graphics.Rect();runOnMainSync(()->check(view.getGlobalVisibleRect(area),"container hidden"));
        java.util.List<AccessibilityNodeInfo> all=new java.util.ArrayList<>();collectNodes(getUiAutomation().getRootInActiveWindow(),all);
        int statuses=0,buttons=0;AccessibilityNodeInfo candidate=null;
        for(AccessibilityNodeInfo n:all){android.graphics.Rect b=new android.graphics.Rect();n.getBoundsInScreen(b);if(b.isEmpty()||!area.contains(b))continue;
            String text=n.getText()==null?"":n.getText().toString(),desc=n.getContentDescription()==null?"":n.getContentDescription().toString();
            if(ReviewSafety.line(d.e.me).equals(text)||ReviewSafety.line(d.e.me).equals(desc))statuses++;
            if("android.widget.Button".contentEquals(n.getClassName()==null?"":n.getClassName())&&"确认导出".equals(desc)){buttons++;candidate=n;}
        }
        boolean bound=task.equals(d.c.focus)&&activity.ownsDesk(d);Row job=findJob(d.e,task);
        check(bound&&job!=null&&job.is("exec",d.e.me)&&job.is("state",Engine.REVIEW)&&job.n("cover")==2&&writes(d.e,task)==0,"review state invalid");
        check(ReviewSafety.permits(task,actual,d.e.me,ReviewSafety.line(d.e.me),statuses,buttons,candidate!=null&&candidate.isEnabled(),candidate!=null&&candidate.isClickable(),candidate!=null),"review control ambiguous");
        return candidate;
    }
    private Row findJob(Engine e,String id){return e.rows("job").stream().filter(j->j.is("id",id)).findFirst().orElse(null);}
    private long writes(Engine e,String id){return e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();}
    private Object direct(Link link) throws Exception {Field f=Link.class.getDeclaredField("direct");f.setAccessible(true);return f.get(link);}
    private long syncTime(Engine e) throws Exception {Field f=Engine.class.getDeclaredField("lastSync");f.setAccessible(true);synchronized(e){return f.getLong(e);}}
    private void observeReconnect(Desk d,String peer) throws Exception {
        Engine e=d.e;Link link=d.link;Object original=direct(link);long sync=syncTime(e);
        LinkObservation observer=new LinkObservation(original,sync,e.paired(peer),e.route().equals(Engine.LAN)&&link.note.equals("已确认 · "+Engine.LAN));
        signal("ANDROID_LINK_BASELINE");
        waitLong(()->observer.down(direct(link),e.paired(peer),e.route().equals(Engine.OFF),link.note.equals("连接中断 · 保留进度")));
        signal("ANDROID_LINK_DOWN");
        waitLong(()->observer.restored(direct(link),syncTime(e),e.paired(peer),e.route().equals(Engine.LAN),link.note.equals("已确认 · "+Engine.LAN)));
        signal("ANDROID_LINK_RESTORED");
    }
    private boolean releaseReview(Desk d,String id,long term,long revision,String view,String peer,boolean local,ReviewGate gate,String token,int[] clicks) throws Exception {
        Engine e=d.e;boolean valid;
        synchronized(e){
            Row current=findJob(e,id);Method allowed=Engine.class.getDeclaredMethod("allowed",Row.class),export=Engine.class.getDeclaredMethod("canExport",String.class);
            allowed.setAccessible(true);export.setAccessible(true);
            valid=current!=null&&current.n("term")==term&&current.n("v")==revision&&view.equals(e.viewId)&&(local||(e.paired(peer)&&!e.route().equals(Engine.OFF)))&&Boolean.TRUE.equals(allowed.invoke(e,current))&&Boolean.TRUE.equals(export.invoke(e,current.s("kind")));
        }
        if(!valid)return false;
        AccessibilityNodeInfo fresh;try{fresh=safeReviewButton(d,id);}catch(AssertionError denied){return false;}
        return gate.release(token,System.currentTimeMillis(),true,()->{check(fresh.performAction(AccessibilityNodeInfo.ACTION_CLICK),"confirmation not clicked");clicks[0]++;});
    }
    private String awaitPipe(String name,long deadline) throws Exception {
        ExecutorService receiver=Executors.newSingleThreadExecutor(r->{Thread t=new Thread(r,"review release");t.setDaemon(true);return t;});
        try{return receiver.submit(()->readPipe(name)).get(Math.max(1,deadline-System.currentTimeMillis()),TimeUnit.MILLISECONDS);}
        finally{receiver.shutdownNow();}
    }
    private void confirmDialog() throws Exception {waitFor(()->{AlertDialog d=dialog();return d!=null&&d.getButton(AlertDialog.BUTTON_POSITIVE)!=null&&"确认".contentEquals(d.getButton(AlertDialog.BUTTON_POSITIVE).getText());});AlertDialog d=dialog();runOnMainSync(()->d.getButton(AlertDialog.BUTTON_POSITIVE).performClick());}
    private void handoffs(Desk d) throws Exception {
        phase="await_incoming";Engine e=d.e;String[] incoming={null};
        waitLong(()->{for(Row j:e.rows("job"))if(j.is("kind",Travel.ALBUM)&&j.is("state",Engine.WAIT)&&!j.is("exec",e.me)){incoming[0]=j.s("id");return true;}return false;});evidenceDesk=d;evidenceId=incoming[0];
        phase="accept";clickButton("任务");clickButton("接手");confirmDialog();String id=incoming[0];evidence("accepted");
        waitLong(()->{Row j=findJob(e,id);return j!=null&&j.is("exec",e.me)&&(j.is("state",Engine.REVIEW)||j.is("state",Engine.DONE)||writes(e,id)>0);});
        phase="preconfirm";evidence("preconfirm");Row before=findJob(e,id);check(before.is("state",Engine.REVIEW)&&before.n("cover")==2&&writes(e,id)==0,"pre-confirm state or write violation");signal("ANDROID_PRECONFIRM_ZERO_WRITE");
        phase="nsh_review";clickButton("选中");clickButton("相册");waitLong(()->{try{return safeReviewButton(d,id)!=null;}catch(AssertionError ignored){return false;}});
        AccessibilityNodeInfo confirmation=safeReviewButton(d,id);signal("ANDROID_NSH_REVIEW_ZERO_WRITES");
        if(reconnect){
            Row held=findJob(e,id);long term=held.n("term"),revision=held.n("v");String view=e.viewId,peer=e.setting("peer");
            check(!peer.isEmpty()&&e.paired(peer),"peer unavailable");
            ReviewGate gate=new ReviewGate(round,directionDeadline);
            phase="observe_reconnect";observeReconnect(d,peer);
            phase="review_release";String token=awaitPipe("release",directionDeadline);
            check(releaseReview(d,id,term,revision,view,peer,false,gate,token,new int[1]),"release denied");
            signal("ANDROID_NSH_CONFIRM_PRESSED");
        }else{
        check(confirmation.performAction(AccessibilityNodeInfo.ACTION_CLICK),"confirmation not clicked");signal("ANDROID_NSH_CONFIRM_PRESSED");
        }
        waitLong(()->{Row j=findJob(e,id);return j!=null&&j.is("state",Engine.DONE);});
        phase="readback";evidence("afterconfirm");Row j=findJob(e,id);byte[] bytes=e.result(id),cover=e.coverImage(id);String html=new String(bytes,StandardCharsets.UTF_8);
        int start=html.indexOf("<img "),end=html.indexOf('>',start);
        phase="readback_format";check(SyntheticHash.valid(expectedCover),"invalid expected digest");
        phase="readback_bytes";check(j.n("cover")==2&&SyntheticHash.matches(cover,expectedCover)&&writes(e,id)==1&&start>=0&&end>start&&html.substring(start,end).contains("base64,"+Row.b64(cover)+"\""),"remote readback mismatch");
        signal("ANDROID_REMOTE_WRITE_READBACK_OK");
        if(reconnect){
            phase="await_source_summary";check(round.equals(awaitPipe("completion",directionDeadline)),"source summary barrier denied");
        }
        if(forwardOnly)return;directionDeadline=System.currentTimeMillis()+260000;
        reverseHandoff(d);
    }
    private void reverseHandoff(Desk d) throws Exception {
        Engine e=d.e;
        // A fresh local task uses the same two files selected through the system picker.
        clickButton("对话");pickSyntheticPhotos(d);clickButton("本机相册");confirmDialog();
        String[] origin={null};waitLong(()->{for(Row row:e.rows("job"))if(row.is("kind",Travel.ALBUM)&&row.is("state",Engine.REVIEW)&&row.is("exec",e.me)){origin[0]=row.s("id");return true;}return false;});evidenceDesk=d;evidenceId=origin[0];evidence("preconfirm");
        clickButton("选中");clickButton("相册");clickNsh("选择第 2 张封面");
        waitLong(()->findJob(e,origin[0]).n("cover")==2);check(findJob(e,origin[0]).n("count")==2,"two-image picker unavailable");
        check(SyntheticHash.matches(e.coverImage(origin[0]),expectedCover),"source synthetic second mismatch");signal("ANDROID_ORIGIN_COVER_MATCH");clickButton("相册");
        clickButton("交接");confirmDialog();waitLong(()->findJob(e,origin[0]).is("state",Engine.WAIT));
        Row offered=findJob(e,origin[0]);long priorTerm=offered.n("term");boolean hadOffer=!offered.s("offer").isEmpty();check(hadOffer,"missing offer");signal("ANDROID_HANDOFF_PENDING");
        waitLong(()->{Row row=findJob(e,origin[0]);return row!=null&&row.is("exec",e.setting("peer"))&&row.n("term")==priorTerm+1&&!e.status(row).contains("原端已封存");});signal("ANDROID_TRANSFER_SUMMARY_OBSERVED");
        waitLong(()->{Row row=findJob(e,origin[0]);return row!=null&&row.is("state",Engine.DONE)&&!row.is("exec",e.me);});
        check(writes(e,origin[0])==0,"origin wrote output");signal("ANDROID_REMOTE_COMPLETION_ZERO_WRITE");
    }
    @Override public void onCreate(Bundle args){super.onCreate(args);mode=args.getString("mode","selftest");expectedCover=args.getString("expected_cover","");expectedFirst=args.getString("expected_first","");forwardOnly="forward".equals(args.getString("direction",""));reverseOnly="reverse".equals(args.getString("direction",""));reconnect="true".equals(args.getString("reconnect",""));round=args.getString("round","");scenario=args.getString("scenario","");start();}
    @Override public void onStart(){
        Bundle result=new Bundle();ExecutorService pool=Executors.newSingleThreadExecutor();
        try{
            activity=(PawkoActivity)startActivitySync(new Intent(getTargetContext(),PawkoActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            runOnMainSync(()->{List<View> edits=views(activity.getWindow().getDecorView(),EditText.class);check(edits.size()==2,"login fields");
                ((EditText)edits.get(0)).setText("isolated-mac");((EditText)edits.get(1)).setText(UUID.randomUUID().toString());
                click(activity.getWindow().getDecorView(),"创建本地身份");});
            Field desk=PawkoActivity.class.getDeclaredField("desk");desk.setAccessible(true);waitFor(()->desk.get(activity)!=null);
            if(!"cross".equals(mode)){
                SyntheticHash.selfTest();ReviewGate.selfTest();LinkObservation.selfTest();signal("REVIEW_GATE_SELFTEST_PASS");phase="synthetic_review";Engine test=((Desk)desk.get(activity)).e;
                android.graphics.Bitmap bitmap=android.graphics.Bitmap.createBitmap(2,2,android.graphics.Bitmap.Config.ARGB_8888);
                bitmap.eraseColor(android.graphics.Color.RED);java.io.ByteArrayOutputStream first=new java.io.ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,first),"fixture first");
                bitmap.eraseColor(android.graphics.Color.BLUE);java.io.ByteArrayOutputStream second=new java.io.ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,second),"fixture second");bitmap.recycle();
                java.util.List<Row> copies=Arrays.asList(Travel.photo(first.toByteArray(),1),Travel.photo(second.toByteArray(),2));String expected=SyntheticHash.hex(second.toByteArray());
                String review=test.start(Travel.ALBUM,copies,true,false,"");syntheticReview=review;
                for(int i=0;i<30&&!findJob(test,review).is("state",Engine.REVIEW);i++)test.stepAll();
                check(findJob(test,review).is("state",Engine.REVIEW),"synthetic review unavailable");
                long beforeWrites=writes(test,review);String noReceipt=ReadEvidence.snapshot(test,review,"preconfirm",expected);
                check(beforeWrites==0&&noReceipt.contains("state=review writes=0")&&noReceipt.contains("receipt=unknown")&&writes(test,review)==beforeWrites,"review evidence changed task");
                phase="synthetic_done";String earlyId=test.start(Travel.ALBUM,copies,false,false,"");
                for(int i=0;i<30&&!findJob(test,earlyId).is("state",Engine.DONE);i++)test.stepAll();
                check(findJob(test,earlyId).is("state",Engine.DONE),"synthetic completion unavailable");
                long beforeEarly=writes(test,earlyId);String early=ReadEvidence.snapshot(test,earlyId,"exit",expected);
                check(beforeEarly==1&&early.contains("state=done writes=1")&&early.contains("readback=true")&&early.contains("second=false")&&writes(test,earlyId)==beforeEarly,"early evidence changed task");
                phase="synthetic_unknown";String verified=test.start(Travel.ALBUM,copies,true,false,"");
                for(int i=0;i<30&&!findJob(test,verified).is("state",Engine.REVIEW);i++)test.stepAll();
                test.chooseCover(verified,2);test.confirmReview(verified);
                for(int i=0;i<30&&!findJob(test,verified).is("state",Engine.DONE);i++)test.stepAll();
                String good=ReadEvidence.snapshot(test,verified,"exit",expected),bad=ReadEvidence.snapshot(test,verified,"exit",SyntheticHash.hex(first.toByteArray())),invalid=ReadEvidence.snapshot(test,verified,"exit","");
                check(good.contains("readback=true second=true")&&bad.contains("second=false")&&invalid.contains("second=invalid")&&writes(test,verified)==1,"image digest evidence");
                phase="synthetic_timeout";long savedDeadline=directionDeadline;directionDeadline=System.currentTimeMillis()+5;boolean expired=false;
                try{waitLong(()->false);}catch(AssertionError expectedTimeout){expired=true;}
                String timely=ReadEvidence.snapshot(test,review,"exit",expected);directionDeadline=savedDeadline;
                check(expired&&timely.contains("state=review writes=0")&&writes(test,review)==0,"timeout exit evidence");
                phase="synthetic_missing";String timeout=ReadEvidence.snapshot(test,"missing-synthetic-task","exit",expected);
                check(timeout.contains("state=unknown writes=unknown")&&timeout.contains("receipt=unknown"),"timeout evidence");
                Bundle proof=new Bundle();proof.putString("digest_fixture",good);proof.putString("review_fixture",noReceipt);proof.putString("early_fixture",early);proof.putString("timeout_fixture",timeout);proof.putString("timeout_exit_fixture",timely);proof.putString("stage","EVIDENCE_SELFTEST_PASS");sendStatus(0,proof);
            }
            if("picker".equals(mode)){
                Desk pickerDesk=(Desk)desk.get(activity);int beforeCallbacks=PickerCallbackEvidence.callbacks;phase="picker_cancel_open";clickButton("选照片");
                waitFor(()->PickerCallbackEvidence.requests>0);check(PickerCallbackEvidence.action&&PickerCallbackEvidence.multiple&&PickerCallbackEvidence.image,"multi intent mismatch");signal("PICKER_INTENT_PASS");
                waitFor(()->node(getUiAutomation().getRootInActiveWindow(),"Show roots")!=null);phase="picker_cancel_back";
                for(int i=0;i<4&&PickerCallbackEvidence.callbacks==beforeCallbacks;i++){
                    AccessibilityNodeInfo active=getUiAutomation().getRootInActiveWindow();String pkg=active==null||active.getPackageName()==null?"":active.getPackageName().toString();
                    if(!"com.google.android.documentsui".equals(pkg))break;
                    check(getUiAutomation().performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK),"cancel unavailable");Thread.sleep(500);
                }
                phase="picker_cancel_callback";waitFor(()->PickerCallbackEvidence.callbacks>beforeCallbacks);check(!PickerCallbackEvidence.ok&&PickerCallbackEvidence.count==0&&pickerDesk.c.photos==null,"cancel imported input");signal("PICKER_CANCEL_PASS");
                pickSyntheticPhotos(pickerDesk);result.putString("result","PICKER_FIXTURE_PASS");finish(0,result);return;
            }
            if("page".equals(mode)){
                ReviewSafety.selfTest();clickButton("任务");clickButton("选中");clickButton("相册");
                waitFor(()->node(getUiAutomation().getRootInActiveWindow(),ReviewSafety.line(((Desk)desk.get(activity)).e.me))!=null);
                inspectPage((Desk)desk.get(activity),syntheticReview);
                // The fixture has cover 1; inspect only, and verify the gate refuses it without clicking.
                boolean denied=false;try{safeReviewButton((Desk)desk.get(activity),syntheticReview);}catch(AssertionError expected){denied=true;}
                check(denied&&writes(((Desk)desk.get(activity)).e,syntheticReview)==0,"nonmatching fixture accepted");
                clickNsh("选择第 2 张封面");Desk pageDesk=(Desk)desk.get(activity);waitFor(()->findJob(pageDesk.e,syntheticReview).n("cover")==2);
                waitFor(()->{try{return safeReviewButton(pageDesk,syntheticReview)!=null;}catch(AssertionError ignored){return false;}});
                boolean wrong=false;try{safeReviewButton(pageDesk,"wrong-synthetic-task");}catch(AssertionError expected){wrong=true;}
                check(wrong&&writes(pageDesk.e,syntheticReview)==0,"wrong task accepted");
                result.putString("result","PAGE_DIAGNOSTIC_PASS");finish(0,result);return;
            }
            if("taskpage".equals(mode)){
                phase="taskpage_open";Desk d=(Desk)desk.get(activity);clickButton("任务");String title="";
                for(Desk.Card card:d.cards())if(syntheticReview.equals(card.jobId))title=card.title;
                check(!title.isEmpty(),"test task card unavailable");
                clickButton("任务页");String label="任务 "+title;waitFor(()->node(getUiAutomation().getRootInActiveWindow(),label)!=null);phase="taskpage_snapshot";
                Field taskField=PawkoActivity.class.getDeclaredField("tasks");taskField.setAccessible(true);Object shell=taskField.get(activity);check(shell!=null,"task page absent");
                Method snapshot=shell.getClass().getDeclaredMethod("snapshot");snapshot.setAccessible(true);JSONObject old;
                synchronized(d.e){old=(JSONObject)snapshot.invoke(shell);}
                int index=-1;org.json.JSONArray cards=old.getJSONArray("cards");for(int i=0;i<cards.length();i++)if(syntheticReview.equals(cards.getJSONObject(i).getString("id")))index=i;
                check(index>=0,"synthetic task missing");JSONObject request=new JSONObject().put("generation",old.getString("generation")).put("index",index).put("id",syntheticReview);
                check(NshAlbumBridge.call(7,new JSONObject().put("state",old).put("request",request).toString())==1,"shared Rust select failed");
                JSONObject wrong=new JSONObject(request.toString()).put("id","other-task");
                check(NshAlbumBridge.call(7,new JSONObject().put("state",old).put("request",wrong).toString())==0&&NshAlbumBridge.call(8,new JSONObject().put("state",old).put("request",request).toString())==0,"wrong task or mode accepted");
                long term=findJob(d.e,syntheticReview).n("term"),revision=findJob(d.e,syntheticReview).n("v");
                d.e.chooseCover(syntheticReview,2,term,revision,d.e.viewId);JSONObject updated;
                synchronized(d.e){updated=(JSONObject)snapshot.invoke(shell);}
                check(NshAlbumBridge.call(7,new JSONObject().put("state",updated).put("request",request).toString())==0,"stale selection accepted");
                phase="taskpage_select";String newTitle="";for(Desk.Card card:d.cards())if(syntheticReview.equals(card.jobId))newTitle=card.title;
                check(!newTitle.isEmpty(),"updated task card unavailable");activity.runOnUiThread(((TaskShell)shell)::sync);Thread.sleep(500);clickNsh("任务 "+newTitle);
                waitFor(()->node(getUiAutomation().getRootInActiveWindow(),"操作 选中")!=null);JSONObject detail;
                synchronized(d.e){detail=(JSONObject)snapshot.invoke(shell);}
                JSONObject action=new JSONObject().put("generation",detail.getString("generation")).put("index",detail.getInt("selected")).put("id",syntheticReview).put("action",0);
                check(NshAlbumBridge.call(8,new JSONObject().put("state",detail).put("request",action).toString())==1,"shared Rust action failed");
                check(NshAlbumBridge.call(8,new JSONObject().put("state",detail).put("request",new JSONObject(action.toString()).put("action",1)).toString())==0,"unknown action accepted");clickNsh("操作 选中");
                phase="taskpage_focus";waitFor(()->syntheticReview.equals(d.c.focus));check(writes(d.e,syntheticReview)==0,"selection wrote task");
                clickButton("锁定");check(taskField.get(activity)==null,"old task view retained");
                Field epoch=shell.getClass().getDeclaredField("epoch");epoch.setAccessible(true);Method checkView=shell.getClass().getDeclaredMethod("check",long.class,String.class);checkView.setAccessible(true);
                boolean denied=false;try{checkView.invoke(shell,epoch.getLong(shell),"detail");}catch(InvocationTargetException ex){denied=true;}check(denied,"closed task view accepted");
                runOnMainSync(()->{List<View> edits=views(activity.getWindow().getDecorView(),EditText.class);check(edits.size()==2,"second login fields");
                    ((EditText)edits.get(0)).setText("isolated-other");((EditText)edits.get(1)).setText(UUID.randomUUID().toString());click(activity.getWindow().getDecorView(),"创建本地身份");});
                waitFor(()->desk.get(activity)!=null);Desk other=(Desk)desk.get(activity);check(other!=d&&other.e.rows("job").isEmpty(),"prior task visible to other identity");
                result.putString("result","TASK_PAGE_JNI_PASS");finish(0,result);return;
            }
            if("exporter".equals(mode)){
                phase="exporter_bridge";BridgeProbe.run();Desk d=(Desk)desk.get(activity);Engine e=d.e;
                android.graphics.Bitmap bitmap=android.graphics.Bitmap.createBitmap(2,2,android.graphics.Bitmap.Config.ARGB_8888);
                bitmap.eraseColor(android.graphics.Color.RED);ByteArrayOutputStream a=new ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,a),"first fixture");
                bitmap.eraseColor(android.graphics.Color.BLUE);ByteArrayOutputStream b=new ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,b),"second fixture");bitmap.recycle();
                List<Row> photos=Arrays.asList(Travel.photo(a.toByteArray(),1),Travel.photo(b.toByteArray(),2));
                for(String layout:new String[]{"画册","紧凑"}){
                    phase="exporter_"+(layout.equals("画册")?"album":"compact");e.configure("exporter","画册");
                    String id=e.start(Travel.ALBUM,photos,true,false,"");for(int i=0;i<30&&!findJob(e,id).is("state",Engine.REVIEW);i++)e.stepAll();
                    check(findJob(e,id).is("state",Engine.REVIEW),"review unavailable");e.chooseCover(id,2);
                    Row old=findJob(e,id);long term=old.n("term"),revision=old.n("v");
                    if(layout.equals("紧凑")){
                        e.configure("exporter",layout);check(findJob(e,id).n("v")>revision&&findJob(e,id).n("cover")==2,"switch did not fence revision");
                        boolean denied=false;try{e.confirmReview(id,term,revision,e.viewId);}catch(IOException expected){denied=true;}
                        check(denied&&writes(e,id)==0,"stale confirmation wrote");
                    }
                    Row current=findJob(e,id);e.confirmReview(id,current.n("term"),current.n("v"),e.viewId);
                    for(int i=0;i<30&&!findJob(e,id).is("state",Engine.DONE);i++)e.stepAll();
                    check(findJob(e,id).is("state",Engine.DONE)&&writes(e,id)==1,"export count");
                    String html=new String(e.result(id),StandardCharsets.UTF_8);int start=html.indexOf("<img "),end=html.indexOf('>',start);
                    check(start>=0&&end>start&&html.substring(start,end).contains("base64,"+Row.b64(b.toByteArray())+"\"")&&html.contains(layout.equals("画册")?"<figure>":"<div>"),"export readback");
                    Bundle proof=new Bundle();proof.putString("exporter",layout+" version=1.0.0 interface=1 writes=1 second=true");sendStatus(0,proof);
                }
                phase="exporter_reopen";File root=new File(getTargetContext().getFilesDir(),"exporter-reopen");check(root.mkdir(),"fixture directory unavailable");
                String reopenedId;long oldRevision,newRevision;
                try(Engine first=new Engine(root.toPath(),"isolated-reopen","isolated-test-password".toCharArray(),Engine.PHONE,true)){
                    reopenedId=first.start(Travel.ALBUM,photos,true,false,"");for(int i=0;i<30&&!findJob(first,reopenedId).is("state",Engine.REVIEW);i++)first.stepAll();
                    first.chooseCover(reopenedId,2);oldRevision=findJob(first,reopenedId).n("v");first.configure("exporter","紧凑");newRevision=findJob(first,reopenedId).n("v");
                    check(newRevision>oldRevision&&writes(first,reopenedId)==0,"revision not changed");
                }
                try(Engine reopened=new Engine(root.toPath(),"isolated-reopen","isolated-test-password".toCharArray(),Engine.PHONE,false)){
                    Row current=findJob(reopened,reopenedId);check(current.n("v")==newRevision&&current.n("cover")==2&&reopened.setting("exporter").equals("紧凑"),"revision lost on reopen");
                    boolean stale=false;try{reopened.confirmReview(reopenedId,current.n("term"),oldRevision,reopened.viewId);}catch(IOException expected){stale=true;}
                    check(stale&&writes(reopened,reopenedId)==0,"reopened stale action wrote");
                    reopened.confirmReview(reopenedId,current.n("term"),newRevision,reopened.viewId);
                    for(int i=0;i<30&&!findJob(reopened,reopenedId).is("state",Engine.DONE);i++)reopened.stepAll();
                    String html=new String(reopened.result(reopenedId),StandardCharsets.UTF_8);
                    check(writes(reopened,reopenedId)==1&&html.contains("<div>")&&html.contains("base64,"+Row.b64(b.toByteArray())+"\""),"reopened result mismatch");
                }
                signal("EXPORTER_REVISION_REOPEN_PASS");
                phase="exporter_revocation";String id=e.start(Travel.ALBUM,photos,true,false,"");for(int i=0;i<30&&!findJob(e,id).is("state",Engine.REVIEW);i++)e.stepAll();
                Row old=findJob(e,id);e.configure("mode","禁止");boolean denied=false;try{e.confirmReview(id,old.n("term"),old.n("v"),e.viewId);}catch(IOException expected){denied=true;}
                check(denied&&writes(e,id)==0,"revoked action wrote");result.putString("result","EXPORTER_BINDING_PASS");finish(0,result);return;
            }
            if("localgate".equals(mode)){
                Desk d=(Desk)desk.get(activity);Engine e=d.e;clickButton("任务");clickButton("选中");clickButton("相册");
                clickNsh("选择第 2 张封面");waitFor(()->findJob(e,syntheticReview).n("cover")==2);
                waitFor(()->{try{return safeReviewButton(d,syntheticReview)!=null;}catch(AssertionError ignored){return false;}});
                Row held=findJob(e,syntheticReview);long term=held.n("term"),revision=held.n("v");String view=e.viewId;
                byte[] cover=e.coverImage(syntheticReview);long end=System.currentTimeMillis()+8000;ReviewGate gate=new ReviewGate(round,end);int[] clicks={0};
                signal("LOCAL_GATE_READY");
                if("revoke".equals(scenario)||"switch".equals(scenario)){
                    Thread t=new Thread(()->{try{Thread.sleep(500);if("revoke".equals(scenario))e.configure("mode","禁止");else d.c.focus="";signal("LOCAL_GATE_CHANGED");}catch(Exception ex){signal("LOCAL_GATE_CHANGE_FAILED");}});t.start();
                }
                String token=null;try{token=awaitPipe("release",end);}catch(TimeoutException expected){}
                boolean applied=releaseReview(d,syntheticReview,term,revision,view,"",true,gate,token,clicks);
                if("ok".equals(scenario)){
                    check(applied&&clicks[0]==1,"valid release denied");
                    waitFor(()->findJob(e,syntheticReview).is("state",Engine.DONE));
                    String html=new String(e.result(syntheticReview),StandardCharsets.UTF_8);check(writes(e,syntheticReview)==1&&html.contains("base64,"+Row.b64(cover)+"\""),"result mismatch");
                    check(!releaseReview(d,syntheticReview,term,revision,view,"",true,gate,token,clicks)&&clicks[0]==1&&writes(e,syntheticReview)==1,"duplicate release wrote");
                    signal("LOCAL_GATE_WRITTEN");check(round.equals(awaitPipe("completion",System.currentTimeMillis()+10000)),"completion barrier denied");
                }else check(!applied&&clicks[0]==0&&writes(e,syntheticReview)==0,"invalid release wrote");
                Bundle b=new Bundle();b.putString("local_gate",scenario+" clicks="+clicks[0]+" writes="+writes(e,syntheticReview)+" readback="+(applied?"true":"not_applicable"));sendStatus(0,b);
                result.putString("result","LOCAL_GATE_PASS");finish(0,result);return;
            }
            phase="pair_controls";runOnMainSync(()->click(activity.getWindow().getDecorView(),"设备"));
            waitFor(()->{for(View v:views(activity.getWindow().getDecorView(),Button.class))if("配对".contentEquals(((Button)v).getText())&&v.isShown())return true;return false;});
            runOnMainSync(()->click(activity.getWindow().getDecorView(),"配对"));
            waitFor(()->dialog()!=null);AlertDialog input=dialog();
            List<View> fields=views(input.getWindow().getDecorView(),EditText.class);check(fields.size()==2,"pair fields");
            Future<String> received=pool.submit(()->{try(BufferedReader in=new BufferedReader(new InputStreamReader(new FileInputStream(channel("code")),StandardCharsets.UTF_8))){return in.readLine();}});
            String value=received.get("cross".equals(mode)?150:30,TimeUnit.SECONDS);check(value!=null&&!value.isEmpty(),"empty test value");
            runOnMainSync(()->{EditText code=(EditText)fields.get(1);code.setText(value);check(value.contentEquals(code.getText()),"pair field readback");
                if("cross".equals(mode)){((EditText)fields.get(0)).setText("127.0.0.1");input.getButton(AlertDialog.BUTTON_POSITIVE).performClick();}
                else input.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();});
            if("cross".equals(mode)){
                waitFor(()->{AlertDialog d=dialog();return d!=null&&d.getButton(AlertDialog.BUTTON_POSITIVE)!=null&&"确认配对".contentEquals(d.getButton(AlertDialog.BUTTON_POSITIVE).getText());});
                AlertDialog actual=dialog();String[] shown={null};
                runOnMainSync(()->{TextView m=actual.findViewById(android.R.id.message);check(m!=null,"missing confirmation message");java.util.regex.Matcher match=java.util.regex.Pattern.compile("核对两端校验码\\s+([A-Za-z0-9_-]{9})").matcher(m.getText());check(match.find(),"missing local verification");shown[0]=match.group(1);});
                writePipe("sas",shown[0]);String verdict=readPipe("decision");
                runOnMainSync(()->actual.getButton("allow".equals(verdict)?AlertDialog.BUTTON_POSITIVE:AlertDialog.BUTTON_NEGATIVE).performClick());
                check("allow".equals(verdict),"verification rejected");
                waitFor(()->{Desk d=(Desk)desk.get(activity);return d!=null&&!d.e.setting("peer").isEmpty()&&!d.e.route().equals(Engine.OFF);});
                signal("ANDROID_PAIR_CONFIRMED");
                if(reverseOnly){Future<String> start=pool.submit(()->readPipe("start"));check("go".equals(start.get(150,TimeUnit.SECONDS)),"receiver not ready");directionDeadline=System.currentTimeMillis()+260000;reverseHandoff((Desk)desk.get(activity));}
                else {directionDeadline=System.currentTimeMillis()+260000;handoffs((Desk)desk.get(activity));}
                evidence("exit");result.putString("result",reverseOnly?"ANDROID_REVERSE_COMPLETE":forwardOnly?"ANDROID_FORWARD_COMPLETE":"ANDROID_CROSS_COMPLETE");finish(0,result);return;
            }
            // Exercise the exact approval dialog and rejection callback using a synthetic mismatch.
            String local=UUID.randomUUID().toString(),other=UUID.randomUUID().toString();check(!local.equals(other),"synthetic mismatch");
            Method approve=PawkoActivity.class.getDeclaredMethod("approve",String.class);approve.setAccessible(true);
            Future<Boolean> decision=pool.submit(()->(Boolean)approve.invoke(activity,"核对两端校验码 "+local));
            waitFor(()->{AlertDialog d=dialog();return d!=null&&d.getButton(AlertDialog.BUTTON_POSITIVE)!=null&&"确认配对".contentEquals(d.getButton(AlertDialog.BUTTON_POSITIVE).getText());});AlertDialog confirmation=dialog();
            runOnMainSync(()->{TextView message=confirmation.findViewById(android.R.id.message);check(message!=null&&message.getText().toString().equals("核对两端校验码 "+local),"local confirmation display");
                String displayed=message.getText().toString().substring("核对两端校验码 ".length());check(!displayed.equals(other),"unexpected match");confirmation.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();});
            check(!decision.get(10,TimeUnit.SECONDS),"mismatch accepted");result.putString("result","CROSS_CONTROL_PASS");
        }catch(Throwable e){result.putString("result","CROSS_CONTROL_FAIL_"+phase.toUpperCase()+" "+e.getClass().getSimpleName());}
        finally{evidence("exit");pool.shutdownNow();if(activity!=null)runOnMainSync(activity::finish);}
        finish(0,result);
    }
}
