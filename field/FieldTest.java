package verify;

import android.app.*;
import android.content.*;
import android.os.*;
import android.view.View;
import android.provider.MediaStore;
import android.database.Cursor;
import java.net.InetAddress;
import android.view.WindowManager;

/** Separate same-signer APK. No synthetic sound or alternate trust store. */
public final class FieldTest extends TravelTest {
    private String host,code;
    private boolean reject;
    public void onCreate(Bundle args){
        reject=args.containsKey("reject");
        host=args.getString("host","");
        code=args.getString("pair","");
        super.onCreate(args);
    }
    private void session() throws Exception {
        if(!host.matches("[0-9.]+")||!InetAddress.getByName(host).isSiteLocalAddress()||
            !code.matches("[a-zA-Z0-9_-]{43}")||Build.MODEL.contains("sdk")
            ||getTargetContext().getSystemService(KeyguardManager.class).isKeyguardLocked())
            throw new AssertionError();
        Intent start=new Intent().setClassName("local.pawko.travel","pawko.PawkoActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        screen=startActivitySync(start);
        runOnMainSync(()->screen.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON));
        identity();tap("设备");tap("配对");
        type("IPv4",host);type("临时配对码",code);code="";tap("确认");
        if(reject){
            tap("拒绝");see("配对被拒绝");see("未配对");tap("锁定");return;
        }
        tap("确认配对");
        see("已确认 · 局域网直连");see("托管中转 · 已关闭");
        tap("隐私");tap("偏好同步 · 否");tap("日期");see("双端同步已开");
        tap("全端暂停感知");see("对端已确认暂停感知");
        tap("对话");tap("Mac 相册 + 手机清单");tap("确认");
        waitFor("Mac 选片已开始",()->albumProgress()>0);
        int[] progress=new int[2];
        runOnMainSync(()->{
            progress[0]=albumProgress();
            screen.startActivity(new Intent().setClassName("local.pawko.field","verify.Cover"));
        });
        waitFor("Pawko 后台",()->!screen.hasWindowFocus());
        waitFor("Pawko 恢复同步",()->screen.hasWindowFocus()&&(progress[1]=albumProgress())>progress[0]);
        log.append("Mac 相册 ").append(progress[0]).append(" → ").append(progress[1]).append('\n');
        tap("暂停换第二张");see("第 2 张封面");see("回执 · 已暂停");
        route("连接中断");route("局域网直连");
        route("连接中断");tap("隐私");tap("遗忘");see("已遗忘");
        route("局域网直连");see("双端同步已开");see("已遗忘");
        tap("任务");see("全停回执");
        tap("接手");tap("确认");
        waitFor("相册执行权已接收",()->all().stream().anyMatch(v->value(v).contains("执行 Android")&&value(v).contains("第 2 张封面")&&
            views((View)v.getParent()).stream().anyMatch(b->value(b).equals("交接"))));
        tap("清单","交接");tap("确认");
        waitFor("本机相册复核",()->all().stream().anyMatch(v->value(v).contains("相册  ")&&value(v).contains("待确认导出")));
        tap("相册","继续");tap("相册","预览");see("第 2 张");see("加密保存，未外发");
        tap("仅感知本窗口一次");tap("关闭");
        tap("相册","另存副本");tap("确认");see("已校验 Download/Pawko/");
        String[] name=new String[1];
        runOnMainSync(()->name[0]=all().stream().map(this::value).filter(t->t.startsWith("已校验 Download/Pawko/"))
            .map(t->t.substring(t.lastIndexOf('/')+1)).findFirst().orElse(""));
        tap("相册","另存副本");tap("确认");see("已有相同副本");
        if(!name[0].matches("Pawko-[a-f0-9-]{36}\\.html"))throw new AssertionError();
        try(Cursor copies=getTargetContext().getContentResolver().query(MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                new String[]{MediaStore.Downloads._ID},"relative_path=? AND _display_name LIKE ?",
                new String[]{"Download/Pawko/",name[0].replace(".html","%.html")},null)){
            if(copies==null||copies.getCount()!=1)throw new AssertionError();
            log.append("本任务导出副本 1\n");
        }
        tap("隐私");tap("本人记录");
        waitFor("Android 仅写一次",()->all().stream().anyMatch(v->value(v).split("本机写入一次",-1).length==2));
        tap("关闭");tap("日期");see("日期 · Android");
        tap("任务");route("连接中断");tap("清单","暂停");see("尚未确认停止");
        tap("设备");tap("重连");type("IPv4",host);tap("确认");
        Thread.sleep(2700);route("连接中断");tap("任务");
        waitFor("撤销后无新相册",()->all().stream().filter(v->value(v).contains("相册  ")).count()==1);
        tap("设备");tap("撤销配对");tap("确认");see("已撤销");see("未配对");see("托管中转 · 已关闭");
        tap("锁定");identity();tap("任务");see("还没有任务");tap("隐私");see("原序 ·");
        tap("锁定");
    }
    public void onStart(){
        Bundle result=new Bundle();
        try{
            session();log.append(reject?"Android rejection PASS\n":"Android physical PASS\n");
            result.putString("stream","\n"+log);
            finish(Activity.RESULT_OK,result);
        }catch(Throwable failure){
            log.append("FAILED ").append(phase).append(" ").append(failure.getClass().getSimpleName()).append('\n');
            result.putString("stream","\n"+log);
            finish(Activity.RESULT_CANCELED,result);
        }
    }
}
