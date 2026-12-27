package pawko;

import java.io.*;
import java.util.*;
import java.util.function.*;

/** One explicitly addressed microphone per turn. Audio and transcripts never enter the journal. */
final class Voice {
    interface Model { String recognize(byte[] pcm) throws Exception; void cancel(); }
    volatile Model model;
    volatile Runnable silence=()->{};
    volatile Consumer<String> speak=s->{};
    volatile BiConsumer<Long,String> heard=(n,s)->{};
    volatile String status="麦克风关闭";
    private long generation,deadline;
    private String flight="",path="",serving="",lastServed="";
    private Row pending,answer,rejection;
    private boolean microphone;
    synchronized boolean reserve(){
        if(!serving.isEmpty())return false;
        microphone=true;return true;
    }
    synchronized void release(){microphone=false;interrupt();}
    synchronized void revokeRemote(){
        if(!serving.isEmpty())interrupt();
        rejection=null;
    }
    private static final int MAX=16000*2*12;
    synchronized long interrupt(){
        generation++;
        silence.run();
        if(model!=null) model.cancel();
        pending=null;
        answer=null;
        flight="";
        serving="";
        status="已停播 · 旧回答丢弃 · 模型取消未确认";
        return generation;
    }
    synchronized void disconnect(){
        if(!flight.isEmpty()||!serving.isEmpty()) interrupt();
    }
    synchronized long turn(){return generation;}
    synchronized boolean current(long n){ return n==generation; }
    synchronized void say(long n,String text){ if(current(n)) speak.accept(text); }
    synchronized long begin(){
        long n=interrupt();
        status="聆听中 · 当次语音";
        return n;
    }
    synchronized void submit(long n,byte[] pcm,boolean local,String via) {
        if(!current(n)) return;
        if(pcm.length<3200||pcm.length>MAX||pcm.length%2!=0){ status="语音需 0.1–12 秒"; return; }
        if(local) runModel(pcm,"",n);
        else {
            if(via.equals(Engine.OFF)) { status="配对 Mac 离线，请打字"; return; }
            flight=Row.id();
            path=via;
            deadline=System.currentTimeMillis()+30000;
            pending=new Row("t","audio","id",flight,"pcm",Row.b64(pcm));
            status="推理中 · 配对 Mac · "+via;
        }
    }
    static String failure(Throwable cause){
        for(Throwable t=cause;t!=null;t=t.getCause()){
            if(t instanceof java.net.ConnectException)return "offline";
            if(t instanceof java.util.concurrent.TimeoutException||t instanceof java.net.SocketTimeoutException)return "timeout";
            if(t instanceof java.util.concurrent.CancellationException)return "cancelled";
        }
        return "error";
    }
    private static String problem(String reason,boolean local){
        String where=local?"本机 Mac":"配对 Mac";
        switch(reason){
            case "empty":return where+" 未返回转写，未执行";
            case "long":return where+" 转写过长，未执行";
            case "timeout":return where+" 推理超时，未重发";
            case "cancelled":return where+" 推理已取消，未执行";
            case "error":return where+" 推理请求失败，未执行";
            default:return local?"本地模型不可用，请检查服务或打字":"配对 Mac 模型不可用，请打字";
        }
    }
    private void runModel(byte[] pcm,String remote,long n){
        status="推理中 · 本机 Mac · MiniCPM-o 4.5";
        Thread thread=new Thread(()->{
            if(!current(n))return;
            String result="",reason="offline";
            try{
                if(model!=null){
                    result=model.recognize(pcm).trim();
                    if(result.length()>160){result="";reason="long";}
                    else reason=result.isEmpty()?"empty":"";
                }
            } catch(Exception e){ reason=failure(e); }
            synchronized(this){
                if(!current(n)) return;
                status=result.isEmpty()?problem(reason,true):"本机 Mac 已转写";
                if(!remote.isEmpty()){
                    if(remote.equals(serving)) answer=new Row("t","speech","id",remote,"reply",result,"reason",reason);
                    return;
                }
            }
            if(!result.isEmpty()) heard.accept(n,result);
        },"Pawko ASR");
        thread.setDaemon(true);
        thread.start();
    }
    synchronized void append(List<Row> packet,String via){
        if(!flight.isEmpty()&&System.currentTimeMillis()>deadline){
            interrupt(); status="配对 Mac 推理超时，未重发"; return;
        }
        if(rejection!=null){
            packet.add(rejection);rejection=null;
        }
        if(!path.equals(via)) return;
        if(pending!=null){ packet.add(pending); pending=null; }
        if(!flight.isEmpty()) packet.add(new Row("t","listening","id",flight));
        if(answer!=null) packet.add(answer);
    }
    synchronized void receive(List<Row> packet,String via,boolean serve) {
        // An adjacent turn can replace the previous subscription in the same packet.
        String listening="";
        for(Row row:packet)if(row.is("t","listening"))listening=row.s("id");
        if(!serving.isEmpty()&&(!serving.equals(listening)||!path.equals(via))){
            if(answer==null)interrupt();
            else {serving="";answer=null;}
        }
        for(Row m:packet){
            if(m.is("t","audio")&&m.is("id",listening)&&!m.is("id",lastServed)){
                String id=m.s("id");
                byte[] pcm=Row.bytes(m.s("pcm"));
                if(pcm.length>MAX||pcm.length<3200||pcm.length%2!=0||id.isEmpty()) continue;
                lastServed=id;
                if(!serve||model==null||microphone||!serving.isEmpty()){
                    rejection=new Row("t","speech","id",id,"reply","","busy",microphone||!serving.isEmpty());
                    continue;
                }
                path=via;
                serving=id;
                runModel(pcm,id,generation);
            }
            if(m.is("t","speech")&&!flight.isEmpty()&&m.is("id",flight)&&path.equals(via)){
                flight="";
                String text=m.s("reply");
                status=m.is("busy","true")?"Mac 正在交互，请指定一端说话":text.isEmpty()?problem(m.s("reason"),false):"配对 Mac 已转写";
                if(!text.isEmpty()&&text.length()<=160) heard.accept(generation,text);
            }
        }
    }

