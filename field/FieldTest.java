package verify;

import android.app.*;
import android.content.*;
import android.os.*;
import android.view.View;
import android.provider.MediaStore;
import android.database.Cursor;
import java.net.InetAddress;
import android.view.WindowManager;

/** Separate same-signer APK. Only the voice case injects synthetic PCM. */
public final class FieldTest extends TravelTest {
    private String host,code;
    private boolean reject,local,voice;
    public void onCreate(Bundle args){
        reject=args.containsKey("reject");
        local=args.containsKey("local");
        voice=args.containsKey("voice");
        host=args.getString("host","");
        code=args.getString("pair","");
        super.onCreate(args);
    }
    private static Object readField(Object owner,String name) throws Exception {
        java.lang.reflect.Field field=owner.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(owner);
    }
    private void checkTarget() throws Exception {
        Object link=readField(readField(screen,"desk"),"link");
        for(int i=0;i<25&&readField(link,"host").equals("");i++)Thread.sleep(40);
        if(!host.equals(readField(link,"host"))||!Integer.valueOf(42615).equals(readField(link,"port"))
            ||!(InetAddress.getByName(host) instanceof java.net.Inet4Address))throw new AssertionError();
        log.append(System.currentTimeMillis()).append(" Android target IPv4 + port match\n");
        try(java.net.DatagramSocket route=new java.net.DatagramSocket()){
            route.connect(InetAddress.getByName(host),42615);
            java.net.NetworkInterface nic=java.net.NetworkInterface.getByInetAddress(route.getLocalAddress());
            String name=nic==null?"":nic.getName();
            log.append(System.currentTimeMillis()).append(" Android default route ")
               .append(name.equals("wlan0")?"Wi-Fi":name.startsWith("tun")?"tun":"other").append('\n');
        }catch(java.io.IOException|SecurityException unavailable){
            log.append(System.currentTimeMillis()).append(" Android route unknown\n");
        }
        Thread.sleep(1450);
        if(readField(link,"note").toString().contains("直连不可用")){
            log.append(System.currentTimeMillis()).append(" Android app direct unavailable\n");
            // Same process and default routing. Do not bind a network or change VPN policy.
            try(java.net.Socket probe=new java.net.Socket()){
                probe.connect(new java.net.InetSocketAddress(host,42615),1300);
                log.append(System.currentTimeMillis()).append(" Android TCP connected\n");
            }catch(java.io.IOException e){
                String error=String.valueOf(e.getMessage()).toLowerCase(java.util.Locale.ROOT);
                log.append(System.currentTimeMillis()).append(" Android TCP ").append(
                    error.contains("refused")?"refused":e instanceof java.net.SocketTimeoutException?"timeout":"unavailable").append('\n');
            }
        }
    }
    private int progress(int count){
        java.util.regex.Pattern pattern=java.util.regex.Pattern.compile("\\n([0-9]+)/"+count+" ·");
        for(View view:all()){
            java.util.regex.Matcher step=pattern.matcher(value(view));
            if(step.find())return Integer.parseInt(step.group(1));
        }
        return -1;
    }
    private void verifyContents(String kind,String html) throws Exception {
        int cursor=0;
        if(kind.equals("相册")){
            int[] order={2,1,3,4,5,6,7,8,9,10,11,12};
            if(html.split("<img ",-1).length!=order.length+1)throw new AssertionError();
            for(int index:order){
                try(java.io.InputStream file=screen.getClassLoader().getResourceAsStream("travel/"+index+".png")){
                    String data=java.util.Base64.getEncoder().encodeToString(file.readAllBytes());
                    String image="<img alt=\"第 "+index+" 张\" src=\"data:image/png;base64,"+data+"\">";
                    int next=html.indexOf(image,cursor);
                    if(next<cursor)throw new AssertionError();
                    cursor=next+image.length();
                }
            }
        }else{
            String[] items="护照 车票 充电器 水壶 药盒 耳机 帽子 雨伞 防晒霜 相机 地图 毛巾 外套 洗漱包 零钱包 转换插头".split(" ");
            if(!kind.equals("清单")||html.split("<li>",-1).length!=items.length+1)throw new AssertionError();
            for(String item:items){
                int next=html.indexOf("<li>□ "+item+"</li>",cursor);
                if(next<cursor)throw new AssertionError();
                cursor=next+1;
            }
        }
    }
    private void standalone() throws Exception {
        tap("设备");see("未配对");see("托管中转 · 已关闭");
        tap("隐私");tap("日期");see("日期 · Android");
        tap("对话");tap("本机相册");tap("确认");see("相册  ");
        tap("对话");tap("本机清单");tap("确认");see("清单  ");
        waitFor("两项都在推进",()->progress(12)>0&&progress(16)>0);
        int[] steps=new int[4];
        runOnMainSync(()->{
            steps[0]=progress(12);
            screen.startActivity(new Intent().setClassName("local.pawko.field","verify.Cover"));
        });
        waitFor("本机进入后台",()->!screen.hasWindowFocus());
        waitFor("前台恢复相册进度",()->screen.hasWindowFocus()&&progress(12)>steps[0]);
        tap("相册","暂停换第二张");see("第 2 张封面");see("已暂停");
        runOnMainSync(()->{steps[1]=progress(12);steps[2]=progress(16);});
        waitFor("清单继续且相册停步",()->progress(12)==steps[1]&&(steps[3]=progress(16))>steps[2]);
        log.append(System.currentTimeMillis()).append(" Android album ").append(steps[0]).append(" -> ")
            .append(steps[1]).append(" cover 2 list ").append(steps[2]).append(" -> ").append(steps[3]).append('\n');
        tap("相册","接管");see("已交还控制");
        type("例如","只教我");tap("发令");see("在任务卡点暂停");
        Thread.sleep(5100);
        waitFor("接管 5 秒未推进",()->progress(12)==steps[1]);
        tap("相册","继续");waitFor("相册恢复推进",()->progress(12)>steps[1]);
        tap("相册","撤权");see("已撤权");
        runOnMainSync(()->steps[1]=progress(12));
        Thread.sleep(2100);
        waitFor("撤权 2 秒未推进",()->progress(12)==steps[1]);
        tap("相册","补授权");see("待继续");
        tap("全部停下");see("Android 已停止新动作");
        tap("相册","继续");tap("清单","继续");
        for(String kind:new String[]{"相册","清单"}){
            boolean[] review={false};
            waitFor("复核 "+kind,()->all().stream().anyMatch(v->value(v).contains(kind+"  ")&&
                ((review[0]=value(v).contains("待确认导出"))||value(v).contains("已完成"))));
            if(review[0])tap(kind,"继续");
            tap(kind,"预览");see("加密保存，未外发");
            if(kind.equals("相册")){see("第 2 张");tap("仅感知本窗口一次");}
            else{see("护照");see("转换插头");}
            tap("关闭");
        }
        verifyJobs();
        tap("隐私");tap("本人记录");
        waitFor("两项各一个提交",()->all().stream().anyMatch(v->value(v).split("本机写入一次",-1).length==3));
        tap("关闭");tap("锁定");identity();tap("任务");see("还没有任务");tap("隐私");see("原序 ·");tap("锁定");
    }
    private void verifyJobs() throws Exception {
        Object engine=readField(readField(screen,"desk"),"e");
        java.lang.reflect.Method rows=engine.getClass().getDeclaredMethod("rows",String.class);
        java.lang.reflect.Method result=engine.getClass().getDeclaredMethod("result",String.class);
        rows.setAccessible(true);result.setAccessible(true);
        java.util.List<?> jobs=(java.util.List<?>)rows.invoke(engine,"job");
        if(jobs.size()!=(voice?1:2))throw new AssertionError();
        java.util.List<?> history=(java.util.List<?>)rows.invoke(engine,"audit");
        for(Object job:jobs){
            java.util.Map<?,?> item=(java.util.Map<?,?>)job;
            long writes=0;
            for(Object entry:history){
                java.util.Map<?,?> row=(java.util.Map<?,?>)entry;
                if(!item.get("id").equals(row.get("id")))continue;
                if("本机写入一次".equals(row.get("action")))writes++;
                if("已暂停".equals(row.get("state"))||"待授权".equals(row.get("state")))
                    log.append(row.get("time")).append(" Android ").append(item.get("kind")).append(" ")
                        .append(row.get("step")).append(" ").append(row.get("action")).append('\n');
            }
            boolean mine=local||"相册".equals(item.get("kind"));
            if(voice&&!mine||mine!=item.get("exec").equals(readField(engine,"me"))||writes!=(mine?1:0)
                ||!(local||voice?"1":"2").equals(item.get("term"))||!"已完成".equals(item.get("state")))throw new AssertionError();
            log.append(item.get("time")).append(" Android ").append(item.get("kind")).append(" ")
                .append(item.get("id").toString(),0,6).append(" writes=").append(writes).append(" term=").append(item.get("term")).append('\n');
            if(!mine)continue;
            byte[] html=(byte[])result.invoke(engine,item.get("id"));
            String sha=java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest(html));
            if(!sha.equals(item.get("sha")))throw new AssertionError();
            verifyContents(item.get("kind").toString(),new String(html,java.nio.charset.StandardCharsets.UTF_8));
            log.append(System.currentTimeMillis()).append(" Android ").append(item.get("kind")).append(" ").append(sha).append('\n');
        }
    }
    private void voiceAlbum() throws Exception {
        see("Mac 推理授权 是");
        tap("隐私");tap("免打扰 · ");see("免打扰 · 是");
        tap("对话");see("云推理关闭");see("推理 授权后由配对 Mac");
        if(readField(screen,"recorder")!=null||readField(screen,"tts")!=null)throw new AssertionError();
        audio(1);tap("确认口令");see("配对 Mac 已转写");see("本机相册已开始");
        tap("任务");see("执行 Android");
        waitFor("相册已推进",()->progress(12)>0);
        audio(2);see("已暂停 · 已停止新动作");
        audio(3);see("继续时用第二张");see("第 2 张封面");
        // The paired Mac resumes this task after shutting down its own model.
        see("待确认导出");tap("相册","继续");see("已完成");
        tap("相册","预览");see("第 2 张");see("加密保存，未外发");tap("关闭");
        verifyJobs();
        tap("设备");see("Mac 推理授权 是");see("托管中转 · 已关闭");
        audio(1);see("配对 Mac 模型不可用，请打字");
        Thread.sleep(1800);
        route("局域网直连");see("托管中转 · 已关闭");
        if(readField(screen,"recorder")!=null||readField(screen,"tts")!=null)throw new AssertionError();
        verifyJobs();
        log.append(System.currentTimeMillis()).append(" Android 12/12 PNG · 复核仍仅写 1 · 无录放\n");
        tap("对话");see("云推理关闭");tap("退出语音");
        tap("设备");tap("撤销配对");tap("确认");see("未配对");tap("锁定");
    }
    private void session() throws Exception {
        if(!local&&(!host.matches("[0-9.]+")||!InetAddress.getByName(host).isSiteLocalAddress()
            ||!code.matches("[a-zA-Z0-9_-]{43}")))throw new AssertionError();
        if(Build.MODEL.contains("sdk")
            ||getTargetContext().getSystemService(KeyguardManager.class).isKeyguardLocked())
            throw new AssertionError();
        Intent start=new Intent().setClassName("local.pawko.travel","pawko.PawkoActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        screen=startActivitySync(start);
        runOnMainSync(()->screen.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON));
        identity();
        if(local){standalone();return;}
        tap("设备");tap("配对");
        type("IPv4",host);type("临时配对码",code);code="";tap("确认");
        checkTarget();
        if(reject){
            tap("拒绝");see("配对被拒绝");see("未配对");tap("锁定");return;
        }
        tap("确认配对");
        see("已确认 · 局域网直连");see("托管中转 · 已关闭");
        java.net.Socket direct=(java.net.Socket)readField(readField(readField(screen,"desk"),"link"),"direct");
        if(direct==null||!direct.isConnected()||direct.isClosed()||!direct.getInetAddress().getHostAddress().equals(host)
            ||direct.getPort()!=42615||!java.net.NetworkInterface.getByInetAddress(direct.getLocalAddress()).getName().equals("wlan0"))
            throw new AssertionError();
        log.append(System.currentTimeMillis()).append(" Android authenticated TCP Wi-Fi\n");
        if(voice){voiceAlbum();return;}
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
        type("例如","进度");tap("发令");see("当前任务状态");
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
        waitFor("双任务完成",()->all().stream().filter(v->value(v).contains(" · 已完成")).count()>=2);
        verifyJobs();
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
            session();log.append(voice?"Android voice PASS\n":local?"Android standalone PASS\n":reject?"Android rejection PASS\n":"Android physical PASS\n");
            result.putString("stream","\n"+log);
            finish(Activity.RESULT_OK,result);
        }catch(Throwable failure){
            log.append("FAILED ").append(phase).append(" ").append(failure.getClass().getSimpleName()).append('\n');
            result.putString("stream","\n"+log);
            finish(Activity.RESULT_CANCELED,result);
        }
    }
}
