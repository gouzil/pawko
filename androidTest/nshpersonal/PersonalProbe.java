package pawko.nshpersonal;

import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import com.longbridge.nsh.NshCacheOptions;
import com.longbridge.nsh.NshView;
import org.json.JSONObject;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

public final class PersonalProbe extends Instrumentation {
    static {System.loadLibrary("pawko_personal_probe");}
    private static native long nativeCall(int op,byte[] data);
    private final Object lock=new Object();
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private final AtomicReference<Gate> next=new AtomicReference<>();
    private final Map<String,Integer> values=new HashMap<>();
    private String user="",device="test-device",stage="start",error="",bounds="";
    private long session;
    private NshView view;private PersonalActivity activity;
    private static final class Gate {
        final boolean hold;final CountDownLatch arrived=new CountDownLatch(1),release=new CountDownLatch(1),done=new CountDownLatch(1);
        volatile long request;volatile boolean applied;
        Gate(boolean hold){this.hold=hold;}
    }
    private static void check(boolean ok,String why){if(!ok)throw new AssertionError(why);}
    private static long call(int op,JSONObject value){return nativeCall(op,value.toString().getBytes(StandardCharsets.UTF_8));}
    private JSONObject args() throws Exception {return new JSONObject().put("session",session);}
    private void identity(String name) throws Exception {
        synchronized(lock){user=name;session=call(0,new JSONObject().put("user",name).put("device",device));check(session>0,"session unavailable");}
    }
    private void grant() throws Exception {synchronized(lock){check(call(1,args())==1,"grant failed");}}
    private void revoke() throws Exception {synchronized(lock){check(call(3,args())==1,"revoke failed");}}
    private int value(String name){synchronized(lock){return values.getOrDefault(name,0);}}
    private long current(long sess,long request,String owner,String dev) throws Exception {
        return currentAction(sess,request,owner,dev,"fixture.write");
    }
    private long currentAction(long sess,long request,String owner,String dev,String action) throws Exception {
        return call(4,new JSONObject().put("session",sess).put("request",request).put("user",owner).put("device",dev).put("action",action));
    }
    private void show(){
        activity=(PersonalActivity)startActivitySync(new Intent(getTargetContext(),PersonalActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        PersonalActivity screen=activity;
        runOnMainSync(()->{
            view=new NshView(screen);view.setErrorListener(message->error=message);
            check(view.setGrantedCapabilities("{\"host\":[\"fixture.write\"]}"),"capability rejected");
            view.setLimits(16,512,1000,100,1000);view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
            view.handle("fixture.write",(ignored,reply)->{
                Gate g=next.getAndSet(null);
                if(g==null){reply.reject("not armed");return;}
                final long capturedSession;final String capturedUser;final long request;
                try{synchronized(lock){capturedSession=session;capturedUser=user;request=call(2,args());}}
                catch(Exception ex){reply.reject("denied");g.done.countDown();return;}
                g.request=request;g.arrived.countDown();
                worker.execute(()->{
                    try{
                        if(request!=0&&g.hold)g.release.await(10,TimeUnit.SECONDS);
                        synchronized(lock){
                            if(request!=0&&current(capturedSession,request,capturedUser,device)==1){
                                values.put(capturedUser,values.getOrDefault(capturedUser,0)+1);g.applied=true;reply.resolve(null);
                            } else reply.reject("denied");
                        }
                    }catch(Exception ex){reply.reject("denied");}
                    finally{g.done.countDown();}
                });
            });
            screen.setContentView(view);check(view.loadAssetBundle("personal"),"bundle load failed");
        });
    }
    private void closeView(){if(view!=null){NshView old=view;PersonalActivity screen=activity;runOnMainSync(()->{old.destroy();screen.finish();});view=null;}}
    private AccessibilityNodeInfo find(AccessibilityNodeInfo n,String text){
        if(n==null)return null;
        if(text.contentEquals(n.getText()==null?"":n.getText())||text.contentEquals(n.getContentDescription()==null?"":n.getContentDescription()))return n;
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo found=find(n.getChild(i),text);if(found!=null)return found;}return null;
    }
    private void describe(AccessibilityNodeInfo n,StringBuilder out){
        if(n==null)return;if(n.getText()!=null)out.append('[').append(n.getText()).append(']');
        if(n.getContentDescription()!=null)out.append('{').append(n.getContentDescription()).append('}');
        for(int i=0;i<n.getChildCount();i++)describe(n.getChild(i),out);
    }
    private void tap() throws Exception {
        AccessibilityNodeInfo node=null;for(int i=0;i<80&&node==null;i++){node=find(getUiAutomation().getRootInActiveWindow(),"Send test request");if(node==null)Thread.sleep(250);}
        check(node!=null,"request button missing");android.graphics.Rect b=new android.graphics.Rect();node.getBoundsInScreen(b);bounds=b.toString();
        if(!node.performAction(AccessibilityNodeInfo.ACTION_CLICK)){
            long t=SystemClock.uptimeMillis();sendPointerSync(MotionEvent.obtain(t,t,MotionEvent.ACTION_DOWN,b.centerX(),b.centerY(),0));
            sendPointerSync(MotionEvent.obtain(t,t+50,MotionEvent.ACTION_UP,b.centerX(),b.centerY(),0));
        }
    }
    private Gate request(boolean hold) throws Exception {stage="request hold="+hold+" user="+user;Gate g=new Gate(hold);check(next.compareAndSet(null,g),"gate already armed");tap();check(g.arrived.await(10,TimeUnit.SECONDS),"host call not received");return g;}
    private void done(Gate g) throws Exception {check(g.done.await(10,TimeUnit.SECONDS),"host call did not complete");Thread.sleep(200);}
    @Override public void onCreate(Bundle args){super.onCreate(args);start();}
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            identity("user-a");grant();show();
            Gate normal=request(false);done(normal);check(normal.applied&&value("user-a")==1,"authorized request failed");
            Gate old=request(true);check(old.request>0,"in-flight not authorized");long oldSession=session;
            check(current(oldSession,old.request,"user-a","other-device")==0,"wrong device accepted");
            check(current(oldSession,old.request,"other-user",device)==0,"wrong user accepted");
            check(currentAction(oldSession,old.request,"user-a",device,"other.action")==0,"wrong action accepted");
            revoke();old.release.countDown();done(old);check(!old.applied&&value("user-a")==1,"revoked request applied");
            Gate denied=request(false);done(denied);check(!denied.applied&&denied.request==0&&value("user-a")==1,"new revoked request applied");
            grant();check(current(oldSession,old.request,"user-a",device)==0,"regrant revived old request");
            Gate again=request(false);done(again);check(again.applied&&value("user-a")==2,"regrant did not permit new request");
            Gate switching=request(true);check(switching.request>0,"switch request missing");
            NshView oldView=view;closeView();identity("user-b");show();
            check(!oldView.send("stale",null),"old view accepted event");
            switching.release.countDown();done(switching);check(!switching.applied&&value("user-a")==2&&value("user-b")==0,"old identity request applied");
            Gate deniedB=request(false);done(deniedB);check(!deniedB.applied&&deniedB.request==0,"new identity inherited grant");
            grant();Gate allowedB=request(false);done(allowedB);check(allowedB.applied&&value("user-b")==1&&value("user-a")==2,"new identity request failed");
            out.putString("evidence","A grant:1; queued revoke:0; new revoked:0; regrant old:0, new:1; switch old:0; B default:0, grant:1; wrong user/device/action:0; old view send:false");
            out.putString("result","PERSONAL_POLICY_PASS");
        }catch(Throwable ex){StringBuilder tree=new StringBuilder();describe(getUiAutomation().getRootInActiveWindow(),tree);out.putString("result","PERSONAL_POLICY_FAIL "+stage+" "+ex+" error="+error+" bounds="+bounds+" tree="+tree);}
        finally{closeView();worker.shutdownNow();}
        finish(0,out);
    }
}
