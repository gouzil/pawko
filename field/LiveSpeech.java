package pawko;

import java.lang.reflect.Field;
import java.util.HashMap;
import java.util.function.Consumer;
import javax.swing.*;
import static pawko.Regression.*;

/** Observe actual user-triggered turns. Never log PCM, free-form speech, identity or process arguments. */
final class LiveSpeech {
    private static void event(String message){
        System.out.println(System.currentTimeMillis()+" "+message);
    }
    private static String category(String text){
        if(text.trim().isEmpty())return "empty";
        if(text.length()>160)return "long";
        if(Commands.isPreview(Commands.normalized(text)))return "preview";
        if(Commands.normalized(text).equals("未知"))return "unknown";
        if(text.contains("制作")||text.contains("创建"))return "create";
        if(text.contains("封面"))return "cover";
        if(text.contains("进度"))return "progress";
        if(text.contains("别说"))return "silence";
        if(text.contains("暂停")||text.contains("停下"))return "pause";
        if(text.contains("嗯"))return "filler";
        if(text.contains("继续"))return "resume";
        if(text.contains("相册"))return "album";
        if(text.contains("清单"))return "checklist";
        return "other";
    }
    static void observe(Desk d) throws Exception {
        Voice v=d.e.voice;
        Voice.Model model=v.model;
        check(model instanceof Omni && d.e.setting("relay").isEmpty() && !d.mic);
        Field player=Pawko.class.getDeclaredField("player"), frame=Pawko.class.getDeclaredField("frame");
        Field preview=Pawko.class.getDeclaredField("preview"),line=Pawko.class.getDeclaredField("line");
        Field reference=Pawko.class.getDeclaredField("echo");
        reference.setAccessible(true);
        player.setAccessible(true);frame.setAccessible(true);preview.setAccessible(true);line.setAccessible(true);
        JFrame window=(JFrame)frame.get(d.ui);
        Runnable silence=v.silence;
        Consumer<String> speak=v.speak;
        v.model=new Voice.Model(){
            public void cancel(){model.cancel();}
            public String recognize(byte[] pcm) throws Exception {
                long start=System.nanoTime(),turn=v.turn();
                event("Mac Omni request turn="+turn+" pcm_ms="+pcm.length/32);
                try{
                    String text=model.recognize(pcm);
                    event("ASR "+category(text)+" turn="+turn+" current="+v.current(turn)+" ms="+(System.nanoTime()-start)/1000000);
                    return text;
                }catch(Exception ex){
                    event("ASR "+Voice.failure(ex)+" turn="+turn+" current="+v.current(turn)+" ms="+(System.nanoTime()-start)/1000000);
                    throw ex;
                }
            }
        };
        v.silence=()->{
            event("interrupt turn="+v.turn()+" mic="+d.mic);
            silence.run();
        };
        v.speak=text->{
            long turn=v.turn();
            event("reply "+(text.startsWith("当前没有任务")||text.startsWith("当前任务状态")?"progress":"other")+" turn="+turn);
            speak.accept(text);
            try{
                Process p=(Process)player.get(d.ui);
                if(p==null){event("player unavailable");return;}
                event("player start turn="+turn);
                p.onExit().thenAccept(done->event("player exit turn="+turn+" code="+done.exitValue()));
            }catch(IllegalAccessException ex){event("player unknown");}
        };
        SwingUtilities.invokeAndWait(()->{
            window.setTitle("Pawko · 中文播报复验");
            d.notice="隔离身份，任务为空。本人点「语音会话」后先安静半秒，见「请说话」再开口。点「暂停感知」结束，最多 45 秒。";
            long[] opened={0};
            boolean[] flags=new boolean[5];
            Echo[] last={null};
            HashMap<String,Long> versions=new HashMap<>();
            new Timer(100,ev->{
                if(d.closed){last[0]=null;((Timer)ev.getSource()).stop();return;}
                if(d.mic&&opened[0]==0){opened[0]=System.nanoTime();event("mic on");}
                if(d.mic&&System.nanoTime()-opened[0]>45_000_000_000L){event("session timeout");d.execute(()->d.pause(false));}
                if(!d.mic&&opened[0]!=0){opened[0]=0;event("mic off");}
                try{
                    Echo current=(Echo)reference.get(d.ui);
                    if(current!=last[0]){
                        if(last[0]!=null)event("reference released filtered_frames="+last[0].filtered);
                        if(current!=null)event("reference ready turn="+v.turn());
                        last[0]=current;
                    }
                    JDialog visible=(JDialog)preview.get(d.ui);
                    boolean[] now={line.get(d.ui)!=null,visible!=null&&visible.isShowing(),
                        d.cards().stream().anyMatch(card->card.actions.containsKey("确认口令")),
                        d.mic&&v.status.startsWith("请说话"),d.mic&&v.status.startsWith("持续收到声音")};
                    for(int i=0;i<now.length;i++)if(now[i]!=flags[i]){
                        event(new String[]{"input","preview","approval","calibrated","continuous"}[i]+" active="+now[i]+" turn="+v.turn());
                        flags[i]=now[i];
                    }
                }catch(IllegalAccessException ex){event("observation failed");}
                for(Row job:d.e.rows("job")){
                    String id=job.s("id");
                    long version=job.n("v");
                    if(Long.valueOf(version).equals(versions.put(id,version)))continue;
                    event(job.s("kind")+" "+id.substring(0,6)+" "+job.s("state")+" step="+job.n("step")+
                        " cover="+job.n("cover")+" writes="+writes(d.e,id));
                    if(job.is("state",Engine.DONE)&&job.is("exec",d.e.me)){
                        try{
                            byte[] html=d.e.result(id);
                            event("private readback matches="+Vault.hash(html).equals(job.s("sha")));
                        }catch(Exception ex){event("readback failed");}
                    }
                }
            }).start();
        });
        event("Mac live ready · mic off · relay off");
    }
}
