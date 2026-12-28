package pawko;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import static pawko.Engine.*;
import static pawko.Travel.*;
import static java.nio.charset.StandardCharsets.UTF_8;

public final class Regression {
    static Path home;
    static Engine mac,phone,b;
    static String which;
    static char[] pass(){return "temporary-test-only".toCharArray();}
    static void check(boolean test){ if(!test) throw new AssertionError(which); }
    interface Action { void run() throws Exception; }
    static void denied(Action a) throws Exception {
        try{ a.run(); throw new AssertionError("expected rejection"); } catch(IOException expected){}
    }
    static void send(Engine from,Engine to) throws IOException {
        to.receive(from.me,LAN,from.send(to.me,LAN));
    }
    static void sync() throws IOException { send(mac,phone); send(phone,mac); }
    static Row get(Engine e,String id){
        return e.rows("job").stream().filter(j->j.is("id",id)).findFirst().orElseThrow(AssertionError::new);
    }
    static long writes(Engine e,String id){
        return e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();
    }
    static String add(Engine e,String kind,boolean review) throws IOException {return e.start(kind,sample(kind),review,false,"");}
    static void run(Engine e,int steps) throws IOException { for(int i=0;i<steps;i++) e.stepAll(); }
    static void trace(Engine e){
        for(Row a:e.rows("audit")) if(!a.s("id").isEmpty())
            System.out.println(which+" "+a.s("time")+" "+(e==b?"B":"A")+" "+e.side+" "+a.s("id").substring(0,6)+" term="+a.s("term")+" step="+a.s("step")+" "+a.s("action")+" "+a.s("sha"));
        for(Row j:e.rows("job")) if(j.is("exec",e.me))
            System.out.println(which+" "+e.side+" "+j.s("kind")+" "+j.s("state")+" cover="+j.s("cover")+" writes="+writes(e,j.s("id")));
    }
    static void test(String code,Action a) throws Exception {
        if(!which.isEmpty()&&!which.equals(code)) return;
        String filter=which;
        which=code;
        home=Files.createTempDirectory("pawko-"+code);
        try {
            mac=new Engine(home,"甲Mac",pass(),MAC,true);
            phone=new Engine(home,"甲手机",pass(),PHONE,true);
            b=new Engine(home,"乙",pass(),MAC,true);
            String key=Row.b64(Vault.random(32));
            mac.pair(phone.me,"Android",key);
            phone.pair(mac.me,"Mac",key);
            sync(); sync();
            a.run();
            trace(mac);trace(phone);trace(b);
            System.out.println(code+" PASS");
        } finally {
            for(Engine e:new Engine[]{mac,phone,b}) if(e!=null) e.close();
            try(java.util.stream.Stream<Path> paths=Files.walk(home)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator) Files.delete(p);
            }
        }
        which=filter;
    }
    public static void main(String[] args) throws Exception {
        which=args.length==0?"":args[0];
        if(!which.matches("D0[1-8]|")) throw new IllegalArgumentException("D01-D08");
        System.out.println("模拟 · JVM 内存传输 · 两端与身份为临时实例 · 脚本输入/模拟音频与模型 · 文件真实写入 · 每例独立复位");
        test("D01",()->{
            check(mac.rows("job").isEmpty()&&mac.setting("relay").isEmpty()&&sample(ALBUM).size()==12);
            check(!sample(LIST).isEmpty()&&phone.setting("model").isEmpty());
        });
        test("D02",()->{
            String a=add(mac,ALBUM,true),l=add(phone,LIST,false);
            run(mac,2);run(phone,2);sync();
            check(get(phone,a).n("step")==2&&get(mac,l).n("step")==2);
            run(mac,12);run(phone,20);sync();
            check(get(phone,a).is("state",REVIEW)&&get(mac,l).is("state",DONE));
            check(new String(phone.result(l),UTF_8).contains("护照"));
        });
        test("D03",()->{
            String a=add(mac,ALBUM,false),z=add(b,LIST,false);
            denied(()->b.control(a,"暂停")); denied(()->b.result(a)); denied(()->mac.send(b.me,LAN));
            denied(()->b.receive(mac.me,LAN,mac.send(phone.me,LAN)));
            check(!new String(b.myData(),UTF_8).contains(a)&&b.rows("job").size()==1&&get(b,z).is("exec",b.me));
            check(!new String(Files.readAllBytes(mac.vault.path("state")),UTF_8).contains(a));
            check(get(mac,a).is("state",RUN));
        });
        test("D04",()->{
            String a=add(mac,ALBUM,false),l=add(mac,LIST,false);
            Commands c=new Commands(mac);
            long old=mac.voice.begin();
            List<String> heard=new ArrayList<>();
            mac.voice.speak=heard::add;
            c.issue("别说话"); mac.voice.say(old,"旧音"); run(mac,2);
            check(get(mac,a).n("step")==2&&get(mac,l).n("step")==2);
            c.issue("暂停相册");run(mac,2);
            check(get(mac,a).n("step")==2&&get(mac,l).n("step")==4);
            c.issue("继续相册");run(mac,1);
            mac.voice.say(mac.voice.begin(),"新答");
            check(get(mac,a).n("step")==3&&heard.equals(Collections.singletonList("新答")));
        });
        test("D05",()->{
            String a=add(mac,ALBUM,false);
            String l=add(phone,LIST,true);
            run(mac,3); sync();sync();
            Commands c=new Commands(phone);
            c.focus=l;
            c.issue("相册停一下，换第二张做封面");sync();sync();
            check(c.focus.equals(a)&&get(mac,a).is("state",PAUSE)&&get(mac,a).n("cover")==2);
            c.issue("交给手机继续");sync();sync();
            check(get(mac,a).s("why").contains("接手")&&get(phone,l).is("state",RUN));
            mac.control(a,"继续");run(mac,1);sync();phone.offline();mac.offline();
            mac.control(a,"暂停换封面");mac.control(a,"交接");run(mac,4);
            check(get(mac,a).is("state",WAIT)&&get(mac,a).n("step")==4);
            sync(); phone.accept(a);send(phone,mac);
            List<Row> repeated=phone.send(mac.me,LAN);
            sync();mac.receive(phone.me,LAN,repeated);sync();sync();
            run(mac,15);run(phone,15);sync();
            check(get(phone,a).is("exec",phone.me)&&get(mac,a).is("exec",phone.me)&&writes(mac,a)==0&&writes(phone,a)==1);
            denied(()->mac.result(a));
            String html=new String(phone.result(a),UTF_8);
            check(html.contains("封面 · 第 2 张")&&html.indexOf("第 2 张")<html.indexOf("第 1 张")&&html.contains(sample(ALBUM).get(1).s("img")));
            check(html.split("<img ",-1).length==13);
            Row done=get(phone,a);
            Engine.CopyRequest request=phone.beginCopy(a,done.n("term"),done.n("v"),phone.viewId);
            Engine.CopyPermit permit=phone.bindCopy(request,home);phone.saveCopy(permit);
            denied(()->phone.saveCopy(permit));
        });
        test("D06",()->{
            String a=add(mac,ALBUM,false);
            run(mac,2); mac.configure("exporter","紧凑");mac.configure("exporter","停用");
            run(mac,1);check(get(mac,a).is("state",AUTH)&&get(mac,a).s("why").contains("缺少"));
            mac.configure("exporter","紧凑");mac.control(a,"继续");run(mac,15);
            check(new String(mac.result(a),UTF_8).contains("<small>#2</small>"));
            mac.configure("exporter","画册");
            String second=add(mac,ALBUM,false);run(mac,15);
            check(new String(mac.result(second),UTF_8).contains("<figcaption>旅行 · 2</figcaption>"));
            check(writes(mac,a)==1&&writes(mac,second)==1);
            String pending=add(mac,ALBUM,true);run(mac,12);
            mac.chooseCover(pending,2);
            Row old=get(mac,pending);String view=mac.viewId;
            mac.configure("exporter","紧凑");
            denied(()->mac.confirmReview(pending,old.n("term"),old.n("v"),view));
            check(writes(mac,pending)==0&&get(mac,pending).is("state",REVIEW));
            mac.confirmReview(pending);run(mac,2);
            String html=new String(mac.result(pending),UTF_8);
            check(html.contains("封面 · 第 2 张")&&html.contains("<small>#2</small>")&&!html.contains("<figcaption>"));
            check(writes(mac,pending)==1);
            String checkpoint=add(mac,ALBUM,true);run(mac,12);
            Row before=get(mac,checkpoint);
            Path root=mac.vault.root, moved=root.resolveSibling(root.getFileName()+"-moved");
            Files.move(root,moved);
            try { denied(()->mac.configure("exporter","画册")); }
            finally { Files.move(moved,root); }
            mac=new Engine(home,"甲Mac",pass(),MAC,false);
            check(mac.setting("exporter").equals("紧凑")&&get(mac,checkpoint).n("v")==before.n("v"));
            check(get(mac,checkpoint).is("state",REVIEW)&&writes(mac,checkpoint)==0);
            mac.confirmReview(checkpoint);run(mac,2);
            check(writes(mac,checkpoint)==1&&new String(mac.result(checkpoint),UTF_8).contains("<small>#2</small>"));
        });
        test("D07",()->{
            String a=add(mac,ALBUM,false);
            run(mac,12);mac.tick(a,true);
            check(get(mac,a).is("state",CHECK));denied(()->mac.control(a,"继续"));
            mac.close();mac=new Engine(home,"甲Mac",pass(),MAC,false);
            run(mac,3);mac.verify(a);check(writes(mac,a)==1&&get(mac,a).is("state",DONE));
            String l=add(mac,LIST,false);
            run(mac,16);mac.tick(l,true);Files.delete(mac.vault.path("out_"+l));
            denied(()->mac.verify(l));run(mac,2);check(writes(mac,l)==1&&get(mac,l).is("state",CHECK));
        });
        test("D08",()->{
            String a=add(mac,ALBUM,false),l=add(phone,LIST,false),z=add(b,LIST,false);
            phone.control(l,"暂停");sync();mac.control(l,"继续");
            List<Row> stale=mac.send(phone.me,LAN);
            phone.control(l,"继续");mac.offline();phone.offline();
            check(mac.stopAll().contains("尚未确认停止"));run(mac,3);run(b,3);
            check(get(mac,a).is("state",PAUSE)&&get(b,z).n("step")==3);
            sync();phone.receive(mac.me,LAN,stale);run(phone,2);sync();
            check(get(phone,l).is("state",PAUSE)&&get(phone,l).n("step")==0&&mac.stopReport().contains("已回执"));
            System.out.println(mac.stopReport());
        });
    }
}
