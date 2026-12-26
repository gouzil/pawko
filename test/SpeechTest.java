package pawko;

import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import static pawko.Travel.*;

public class SpeechTest {
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("pawko-speech");
        try(Engine e=new Engine(dir,"甲","controlled-copy".toCharArray(),"Mac",true)){
            Commands c=new Commands(e);
            Omni model=new Omni(Integer.parseInt(args[0]));
            e.voice.model=new Voice.Model(){
                public void cancel(){model.cancel();}
                public String recognize(byte[] pcm) throws Exception {
                    try { String r=model.recognize(pcm); System.out.println("合成口令模型原始输出 "+r); return r; }
                    catch(Exception ex){System.out.println("模型异常 "+ex);throw ex;}
                }
            };
            c.start(LIST);
            String list=c.focus;
            List<String> replies=new ArrayList<>();
            e.voice.speak=replies::add;
            BlockingQueue<String> result=new LinkedBlockingQueue<>();
            e.voice.heard=(n,text)->{
                if(!e.voice.current(n)) return;
                try {
                    String reply=c.command(text,true);
                    e.voice.say(n,reply);
                    result.add(text+" => "+reply);
                } catch(Exception err){ result.add(text+" => 未执行"); }
            };
            for(int i=1;i<args.length;i++){
                long old=e.voice.begin(),turn=e.voice.begin();
                e.voice.say(old,"旧音");
                long t=System.nanoTime();
                e.voice.submit(turn,Files.readAllBytes(Paths.get(args[i])),true,Engine.OFF);
                String rec=result.poll(30,TimeUnit.SECONDS);
                System.out.println("Mac / MiniCPM-o 4.5 / 合成中文 "+i+" "+(System.nanoTime()-t)/1000000+" ms "+(rec==null?e.voice.status:rec));
                if(rec==null) throw new AssertionError("本机模型未返回");
                e.stepAll();Thread.sleep(700);
            }
            if(e.rows("job").size()!=2||replies.contains("旧音")||replies.size()!=args.length-1) throw new AssertionError("语音动作或新答恢复失败");
            Row album=e.rows("job").get(1);
            if(!album.is("state",Engine.PAUSE)||album.n("cover")!=2||album.n("step")!=1) throw new AssertionError("暂停或改封面失败");
            String id=album.s("id");
            e.control(id,"继续");
            for(int i=0;i<20;i++) e.stepAll();
            e.control(id,"继续");
            e.control(list,"继续");
            e.stepAll();
            System.out.println("本机已回读 · 相册 "+Vault.hash(e.result(id))+" 清单 "+Vault.hash(e.result(list))+" · 新答 "+replies.size()+" 旧音 0（数字事件）");
            for(String answer:replies){
                Path speech=dir.resolve(Row.id()+".aiff");
                int status=new ProcessBuilder("/usr/bin/say","-v","Tingting","-o",speech.toString(),answer).start().waitFor();
                if(status!=0)throw new AssertionError("语音合成失败");
                Process decoder=new ProcessBuilder("ffmpeg","-v","error","-i",speech.toString(),"-f","s16le","-").start();
                byte[] samples=decoder.getInputStream().readAllBytes();
                boolean signal=false;
                for(byte value:samples) if(Math.abs(value)>8){signal=true;break;}
                if(decoder.waitFor()!=0||samples.length<4096||!signal)throw new AssertionError("音频为空");
                Files.delete(speech);
            }
            System.out.println("Tingting 离线新答音频 · 3/3 非空 · 未连接扬声器");
            try(Engine phone=new Engine(dir,"手机","controlled-copy".toCharArray(),"Android",true)){
                String key=Row.b64(Vault.random(32));
                e.pair(phone.me,"手机",key);phone.pair(e.me,"Mac",key);
                e.configure("model","是");
                Regression.send(e,phone);Regression.send(phone,e);
                String task=Regression.add(phone,ALBUM,false);
                phone.voice.heard=(n,text)->{
                    try{new Commands(phone).command(text,true);}
                    catch(Exception ex){throw new IllegalStateException(ex);}
                };
                phone.voice.submit(phone.voice.begin(),Files.readAllBytes(Paths.get(args[2])),false,Engine.LAN);
                for(int i=0;i<300&&!Regression.get(phone,task).is("state",Engine.PAUSE);i++){
                    Regression.send(phone,e);Regression.send(e,phone);Thread.sleep(100);
                }
                if(!Regression.get(phone,task).is("state",Engine.PAUSE))throw new AssertionError("转写中继失败");
                System.out.println("JVM 模拟手机发 PCM → Mac 真模型 → 模拟手机执行暂停并回执");
                Regression.send(phone,e);
                String duet=Regression.add(e,ALBUM,true);
                c.focus=duet;
                Regression.send(e,phone);
                byte[] same=Files.readAllBytes(Paths.get(args[2]));
                if(!e.voice.reserve()||!phone.voice.reserve())throw new AssertionError("会话未释放");
                phone.voice.heard=(n,text)->{throw new AssertionError("重复回应");};
                e.voice.submit(e.voice.begin(),same,true,Engine.LAN);
                phone.voice.submit(phone.voice.begin(),same,false,Engine.LAN);
                Regression.send(phone,e);Regression.send(e,phone);
                if(!phone.voice.status.contains("正在交互"))throw new AssertionError("未拒绝重复输入");
                if(result.poll(30,TimeUnit.SECONDS)==null||replies.size()!=4||!Regression.get(e,duet).is("state",Engine.PAUSE)
                    ||e.rows("audit").stream().filter(row->row.is("id",duet)&&row.s("action").startsWith("已暂停")).count()!=1)
                    throw new AssertionError("同一音频执行次数不符");
                System.out.println("同一 JVM 内两端同时提交同一段暂停 PCM，交互中 Mac 真模型回应 1，暂停 1 次，模拟手机收到忙碌");
            }
        }
    }
}
