package pawko.nshservice;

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
public final class SignedPlanProbe extends Instrumentation {
    private static final String ID="com.example.pawko.planexperiment";
    private String H1="4ba0e64c1625cc6c587ee264ac82b85705a0e8348ef826608f0a250e5ec5c358";
    private String H2="9968b257f98b9bfe0ca8617cdeeca3fbde4aaed465ad432767fe818cfc4f8be5";
    private String ROOT="abd0d42bb65009b35929f5fea98aca18c17725914005a6a74bd2f79dc625f16f";
    private String stage,first64,second64,root64,fixture;private boolean delayHost;private String[] names={"Alice","Bob","Child"};private String thirdId="child";
    private volatile JSONObject lastRequest,lastResponse,lastOpenResponse;private final java.util.concurrent.atomic.AtomicInteger updateCalls=new java.util.concurrent.atomic.AtomicInteger();
    private PlanActivity activity;private NshView view;
    private final java.util.concurrent.ExecutorService host=java.util.concurrent.Executors.newSingleThreadExecutor();
    private final java.util.concurrent.atomic.AtomicInteger hostCalls=new java.util.concurrent.atomic.AtomicInteger();
    private final Object authorityLock=new Object();private long generation;private boolean active;
    private static final class Gate {final java.util.concurrent.CountDownLatch arrived=new java.util.concurrent.CountDownLatch(1),release=new java.util.concurrent.CountDownLatch(1),done=new java.util.concurrent.CountDownLatch(1);volatile boolean denied;volatile JSONObject request;}
    private final java.util.concurrent.atomic.AtomicReference<Gate> nextGate=new java.util.concurrent.atomic.AtomicReference<>();
    private JSONObject hostOp(int op,JSONObject input)throws Exception{synchronized(authorityLock){return ServiceProbe.invoke(op,input);}}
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
            if(!keys(cap,"clipboard","fs","network","openUrl","picker","process","statusBar","host"))return false;
            JSONArray h=cap.getJSONArray("host");if(h.length()!=2||!"pawko.split.open".equals(h.getString(0))||!"pawko.split.update".equals(h.getString(1)))return false;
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
        JSONObject extra=new JSONObject(hdr.getJSONObject("capabilities").toString());extra.put("host",new JSONArray().put("pawko.split.open").put("pawko.split.update").put("fixture.write"));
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
    private void drag(String label,int deltaDp) throws Exception {drag(label,deltaDp,600);}
    private void drag(String label,int deltaDp,int settle) throws Exception {
        AccessibilityNodeInfo n=await(label);android.graphics.Rect b=new android.graphics.Rect();n.getBoundsInScreen(b);
        check(b.width()>0&&b.height()>0,"invalid slider bounds");int from=b.centerX(),to=from+Math.round(deltaDp*getTargetContext().getResources().getDisplayMetrics().density),y=b.centerY();
        long t=SystemClock.uptimeMillis();sendPointerSync(MotionEvent.obtain(t,t,MotionEvent.ACTION_DOWN,from,y,0));
        for(int i=1;i<=10;i++){Thread.sleep(30);sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_MOVE,from+(to-from)*i/10,y,0));}
        sendPointerSync(MotionEvent.obtain(t,SystemClock.uptimeMillis(),MotionEvent.ACTION_UP,to,y,0));if(settle>0)Thread.sleep(settle);
    }
    private int graphWidth(String name) throws Exception {AccessibilityNodeInfo n=await(name+" graph");android.graphics.Rect b=new android.graphics.Rect();n.getBoundsInScreen(b);return b.width();}
    private JSONObject testInput(int a,int b,int c)throws Exception{return new JSONObject().put("total",30000).put("ids",new JSONArray().put("alice").put("bob").put(thirdId)).put("weights",new JSONArray().put(a).put(b).put(c));}
    private int[] amounts(){
        String text=tree();int[] values=new int[3];for(int i=0;i<3;i++){Matcher m=Pattern.compile(Pattern.quote("["+names[i]+" ")+"([0-9]+)\\.([0-9]{2})\\]").matcher(text);if(!m.find())return null;values[i]=Integer.parseInt(m.group(1))*100+Integer.parseInt(m.group(2));}return values;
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
        long begin=SystemClock.elapsedRealtime();final long token;synchronized(authorityLock){token=++generation;active=true;}runOnMainSync(()->{
            view=new NshView(screen);view.setErrorListener(error::set);check(view.setGrantedCapabilities("{\"host\":[\"pawko.split.open\",\"pawko.split.update\"]}"),"permissions invalid");
            for(String method:new String[]{"pawko.split.open","pawko.split.update"})view.handle(method,(data,reply)->{
                if(reply.isPost()){reply.reject("denied");return;}
                Gate gate=method.endsWith("update")?nextGate.getAndSet(null):null;
                host.execute(()->{
                    try{JSONObject request=data instanceof JSONObject?(JSONObject)data:data instanceof java.util.Map?new JSONObject((java.util.Map<?,?>)data):null;
                        if(request==null){reply.reject("denied");return;}
                        if(gate!=null){gate.request=request;gate.arrived.countDown();if(!gate.release.await(10,java.util.concurrent.TimeUnit.SECONDS))throw new IllegalStateException();}
                        if(delayHost&&method.endsWith("update"))Thread.sleep(200);
                        synchronized(authorityLock){
                            if(!active||token!=generation){if(gate!=null)gate.denied=true;reply.reject("denied");return;}
                            JSONObject response=ServiceProbe.invoke(method.endsWith("update")?3:2,request);hostCalls.incrementAndGet();
                            if(method.endsWith("update")){updateCalls.incrementAndGet();lastRequest=new JSONObject(request.toString());if(response.getBoolean("ok"))lastResponse=response.getJSONObject("value");}else if(response.getBoolean("ok"))lastOpenResponse=response.getJSONObject("value");
                            if(response.getBoolean("ok"))reply.resolve(response.get("value"));else{if(gate!=null)gate.denied=true;active=false;generation++;reply.reject("denied");screen.runOnUiThread(()->{if(view!=null){view.destroy();view=null;}screen.finish();});}
                        }
                    }catch(Exception ex){if(gate!=null)gate.denied=true;reply.reject("denied");}
                    finally{if(gate!=null)gate.done.countDown();}
                });
            });
            view.setLimits(16,512,1000,100,1000);view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
            view.setStorageDirectory(storage);screen.setContentView(view);view.runPackage(pkg);
        });
        await("Ready");await(build==1?"Travel Split":"Travel Split (Child Pays Half Adult)");out.putLong(key+"_frame_ms",SystemClock.elapsedRealtime()-begin);
    }
    private void closeView(){synchronized(authorityLock){active=false;generation++;}if(view!=null){runOnMainSync(()->{view.destroy();activity.finish();});view=null;}}
    @Override public void onCreate(Bundle args){super.onCreate(args);fixture=args.getString("fixture","original");boolean candidate="candidate".equals(fixture);delayHost=true;
        if(candidate){H1="e0defa33fa04a6d97e1e6f404a58f71d69053e83f0891e3c4a924ddc3f15b49b";H2="f807ec6f3316821f4401d5f0fbfffc1629b002696c1bdeb2ddd07ba709436627";ROOT="7d8d6e8ef1ff64d30b5281789712a12c9c8c6938bc2d8bee8310ad2515813b93";}
        if("field".equals(fixture)){H1="d94e4643c56a7775db7fc9f77aef183fe7294da413b58150249d488ee3c5e81b";H2="18970b71a8cf1946dc7e84cce5e4f31bb31b767ff84029ed82ba032e53275841";ROOT="b66495f5cc7276cde988f32a029d3cf181b73581eda6962737d4b37673eca2e8";names=new String[]{"Alice (Adult)","Bob (Adult)","Charlie (Child)"};thirdId="charlie";}
        stage=args.getString("stage","");first64=args.getString("first","");second64=args.getString("second","");root64=args.getString("root","");start();}
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            File base=getTargetContext().getFilesDir(),userA=new File(base,"plan-user-a"),userB=new File(base,"plan-user-b");
            File trustA=new File(userA,"trust"),trustB=new File(userB,"trust"),cacheA=new File(userA,"cache"),cacheB=new File(userB,"cache");
            File serviceDir=new File(base,"exclusive-service");JSONObject servicePath=new JSONObject().put("path",serviceDir.getAbsolutePath()).put("third_id",thirdId),empty=new JSONObject();
            if("import".equals(stage)){check(serviceDir.mkdir(),"service directory exists");check(ServiceProbe.invoke(10,servicePath).getBoolean("ok"),"service init denied");}
            check(ServiceProbe.invoke(0,servicePath).getBoolean("ok")&&hostOp(11,empty).getBoolean("ok")&&hostOp(5,empty).getBoolean("ok"),"service unavailable");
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
                    check(Arrays.equals(waitAmounts(),new int[]{10000,10000,10000})&&hostCalls.get()>0,"build 1 host default mismatch");out.putString("initial",Arrays.toString(waitAmounts()));
                    int initialGraph=graphWidth(names[0]),beforeSmall=updateCalls.get();drag(names[0]+" weight",-20);Thread.sleep(1400);out.putString("small_weights",updateCalls.get()==beforeSmall?"[10,10,10]":lastRequest.getJSONArray("weights").toString());out.putInt("small_updates",updateCalls.get()-beforeSmall);out.putString("small_amounts",Arrays.toString(waitAmounts()));out.putInt("small_graph_width",graphWidth(names[0]));
                    closeView();check(hostOp(3,testInput(10,10,10)).getBoolean("ok"),"test reset denied");show(a,one,new File(userA,"storage"),1,out,"reset");
                    check(Arrays.equals(waitAmounts(),new int[]{10000,10000,10000}),"test reset mismatch");int beforeLarge=updateCalls.get();drag(names[0]+" weight",-150);Thread.sleep(1400);check(updateCalls.get()>beforeLarge,"large drag produced no update");out.putString("large_weights",lastRequest.getJSONArray("weights").toString());out.putInt("large_updates",updateCalls.get()-beforeLarge);out.putString("large_amounts",Arrays.toString(waitAmounts()));out.putInt("large_graph_width",graphWidth(names[0]));out.putInt("initial_graph_width",initialGraph);
                    String[] labels={names[0]+" weight",names[1]+" weight",names[2]+" weight"};int[] delta={150,-150,-80};
                    for(int i=0;i<labels.length;i++){int[] before=waitAmounts();int graphBefore=graphWidth(names[i]),calls=updateCalls.get();drag(labels[i],delta[i]);Thread.sleep(900);int[] after=waitAmounts();int graphAfter=graphWidth(names[i]);check(!Arrays.equals(before,after)&&graphBefore!=graphAfter,"drag or graph unchanged "+labels[i]);out.putString("drag_"+labels[i],Arrays.toString(after));out.putString("weights_"+labels[i],lastRequest.getJSONArray("weights").toString());out.putString("graph_"+labels[i],graphBefore+"->"+graphAfter);out.putInt("updates_"+labels[i],updateCalls.get()-calls);}
                    int continuousBefore=updateCalls.get();drag(names[0]+" weight",-150,0);drag(names[0]+" weight",150,0);Thread.sleep(1600);
                    int[] continuous=waitAmounts();JSONArray rustAmounts=lastResponse.getJSONArray("amounts");
                    check(rustAmounts.getInt(0)==continuous[0]&&rustAmounts.getInt(1)==continuous[1]&&rustAmounts.getInt(2)==continuous[2],"UI and Rust differ");
                    out.putString("continuous_weights",lastRequest.getJSONArray("weights").toString());out.putString("continuous_amounts",Arrays.toString(continuous));out.putInt("continuous_updates",updateCalls.get()-continuousBefore);out.putInt("continuous_graph_width",graphWidth(names[0]));
                    int[] actual=waitAmounts();String actualWeights=lastRequest.getJSONArray("weights").toString();check(!Arrays.equals(actual,new int[]{10000,10000,10000})&&!Arrays.equals(actual,new int[]{12000,12000,6000}),"non-default input required");getTargetContext().getSharedPreferences("plan-test-expectation",0).edit().putInt("a",actual[0]).putInt("b",actual[1]).putInt("c",actual[2]).putString("weights",actualWeights).commit();
                    Thread.sleep(1500);
                    Gate gate=new Gate();check(nextGate.compareAndSet(null,gate),"gate unavailable");int heldDelta=lastRequest.getJSONArray("weights").getInt(0)<=1?150:-150;drag(names[0]+" weight",heldDelta);
                    check(gate.arrived.await(10,java.util.concurrent.TimeUnit.SECONDS),"held request missing");
                    check(hostOp(4,empty).getBoolean("ok"),"revoke failed");closeView();gate.release.countDown();
                    check(gate.done.await(10,java.util.concurrent.TimeUnit.SECONDS)&&gate.denied,"old request not denied");
                    check(!hostOp(3,gate.request).getBoolean("ok"),"new revoked request accepted");
                    check(hostOp(11,empty).getBoolean("ok")&&hostOp(5,empty).getBoolean("ok"),"regrant failed");
                    show(a,one,new File(userA,"storage"),1,out,"after_revoke");check(Arrays.equals(actual,waitAmounts()),"revoked request changed inputs");closeView();out.putString("revocation","held_and_new_denied");
                    File two=importPackage(a,cacheA,second,2);show(a,two,new File(userA,"storage"),2,out,"build2");
                    check(Arrays.equals(actual,waitAmounts())&&actualWeights.equals(lastOpenResponse.getJSONObject("inputs").getJSONArray("weights").toString()),"upgrade lost changed values");out.putString("upgraded_weights",actualWeights);out.putString("upgraded",Arrays.toString(waitAmounts()));closeView();
                    check(hostOp(6,empty).getBoolean("ok")&&hostOp(11,empty).getBoolean("ok")&&hostOp(5,empty).getBoolean("ok"),"switch failed");
                    try(NshTrust b=new NshTrust(trustB)){
                        check(b.addRoot(rootText),"second test root rejected");File fresh=importPackage(b,cacheB,second,2);
                        Files.write(new File(userB,"root.pub").toPath(),root);
                        show(b,fresh,new File(userB,"storage"),2,out,"fresh_user");
                        check(Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"fresh user default mismatch");out.putString("fresh",Arrays.toString(waitAmounts()));closeView();
                    }
                check(hostOp(13,empty).getBoolean("ok"),"switch back failed");
                }else if("reopen".equals(stage)){
                    android.content.SharedPreferences p=getTargetContext().getSharedPreferences("plan-test-expectation",0);
                    int[] expected={p.getInt("a",-1),p.getInt("b",-1),p.getInt("c",-1)};
                    show(a,new File(cacheA,"build-2.nshpkg"),new File(userA,"storage"),2,out,"reopen");
                    check(Arrays.equals(expected,waitAmounts())&&p.getString("weights","").equals(lastOpenResponse.getJSONObject("inputs").getJSONArray("weights").toString()),"process reopen lost actual changed inputs");out.putString("reopened_weights",p.getString("weights",""));out.putString("reopened",Arrays.toString(waitAmounts()));closeView();
                    check(hostOp(6,empty).getBoolean("ok")&&hostOp(11,empty).getBoolean("ok")&&hostOp(5,empty).getBoolean("ok"),"restart switch failed");
                    try(NshTrust b=new NshTrust(trustB)){
                        byte[] userBRoot=Files.readAllBytes(new File(userB,"root.pub").toPath());
                        check(ROOT.equals(hash(userBRoot)),"second cached root mismatch");
                        check(b.addRoot(new String(userBRoot,StandardCharsets.UTF_8)),"second root rejected");show(b,new File(cacheB,"build-2.nshpkg"),new File(userB,"storage"),2,out,"fresh_reopen");
                        check(Arrays.equals(waitAmounts(),new int[]{12000,12000,6000}),"fresh user state changed");closeView();
                    }
                }else throw new AssertionError("unknown stage");
                out.putString("result","SIGNED_PLAN_"+stage.toUpperCase()+"_PASS");
            }
        }catch(Throwable ex){out.putString("result","SIGNED_PLAN_"+stage.toUpperCase()+"_FAIL "+ex);}
        finally{closeView();host.shutdownNow();}
        finish(0,out);
    }
}
