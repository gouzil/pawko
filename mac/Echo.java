package pawko;

import java.io.*;
import java.nio.*;
import java.util.Arrays;

/** Compare input against this reply only. Never retain a microphone frame. */
final class Echo {
    private final short[] speech;
    final long start=System.nanoTime();
    volatile int filtered;
    private int next=-1;
    Echo(byte[] data){
        speech=new short[data.length/2];
        ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(speech);
    }
    static byte[] reference(Process p,String text) throws IOException {
        OutputStream request=p.getOutputStream();
        request.write((text.replace('\n',' ')+"\n").getBytes(java.nio.charset.StandardCharsets.UTF_8));
        request.flush();
        DataInputStream in=new DataInputStream(p.getInputStream());
        int size=in.readInt();
        if(size<640||size>8_000_000||size%2!=0)throw new IOException();
        byte[] data=new byte[size];
        in.readFully(data);
        return data;
    }
    void filter(byte[] input,int bytes,int position){
        int n=bytes/2;
        if(n<80)return;
        int predicted=next;
        if(next>=0)next+=n;
        long energy=0;
        for(int i=0;i<n;i+=4){
            int x=(short)((input[2*i+1]<<8)|(input[2*i]&255));
            energy+=x*x;
        }
        if(energy<(long)n/4*400*400)return;
        // Search for output latency and acoustic delay, independent of loudspeaker volume.
        int end=Math.min(position+1600,speech.length-n);
        int first=Math.max(0,position-16000);
        if(predicted>=first&&predicted<=end){
            first=Math.max(first,predicted-12);
            end=Math.min(end,predicted+12);
        }
        int best=-1;
        double score=predicted<0?0.80:0.48;
        for(int k=first;k<=end;k++){
            long cross=0,reference=0;
            for(int i=0;i<n;i+=4){
                int x=(short)((input[2*i+1]<<8)|(input[2*i]&255)),y=speech[k+i];
                cross+=x*y;reference+=y*y;
            }
            if(reference==0)continue;
            double similarity=(double)cross*cross/energy/reference;
            if(similarity>score){best=k;score=similarity;}
        }
        if(best>=0){
            next=best+n;
            Arrays.fill(input,0,bytes,(byte)0);
            filtered++;
        }
    }
}
