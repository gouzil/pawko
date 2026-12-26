package pawko;

import java.nio.file.*;
import static pawko.Travel.*;
import static pawko.Engine.*;

/** Synthetic-user host used only by the disposable AVD test. */
public final class MacPeer {
    public static void main(String[] args) throws Exception {
        Path work=Paths.get(args[0]);
        try(Engine mac=new Engine(work,"模拟器对端",Regression.pass(),MAC,true);
            Link link=new Link(mac,question->question.startsWith("Android · Android"),Link.PORT)){
            Files.writeString(work.resolve("invite"),link.start("127.0.0.1",""),StandardOpenOption.CREATE_NEW);
            String album="",list="";
            boolean offered=false,accept=false;
            long end=System.currentTimeMillis()+105000;
            long next=0;
            while(System.currentTimeMillis()<end){
                for(Row request:mac.rows("request")){
                    if(!request.is("kind",ALBUM)) throw new AssertionError();
                    album=request.s("id");
                    mac.answer(album,sample(ALBUM),true);
                    System.out.println("Mac 确认相册 "+album.substring(0,6));
                }
                for(Row j:mac.rows("job")){
                    if(j.is("kind",LIST)){
                        list=j.s("id");
                        if(j.is("state",WAIT)&&!accept){
                            mac.accept(list);accept=true;
                            System.out.println("Mac 检查清单 步骤="+j.s("step"));
                        }
                        if(j.is("state",REVIEW)&&j.is("exec",mac.me))mac.control(list,"继续");
                    }else if(!offered&&j.is("state",PAUSE)&&j.n("cover")==2){
                        System.out.println("Mac 暂停回执 "+j.s("time")+" 已选="+j.s("step")+" cover=2");
                        mac.control(album,"交接");offered=true;
                    }
                }
                if(!album.isEmpty()&&!list.isEmpty()&&NetworkTest.state(mac,album,DONE)&&NetworkTest.state(mac,list,DONE)){
                    Row remote=Regression.get(mac,album);
                    if(remote.is("exec",mac.me)||remote.n("cover")!=2||Regression.writes(mac,album)!=0
                            ||Regression.writes(mac,list)!=1)throw new AssertionError();
                    byte[] tasks=mac.result(list);
                    String text=new String(tasks,java.nio.charset.StandardCharsets.UTF_8);
                    for(String item:ITEMS)if(!text.contains(item))throw new AssertionError("清单丢失");
                    System.out.println("Mac 清单 16/16 写入 1 · "+Vault.hash(tasks));
                    System.out.println("Android 相册回执 "+remote.s("sha")+" · Mac 写入 0");
                    Files.writeString(work.resolve("sha"),remote.s("sha"));
                    return;
                }
                if(System.currentTimeMillis()>=next){mac.stepAll();next=System.currentTimeMillis()+680;}
                Thread.sleep(120);
            }
            throw new AssertionError("超时 "+link.note);
        }
    }
}
