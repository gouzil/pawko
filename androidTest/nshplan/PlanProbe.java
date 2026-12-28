package pawko.nshplan;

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
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.atomic.AtomicReference;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Isolated import/host test; no personal-app activation framework or production trust. */
public final class PlanProbe extends Instrumentation {
    private static final String ID="com.example.pawko.planexperiment";
    private static final String H1="21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8";
    private static final String H2="e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156";
    private static final String ROOT="dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca";
    private String stage,first64,second64,root64;
    private PlanActivity activity;private NshView view;
    private final AtomicReference<String> error=new AtomicReference<>();
    private static void check(boolean value,String message){if(!value)throw new AssertionError(message);}
    private static String hash(byte[] bytes) throws Exception {
        byte[] digest=MessageDigest.getInstance("SHA-256").digest(bytes);StringBuilder b=new StringBuilder();
        for(byte n:digest)b.append(String.format("%02x",n&255));return b.toString();
    }
    private static boolean keys(JSONObject obj,String... expected){
        Set<String> actual=new HashSet<>();obj.keys().forEachRemaining(actual::add);
        return actual.equals(new HashSet<>(Arrays.asList(expected)));
    }
    private static boolean allowed(JSONObject cap){
        try{
            if(!keys(cap,"clipboard","fs","network","openUrl","picker","process","statusBar"))return false;
            if(cap.getBoolean("clipboard")||cap.getBoolean("openUrl")||cap.getBoolean("picker")||cap.getBoolean("statusBar"))return false;
            JSONObject fs=cap.getJSONObject("fs"),net=cap.getJSONObject("network"),process=cap.getJSONObject("process");
            return keys(fs,"read","write")&&fs.getJSONArray("read").length()==0&&fs.getJSONArray("write").length()==0&&
                keys(net,"hosts","http")&&net.getJSONArray("hosts").length()==0&&net.getJSONArray("http").length()==0&&
                keys(process,"env","execute","exit")&&process.getJSONArray("env").length()==0&&process.getJSONArray("execute").length()==0&&!process.getBoolean("exit");
        }catch(Exception ex){return false;}
    }
    private static JSONObject header(byte[] bytes,int build) throws Exception {
        check(bytes.length>=12,"short header");int n=ByteBuffer.wrap(bytes,8,4).order(ByteOrder.LITTLE_ENDIAN).getInt();
        check(n>0&&n<=65536&&n<=bytes.length-12,"invalid header length");
        JSONObject header=new JSONObject(new String(bytes,12,n,StandardCharsets.UTF_8));JSONObject app=header.getJSONObject("app");
        check(ID.equals(app.getString("id"))&&"1.0.0".equals(app.getString("version"))&&app.getInt("build")==build,"app metadata mismatch");
        check("0.11.1".equals(header.getString("minRuntime")),"runtime mismatch");
        check(allowed(header.getJSONObject("capabilities")),"capabilities exceed ceiling");return header;
    }
    private File importPackage(NshTrust trust,File folder,byte[] bytes,int build) throws Exception {
        check(hash(bytes).equals(build==1?H1:H2),"package digest mismatch");JSONObject hdr=header(bytes,build);
        JSONObject extra=new JSONObject(hdr.getJSONObject("capabilities").toString());extra.put("host",new JSONArray().put("fixture.write"));
        check(!allowed(extra),"extra host capability accepted");
        JSONObject network=new JSONObject(hdr.getJSONObject("capabilities").toString());network.getJSONObject("network").put("hosts",new JSONArray().put("example.invalid"));
        check(!allowed(network),"extra network capability accepted");
        check(folder.isDirectory()||folder.mkdirs(),"cache unavailable");
        File temp=new File(folder,"candidate.tmp"),cached=new File(folder,"build-"+build+".nshpkg");
        check(!temp.exists()&&!cached.exists(),"cache is not fresh");Files.write(temp.toPath(),bytes);
        try(NshPackage pkg=trust.openPackage(temp)){
            check(ID.equals(pkg.appId)&&"1.0.0".equals(pkg.version)&&pkg.build==build,"verified metadata mismatch");
        }
        Files.move(temp.toPath(),cached.toPath(),StandardCopyOption.ATOMIC_MOVE);
        check(hash(Files.readAllBytes(cached.toPath())).equals(build==1?H1:H2),"cache digest mismatch");return cached;
    }
    private AccessibilityNodeInfo find(AccessibilityNodeInfo n,String label){
        if(n==null)return null;
        if(label.contentEquals(n.getText()==null?"":n.getText())||label.contentEquals(n.getContentDescription()==null?"":n.getContentDescription()))return n;
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo v=find(n.getChild(i),label);if(v!=null)return v;}return null;
    }
    private void describe(AccessibilityNodeInfo n,StringBuilder b){
        if(n==null)return;if(n.getText()!=null)b.append('[').append(n.getText()).append(']');
        if(n.getContentDescription()!=null)b.append('{').append(n.getContentDescription()).append('}');
        for(int i=0;i<n.getChildCount();i++)describe(n.getChild(i),b);
    }
    private String tree(){StringBuilder b=new StringBuilder();describe(getUiAutomation().getRootInActiveWindow(),b);return b.toString();}
    private AccessibilityNodeInfo await(String label) throws Exception {
        AccessibilityNodeInfo found=null;for(int i=0;i<80&&found==null;i++){found=find(getUiAutomation().getRootInActiveWindow(),label);if(found==null)Thread.sleep(250);}
        check(found!=null,"missing "+label+" tree="+tree()+" error="+error.get());return found;
    }
    private void drag(String label,int deltaDp) throws Exception {
        AccessibilityNodeInfo n=await(label);android.graphics.Rect b=new android.graphics.Rect();n.getBoundsInScreen(b);
        check(b.width()>0&&b.height()>0,"invalid slider bounds");int from=b.centerX(),to=from+Math.round(deltaDp*getTargetContext().getResources().getDisplayMetrics().density),y=b.centerY();
        long t=SystemClock.uptimeMillis();sendPointerSync(MotionEvent.obtain(t,t,MotionEvent.ACTION_DOWN,from,y,0));
        for(int i=1;i<=10;i++){Thread.sleep(30);sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_MOVE,from+(to-from)*i/10,y,0));}
        sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_UP,to,y,0));Thread.sleep(600);
    }
    private int[] amounts(){
        String text=tree();int[] values=new int[3];String[] names={"Alice ","Bob ","Child "};
        for(int i=0;i<3;i++){Matcher m=Pattern.compile(Pattern.quote("["+names[i])+"([0-9]+)\\.([0-9]{2})\\]").matcher(text);if(!m.find())return null;values[i]=Integer.parseInt(m.group(1))*100+Integer.parseInt(m.group(2));}return values;
    }
    private int[] waitAmounts() throws Exception {
        int[] a=null;for(int i=0;i<80&&a==null;i++){a=amounts();if(a==null)Thread.sleep(250);}
        check(a!=null,"amounts missing tree="+tree()+" error="+error.get());check(a[0]+a[1]+a[2]==30000,"total mismatch");return a;
    }
    private void show(NshTrust trust,File cached,File storage,int build,Bundle out,String key) throws Exception {
        byte[] bytes=Files.readAllBytes(cached.toPath());check(hash(bytes).equals(build==1?H1:H2),"cached file changed");header(bytes,build);
        long start=SystemClock.elapsedRealtime();NshPackage pkg=trust.openPackage(cached);out.putLong(key+"_verify_ms",SystemClock.elapsedRealtime()-start);
        check(ID.equals(pkg.appId)&&"1.0.0".equals(pkg.version)&&pkg.build==build,"verified app mismatch");
        check(storage.isDirectory()||storage.mkdirs(),"storage unavailable");
        activity=(PlanActivity)startActivitySync(new Intent(getTargetContext(),PlanActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));PlanActivity screen=activity;
        long begin=SystemClock.elapsedRealtime();runOnMainSync(()->{
            view=new NshView(screen);view.setErrorListener(error::set);check(view.setGrantedCapabilities("{}"),"permissions invalid");
            view.setLimits(16,512,1000,100,1000);view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
            view.setStorageDirectory(storage);screen.setContentView(view);view.runPackage(pkg);
        });
        await("Ready");await(build==1?"Travel Split":"Travel Split (Child Pays Half Adult)");out.putLong(key+"_frame_ms",SystemClock.elapsedRealtime()-begin);
    }
    private void closeView(){if(view!=null){runOnMainSync(()->{view.destroy();activity.finish();});view=null;}}
    @Override public void onCreate(Bundle args){super.onCreate(args);stage=args.getString("stage","");first64=args.getString("first","");second64=args.getString("second","");root64=args.getString("root","");start();}
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            File base=getTargetContext().getFilesDir(),userA=new File(base,"plan-user-a"),userB=new File(base,"plan-user-b");
            File trustA=new File(userA,"trust"),trustB=new File(userB,"trust"),cacheA=new File(userA,"cache"),cacheB=new File(userB,"cache");
            byte[] root;
            if("reopen".equals(stage)){
                check(root64.isEmpty()&&first64.isEmpty()&&second64.isEmpty(),"unexpected restart input");
                root=Files.readAllBytes(new File(userA,"root.pub").toPath());
            }else root=android.util.Base64.decode(root64,android.util.Base64.DEFAULT);
            check(ROOT.equals(hash(root)),"root mismatch");String rootText=new String(root,StandardCharsets.UTF_8);
            try(NshTrust a=new NshTrust(trustA)){
                check(a.addRoot(rootText),"test root rejected");
                if("import".equals(stage)){
                    byte[] first=android.util.Base64.decode(first64,android.util.Base64.DEFAULT),second=android.util.Base64.decode(second64,android.util.Base64.DEFAULT);
                    File one=importPackage(a,cacheA,first,1);Files.write(new File(userA,"root.pub").toPath(),root);show(a,one,new File(userA,"storage"),1,out,"build1");
                    check(Arrays.equals(waitAmounts(),new int[]{10000,10000,10000}),"build 1 default mismatch");out.putString("initial",Arrays.toString(waitAmounts()));
                    String[] labels={"Alice weight","Bob weight","Child weight"};int[] delta={-150,-150,-80};
                    for(int i=0;i<labels.length;i++){int[] before=waitAmounts();drag(labels[i],delta[i]);int[] after=waitAmounts();check(!Arrays.equals(before,after),"drag unchanged "+labels[i]);out.putString("drag_"+labels[i],Arrays.toString(after));}
                    int[] actual=waitAmounts();getTargetContext().getSharedPreferences("plan-test-expectation",0).edit().putInt("a",actual[0]).putInt("b",actual[1]).putInt("c",actual[2]).commit();
                    Thread.sleep(1500);closeView();
                    File two=importPackage(a,cacheA,second,2);show(a,two,new File(userA,"storage"),2,out,"build2");
                    check(Arrays.equals(actual,waitAmounts()),"upgrade lost changed values");out.putString("upgraded",Arrays.toString(waitAmounts()));closeView();
                    try(NshTrust b=new NshTrust(trustB)){
                        check(b.addRoot(rootText),"second test root rejected");File fresh=importPackage(b,cacheB,second,2);
                        Files.write(new File(userB,"root.pub").toPath(),root);
                        show(b,fresh,new File(userB,"storage"),2,out,"fresh_user");
                        check(Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"fresh user default mismatch");out.putString("fresh",Arrays.toString(waitAmounts()));closeView();
                    }
                }else if("reopen".equals(stage)){
                    android.content.SharedPreferences p=getTargetContext().getSharedPreferences("plan-test-expectation",0);
                    int[] expected={p.getInt("a",-1),p.getInt("b",-1),p.getInt("c",-1)};
                    show(a,new File(cacheA,"build-2.nshpkg"),new File(userA,"storage"),2,out,"reopen");
                    check(Arrays.equals(expected,waitAmounts()),"process reopen lost actual changed inputs");out.putString("reopened",Arrays.toString(waitAmounts()));closeView();
                    try(NshTrust b=new NshTrust(trustB)){
                        byte[] userBRoot=Files.readAllBytes(new File(userB,"root.pub").toPath());
                        check(ROOT.equals(hash(userBRoot)),"second cached root mismatch");
                        check(b.addRoot(new String(userBRoot,StandardCharsets.UTF_8)),"second root rejected");show(b,new File(cacheB,"build-2.nshpkg"),new File(userB,"storage"),2,out,"fresh_reopen");
                        check(Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"fresh user state changed");closeView();
                    }
                }else throw new AssertionError("unknown stage");
                out.putString("result","PLAN_"+stage.toUpperCase()+"_PASS");
            }
        }catch(Throwable ex){out.putString("result","PLAN_"+stage.toUpperCase()+"_FAIL "+ex);}
        finally{closeView();}
        finish(0,out);
    }
}
