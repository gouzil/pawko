package pawko;

import java.lang.reflect.*;
import java.net.Socket;
import java.nio.file.*;
import javax.swing.*;
import static pawko.ClientPeer.*;
import static pawko.Engine.*;
import static pawko.MacUiTest.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

public final class FieldPeer {
    static String id(Engine e,String kind){
        return e.rows("job").stream().filter(j->j.is("kind",kind)).findFirst().orElseThrow().s("id");
    }
    static void checkLan(String host) throws Exception {
        path(LAN);
        Field socket=Link.class.getDeclaredField("direct");socket.setAccessible(true);
        Socket direct=(Socket)socket.get(desk.link);
        check(direct!=null&&!direct.getInetAddress().isLoopbackAddress()&&direct.getLocalAddress().getHostAddress().equals(host));
        check(direct.getInetAddress().getHostAddress().equals(System.getenv("FIELD_PHONE")));
        check(desk.e.setting("relay").isEmpty());
        System.out.println("LAN verified · Mac interface and phone Wi-Fi address match · relay off");
    }
    static void events(Path work) throws Exception {
        Engine e=desk.e;
        e.configure("mode","自动通知");
        Path watch=Files.createDirectory(work.resolve("input"));
        Method observe=Pawko.class.getDeclaredMethod("observe",Desk.class,Path.class);observe.setAccessible(true);
        SwingUtilities.invokeAndWait(()->{
            try{observe.invoke(desk.ui,desk,watch);}catch(Exception ex){throw new IllegalStateException(ex);}
        });
        Files.write(watch.resolve("01.png"),Row.bytes(sample(ALBUM).get(0).s("img")),StandardOpenOption.CREATE_NEW);
        waitFor("Mac 测试目录实际事件",()->e.rows("event").size()==1);
        String generated=e.rows("event").get(0).s("job");
        waitFor("单图副本已导出",()->get(e,generated).is("state",DONE));
        String key=e.rows("event").get(0).s("id");
        desk.event(key,()->{throw new AssertionError("duplicate read");});
        check(e.start(ALBUM,sample(ALBUM),false,false,key).equals(generated)&&writes(e,generated)==1);
        denied(()->desk.c.issue("删除原件"));
        e.configure("exporter","紧凑");
        denied(()->desk.c.issue("分享相册"));
        check(java.util.Arrays.equals(Files.readAllBytes(watch.resolve("01.png")),Row.bytes(sample(ALBUM).get(0).s("img"))));
        Files.move(watch,work.resolve("moved"));
        Files.createDirectory(watch);
        Files.write(watch.resolve("02.png"),Row.bytes(sample(ALBUM).get(1).s("img")),StandardOpenOption.CREATE_NEW);
        waitFor("目录替换即停",()->desk.senseEnd==0);
        check(e.rows("event").size()==1);
        String held=add(e,LIST,true);
        e.control(held,"撤权");
        long frozen=get(e,held).n("step");
        Thread.sleep(2300);
        check(get(e,held).n("step")==frozen&&get(e,held).is("state",AUTH));
        System.out.println("A05 目录事件及重复通知写 1 · 删除和换插件分享均拒绝 · 原件不变 · 换源与撤权无后续动作");
        e.preference("日期");
        java.io.File[] files=new java.io.File[12];
        int n=0;
        for(Row photo:sample(ALBUM)){
            Path file=work.resolve("copy-"+n+".png");
            Files.write(file,Row.bytes(photo.s("img")),StandardOpenOption.CREATE_NEW);
            files[n++]=file.toFile();
        }
        desk.c.photos=Pawko.photos(files);
        desk.c.issue("这次倒序");
        desk.c.start(ALBUM);
        String id=desk.c.focus;
        check(get(e,id).is("sort","倒序")&&e.setting("sort").equals("日期")&&!desk.c.reverse);
        waitFor("本机选片推进",()->get(e,id).n("step")>0);
        e.control(id,"接管");
        long before=get(e,id).n("step");
        desk.type("只教我");
        Thread.sleep(5100);
        check(get(e,id).is("state",PAUSE)&&get(e,id).n("step")==before);
        e.control(id,"继续");
        waitFor("手动恢复至导出前复核",()->get(e,id).is("state",REVIEW));
        e.control(id,"继续");
        waitFor("手动确认导出",()->get(e,id).is("state",DONE));
        SwingUtilities.invokeLater(()->desk.execute(()->desk.ui.operation("预览",id)));
        see("加密保存，未外发");
        String html=new String(e.result(id),java.nio.charset.StandardCharsets.UTF_8);
        int offset=0;
        for(int i=11;i>=0;i--){
            int image=html.indexOf(desk.c.photos.get(i).s("img"),offset);
            check(image>=offset);
            offset=image+1;
        }
        check(writes(e,id)==1);
        System.out.println("12 份文件 API 读取，导出倒序 12/12 已核对，写入一次 "+Vault.hash(e.result(id)));
        System.out.println("A07 接管时步骤 "+before+"，只教我后保持 5 秒，继续导出，真实预览 · A08 日期 + 一次倒序");
    }
    static void invite(Path work,String host) throws Exception {
        String code=desk.link.start(host,"");
        Field listener=Link.class.getDeclaredField("listener");listener.setAccessible(true);
        java.net.ServerSocket server=null;
        for(int i=0;i<50&&server==null;i++){
            Thread.sleep(40);
            server=(java.net.ServerSocket)listener.get(desk.link);
        }
        check(server!=null&&server.isBound()&&server.getInetAddress() instanceof java.net.Inet4Address
            &&server.getInetAddress().equals(Link.local(host))&&server.getLocalPort()==Link.PORT);
        try(Socket self=new Socket()){
            self.connect(server.getLocalSocketAddress(),1300);
            System.out.println(System.currentTimeMillis()+" Mac Wi-Fi IPv4 listener · self TCP connected");
            self.getOutputStream().write(Vault.random(32));
            self.setSoTimeout(2000);
            check(self.getInputStream().readNBytes(32).length==32);
            System.out.println(System.currentTimeMillis()+" Mac self handshake start PASS");
        }catch(java.io.IOException ex){
            System.out.println(System.currentTimeMillis()+" Mac self check "+ex.getClass().getSimpleName());
            // A local diagnostic failure must not block testing the authorized phone.
        }
        Files.writeString(work.resolve("pair"),code,StandardOpenOption.WRITE);
        try{tap(UIManager.getString("OptionPane.yesButtonText"));}
        finally{
            System.out.println(System.currentTimeMillis()+" Mac listener active="+(!server.isClosed()&&server==listener.get(desk.link)));
        }
    }
    static void voiceAlbum(Path work,String host) throws Exception {
        Engine e=desk.e;
        Path signals=Paths.get(System.getenv("FIELD_AUDIO"));
        Voice.Model local=e.voice.model;
        check(local instanceof Omni);
        e.voice.model=new Voice.Model(){
            String first;
            public void cancel(){local.cancel();}
            public String recognize(byte[] pcm) throws Exception {
                int n=turns.incrementAndGet();
                checkLan(host);
                String hash=Vault.hash(pcm);
                if(n==1)first=hash;
                if(n==4)check(first.equals(hash)&&Files.exists(signals.resolve("stopped")));
                System.out.println(System.currentTimeMillis()+" Mac Omni "+n+" samples="+pcm.length/2+" digest="+hash);
                long start=System.nanoTime();
                try{
                    String text=local.recognize(pcm);
                    System.out.println("Mac MiniCPM-o "+n+" ms="+(System.nanoTime()-start)/1000000+" ASR="+text.replaceAll("\\s+"," "));
                    return text;
                }catch(Exception ex){
                    System.out.println("Mac Omni "+n+" "+ex.getClass().getSimpleName());
                    throw ex;
                }
            }
        };
        tap("设备");tap("切换配对端语音授权");
        invite(work,host);
        checkLan(host);
        waitFor("Redmi 发起语音相册",()->e.rows("job").size()==1);
        String album=id(e,ALBUM);
        waitFor("手机执行端暂停",()->get(e,album).is("state",PAUSE));
        Row stop=get(e,album);
        waitFor("第二张封面",()->get(e,album).n("cover")==2);
        check(turns.get()==3&&stop.n("step")>0&&stop.n("step")==get(e,album).n("step"));
        System.out.println("Redmi "+album.substring(0,6)+" stop="+stop.s("time")+" step="+stop.s("step")+" cover=2");
        Files.createFile(signals.resolve("stop"));
        waitFor("仅本次模型已退出",()->Files.exists(signals.resolve("stopped")));
        e.control(album,"继续");
        String command=e.lastSent();
        waitFor("手机继续回执",()->e.rows("receipt").stream().anyMatch(r->r.is("id",album)&&r.is("cmd",command)&&r.is("result",RUN)));
        System.out.println("Redmi ack="+e.rows("receipt").get(0).s("time"));
        waitFor("手机完成",()->get(e,album).is("state",DONE));
        waitFor("本机明确报错",()->e.voice.status.contains("本地模型不可用"));
        checkLan(host);
        Row job=get(e,album);
        check(turns.get()==4&&job.is("exec",e.setting("peer"))&&job.n("term")==1&&writes(e,album)==0&&e.rows("job").size()==1);
        System.out.println(e.voice.status+" · Mac writes=0 · Redmi sha="+job.s("sha"));
        waitFor("手机结束直连",()->e.route().equals(OFF));
        System.out.println("Mac voice PASS");
    }
    static void session(Path work,boolean voice) throws Exception {
        String host=System.getenv("FIELD_MAC");
        check(Link.local(host).isSiteLocalAddress());
        launch();
        if(voice){voiceAlbum(work,host);return;}
        Engine e=desk.e;
        invite(work,host);
        waitFor("单边同意未配对",()->desk.link.note.contains("配对被拒绝")&&e.setting("key").isEmpty());
        invite(work,host);
        checkLan(host);
        e.configure("sync","是");
        waitFor("手机日期偏好抵达 Mac",()->e.setting("sort").equals("日期"));
        tap("任务");tap("确认执行");
        waitFor("Mac 相册和 Android 清单",()->e.rows("job").size()==2);
        String album=id(e,ALBUM),list=id(e,LIST);
        check(get(e,album).is("exec",e.me)&&get(e,list).is("exec",e.setting("peer")));
        String albumSource=get(e,album).s("digest"),listSource=get(e,list).s("digest");
        type("进度");see("当前任务状态");
        waitFor("相册定向停步",()->get(e,album).is("state",PAUSE)&&get(e,album).n("cover")==2);
        Row stopped=get(e,album);
        long step=get(e,list).n("step");
        waitFor("清单单独推进",()->get(e,list).n("step")>step);
        check(stopped.n("step")==get(e,album).n("step"));
        System.out.println("album="+album.substring(0,6)+" cover=2 stop="+stopped.s("time")+" step="+stopped.s("step")+" list="+step+"→"+get(e,list).n("step"));
        e.control(list,"暂停");
        waitFor("Android 暂停回执",()->e.rows("out").isEmpty()&&get(e,list).is("state",PAUSE));
        Row old;
        synchronized(e){e.control(list,"继续");old=e.rows("out").get(0);}
        waitFor("继续已回执",()->e.rows("out").isEmpty()&&get(e,list).is("state",RUN));
        desk.link.close();
        check(e.control(list,"暂停").contains("尚未确认"));
        long last=get(e,list).n("step");
        System.out.println(System.currentTimeMillis()+" 仅断开 Mac 测试连接 · 尚未确认停止");
        Thread.sleep(2500);
        desk.link.start(host,"");checkLan(host);
        waitFor("重连后暂停",()->e.rows("out").isEmpty()&&get(e,list).is("state",PAUSE));
        long frozen=get(e,list).n("step");
        Row ack=e.rows("receipt").stream().filter(row->row.is("id",list)).findFirst().orElseThrow();
        check(ack.is("result",PAUSE));
        System.out.println("手机清单 "+list.substring(0,6)+" 离线最后进度 "+last+" → "+frozen+" ack="+ack.s("time"));
        Method replace=Engine.class.getDeclaredMethod("replace",Row.class);replace.setAccessible(true);
        synchronized(e){replace.invoke(e,old);}
        waitFor("旧继续已明确拒绝",()->e.rows("receipt").stream().anyMatch(r->r.is("cmd",old.s("cmd"))&&r.s("result").contains("拒绝")));
        Thread.sleep(1100);
        check(get(e,list).n("step")==frozen&&get(e,list).is("state",PAUSE));
        desk.link.close();
        tap("全部停下  ⌃⇧.");see("尚未确认停止");
        e.preference("倒序");
        System.out.println(System.currentTimeMillis()+" 全停 · 尚未确认停止");
        Thread.sleep(4200);
        desk.link.start(host,"");checkLan(host);see("已回执");
        Row all=e.rows("receipt").stream().filter(r->r.is("id","all")).findFirst().orElseThrow();
        check(all.is("result","已停止")&&get(e,list).n("step")==frozen);
        System.out.println("Android 全停回执 "+all.s("time")+" 清单 "+frozen);
        waitFor("手机离线遗忘优先",()->e.setting("deleted").equals("是")&&e.setting("sort").equals("原序"));
        e.control(album,"接管");see("已交还控制");
        check(get(e,album).n("step")==stopped.n("step"));
        tap("交接");tap(UIManager.getString("OptionPane.yesButtonText"));
        waitFor("手机接手相册",()->get(e,album).is("exec",e.setting("peer"))&&!get(e,album).is("state",WAIT));
        waitFor("清单反向交接",()->get(e,list).is("state",WAIT));
        e.accept(list);
        waitFor("Mac 接手清单",()->get(e,list).is("exec",e.me));
        waitFor("Mac 清单复核",()->get(e,list).is("state",REVIEW)||get(e,list).is("state",DONE));
        if(get(e,list).is("state",REVIEW))e.control(list,"继续");
        waitFor("两端完成",()->get(e,list).is("state",DONE)&&get(e,album).is("state",DONE));
        check(get(e,list).n("term")==2&&get(e,album).n("term")==2&&writes(e,list)==1&&writes(e,album)==0);
        check(get(e,list).is("exec",e.me)&&get(e,album).is("exec",e.setting("peer")));
        check(get(e,list).is("digest",listSource)&&get(e,album).is("digest",albumSource));
        for(Row row:e.rows("audit"))if(row.is("action","写入权已交出")||row.is("action","本机写入一次")
                ||row.s("action").contains("接手确认 · 复用已选副本"))
            System.out.println(row.s("time")+" Mac "+row.s("id").substring(0,6)+" step="+row.s("step")+
                " term="+row.s("term")+" "+row.s("action"));
        System.out.println("both inputs unchanged · Mac album writes=0 list writes=1 term=2");
        byte[] output=e.result(list);
        String html=new String(output,java.nio.charset.StandardCharsets.UTF_8);
        check(html.split("<li>",-1).length==ITEMS.length+1);
        int index=0;
        for(String item:ITEMS){
            int next=html.indexOf("<li>□ "+item+"</li>",index);
            check(next>=index);
            index=next+1;
        }
        e.saveCopy(list,work);
        check(java.util.Arrays.equals(output,Files.readAllBytes(work.resolve("Pawko-"+list+".html"))));
        System.out.println("Mac 16/16 清单写 1 另存回读 "+Vault.hash(output)+" · 相册写 0 手机回执 "+get(e,album).s("sha"));
        Files.writeString(work.resolve("result"),album+" "+get(e,album).s("sha"),StandardOpenOption.CREATE_NEW);
        waitFor("手机再次更改偏好",()->e.setting("sort").equals("日期"));
        String active=add(e,LIST,true);
        waitFor("撤销前测试清单",()->get(e,active).n("step")>=2);
        tap("设备");tap("撤销配对");tap(UIManager.getString("OptionPane.yesButtonText"));see("未配对");
        check(e.setting("key").isEmpty()&&e.setting("relay").isEmpty());
        long before=get(e,active).n("step");
        desk.link.start(host,"");
        desk.type("这次倒序");
        desk.c.start(ALBUM);
        String after=desk.c.focus;
        check(get(e,after).is("sort","倒序")&&!desk.c.reverse);
        Thread.sleep(4200);
        check(e.route().equals(OFF)&&get(e,after).n("step")>0);
        check(get(e,active).n("step")>before&&get(e,active).is("state",RUN)&&e.setting("peer").isEmpty());
        check(desk.link.note.contains("身份校验未通过"));
        System.out.println("Mac 撤销后旧密钥重连被拒 · 新相册仅本机 · 旧端暂停未生效 "+before+" → "+get(e,active).n("step"));
        check(e.setting("sort").equals("日期"));
        System.out.println("已同步日期保持 · 一次倒序已消费");
        tap("锁定 / 切换");identity();tap("任务");see("还没有任务");tap("隐私");see("原序 ·");
        System.out.println("Mac physical PASS");
    }
    public static void main(String[] args){
        try{
            Path work=Paths.get(args[0]);
            System.setProperty("user.home",work.toString());
            check(System.getProperty("java.home","").contains("/Pawko.app/Contents/runtime/"));
            for(Class<?> c:new Class<?>[]{Pawko.class,Desk.class,Link.class,Engine.class})
                check(c.getProtectionDomain().getCodeSource().getLocation().toString().endsWith("Pawko.app/Contents/app/Pawko.jar"));
            if(args.length==2&&args[1].equals("live")){
                launch();LiveSpeech.observe(desk);return;
            }else if(args.length==2&&args[1].equals("local")){
                launch();events(work);
            }else session(work,args.length==2&&args[1].equals("voice"));
            System.exit(0);
        }catch(Throwable ex){
            System.out.println("FAILED "+ex.getClass().getSimpleName());
            for(StackTraceElement f:ex.getStackTrace())if(f.getClassName().startsWith("pawko."))System.out.println(f.getMethodName()+" line "+f.getLineNumber());
            System.exit(1);
        }
    }
}
