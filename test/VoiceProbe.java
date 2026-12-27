package pawko;

import java.net.*;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import static pawko.Regression.*;

/** Isolated Mac desk. Only the first query uses a real local model. No audio hardware. */
public final class VoiceProbe implements Desk.UI {
    final BlockingQueue<String> replies=new LinkedBlockingQueue<>();
    int opened;
    public void later(Runnable work){work.run();}
    public void confirm(String description,Desk.Step yes){throw new AssertionError("unexpected modal");}
    public void operation(String name,String id){check(name.equals("预览"));opened++;}
    public void silence(){}
    public void speak(String text){replies.add(text);}
    public void stopCapture(){}
    static void feed(Desk d,byte[] data){
        Voice.Listener in=d.listener();
        for(int i=0;i<data.length;i+=640)in.frame(Arrays.copyOfRange(data,i,i+640),640);
        for(int i=0;i<32;i++)in.frame(new byte[640],640);
    }
    static Desk.Step approval(Desk d){
        return d.cards().stream().filter(c->c.actions.containsKey("确认口令"))
            .map(c->c.actions.get("确认口令")).findFirst().orElse(null);
    }
    static void endpoint(){
        Voice v=new Voice();
        List<Long> submitted=new ArrayList<>();
        Voice.Listener listener=new Voice.Listener(v,(n,b)->submitted.add(n));
        Random r=new Random(42);
        byte[] noise=new byte[640];
        for(int phase=0;phase<2;phase++){
            if(phase==1)listener.calibrate();
            for(int i=0;i<660;i++){
                for(int j=0;j<640;j+=2){
                    int x=r.nextInt(3401)-1700;
                    noise[j]=(byte)x;noise[j+1]=(byte)(x>>8);
                }
                listener.frame(noise,640);
            }
            check(submitted.size()==1&&v.current(submitted.get(0)));
            for(int i=0;i<32;i++)listener.frame(new byte[640],640);
        }
        byte[] spoken=new byte[640];Arrays.fill(spoken,(byte)13);
        for(int i=0;i<15;i++)listener.frame(spoken,640);
        for(int i=0;i<32;i++)listener.frame(noise,640);
        check(submitted.size()==2&&v.current(submitted.get(1)));
        System.out.println("连续 13.2 秒超过旧阈值 · 满段后不自取消，校准后背景单独提交 0，随后短句提交 1");
    }
    static void failed(Desk d,byte[] audio,Voice.Model service,String expected) throws Exception {
        Voice v=d.e.voice;
        v.model=service;
        feed(d,audio);
        for(int i=0;i<500&&v.status.startsWith("推理中");i++)Thread.sleep(10);
        check(v.status.contains(expected)&&approval(d)==null);
        System.out.println(v.status);
    }
    public static void main(String[] args) throws Exception {
        endpoint();
        VoiceProbe ui=new VoiceProbe();
        Path input=Paths.get(args[1]);
        byte[] audio=Files.readAllBytes(input);
        try(Desk d=new Desk(new Engine(input.getParent(),"probe",pass(),Engine.MAC,true),ui,m->false)){
            d.clock.shutdownNow();
            check(d.header().contains("未配对 · 仅本机")&&!d.header().contains(Engine.OFF));
            Voice v=d.e.voice;
            d.beginMic();
            v.model=new Omni(Integer.parseInt(args[0]));
            feed(d,audio);
            check(Objects.toString(ui.replies.poll(36,TimeUnit.SECONDS),"").startsWith("当前没有任务"));
            check(approval(d)==null&&ui.opened==0);
            System.out.println("合成进度 → Mac VAD → 本地 MiniCPM-o 4.5 → 状态回复 1，弹框 0，预览 0");
            long turn=v.turn();
            feed(d,new byte[32000]);check(v.current(turn));
            byte[] shortBurst=new byte[1280];Arrays.fill(shortBurst,(byte)12);
            feed(d,shortBurst);check(v.status.contains("不足"));
            int closed;
            try(ServerSocket s=new ServerSocket(0,1,InetAddress.getByName("127.0.0.1"))){closed=s.getLocalPort();}
            failed(d,audio,new Omni(closed),"本地模型不可用");
            for(String expected:new String[]{"未返回转写","超时","转写过长","请求失败"}){
                failed(d,audio,new Voice.Model(){
                    public void cancel(){}
                    public String recognize(byte[] pcm)throws Exception{
                        if(expected.equals("超时"))throw new ExecutionException(new TimeoutException());
                        if(expected.equals("请求失败"))throw new java.io.IOException();
                        return expected.equals("转写过长")?"X".repeat(161):" ";
                    }
                },expected);
            }
            v.heard.accept(v.begin(),"未知");check(d.notice.contains("未识别"));
            check(d.e.rows("job").isEmpty()&&d.e.setting("relay").isEmpty()&&ui.replies.isEmpty());
            System.out.println("静音、40ms 短音、连接拒绝、模拟空回复/超时/超长/请求错误及未知意图 · 任务 0");
            String id=add(d.e,Travel.ALBUM,false);run(d.e,14);
            v.heard.accept(v.begin(),"制作旅行相册");
            Desk.Step expired=Objects.requireNonNull(approval(d));
            v.heard.accept(v.begin(),"进度");
            check(approval(d)==null&&ui.opened==0);expired.run();
            v.heard.accept(v.begin(),"预览");
            Desk.Step preview=Objects.requireNonNull(approval(d));
            d.pause(false);check(approval(d)==null);preview.run();check(ui.opened==0);
            d.beginMic();v.heard.accept(v.begin(),"给我看一下，先别发");
            Desk.Step fresh=Objects.requireNonNull(approval(d));
            check(ui.opened==0);fresh.run();fresh.run();
            check(ui.opened==1&&writes(d.e,id)==1&&d.e.rows("job").size()==1);
            System.out.println("隔离意图回归 · 新轮和暂停使旧确认失效，重复确认仅预览 1 次，原副本写入仍为 1");
        }
    }
}
