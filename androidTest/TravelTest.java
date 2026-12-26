package verify;

import android.app.*;
import android.content.*;
import android.os.*;
import android.view.*;
import android.view.inspector.WindowInspector;
import android.widget.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicBoolean;

public final class TravelTest extends Instrumentation {
    private String invite,token;
    private boolean clients,speech;
    private Object listener;
    private final StringBuilder log=new StringBuilder();
    private String phase="启动";
    private Activity screen;
    public void onCreate(Bundle args){super.onCreate(args);invite=args.getString("invite");clients=args.containsKey("clients");speech="speech".equals(args.getString("clients"));start();}
    private void trustLocalFixture() throws Exception {
        // Only the independent instrumentation process trusts the disposable localhost certificate.
        java.security.KeyStore keys=java.security.KeyStore.getInstance(java.security.KeyStore.getDefaultType());
        keys.load(null,null);
        try(java.io.InputStream der=getContext().getAssets().open("test.crt")){
            keys.setCertificateEntry("local",java.security.cert.CertificateFactory.getInstance("X.509").generateCertificate(der));
        }
        try(java.io.InputStream data=getContext().getAssets().open("test.token")){
            token=new java.io.BufferedReader(new java.io.InputStreamReader(data)).readLine();
        }
        javax.net.ssl.TrustManagerFactory trust=javax.net.ssl.TrustManagerFactory.getInstance(javax.net.ssl.TrustManagerFactory.getDefaultAlgorithm());
        trust.init(keys);
        javax.net.ssl.SSLContext tls=javax.net.ssl.SSLContext.getInstance("TLS");
        tls.init(null,trust.getTrustManagers(),null);javax.net.ssl.SSLContext.setDefault(tls);
    }
    // The test APK supplies raw PCM to the installed app's VAD. No AudioRecord, TTS device or text command.
    private void audio(int n) throws Exception {
        phase="合成音频 "+n;
        if(n==1||n==2){
            java.lang.reflect.Field field=screen.getClass().getDeclaredField("desk");
            field.setAccessible(true);
            Object desk=field.get(screen);
            java.lang.reflect.Method start=desk.getClass().getDeclaredMethod("beginMic");
            start.setAccessible(true);start.invoke(desk);
            java.lang.reflect.Method input=desk.getClass().getDeclaredMethod("listener");
            input.setAccessible(true);listener=input.invoke(desk);
        }
        java.lang.reflect.Method send=listener.getClass().getDeclaredMethod("frame",byte[].class,int.class);
        send.setAccessible(true);
        try(java.io.InputStream raw=getContext().getAssets().open((n-1)+".raw")){
            byte[] data=raw.readAllBytes();
            for(int p=0;p<data.length;p+=640)send.invoke(listener,Arrays.copyOfRange(data,p,p+640),640);
            for(int i=0;i<32;i++)send.invoke(listener,new byte[640],640);
            log.append("AVD PCM ").append(n).append(" samples=").append(data.length/2).append('\n');
        }
    }
    private void longChecklist() throws Exception {
        java.lang.reflect.Field d=screen.getClass().getDeclaredField("desk");d.setAccessible(true);
        Object desk=d.get(screen);
        java.lang.reflect.Field c=desk.getClass().getDeclaredField("c");c.setAccessible(true);
        Object commands=c.get(desk);
        java.lang.reflect.Field items=commands.getClass().getDeclaredField("items");items.setAccessible(true);
        Class<?> travel=screen.getClassLoader().loadClass("pawko.Travel");
        java.lang.reflect.Method lines=travel.getDeclaredMethod("lines",String.class);lines.setAccessible(true);
        StringBuilder fixture=new StringBuilder();
        for(int i=1;i<=60;i++)fixture.append("行前检查项 ").append(i).append('\n');
        items.set(commands,lines.invoke(null,fixture.toString()));
    }
    private void spoken() throws Exception {
        tap("对话");tap("解除选中");tap("任务");
        audio(2);see("已停播，任务继续");
        audio(3);see("继续聆听");
        audio(4);see("选中具体任务");
        audio(5);see("第 2 张封面");see("回执 · 已暂停");
        see("待确认导出");tap("清单","继续");see("已完成");
        audio(6);see("第 1 张封面");see("回执 · 已暂停");
        audio(7);see("第 2 张封面");see("回执 · 已暂停");
        audio(8);tap("确认");tap("接手");tap("确认");
        see("待确认导出");tap("相册","继续");
        waitFor("相册本机可预览",()->all().stream().anyMatch(v->value(v).equals("预览")&&
            views((View)v.getParent().getParent()).stream().anyMatch(item->value(item).contains("相册  "))));
        audio(9);see("加密保存，未外发");see("第 2 张");see("清单 ");tap("关闭");
        tap("隐私");tap("本人记录");
        waitFor("手机共两次写入，语音无记录",()->all().stream().anyMatch(v->value(v).split("本机写入一次",-1).length==3
            &&!value(v).contains("先别说话")&&!value(v).contains("先别发")));
        tap("关闭");tap("锁定");
    }
    private void relay() throws Exception {
        tap("配置中转");type("主机:端口","127.0.0.1:42617");type("独立接入令牌",token);tap("确认");
        see("托管中转 · 已允许");
    }
    private void route(String expected) throws Exception {see("·   "+expected+"   ·");}
    private List<View> views(View root){
        List<View> all=new ArrayList<>();
        if(root.getVisibility()!=View.VISIBLE)return all;
        all.add(root);
        if(root instanceof ViewGroup){
            ViewGroup group=(ViewGroup)root;
            for(int i=0;i<group.getChildCount();i++)all.addAll(views(group.getChildAt(i)));
        }
        return all;
    }
    private List<View> all(){
        List<View> found=new ArrayList<>();
        for(View root:WindowInspector.getGlobalWindowViews())if(root.isShown())found.addAll(views(root));
        return found;
    }
    private String value(View v){return v instanceof TextView?((TextView)v).getText().toString():"";}
    interface Probe{boolean run();}
    private void waitFor(String label,Probe probe) throws Exception {
        phase=label;
        long start=SystemClock.elapsedRealtime();
        while(SystemClock.elapsedRealtime()-start<(speech?68000:25000)){
            AtomicBoolean ok=new AtomicBoolean();
            runOnMainSync(()->ok.set(probe.run()));
            if(ok.get()){
                log.append(SystemClock.elapsedRealtime()-start).append(" ms ").append(label).append('\n');
                Thread.sleep(160);
                return;
            }
            Thread.sleep(180);
        }
        throw new AssertionError(label);
    }
    private void see(String text) throws Exception {waitFor(text,()->all().stream().anyMatch(v->value(v).contains(text)));}
    private void tap(String name) throws Exception {tap("",name);}
    private void tap(String kind,String name) throws Exception {
        waitFor(kind+" "+name,()->{
            for(View v:all()) if(v instanceof Button&&value(v).equals(name)){
                if(!kind.isEmpty()){
                    View card=(View)v.getParent().getParent();
                    if(views(card).stream().noneMatch(item->value(item).contains(kind+"  ")))continue;
                }
                return v.performClick();
            }
            return false;
        });
    }
    private void type(String hint,String text) throws Exception {
        waitFor("填写 "+hint,()->{
            for(View v:all()) if(v instanceof EditText && String.valueOf(((EditText)v).getHint()).contains(hint)){
                ((EditText)v).setText(text);return true;
            }
            return false;
        });
    }
    private int albumProgress(){
        for(View v:all())if(value(v).contains("执行 Mac")){
            java.util.regex.Matcher m=java.util.regex.Pattern.compile("\\n([0-9]+)/"+(speech?60:12)+" ·").matcher(value(v));
            if(m.find())return Integer.parseInt(m.group(1));
        }
        return -1;
    }
    private void identity() throws Exception {
        type("身份名称","test"+UUID.randomUUID().toString().substring(0,8));
        type("口令至少",UUID.randomUUID().toString());
        tap("创建本地身份");see("旅行工作台");
    }
    public void onStart(){
        Bundle result=new Bundle();
        try {
            if(!Build.FINGERPRINT.contains("generic")&&!Build.MODEL.contains("sdk"))throw new AssertionError("仅模拟器");
            if(clients)trustLocalFixture();
            Intent start=new Intent().setClassName("local.pawko.travel","pawko.PawkoActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            screen=startActivitySync(start);
            identity();tap("设备");tap("配对");
            type("IPv4","127.0.0.1");type("临时配对码",invite);tap("确认");tap("确认配对");
            see("已确认 · 局域网直连");
            if(clients)relay();
            if(speech){see("Mac 推理授权 是");audio(1);see("仅本机预览");longChecklist();}
            tap("对话");tap("Mac 相册 + 手机清单");tap("确认");
            see("相册  "); see("清单  ");
            waitFor("收到 Mac 相册进度",()->albumProgress()>=0);
            int[] progress=new int[2];
            runOnMainSync(()->{progress[0]=albumProgress();screen.moveTaskToBack(true);});
            Thread.sleep(2600);
            ActivityManager manager=(ActivityManager)screen.getSystemService(Context.ACTIVITY_SERVICE);
            manager.getAppTasks().get(0).moveToFront();
            see("相册  ");
            waitFor("从后台返回后同步 Mac 进度",()->(progress[1]=albumProgress())>progress[0]);
            log.append("Mac 相册退后台前后 ").append(progress[0]).append(" → ").append(progress[1]).append('\n');
            if(clients)route("托管中转");
            if(speech){
                spoken();
                result.putString("stream","\n"+log+"Android AVD PASS\n");
                finish(Activity.RESULT_OK,result);return;
            }
            tap("暂停换第二张");see("第 2 张封面");
            if(clients){
                route("连接中断");route("托管中转");
                route("连接中断");route("托管中转");see("全停回执");route("局域网直连");
            }
            tap("接手");tap("确认");
            waitFor("Android 本机接手",()->all().stream().anyMatch(v->value(v).contains("执行 Android")&&value(v).contains("第 2 张封面")&&
                views((View)v.getParent()).stream().anyMatch(button->value(button).equals("交接"))));
            tap("清单","交接");tap("确认");see("待确认导出");tap("相册","继续");
            tap("相册","预览");see("第 2 张");see("加密保存，未外发");see("清单 ");tap("仅感知本窗口一次");tap("关闭");
            tap("相册","另存副本");tap("确认");see("已校验 Download/Pawko/");
            tap("相册","另存副本");tap("确认");see("已有相同副本");
            if(clients){
                tap("隐私");tap("本人记录");
                waitFor("手机相册仅写一次",()->all().stream().anyMatch(v->value(v).split("本机写入一次",-1).length==2));
                tap("关闭");tap("设备");tap("关闭中转");see("托管中转 · 已关闭");
                route("连接中断");route("局域网直连");relay();route("托管中转");
                tap("任务");
                waitFor("撤销前已有第二项清单",()->all().stream().filter(v->value(v).contains("清单  ")).count()==2);
                route("连接中断");tap("清单","暂停");see("尚未确认停止");
                tap("设备");tap("重连");tap("确认");route("连接中断");
                Thread.sleep(2400);
                tap("任务");
                waitFor("旧绑定未见新相册，控制仍未确认",()->all().stream().filter(v->value(v).contains("相册  ")).count()==1
                    &&all().stream().anyMatch(v->value(v).contains("尚未确认停止")));
                tap("设备");tap("撤销配对");tap("确认");see("已撤销");see("未配对");see("托管中转 · 已关闭");
                tap("配置中转");type("主机:端口","127.0.0.1:42617");type("独立接入令牌",token);tap("确认");
                see("需先配对");see("托管中转 · 已关闭");
                Thread.sleep(2800);
                tap("任务");waitFor("撤销后无远端清单",()->all().stream().noneMatch(v->value(v).contains("清单  ")));
            }
            tap("锁定");identity();tap("任务");see("还没有任务");
            result.putString("stream","\n"+log+"Android AVD PASS\n");
            finish(Activity.RESULT_OK,result);
        }catch(Throwable err){
            result.putString("stream","\n"+log+"FAILED "+phase+" "+err.getClass().getSimpleName()+"\n");
            finish(Activity.RESULT_CANCELED,result);
        }
    }
}
