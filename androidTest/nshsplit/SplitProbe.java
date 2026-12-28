package pawko.nshsplit;

import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import com.longbridge.nsh.NshCacheOptions;
import com.longbridge.nsh.NshPackage;
import com.longbridge.nsh.NshTrust;
import com.longbridge.nsh.NshView;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.concurrent.atomic.AtomicReference;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class SplitProbe extends Instrumentation {
    private String phase,gestureInfo="";
    protected String storageName="split-storage",expectedTotal="Total 310.00";
    private NshView view;
    private SplitActivity activity;
    private final AtomicReference<String> error=new AtomicReference<>();
    private static void check(boolean value,String why){if(!value)throw new AssertionError(why);}
    private AccessibilityNodeInfo find(AccessibilityNodeInfo n,String text){
        if(n==null)return null;
        if(text.contentEquals(n.getText()==null?"":n.getText())||text.contentEquals(n.getContentDescription()==null?"":n.getContentDescription()))return n;
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo found=find(n.getChild(i),text);if(found!=null)return found;}
        return null;
    }
    private void describe(AccessibilityNodeInfo n,StringBuilder b){
        if(n==null)return;
        if(n.getText()!=null)b.append('[').append(n.getText()).append(']');
        if(n.getContentDescription()!=null)b.append('{').append(n.getContentDescription()).append('}');
        for(int i=0;i<n.getChildCount();i++)describe(n.getChild(i),b);
    }
    private String tree(){StringBuilder b=new StringBuilder();describe(getUiAutomation().getRootInActiveWindow(),b);return b.toString();}
    protected AccessibilityNodeInfo await(String label) throws Exception {
        AccessibilityNodeInfo n=null;
        for(int i=0;i<80&&n==null;i++){n=find(getUiAutomation().getRootInActiveWindow(),label);if(n==null)Thread.sleep(250);}
        check(n!=null,"missing "+label+" tree="+tree()+" error="+error.get());return n;
    }
    protected void gesture(String label,boolean drag) throws Exception {
        AccessibilityNodeInfo n=await(label);android.graphics.Rect b=new android.graphics.Rect();n.getBoundsInScreen(b);
        check(b.width()>0&&b.height()>0,"empty bounds "+label+" "+b);
        gestureInfo="bounds="+b+" class="+n.getClassName()+" range="+n.getRangeInfo()+" actions="+n.getActionList();
        int from=b.centerX(),to=drag?from+Math.round(160*getTargetContext().getResources().getDisplayMetrics().density):from,y=b.centerY();
        long t=SystemClock.uptimeMillis();sendPointerSync(MotionEvent.obtain(t,t,MotionEvent.ACTION_DOWN,from,y,0));
        if(drag)for(int i=1;i<=10;i++){Thread.sleep(30);sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_MOVE,from+(to-from)*i/10,y,0));}
        sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_UP,to,y,0));Thread.sleep(600);
    }
    private int[] amounts(){
        String text=tree();int[] values=new int[3];String[] labels={"Adult A ","Adult B ","Child "};
        for(int i=0;i<3;i++){
            Matcher m=Pattern.compile(Pattern.quote("["+labels[i])+"([0-9]+)\\.([0-9]{2})\\]").matcher(text);
            if(!m.find())return null;values[i]=Integer.parseInt(m.group(1))*100+Integer.parseInt(m.group(2));
        }
        return values;
    }
    protected int[] waitAmounts() throws Exception {
        int[] values=null;for(int i=0;i<80&&values==null;i++){values=amounts();if(values==null)Thread.sleep(250);}
        check(values!=null,"no amounts "+tree()+" error="+error.get());return values;
    }
    private String measured() throws Exception {int[] a=waitAmounts();check(a[0]+a[1]+a[2]==30000||a[0]+a[1]+a[2]==31000,"sum wrong");return java.util.Arrays.toString(a);}
    private void show(NshTrust trust,File pkg,Bundle out,String key) throws Exception {
        long start=SystemClock.elapsedRealtime();NshPackage verified=trust.openPackage(pkg);
        out.putLong(key+"_verify_ms",SystemClock.elapsedRealtime()-start);
        check("com.example.pawko.splitfixture".equals(verified.appId),"wrong app");
        check(verified.build==1,"wrong first build");
        activity=(SplitActivity)startActivitySync(new Intent(getTargetContext(),SplitActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        SplitActivity screen=activity;long begin=SystemClock.elapsedRealtime();
        runOnMainSync(()->{
            view=new NshView(screen);view.setErrorListener(error::set);
            check(view.setGrantedCapabilities("{}"),"permission configuration rejected");
            view.setLimits(16,512,1000,100,1000);
            view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
            File storage=new File(getTargetContext().getFilesDir(),storageName);
            check(storage.isDirectory()||storage.mkdirs(),"storage unavailable");
            view.setStorageDirectory(storage);screen.setContentView(view);view.runPackage(verified);
        });
        await("Total 300.00");out.putLong(key+"_frame_ms",SystemClock.elapsedRealtime()-begin);
    }
    protected void closeView(){if(view!=null){runOnMainSync(()->{view.destroy();activity.finish();});view=null;}}
    @Override public void onCreate(Bundle args){super.onCreate(args);phase=args.getString("phase","first");start();}
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            File[] packages={new File(getTargetContext().getCacheDir(),"1.nshpkg"),new File(getTargetContext().getCacheDir(),"2.nshpkg")};
            for(int i=0;i<2;i++)try(java.io.InputStream in=getTargetContext().getAssets().open((i+1)+".nshpkg")){Files.copy(in,packages[i].toPath(),StandardCopyOption.REPLACE_EXISTING);}
            String root;try(java.io.InputStream in=getTargetContext().getAssets().open("root.pub")){root=new String(in.readAllBytes(),java.nio.charset.StandardCharsets.UTF_8);}
            try(NshTrust trust=new NshTrust(new File(getTargetContext().getFilesDir(),"split-trust"))){
                check(trust.addRoot(root),"test root rejected");
                if("first".equals(phase)){
                    show(trust,packages[0],out,"build1");out.putString("initial",measured());
                    check(java.util.Arrays.equals(waitAmounts(),new int[]{10000,10000,10000}),"initial weights");
                    for(String label:new String[]{"Adult A weight","Adult B weight","Child weight"}){
                        String before=measured();gesture(label,true);String after=measured();
                        check(!before.equals(after),"drag unchanged "+label+" "+gestureInfo+" tree="+tree());out.putString("drag_"+label,after);
                    }
                    out.putString("before_reset",measured());gesture("Reset half shares",false);out.putString("after_reset",measured());
                    check(java.util.Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"reset incorrect");
                    gesture("Add ten",false);await("Total 310.00");
                    check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"add ten incorrect");
                    out.putString("saved",measured());Thread.sleep(1500);closeView();
                    // Same view storage, newer signed package, no desktop service.
                    showWithoutInitialTotal(trust,packages[1],out,"build2");
                    await("Total 310.00");check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"upgrade storage lost");
                    out.putString("upgrade",measured());closeView();
                    try(NshPackage old=trust.openPackage(packages[0])){throw new AssertionError("older build accepted");}
                    catch(NshPackage.RefusedException expected){out.putString("rollback_refusal",expected.getMessage());}
                    showWithoutInitialTotal(trust,packages[1],out,"after_rollback_rejection");
                    check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"rollback refusal changed data");
                    out.putString("after_rollback",measured());closeView();
                }else if("isolation".equals(phase)){
                    showWithoutInitialTotal(trust,packages[1],out,"user_a");
                    check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"user A initial state");
                    NshView old=view;closeView();check(!old.send("stale",null),"old user A view accepted send");
                    storageName="split-storage-b";expectedTotal="Total 300.00";
                    try(NshTrust userB=new NshTrust(new File(getTargetContext().getFilesDir(),"split-trust-b"))){
                        check(userB.addRoot(root),"user B test root rejected");
                        showWithoutInitialTotal(userB,packages[1],out,"user_b");
                        check(java.util.Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"user B saw user A state");
                        gesture("Add ten",false);await("Total 310.00");gesture("Add ten",false);await("Total 320.00");
                        check(java.util.Arrays.equals(waitAmounts(),new int[]{12800,12800,6400}),"user B calculation");
                        Thread.sleep(1500);old=view;closeView();check(!old.send("stale",null),"old user B view accepted send");
                        storageName="split-storage";expectedTotal="Total 310.00";
                        showWithoutInitialTotal(trust,packages[1],out,"user_a_reopen");
                        check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"user A changed by B");closeView();
                        storageName="split-storage-b";expectedTotal="Total 320.00";
                        showWithoutInitialTotal(userB,packages[1],out,"user_b_reopen");
                        check(java.util.Arrays.equals(waitAmounts(),new int[]{12800,12800,6400}),"user B state not saved");closeView();
                        out.putString("identity_isolation","same process A 310=[124,124,62], B 320=[128,128,64], old view send rejected");
                    }
                }else{
                    try(NshPackage old=trust.openPackage(packages[0])){throw new AssertionError("older build accepted after restart");}
                    catch(NshPackage.RefusedException expected){out.putString("restart_rollback_refusal",expected.getMessage());}
                    showWithoutInitialTotal(trust,packages[1],out,"reopen");
                    await("Total 310.00");check(java.util.Arrays.equals(waitAmounts(),new int[]{12400,12400,6200}),"process restart storage lost");
                    out.putString("restart",measured());closeView();
                }
                out.putString("result","SPLIT_"+phase.toUpperCase()+"_PASS");
            }
        }catch(Throwable ex){out.putString("result","SPLIT_"+phase.toUpperCase()+"_FAIL "+ex);}
        finally{closeView();}
        finish(0,out);
    }
    protected void showWithoutInitialTotal(NshTrust trust,File pkg,Bundle out,String key) throws Exception {
        long start=SystemClock.elapsedRealtime();NshPackage verified=trust.openPackage(pkg);out.putLong(key+"_verify_ms",SystemClock.elapsedRealtime()-start);
        check("com.example.pawko.splitfixture".equals(verified.appId),"wrong app");
        check(verified.build==2,"wrong newer build");
        activity=(SplitActivity)startActivitySync(new Intent(getTargetContext(),SplitActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        SplitActivity screen=activity;long begin=SystemClock.elapsedRealtime();
        runOnMainSync(()->{view=new NshView(screen);view.setErrorListener(error::set);check(view.setGrantedCapabilities("{}"),"permission configuration rejected");
            view.setLimits(16,512,1000,100,1000);view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
            view.setStorageDirectory(new File(getTargetContext().getFilesDir(),storageName));screen.setContentView(view);view.runPackage(verified);});
        await("Fixture revision 2");await(expectedTotal);out.putLong(key+"_frame_ms",SystemClock.elapsedRealtime()-begin);
    }
}
