package pawko;

import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.atomic.*;
import java.util.function.BooleanSupplier;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

public final class NetworkTest {
    static void until(String label,BooleanSupplier ok) throws Exception {
        long start=System.nanoTime();
        while(!ok.getAsBoolean()){
            if(System.nanoTime()-start>18_000_000_000L) throw new AssertionError(label+" timed out");
            Thread.sleep(40);
        }
        System.out.println(label+" "+(System.nanoTime()-start)/1000000+" ms");
    }
    static boolean state(Engine e,String id,String expected){
        return e.rows("job").stream().anyMatch(j->j.is("id",id)&&j.is("state",expected));
    }
    static void connect(Engine a,Engine b,String expected) throws Exception {
        until("path "+expected,()->a.route().equals(expected)&&b.route().equals(expected));
    }
    public static void main(String[] args) throws Exception {
        String loop="127.0.0.1";
        String password=System.getenv("PAWKO_STORE_PASSWORD"),token=System.getenv("PAWKO_RELAY_TOKEN");
        Path tmp=Files.createTempDirectory("pawko-net");
        int port;
        try(ServerSocket s=new ServerSocket(0,1,InetAddress.getByName(loop))){port=s.getLocalPort();}
        AtomicInteger confirms=new AtomicInteger();
        AtomicBoolean approve=new AtomicBoolean();
        Link.Approval prompt=msg->{confirms.incrementAndGet();return approve.get();};
        try(Relay server=new Relay(Relay.tls(Paths.get(args[0]),password.toCharArray()),InetAddress.getByName(loop),0,token);
            Engine a=new Engine(tmp,"Mac",pass(),MAC,true);Engine b=new Engine(tmp,"Android",pass(),PHONE,true);
            Link one=new Link(a,prompt,port); Link two=new Link(b,prompt,port)){
            Link.background(()->{try{server.serve();}catch(IOException ignored){}});
            String endpoint=loop+":"+server.port();
            System.out.println("本机回环 · 临时 TLS 证书 · 两个 JVM 客户端实例 · 非双真机");
            two.start(loop,one.start(loop,""));
            until("双端拒绝",()->confirms.get()==2);
            Thread.sleep(350);
            check(!a.paired(b.me)&&!b.paired(a.me));
            approve.set(true);
            two.start(loop,one.start(loop,""));
            connect(a,b,LAN);
            check(confirms.get()==4&&a.paired(b.me)&&b.paired(a.me));
            String album=b.request(ALBUM);
            until("手机发起 Mac 待确认",()->a.rows("request").size()==1);
            a.answer(album,sample(ALBUM),false);
            String list=add(b,LIST,false);
            run(a,3);run(b,3);
            until("两端进度",()->state(b,album,RUN)&&state(a,list,RUN));
            one.relay(endpoint,token);two.relay(endpoint,token);
            two.start("","");
            connect(a,b,RELAY);
            b.control(album,"暂停换封面");
            until("中转暂停回执",()->state(b,album,PAUSE)&&b.rows("out").isEmpty());
            run(b,3); check(get(b,list).n("step")==6&&get(a,album).n("cover")==2);
            two.start(loop,"");
            connect(a,b,LAN);
            a.control(album,"交接");
            until("Mac 停写",()->state(b,album,WAIT));b.accept(album);
            until("Android 获写权",()->get(b,album).is("exec",b.me));
            b.control(list,"交接");
            until("Android 停写",()->state(a,list,WAIT));a.accept(list);
            until("Mac 获写权",()->get(a,list).is("exec",a.me));
            run(a,20);run(b,20);
            until("两项完成",()->state(a,album,DONE)&&state(b,list,DONE));
            check(writes(a,album)==0&&writes(b,album)==1&&writes(b,list)==0&&writes(a,list)==1);
            System.out.println("同一相册 "+album.substring(0,6)+" Android cover="+get(b,album).s("cover")+" 写入 0/1 "+Vault.hash(b.result(album)));
            System.out.println("同一清单 "+list.substring(0,6)+" Mac 写入 1/0 "+Vault.hash(a.result(list)));
            String job=add(a,ALBUM,false);
            until("相册同步",()->state(b,job,RUN));
            two.close();Thread.sleep(400);
            check(b.stopAll().contains("尚未确认停止"));System.out.println("断线全停 · 尚未确认停止");
            two.start("","");
            connect(a,b,RELAY);
            until("重连全停回执",()->state(a,job,PAUSE)&&b.stopReport().contains("已回执"));
            two.relay("",""); one.relay("","");
            connect(a,b,OFF); Thread.sleep(1200); check(b.route().equals(OFF));
            two.start(loop,"");connect(a,b,LAN);
            a.configure("sync","是");b.configure("sync","是");b.preference("日期");
            until("偏好同步",()->a.setting("sort").equals("日期"));
            two.close();a.preference("遗忘");b.preference("倒序");two.start(loop,"");
            until("离线删除优先",()->b.setting("deleted").equals("是")&&a.setting("deleted").equals("是"));
            one.relay(endpoint,token);two.relay(endpoint,token);two.start("","");connect(a,b,RELAY);
            two.close();b.revoke();
            String secret=add(a,LIST,true);
            Thread.sleep(1200);
            check(!b.paired(a.me)&&b.setting("relay").isEmpty()&&!state(b,secret,RUN));
            denied(()->a.receive(b.me,LAN,b.send(a.me,LAN)));
            System.out.println("撤销配对 · 新任务不可读 PASS");
        }
    }
}
