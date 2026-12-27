package pawko;

import java.awt.Color;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import javax.swing.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Scoped checks for the field cases. These do not imply hardware acceptance. */
public final class Acceptance {
    static final class TestUi implements Desk.UI {
        int stopped;
        public void later(Runnable r){r.run();}
        public void confirm(String description,Desk.Step yes){throw new AssertionError();}
        public void operation(String action,String id){throw new AssertionError();}
        public void silence(){}
        public void speak(String text){}
        public void stopCapture(){stopped++;}
    }
    static void exif(){
        java.nio.ByteBuffer meta=java.nio.ByteBuffer.allocate(76);
        meta.putShort((short)0xffd8).putShort((short)0xffe1).putShort((short)72);
        meta.putInt(0x45786966).putShort((short)0);
        meta.putShort((short)0x4d4d).putShort((short)42).putInt(8);
        meta.putShort((short)1).putShort((short)0x8769).putShort((short)4).putInt(1).putInt(26).putInt(0);
        meta.putShort((short)1).putShort((short)0x9003).putShort((short)2).putInt(20).putInt(44).putInt(0);
        meta.put("2026:12:26 10:11:12".getBytes(UTF_8)).put((byte)0);
        check(taken(meta.array(),1)==java.time.Instant.parse("2026-12-26T10:11:12Z").toEpochMilli());
        for(int size=0;size<76;size++)check(taken(Arrays.copyOf(meta.array(),size),1)==1);
    }
    static void capture(String marker) throws Exception {
        SwingUtilities.invokeAndWait(()->{
            JPanel group=new JPanel(null);group.setSize(200,90);
            JPanel selected=new JPanel();selected.setOpaque(true);selected.setBackground(Color.BLUE);
            JViewport view=new JViewport();view.setView(selected);
            view.setBounds(0,0,100,90);selected.setSize(100,90);
            group.add(view);
            JPanel neighbor=new JPanel();neighbor.setBackground(Color.MAGENTA);neighbor.setBounds(100,0,100,90);
            neighbor.add(new JLabel(marker));group.add(neighbor);
            BufferedImage pixels=Pawko.capture(view);
            check(pixels.getWidth()==100&&pixels.getHeight()==90);
            for(int x=0;x<100;x++)for(int y=0;y<90;y++)check(pixels.getRGB(x,y)==Color.BLUE.getRGB());
            pixels.flush();
        });
    }
    static void voice() throws Exception {
        Voice v=new Voice();
        AtomicInteger cancellations=new AtomicInteger();
        List<String> played=new ArrayList<>();
        v.speak=played::add;
        v.model=new Voice.Model(){
            public void cancel(){cancellations.incrementAndGet();}
            public String recognize(byte[] pcm){return "嗯";}
        };
        for(int when:new int[]{2,15,29}){
            long original=v.begin();
            Voice.Listener listener=new Voice.Listener(v,(n,pcm)->v.say(n,"新答"));
            byte[] active=new byte[640];Arrays.fill(active,(byte)12);
            for(int i=0;i<when;i++)v.say(original,"音");
            listener.frame(active,640);listener.frame(active,640);
            check(!v.current(original));
            v.say(original,"旧音");
            for(int i=0;i<10;i++)listener.frame(active,640);
            for(int i=0;i<30;i++)listener.frame(new byte[640],640);
            check(played.get(played.size()-1).equals("新答")&&!played.contains("旧音"));
        }
        check(cancellations.get()>=6);
        System.out.println("A03 部分 · 合成帧早/中/晚，旧轮回流 0，新答 3/3；无声学计时");
    }
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("pawko-accept");
        try(Engine a=new Engine(dir,"甲",pass(),MAC,true);Engine b=new Engine(dir,"手机",pass(),PHONE,true);
            Engine other=new Engine(dir,"乙",pass(),MAC,true)){
            String secret=Row.b64(Vault.random(32));
            a.pair(b.me,"手机",secret);b.pair(a.me,"甲",secret);send(a,b);send(b,a);
            String id=add(a,ALBUM,false);
            denied(()->other.control(id,"暂停"));
            byte[] encrypted=Vault.seal(Row.bytes(secret),"frame",new byte[]{1,2,3});
            encrypted[9]^=1;
            denied(()->Vault.open(Row.bytes(secret),"frame",encrypted));
            denied(()->Link.local("example.com"));
            System.out.println("A01 部分 · 跨身份拒绝，密文异常拒绝，直连拒绝公共域名");
            run(a,3);send(a,b);check(get(b,id).n("step")==3);
            System.out.println("A02 部分 · 对齐真实选片步骤 3，跨平台另见 AVD 记录");
            voice();
            AtomicInteger calls=new AtomicInteger();
            a.voice.model=new Voice.Model(){
                public void cancel(){}
                public String recognize(byte[] data){calls.incrementAndGet();return "暂停相册";}
            };
            a.configure("model","是");
            a.voice.reserve();
            b.voice.submit(b.voice.begin(),new byte[6400],false,LAN);send(b,a);send(a,b);
            check(b.voice.status.contains("正在交互")&&calls.get()==0);
            a.voice.release();
            List<String> heard=new ArrayList<>();
            b.voice.heard=(n,text)->heard.add(text);
            b.voice.submit(b.voice.begin(),new byte[6400],false,LAN);send(b,a);
            for(int i=0;i<10&&heard.isEmpty();i++){Thread.sleep(50);send(a,b);}
            check(heard.size()==1&&calls.get()==1);
            // The user's next turn can arrive before an empty synchronization packet.
            b.voice.submit(b.voice.begin(),new byte[6400],false,LAN);send(b,a);
            for(int i=0;i<10&&heard.size()==1;i++){Thread.sleep(50);send(a,b);}
            send(b,a);send(a,b);check(heard.size()==2&&calls.get()==2);
            CountDownLatch started=new CountDownLatch(1),canceled=new CountDownLatch(1);
            a.voice.model=new Voice.Model(){
                public void cancel(){canceled.countDown();}
                public String recognize(byte[] data) throws Exception {
                    if(data[0]==0){
                        started.countDown();canceled.await(2,TimeUnit.SECONDS);
                        return "过期";
                    }
                    return "新答";
                }
            };
            b.voice.submit(b.voice.begin(),new byte[6400],false,LAN);send(b,a);
            check(started.await(2,TimeUnit.SECONDS));
            byte[] next=new byte[6400];next[0]=1;
            b.voice.submit(b.voice.begin(),next,false,LAN);send(b,a);
            for(int i=0;i<10&&heard.size()==2;i++){Thread.sleep(50);send(a,b);}
            send(b,a);send(a,b);
            check(canceled.getCount()==0&&heard.size()==3&&heard.get(2).equals("新答"));
            System.out.println("A03 两轮连续到达均只答一次，未完成上一轮时改口仅返回新答");
            System.out.println("A03 部分 · Mac 正在交互时拒绝重复输入，独立轮次只答一次（模拟推理）");
            String marker=Row.id();
            capture(marker);
            String dimension="300 × 180";
            check(Pawko.windowResult(dimension).contains(dimension));
            check(!Pawko.windowResult(dimension+" "+marker).contains(marker));
            String[] stages={"取消选窗","未授权","选窗器启动失败","屏幕不可用","系统已停止共享","超时","来源已变化","取帧失败"};
            for(int i=0;i<stages.length;i++)check(Pawko.windowFailure(i+2).contains(stages[i]));
            check(Pawko.windowFailure(99).contains("暂停"));
            System.out.println("A04 取消、授权、选窗器、屏幕、系统停止、超时、来源及取帧错误可区分");
            for(boolean dictation:new boolean[]{false,true}){
                String data=Row.b64(new byte[6400]);
                String msg=Omni.message(data,dictation);
                check(msg.contains("\"role\":\"user\",\"content\":[{\"type\":\"audio\",\"data\":\""+data+"\"}]"));
                check(!msg.contains(marker)&&!msg.contains("\"image\"")&&!msg.contains(dimension));
            }
            TestUi ui=new TestUi();
            try(Desk desk=new Desk(a,ui,msg->false)){
                desk.watch("指定目录");
                desk.pause(true);check(desk.senseEnd==0&&ui.stopped==1&&a.sensorPending());
                send(a,b);send(b,a);check(!a.sensorPending());
                String record=new String(a.myData(),UTF_8);
                check(!record.contains(marker)&&!record.contains(dimension));
                System.out.println("A04 模型两种请求均仅含音频输入，尺寸外输出被拒，记录无测试标记");
                System.out.println("A04 部分 · 指定预览 9000 像素，邻区唯一色 0，全端暂停后收到回执");
                a.configure("mode","自动通知");
                desk.watch("指定目录");
                AtomicInteger reads=new AtomicInteger();
                Desk.Load images=()->{reads.incrementAndGet();return sample(ALBUM);};
                desk.event("same",images);desk.event("same",images);
                check(reads.get()==1&&a.rows("event").size()==1);
                String event=a.rows("event").get(0).s("job");
                desk.c.focus=event;
                desk.c.issue("用第二张图片作封面");
                denied(()->desk.c.issue("不要用第一张照片作为封面"));
                denied(()->desk.c.issue("用第一张或第二张做封面"));
                check(get(a,event).n("cover")==2);
                desk.c.issue("好的，我会用第一张照片作为封面。");
                check(get(a,event).n("cover")==1);
                denied(()->desk.c.issue("删除原片"));denied(()->desk.c.issue("发群"));
                a.configure("exporter","紧凑");denied(()->desk.c.issue("分享相册"));
                run(a,14);check(writes(a,event)==1);
                String locked=add(a,LIST,false);
                a.control(locked,"撤权");run(a,2);
                check(get(a,locked).n("step")==0);denied(()->a.control(locked,"继续"));
                desk.pause(false);desk.event("after",images);check(reads.get()==1);
                System.out.println("A05 部分 · 同事件 2 次导出 1，撤权后新增步骤 0，分享删除拒绝");
                a.voice.model=null;
                a.voice.submit(a.voice.begin(),new byte[8000],true,OFF);
                for(int i=0;i<10&&!a.voice.status.contains("不可用");i++)Thread.sleep(50);
                check(a.voice.status.contains("不可用")&&a.setting("relay").isEmpty());
                System.out.println("A06 部分 · 本地模型缺失返回不可用，无备用云客户端");
                String manual=add(a,ALBUM,false);
                a.control(manual,"接管");desk.c.issue("只教我怎么换封面");run(a,4);
                check(get(a,manual).n("step")==0&&get(a,manual).is("state",PAUSE));
                check(new String(a.result(event),UTF_8).contains("封面"));
                System.out.println("A07 部分 · 接管后 4 轮无动作，只教我无副作用，产物已回读");
                exif();a.configure("sync","是");b.configure("sync","是");
                send(b,a);send(a,b);b.preference("日期");send(b,a);
                String reversed=a.start(ALBUM,sample(ALBUM),true,true,"");
                check(get(a,reversed).is("sort","倒序")&&a.setting("sort").equals("日期"));
                a.preference("遗忘");b.preference("倒序");send(b,a);send(a,b);
                check(a.setting("deleted").equals("是")&&b.setting("deleted").equals("是")&&other.setting("sort").equals("原序"));
                System.out.println("A08 部分 · 一次例外保留长期值，离线冲突删除优先，乙无偏好");
            }
        }
        System.out.println("Scoped PASS · A09–A13 另见 network 与 avd");
    }
}
