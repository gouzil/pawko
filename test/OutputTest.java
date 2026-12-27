package pawko;

import java.lang.reflect.Field;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import static pawko.Regression.*;

/** Test the packaged JAR and its signed sibling helper. Never open an input line or play speech. */
public final class OutputTest {
    static Process start(Pawko app,Desk d,String text,String mode) throws Exception {
        Field f=Pawko.class.getDeclaredField("player");
        f.setAccessible(true);
        synchronized(d.e.voice){
            app.play(text,mode);
            return (Process)f.get(app);
        }
    }
    static void finish(Process p,int expected)throws Exception{
        try{check(p!=null&&p.waitFor(20,TimeUnit.SECONDS)&&p.exitValue()==expected);}
        finally{if(p!=null)p.destroyForcibly();}
    }
    public static void main(String[] args)throws Exception{
        Path appDir=Paths.get("build/mac/Pawko.app/Contents").toRealPath();
        check(Paths.get(Pawko.class.getProtectionDomain().getCodeSource().getLocation().toURI())
            .equals(appDir.resolve("app/Pawko.jar")));
        System.setProperty("jpackage.app-path",appDir.resolve("MacOS/Pawko").toString());
        Path temp=Files.createTempDirectory("pawko-output");
        Pawko app=new Pawko();
        try(Desk d=new Desk(new Engine(temp,"test",pass(),Engine.MAC,true),app,m->false)){
            Field desk=Pawko.class.getDeclaredField("desk");desk.setAccessible(true);desk.set(app,d);
            d.type("进度");
            String receipt=d.feedback();
            check(receipt.startsWith("当前没有任务"));
            finish(start(app,d,"","--offline"),1);
            for(int i=0;i<100&&!d.e.voice.status.contains("文字回执");i++)Thread.sleep(10);
            check(d.e.voice.status.contains("文字为空")&&d.feedback().equals(receipt));
            check(Pawko.speechFailure(10).contains("音色")&&Pawko.speechFailure(5).contains("设备"));
            System.out.println("打包语音入口 · 空文本拒绝，文字回执保留，音色及设备故障可区分");
            Process stale=start(app,d,receipt,"--offline");
            d.e.voice.interrupt();
            check(stale.waitFor(3,TimeUnit.SECONDS)&&stale.exitValue()!=0);
            finish(start(app,d,receipt,"--offline"),0);
            System.out.println("旧轮取消，打包助手完成实际中文合成和整段离线渲染");
            finish(start(app,d,receipt,"--check-output"),0);
            check(!d.mic&&d.feedback().equals(receipt)&&d.e.rows("job").isEmpty());
            System.out.println("默认输出启动，独立全零缓冲 100 ms，收到 dataPlayedBack，未播放语音，任务 0");
        }finally{
            try(var files=Files.walk(temp)){
                for(Path f:files.sorted(java.util.Comparator.reverseOrder()).toArray(Path[]::new))Files.delete(f);
            }
        }
    }
}