    /** Keep the first syllable, including the extra noise check during Mac playback. */
    static final class Listener {
        private final Voice voice;
        private final BiConsumer<Long,byte[]> ready;
        private final ByteArrayOutputStream buffer=new ByteArrayOutputStream();
        private final byte[] lead=new byte[3840];
        private int loud,quiet,used;
        private double threshold=650*650;
        private double[] background;
        private int measured;
        private boolean waitForGap;
        private long turn;
        Listener(Voice voice,BiConsumer<Long,byte[]> ready){ this.voice=voice; this.ready=ready; }
        void calibrate(){
            background=new double[25];
            measured=0;
            voice.status="测量背景音，请先安静半秒";
        }
        void frame(byte[] pcm,int length){
            frame(pcm,length,false);
        }
        void frame(byte[] pcm,int length,boolean playback){
            double energy=0;
            for(int i=1;i<length;i+=2){int x=(short)((pcm[i]<<8)|(pcm[i-1]&255)); energy+=(double)x*x;}
            if(length<2)return;
            energy/=length/2.0;
            if(background!=null){
                background[measured++]=energy;
                if(measured==background.length){
                    Arrays.sort(background);
                    threshold=Math.max(650*650,background[measured/2]*1.6*1.6);
                    background=null;
                    voice.status="请说话 · 说完停顿片刻";
                }
                return;
            }
            boolean speech=energy>threshold;
            if(waitForGap){
                quiet=speech?0:quiet+length;
                if(quiet>=6400)waitForGap=false;
                return;
            }
            loud=speech?loud+1:0;
            if(turn==0){
                if(loud<(playback?5:2)){
                    int n=Math.min(length,lead.length);
                    int keep=Math.min(used,lead.length-n);
                    System.arraycopy(lead,used-keep,lead,0,keep);
                    System.arraycopy(pcm,0,lead,keep,n);
                    used=keep+n;return;
                }
                turn=voice.begin();quiet=0;
                buffer.write(lead,0,used);used=0;
            }
            if(!voice.current(turn)){ turn=0; buffer.reset(); return; }
            buffer.write(pcm,0,length);
            quiet=speech?0:quiet+length;
            if(buffer.size()>=64000&&quiet==0)voice.status="持续收到声音 · 请停顿 0.6 秒以转写";
            if(quiet>=19200 || buffer.size()>=MAX-1280){
                // Do not let the same uninterrupted input cancel its own request at the clip limit.
                waitForGap=quiet<19200;
                byte[] b=buffer.toByteArray();
                int first=0,last=b.length-(threshold>650*650?Math.max(0,quiet-3200):0);
                while(first+1<last&&Math.abs((short)((b[first+1]<<8)|(b[first]&255)))<328)first+=2;
                while(last>first+1&&Math.abs((short)((b[last-1]<<8)|(b[last-2]&255)))<328)last-=2;
                if(last-first>=3200)ready.accept(turn,Arrays.copyOfRange(b,first,last));
                else if(voice.current(turn))voice.status="有效语音不足 0.1 秒，未执行";
                turn=0; loud=0; buffer.reset();
            }
        }
    }
}
