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

/** Test-only instrumentation; never included in the normal APK. */
public final class CrossProbe extends Instrumentation {
    private PawkoActivity activity;
    private String mode,expectedCover,phase="start";
    private Desk evidenceDesk;private String evidenceId;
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
        long end=System.currentTimeMillis()+300000;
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
    private Row findJob(Engine e,String id){return e.rows("job").stream().filter(j->j.is("id",id)).findFirst().orElse(null);}
    private long writes(Engine e,String id){return e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();}
    private void confirmDialog() throws Exception {waitFor(()->{AlertDialog d=dialog();return d!=null&&d.getButton(AlertDialog.BUTTON_POSITIVE)!=null&&"确认".contentEquals(d.getButton(AlertDialog.BUTTON_POSITIVE).getText());});AlertDialog d=dialog();runOnMainSync(()->d.getButton(AlertDialog.BUTTON_POSITIVE).performClick());}
    private void handoffs(Desk d) throws Exception {
        Engine e=d.e;String[] incoming={null};
        waitLong(()->{for(Row j:e.rows("job"))if(j.is("kind",Travel.ALBUM)&&j.is("state",Engine.WAIT)&&!j.is("exec",e.me)){incoming[0]=j.s("id");return true;}return false;});evidenceDesk=d;evidenceId=incoming[0];
        clickButton("任务");clickButton("接手");confirmDialog();String id=incoming[0];evidence("accepted");
        waitLong(()->{Row j=findJob(e,id);return j!=null&&j.is("exec",e.me)&&(j.is("state",Engine.REVIEW)||j.is("state",Engine.DONE)||writes(e,id)>0);});
        evidence("preconfirm");Row before=findJob(e,id);check(before.is("state",Engine.REVIEW)&&before.n("cover")==2&&writes(e,id)==0,"pre-confirm state or write violation");signal("ANDROID_PRECONFIRM_ZERO_WRITE");
        clickButton("选中");clickButton("相册");clickNsh("确认导出");
        waitLong(()->{Row j=findJob(e,id);return j!=null&&j.is("state",Engine.DONE);});
        evidence("afterconfirm");Row j=findJob(e,id);byte[] bytes=e.result(id),cover=e.coverImage(id);String html=new String(bytes,StandardCharsets.UTF_8);
        int start=html.indexOf("<img "),end=html.indexOf('>',start);
        check(j.n("cover")==2&&Vault.hash(cover).equals(expectedCover)&&writes(e,id)==1&&start>=0&&end>start&&html.substring(start,end).contains("base64,"+Row.b64(cover)+"\""),"remote readback mismatch");
        signal("ANDROID_REMOTE_WRITE_READBACK_OK");
        // A fresh local task uses the application's built-in synthetic numbered photos.
        clickButton("对话");clickButton("用示例副本");clickButton("本机相册");confirmDialog();
        String[] origin={null};waitLong(()->{for(Row row:e.rows("job"))if(!row.is("id",id)&&row.is("kind",Travel.ALBUM)&&row.is("state",Engine.REVIEW)&&row.is("exec",e.me)){origin[0]=row.s("id");return true;}return false;});
        clickButton("选中");clickButton("相册");clickNsh("选择第 2 张封面");
        waitLong(()->findJob(e,origin[0]).n("cover")==2);check(findJob(e,origin[0]).n("count")==2,"two-image picker unavailable");
        check(Vault.hash(e.coverImage(origin[0])).equals(expectedCover),"source synthetic second mismatch");signal("ANDROID_ORIGIN_COVER_MATCH");clickButton("相册");
        clickButton("交接");confirmDialog();waitLong(()->findJob(e,origin[0]).is("state",Engine.WAIT));
        Row offered=findJob(e,origin[0]);long priorTerm=offered.n("term");boolean hadOffer=!offered.s("offer").isEmpty();check(hadOffer,"missing offer");signal("ANDROID_HANDOFF_PENDING");
        waitLong(()->{Row row=findJob(e,origin[0]);return row!=null&&row.is("exec",e.setting("peer"))&&row.n("term")==priorTerm+1&&!e.status(row).contains("原端已封存");});signal("ANDROID_TRANSFER_SUMMARY_OBSERVED");
        waitLong(()->{Row row=findJob(e,origin[0]);return row!=null&&row.is("state",Engine.DONE)&&!row.is("exec",e.me);});
        check(writes(e,origin[0])==0,"origin wrote output");signal("ANDROID_REMOTE_COMPLETION_ZERO_WRITE");
    }
    @Override public void onCreate(Bundle args){super.onCreate(args);mode=args.getString("mode","selftest");expectedCover=args.getString("expected_cover","");start();}
    @Override public void onStart(){
        Bundle result=new Bundle();ExecutorService pool=Executors.newSingleThreadExecutor();
        try{
            activity=(PawkoActivity)startActivitySync(new Intent(getTargetContext(),PawkoActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            runOnMainSync(()->{List<View> edits=views(activity.getWindow().getDecorView(),EditText.class);check(edits.size()==2,"login fields");
                ((EditText)edits.get(0)).setText("isolated-mac");((EditText)edits.get(1)).setText(UUID.randomUUID().toString());
                click(activity.getWindow().getDecorView(),"创建本地身份");});
            Field desk=PawkoActivity.class.getDeclaredField("desk");desk.setAccessible(true);waitFor(()->desk.get(activity)!=null);
            if(!"cross".equals(mode)){
                phase="synthetic_review";Engine test=((Desk)desk.get(activity)).e;
                android.graphics.Bitmap bitmap=android.graphics.Bitmap.createBitmap(2,2,android.graphics.Bitmap.Config.ARGB_8888);
                bitmap.eraseColor(android.graphics.Color.RED);java.io.ByteArrayOutputStream first=new java.io.ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,first),"fixture first");
                bitmap.eraseColor(android.graphics.Color.BLUE);java.io.ByteArrayOutputStream second=new java.io.ByteArrayOutputStream();check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,second),"fixture second");bitmap.recycle();
                java.util.List<Row> copies=Arrays.asList(Travel.photo(first.toByteArray(),1),Travel.photo(second.toByteArray(),2));String expected=Vault.hash(second.toByteArray());
                String review=test.start(Travel.ALBUM,copies,true,false,"");
                for(int i=0;i<30&&!findJob(test,review).is("state",Engine.REVIEW);i++)test.stepAll();
                check(findJob(test,review).is("state",Engine.REVIEW),"synthetic review unavailable");
                long beforeWrites=writes(test,review);String noReceipt=ReadEvidence.snapshot(test,review,"preconfirm",expected);
                check(beforeWrites==0&&noReceipt.contains("state=review writes=0")&&noReceipt.contains("receipt=unknown")&&writes(test,review)==beforeWrites,"review evidence changed task");
                phase="synthetic_done";String earlyId=test.start(Travel.ALBUM,copies,false,false,"");
                for(int i=0;i<30&&!findJob(test,earlyId).is("state",Engine.DONE);i++)test.stepAll();
                check(findJob(test,earlyId).is("state",Engine.DONE),"synthetic completion unavailable");
                long beforeEarly=writes(test,earlyId);String early=ReadEvidence.snapshot(test,earlyId,"exit",expected);
                check(beforeEarly==1&&early.contains("state=done writes=1")&&early.contains("readback=true")&&early.contains("second=false")&&writes(test,earlyId)==beforeEarly,"early evidence changed task");
                phase="synthetic_unknown";String timeout=ReadEvidence.snapshot(test,"missing-synthetic-task","exit",expected);
                check(timeout.contains("state=unknown writes=unknown")&&timeout.contains("receipt=unknown"),"timeout evidence");
                Bundle proof=new Bundle();proof.putString("review_fixture",noReceipt);proof.putString("early_fixture",early);proof.putString("timeout_fixture",timeout);proof.putString("stage","EVIDENCE_SELFTEST_PASS");sendStatus(0,proof);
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
                handoffs((Desk)desk.get(activity));result.putString("result","ANDROID_CROSS_COMPLETE");finish(0,result);return;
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
