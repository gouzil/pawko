package pawko;

import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Both desks use the normal recognition and command path. The test supplies frames and approvals only. */
public final class VoiceJourney implements Desk.UI {
    private final Engine owner;
    private final Path work;
    private int previews,played,stops;
    private long stoppedAt;
    private static final List<Integer> missed=new ArrayList<>();
    private static void grade(int turn,boolean ok){
        if(!ok){missed.add(turn);System.out.println("  未达预期 turn="+turn);}
    }
    private byte[] playing;
    private final List<String> inputs=new CopyOnWriteArrayList<>();
    VoiceJourney(Engine engine,Path root){owner=engine;work=root;}
    public void later(Runnable block){block.run();}
    public void confirm(String description,Desk.Step yes){
        try{ yes.run(); }catch(Exception ex){throw new AssertionError(ex);}
    }
    public void stopCapture(){}
    public void silence(){if(playing!=null){stops++;stoppedAt=System.currentTimeMillis();}playing=null;}
    public void operation(String action,String id) throws Exception {
        check(action.equals("预览"));
        String html=new String(owner.result(id),java.nio.charset.StandardCharsets.UTF_8);
        check(html.contains("第 2 张")&&html.split("<img ",-1).length==13&&!html.contains("http://")&&!html.contains("https://"));
        previews++;
    }
    public void speak(String answer){
        try{
            Path file=work.resolve(Row.id()+".aiff");
            check(new ProcessBuilder("/usr/bin/say","-v","Tingting","-o",file.toString(),answer).start().waitFor()==0);
            Process decode=new ProcessBuilder("ffmpeg","-v","error","-i",file.toString(),"-f","s16le","-").start();
            byte[] bytes=decode.getInputStream().readAllBytes();
            check(decode.waitFor()==0&&bytes.length>3200);
            Files.delete(file);
            boolean sound=false;
            for(byte b:bytes)if(Math.abs(b)>12){sound=true;break;}
            check(sound);playing=bytes;played++;
        }catch(Exception ex){throw new AssertionError(ex);}
    }
    private static void exchange(Engine mac,Engine phone) throws Exception {
        send(phone,mac);
        List<Row> reply=mac.send(phone.me,LAN);
        phone.receive(mac.me,LAN,reply);
        if(reply.stream().anyMatch(m->m.is("t","speech")))phone.receive(mac.me,LAN,reply);
    }
    private static void choose(Desk desk,String id,String label) throws Exception {
        desk.page=1;
        for(Desk.Card card:desk.cards())if(card.title.contains(id.substring(0,6))&&card.actions.containsKey(label)){
            card.actions.get(label).run();return;
        }
        throw new AssertionError("未出现 "+label);
    }
    private void speakInto(Desk d,Engine mac,Path path,int turn) throws Exception {
        byte[] bytes=Files.readAllBytes(path);
        Voice v=d.e.voice;
        long old=v.turn();
        int prior=played;
        Voice.Listener listener=d.listener();
        long t=System.nanoTime();
        int onset=-1,priorStops=stops;
        for(int p=0;p<bytes.length;p+=640){
            listener.frame(Arrays.copyOfRange(bytes,p,p+640),640);
            if(onset<0&&!v.current(old))onset=(p+640)/32;
        }
        System.out.println("  turn="+turn+" 帧检测位置="+onset+"ms 数字停播="+(stops>priorStops?stoppedAt:"无在播缓冲"));
        for(int i=0;i<32;i++)listener.frame(new byte[640],640);
        check(!v.current(old)&&playing==null);
        v.say(old,"过期回答");
        check(played==prior);
        for(int i=0;i<310;i++){
            exchange(mac,owner);
            if(!v.status.startsWith("推理中"))break;
            Thread.sleep(95);
        }
        exchange(mac,owner);
        for(Desk.Card card:d.cards())if(card.actions.containsKey("确认口令"))card.actions.get("确认口令").run();
        mac.stepAll();owner.stepAll();exchange(mac,owner);
        String decoded=inputs.size()>=turn?inputs.get(turn-1):"缺失";
        System.out.printf("turn=%d pcm=%d ms=%d ASR=%s action=%s newAudio=%d stale=0%n",
            turn,bytes.length/2,TimeUnit.NANOSECONDS.toMillis(System.nanoTime()-t),decoded,
            d.feedback().replaceAll("听到「.*」 · ","").replace('\n',' '),played-prior);
        Thread.sleep(650);
    }
    public static void main(String[] args) throws Exception {
        which="voice-journey";
        Path dir=Paths.get(args[1]).getParent();
        try(Engine host=new Engine(dir,"Mac",pass(),MAC,true);Engine mobile=new Engine(dir,"Android",pass(),PHONE,true)){
            String key=Row.b64(Vault.random(32));
            host.pair(mobile.me,PHONE,key);mobile.pair(host.me,MAC,key);
            host.configure("model","是");
            VoiceJourney sink=new VoiceJourney(mobile,dir);
            Omni model=new Omni(Integer.parseInt(args[0]));
            host.voice.model=new Voice.Model(){
                public void cancel(){model.cancel();}
                public String recognize(byte[] pcm) throws Exception {
                    String result=model.recognize(pcm).trim();
                    sink.inputs.add(result.replaceAll("\\s+"," "));
                    return result;
                }
            };
            try(Desk m=new Desk(host,new VoiceJourney(host,dir),msg->false);
                Desk p=new Desk(mobile,sink,msg->false)){
                // Advance one real step per utterance so cold inference cannot finish a 12-photo job before the stop test.
                m.clock.shutdownNow();p.clock.shutdownNow();
                exchange(host,mobile);exchange(host,mobile);
                p.beginMic();
                System.out.println("合成中文 · 同一 JVM 内两端 · 每轮触发一步 · 内存传输 · Mac MiniCPM-o · 数字 TTS 无扬声器");
                sink.speakInto(p,host,Paths.get(args[1]),1);
                check(sink.playing!=null);
                String album=add(host,ALBUM,true);
                String list=add(mobile,LIST,true);
                exchange(host,mobile);
                int paused=-1;long listAtStop=0;
                for(int i=2;i<=9;i++){
                    int prior=sink.played;
                    sink.speakInto(p,host,Paths.get(args[i]),i);
                    Row a=get(host,album),l=get(mobile,list);
                    System.out.printf("  执行=%s %s step=%d cover=%d phoneList=%d%n",a.is("exec",host.me)?MAC:PHONE,a.s("state"),a.n("step"),a.n("cover"),l.n("step"));
                    if(i==2)grade(i,sink.playing==null&&sink.stops>=1&&p.notice.contains("已停播")&&a.is("state",RUN)&&l.is("state",RUN));
                    if(i==3)grade(i,p.notice.contains("继续聆听")&&a.is("state",RUN)&&l.is("state",RUN)&&sink.played==prior);
                    if(i==4)grade(i,p.notice.contains("选中具体任务")&&a.is("state",RUN)&&l.is("state",RUN));
                    if(i==5){
                        check(a.is("state",PAUSE)&&a.n("cover")==2&&sink.played>prior);
                        paused=(int)a.n("step");listAtStop=l.n("step");
                        Row receipt=mobile.rows("receipt").stream().filter(r->r.is("id",album)).findFirst().orElseThrow();
                        check(receipt.is("result",PAUSE)&&p.feedback().contains("回执 · 已暂停"));
                        System.out.println("  设备回执 "+receipt.s("time")+" "+receipt.s("result"));
                    }
                    if(i==6||i==7)grade(i,a.n("step")==paused&&a.is("state",PAUSE)&&a.n("cover")==i-5);
                    if(i==8){
                        check(a.s("why").contains("接手")&&a.n("step")==paused&&l.n("step")>listAtStop);
                        choose(m,album,"交接");exchange(host,mobile);
                        choose(p,album,"接手");
                        for(int k=0;k<5;k++)exchange(host,mobile);
                        check(get(mobile,album).is("exec",mobile.me));
                        run(mobile,15);
                        if(get(mobile,album).is("state",REVIEW))choose(p,album,"继续");
                        run(mobile,1);exchange(host,mobile);
                    }
                }
                check(sink.previews==1&&writes(host,album)==0&&writes(mobile,album)==1);
                check(sink.inputs.size()==9&&mobile.rows("job").size()==2&&host.rows("job").size()==2);
                check(mobile.setting("relay").isEmpty()&&host.setting("relay").isEmpty());
                System.out.println("动作符合 "+(9-missed.size())+"/9 · 未达 "+missed+" · 每条答复重放一次 · 单次预览无外发 · Mac/手机写入 0/1 · 数字新答 "+sink.played+" · "+Vault.hash(mobile.result(album)));
                check(missed.isEmpty());
            }
        }
    }
}
