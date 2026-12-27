package pawko;

import java.util.*;
import java.nio.*;
import static pawko.Regression.check;

/** Offline speaker-to-microphone mixtures. Neither a microphone nor a speaker is opened. */
public final class EchoTest {
    static short[] render(String text)throws Exception{
        Process p=new ProcessBuilder("build/mac/Pawko.app/Contents/MacOS/PawkoSpeech","--offline").start();
        try{
            byte[] data=Echo.reference(p,text);
            p.getOutputStream().write("ready\n".getBytes(java.nio.charset.StandardCharsets.UTF_8));
            p.getOutputStream().close();
            check(p.waitFor()==0);
            short[] samples=new short[data.length/2];
            ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(samples);
            return samples;
        }finally{p.destroyForcibly();}
    }
    static int sample(short[] x,int i){return i<0||i>=x.length?0:x[i];}
    static int simulate(short[] reply,short[] user,int delay,int onset,boolean filter){
        Voice v=new Voice();
        long turn=v.begin();
        byte[] ref=new byte[reply.length*2];
        ByteBuffer.wrap(ref).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().put(reply);
        Echo echo=new Echo(ref);
        Voice.Listener in=new Voice.Listener(v,(n,b)->{throw new AssertionError("unexpected input");});
        Random noise=new Random(45);
        byte[] frame=new byte[640];
        for(int start=0;start<reply.length+delay+1600;start+=320){
            ByteBuffer pcm=ByteBuffer.wrap(frame).order(ByteOrder.LITTLE_ENDIAN);
            for(int i=start;i<start+320;i++){
                int j=i-delay;
                double sound=sample(reply,j)*0.54+sample(reply,j-79)*0.16+noise.nextInt(301)-150;
                if(onset>=0)sound+=sample(user,i-onset);
                else if(onset==-1&&i>=16000&&i<16640)sound+=4000;
                pcm.putShort((short)Math.max(-32768,Math.min(32767,sound)));
            }
            if(filter)echo.filter(frame,640,start+320);
            in.frame(frame,640,filter);
            if(!v.current(turn))return (start+320)/16;
        }
        if(filter)check(echo.filtered>0);
        return -1;
    }
    public static void main(String[] args)throws Exception{
        short[] reply=render("当前没有任务。你可以在任务页查看执行记录。");
        short[] user=render("先别说话");
        int first=0;while(first<user.length&&Math.abs(user[first])<650)first++;
        user=Arrays.copyOfRange(user,first,user.length);
        check(user.length>3200&&reply.length>50000);
        System.out.println("离线合成 · 答复 "+reply.length/16+" ms · 无硬件录放");
        for(int delay:new int[]{413,2931,8167}){
            int before=simulate(reply,user,delay,-2,false);
            int after=simulate(reply,user,delay,-2,true),transientNoise=simulate(reply,user,delay,-1,true);
            if(before<0||after!=-1||transientNoise!=-1)throw new AssertionError(before+" / "+after+" / "+transientNoise);
            System.out.println("回放延迟 "+delay+" samples，旧逻辑 "+before+" ms 停播，修复后回声及 40 ms 噪声均未停");
            for(int pos:new int[]{1,5,8}){
                int start=delay+reply.length*pos/10;
                int ms=simulate(reply,user,delay,start,true)-start/16;
                System.out.println("叠加口令 "+pos+"/10 至触发 "+ms+" ms");
                check(ms>0&&ms<=320);
            }
        }
    }
}
