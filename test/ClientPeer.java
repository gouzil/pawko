package pawko;

import java.lang.reflect.*;
import java.net.*;
import java.nio.file.*;
import java.util.concurrent.atomic.*;
import java.util.function.BooleanSupplier;
import javax.swing.*;
import static pawko.Engine.*;
import static pawko.Travel.*;
import static pawko.Regression.*;
import static pawko.MacUiTest.*;

/** Runs the Swing entry point and client code from the built .app jar, not the MacPeer test executor. */
public final class ClientPeer {
    static Desk desk;
    static Relay server;
    static boolean speech;
    static AtomicInteger turns=new AtomicInteger();
    static void serve(Path work,String token) throws Exception {
        Relay running=new Relay(Relay.tls(work.resolve("tls.p12"),System.getenv("PAWKO_STORE_PASSWORD").toCharArray()),
                InetAddress.getByName(LOOP),42617,token);
        server=running;
        Link.background(()->{try{running.serve();}catch(java.io.IOException ignored){}});
    }
    static final String LOOP="127.0.0.1";
    static final String ENDPOINT=LOOP+":42617";
    static void waitFor(String label,BooleanSupplier condition) throws Exception {
        long limit=System.nanoTime()+(speech?150:35)*1_000_000_000L;
        while(!condition.getAsBoolean()){
            if(System.nanoTime()>limit)throw new AssertionError(label+" "+desk.link.note+" "+desk.e.route());
            Thread.sleep(80);
        }
        System.out.println(System.currentTimeMillis()+" "+label);
    }
    static void path(String expected) throws Exception {waitFor("Mac path "+expected,()->desk.e.route().equals(expected));}
    static void launch() throws Exception {
        AtomicReference<Pawko> app=new AtomicReference<>();
        Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
        SwingUtilities.invokeAndWait(()->{
            try{Pawko client=new Pawko();app.set(client);open.invoke(client);}
            catch(Exception e){throw new IllegalStateException(e);}
        });
        identity();
        Field field=Pawko.class.getDeclaredField("desk");field.setAccessible(true);
        desk=(Desk)field.get(app.get());
    }
    static void spoken(Engine mac,String album,String list) throws Exception {
        waitFor("语音定向停止",()->get(mac,album).is("state",PAUSE)&&get(mac,album).n("cover")==2);
        Row stopped=get(mac,album);
        System.out.println("Mac 相册 "+album.substring(0,6)+" step="+stopped.s("step")+" ack="+stopped.s("time")+" cover=2 · 清单 "+get(mac,list).s("state"));
        long step=get(mac,list).n("step");
        check(stopped.n("step")<stopped.n("count")&&get(mac,list).is("state",RUN));
        waitFor("清单持续推进",()->get(mac,list).n("step")>step);
        check(get(mac,album).n("step")==stopped.n("step"));
        System.out.println("相册 "+stopped.n("step")+"/60 暂停不变，手机清单 "+step+" → "+get(mac,list).n("step"));
        waitFor("手机清单独立完成",()->get(mac,list).is("state",DONE));
        waitFor("改口为第一张",()->get(mac,album).n("cover")==1);
        waitFor("再次选第二张",()->get(mac,album).n("cover")==2);
        waitFor("语音请求接手",()->get(mac,album).s("why").contains("接手"));
        check(get(mac,album).n("step")==stopped.n("step")&&get(mac,album).is("state",PAUSE));
        tap("交接");tap(UIManager.getString("OptionPane.yesButtonText"));
        waitFor("手机相册完成",()->get(mac,album).is("state",DONE));
        check(get(mac,album).is("exec",mac.setting("peer"))&&get(mac,album).n("term")==2);
        check(get(mac,album).n("cover")==2&&writes(mac,album)==0&&writes(mac,list)==0);
        waitFor("九段音频已处理",()->turns.get()==9);
        path(OFF);
        check(turns.get()==9&&mac.rows("job").size()==2);
        System.out.println("实际客户端 · Android 本地写入，Mac 两项写入均 0，手机回执相册 "+
            get(mac,album).s("sha")+" 清单 "+get(mac,list).s("sha"));
    }
    static void scenario(Path work,String token) throws Exception {
        Engine mac=desk.e;
        Files.writeString(work.resolve("invite"),desk.link.start(LOOP,""),StandardOpenOption.CREATE_NEW);
        tap(UIManager.getString("OptionPane.yesButtonText"));
        path(LAN);
        desk.link.relay(ENDPOINT,token);
        if(speech){
            // Give the slow cold model time to interrupt an active real-clock task.
            desk.c.photos=new java.util.ArrayList<>();
            for(int i=0;i<5;i++)desk.c.photos.addAll(sample(ALBUM));
            Voice.Model local=mac.voice.model;
            mac.voice.model=new Voice.Model(){
                public void cancel(){local.cancel();}
                public String recognize(byte[] pcm) throws Exception {
                    long start=System.currentTimeMillis();
                    String text;
                    try{ text=local.recognize(pcm); }
                    catch(Exception failure){
                        System.out.println("模型未完成 · "+failure.getClass().getSimpleName()+" ms="+(System.currentTimeMillis()-start));
                        throw failure;
                    }
                    System.out.println("音频 "+turns.incrementAndGet()+" "+mac.route()+" Mac MiniCPM-o pcm="+pcm.length/2+
                        " ms="+(System.currentTimeMillis()-start)+" ASR="+text.replaceAll("\\s+"," "));
                    return text;
                }
            };
            tap("设备");tap("切换配对端语音授权");
        }
        if(speech)waitFor("手机已发起组合",()->!mac.rows("request").isEmpty());
        tap("任务");tap("确认执行");
        waitFor("Mac 已受理",()->mac.rows("job").size()==2);
        String album=mac.rows("job").stream().filter(j->j.is("kind",ALBUM)).findFirst().orElseThrow().s("id");
        String list=mac.rows("job").stream().filter(j->j.is("kind",LIST)).findFirst().orElseThrow().s("id");
        waitFor("后台推进",()->get(mac,album).n("step")>=5);
        desk.link.start("","");
        path(RELAY);
        if(speech){spoken(mac,album,list);return;}
        waitFor("相册停止",()->get(mac,album).is("state",PAUSE)&&get(mac,album).n("cover")==2);
        Row first=get(mac,album);
        long step=get(mac,list).n("step");
        waitFor("清单继续",()->get(mac,list).n("step")>step);
        check(first.n("step")==get(mac,album).n("step"));
        System.out.println("album="+album.substring(0,6)+" cover=2 stop="+first.s("time")+" step="+first.s("step")+" list="+step+"→"+get(mac,list).n("step"));
        mac.control(list,"暂停");
        waitFor("清单暂停回执",()->get(mac,list).is("state",PAUSE)&&mac.rows("out").isEmpty());
        Row old;
        synchronized(mac){
            mac.control(list,"继续");
            old=mac.rows("out").get(0);
        }
        waitFor("继续确认",()->get(mac,list).is("state",RUN)&&mac.rows("out").isEmpty());
        server.close();
        path(OFF);
        long before=get(mac,list).n("step");
        check(mac.control(list,"暂停").contains("尚未确认"));
        check(mac.status(get(mac,list)).contains("尚未确认"));
        System.out.println("Mac 离线申请暂停清单 · 尚未确认停止");
        Thread.sleep(2200);
        serve(work,token);
        path(RELAY);
        waitFor("重连停止回执",()->get(mac,list).is("state",PAUSE)&&mac.rows("out").isEmpty());
        long checkpoint=get(mac,list).n("step");
        Row ack=mac.rows("receipt").stream().filter(r->r.is("id",list)).findFirst().orElseThrow();
        check(ack.is("result",PAUSE));
        System.out.println("Android 清单离线最后已知 "+before+" → 停止 "+checkpoint+" 回执 "+ack.s("time"));
        // Re-enqueue an actual old command; the client must send it over the re-established TLS path.
        Method replace=Engine.class.getDeclaredMethod("replace",Row.class);replace.setAccessible(true);
        synchronized(mac){replace.invoke(mac,old);}
        waitFor("旧继续被 Android 拒绝",()->mac.rows("receipt").stream()
            .anyMatch(r->r.is("cmd",old.s("cmd"))&&r.s("result").contains("拒绝")));
        Thread.sleep(1200);
        check(get(mac,list).n("step")==checkpoint&&get(mac,list).is("state",PAUSE));
        server.close();path(OFF);
        tap("全部停下  ⌃⇧.");see("尚未确认停止");
        check(mac.stopReport().contains("尚未确认停止"));
        System.out.println(System.currentTimeMillis()+" Mac 全停，Android 未确认");
        Thread.sleep(1800);
        serve(work,token);path(RELAY);see("已回执");
        Row all=mac.rows("receipt").stream().filter(r->r.is("id","all")).findFirst().orElseThrow();
        check(all.is("result","已停止")&&get(mac,list).n("step")==checkpoint);
        System.out.println("Android 全停回执 "+all.s("time")+"，清单仍在 "+checkpoint);
        Thread.sleep(1250);
        desk.link.start(LOOP,"");path(LAN);
        mac.control(album,"交接");
        waitFor("Android 接手",()->!get(mac,album).is("exec",mac.me)&&!get(mac,album).is("state",WAIT));
        waitFor("反向清单副本",()->get(mac,list).is("state",WAIT));
        mac.accept(list);
        waitFor("Mac 清单接手",()->get(mac,list).is("exec",mac.me));
        waitFor("清单末步",()->get(mac,list).is("state",REVIEW)||get(mac,list).is("state",DONE));
        if(get(mac,list).is("state",REVIEW))mac.control(list,"继续");
        waitFor("双端完成",()->get(mac,list).is("state",DONE)&&get(mac,album).is("state",DONE));
        check(writes(mac,list)==1&&writes(mac,album)==0&&get(mac,album).n("cover")==2);
        String body=new String(mac.result(list),java.nio.charset.StandardCharsets.UTF_8);
        for(String item:ITEMS)check(body.contains(item));
        Files.writeString(work.resolve("sha"),get(mac,album).s("sha"));
        Files.writeString(work.resolve("album"),album);
        check(get(mac,album).n("term")==2&&get(mac,list).n("term")==2);
        check(get(mac,album).is("exec",mac.setting("peer"))&&get(mac,list).is("exec",mac.me));
        System.out.println("相册和清单写入代次均为 2，原端已交出写入权");
        System.out.println("Mac 清单 "+list.substring(0,6)+" 从 "+checkpoint+" 接力，16/16 只写 1 · "+Vault.hash(mac.result(list)));
        System.out.println("Mac 相册 "+album.substring(0,6)+" 写入 0 · 手机回执 "+get(mac,album).s("sha"));
        Thread.sleep(3500);
        desk.link.start("","");
        Thread.sleep(2500);
        check(mac.route().equals(OFF));
        System.out.println("手机关闭中转 · Mac 仅中转不可达");
        desk.link.start(LOOP,"");path(LAN);
        Thread.sleep(3200);
        desk.link.start("","");path(RELAY);
        String active=add(mac,LIST,true);
        waitFor("中转上同步撤销前清单",()->get(mac,active).n("step")>=3);
        tap("设备");tap("撤销配对");tap(UIManager.getString("OptionPane.yesButtonText"));see("未配对");
        check(mac.route().equals(OFF)&&mac.setting("key").isEmpty()&&mac.setting("relay").isEmpty());
        long beforeRevoke=get(mac,active).n("step");
        String hidden=add(mac,ALBUM,true);
        Thread.sleep(8000);
        check(mac.route().equals(OFF)&&get(mac,active).is("state",RUN)&&get(mac,hidden).n("step")>0);
        System.out.println("Mac 撤销后拒绝旧绑定 · 清单 "+beforeRevoke+" → "+get(mac,active).n("step")+" · 新相册仅本机");
        System.out.println("Mac packaged jar + Android APK · PASS");
    }
    public static void main(String[] args){
        try{
            Path work=Paths.get(args[0]);
            speech=args[1].equals("speech");
            System.setProperty("user.home",work.toString());
            System.setProperty("javax.net.ssl.trustStore",work.resolve("trust.p12").toString());
            System.setProperty("javax.net.ssl.trustStorePassword",System.getenv("PAWKO_STORE_PASSWORD"));
            check(System.getProperty("jpackage.app-path","").endsWith("/Pawko.app/Contents/MacOS/Pawko"));
            check(System.getProperty("java.home","").contains("/Pawko.app/Contents/runtime/"));
            System.out.println("Mac jpackage 启动器和随包运行时 · 测试副本 · 正式客户端 JAR");
            for(Class<?> c:new Class<?>[]{Pawko.class,Desk.class,Engine.class,Link.class})
                check(c.getProtectionDomain().getCodeSource().getLocation().toString().endsWith("Pawko.app/Contents/app/Pawko.jar"));
            String token=System.getenv("PAWKO_RELAY_TOKEN");
            serve(work,token);
            try{launch();scenario(work,token);}finally{server.close();}
            System.exit(0);
        }catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
