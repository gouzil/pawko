package pawko;

import java.io.*;
import java.net.URI;
import java.net.http.*;
import java.nio.*;
import java.time.Duration;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;

/** Turn-based, audio-only llama.cpp-omni. Playback and task confirmation belong to Pawko. */
final class Omni implements Voice.Model {
    private static final HttpClient CLIENT=HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(3))
        .proxy(HttpClient.Builder.NO_PROXY).build();
    private final int port;
    private WebSocket running;
    private CompletableFuture<String> waiting;
    private long version;
    Omni(int port){this.port=port;}
    public synchronized void cancel(){
        version++;
        if(waiting!=null)waiting.cancel(false);
        if(running!=null)running.abort();
        running=null;waiting=null;
    }
    private static String field(String json,String key){
        Matcher m=Pattern.compile("\""+key+"\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"").matcher(json);
        if(!m.find()) return "";
        String text=m.group(1).replace("\\n","\n").replace("\\r","\r").replace("\\t","\t");
        Matcher unicode=Pattern.compile("\\\\u([a-fA-F0-9]{4})").matcher(text);
        return unicode.replaceAll(match->Matcher.quoteReplacement(String.valueOf((char)Integer.parseInt(match.group(1),16))));
    }
    // The recognizer sometimes echoes multiple alternatives. Re-transcribe the same audio once, never pick a substring.
    private static final String COMMANDS="你是中文短语速记员。禁止回答或解释，只能输出一句听到的原话。可选短语用竖线分隔：嗯|停一下|先别说话|进度|给我看一下先别发|交给手机继续|交给电脑继续|换第一张做封面|换第二张做封面|相册停一下换第二张做封面|全部停下|暂停相册|继续相册|制作旅行相册|暂停清单|继续清单|整理清单|未知。";
    private static final String DICTATION="你是语音指令转写器。任务为相册或清单，动作包括制作、整理、暂停、继续、换封面、接手、预览。可能只有语气词或者“先别说话”“停一下”“问进度”“全部停下”。请只输出听到的原话，无法判断输出未知，不要额外解释。";
    public String recognize(byte[] pcm) throws Exception {
        long turn;
        synchronized(this){turn=++version;}
        ByteBuffer samples=ByteBuffer.wrap(pcm).order(ByteOrder.LITTLE_ENDIAN);
        ByteBuffer floats=ByteBuffer.allocate(pcm.length*2).order(ByteOrder.LITTLE_ENDIAN);
        while(samples.hasRemaining()) floats.putFloat(samples.getShort()/32768f);
        String data=Base64.getEncoder().encodeToString(floats.array());
        String result=transcribe(data,false,turn).trim().replaceAll("^\\|+|\\|+$","").trim();
        // A long utterance reduced to a filler deserves a second listen, never an inferred action.
        boolean uncertain=pcm.length>16000&&result.matches("[，,。.!！\\s]*嗯[，,。.!！\\s]*");
        if(result.contains("|")||uncertain){
            Thread.sleep(600);
            synchronized(this){if(turn!=version)throw new CancellationException();}
            result=transcribe(data,true,turn).trim();
            if(uncertain&&!result.matches("(好的[，,]?)?(我)?(停一下|暂停一下|等一下|嗯)[。！!]?"))return "未知";
        }
        return result;
    }
    static String message(String data,boolean dictation){
        String instruction=dictation?DICTATION:COMMANDS;
        return "{\"type\":\"input.append\",\"input\":{\"messages\":[{\"role\":\"system\",\"content\":\""+instruction+"\"},{\"role\":\"user\",\"content\":[{\"type\":\"audio\",\"data\":\""+data+"\"}]}],\"streaming\":true,\"generation\":{\"max_new_tokens\":32},\"max_slice_nums\":1}}";
    }
    private String transcribe(String data,boolean dictation,long turn) throws Exception {
        String request=message(data,dictation);
        CompletableFuture<String> result=new CompletableFuture<>();
        WebSocket socket=CLIENT.newWebSocketBuilder().buildAsync(URI.create("ws://127.0.0.1:"+port+"/backend"),new WebSocket.Listener(){
            final StringBuilder frame=new StringBuilder();
            public CompletionStage<?> onText(WebSocket ws,CharSequence chunk,boolean last){
                if(frame.length()+chunk.length()>65536){ws.abort();result.completeExceptionally(new IOException());return null;}
                frame.append(chunk);
                if(last){
                    String msg=frame.toString();frame.setLength(0);
                    String event=field(msg,"type");

                    if(event.equals("session.created")) ws.sendText(request,true);
                    else if(event.equals("response.done")||field(msg,"kind").equals("response.done")) result.complete(field(msg,"text"));
                    else if(event.equals("error")||event.equals("session.closed")) result.completeExceptionally(new IOException());
                }
                ws.request(1);return null;
            }
            public void onError(WebSocket ws,Throwable e){result.completeExceptionally(e);}
            public CompletionStage<?> onClose(WebSocket ws,int code,String reason){result.completeExceptionally(new IOException());return null;}
        }).get(5,TimeUnit.SECONDS);
        synchronized(this){
            if(turn!=version){socket.abort();throw new CancellationException();}
            running=socket;waiting=result;
        }
        try{
            socket.sendText("{\"type\":\"session.init\",\"payload\":{\"mode\":\"turn_based\",\"use_tts\":false,\"config\":{\"temperature\":0.0}}}",true);
            return result.get(26,TimeUnit.SECONDS);
        } finally {
            synchronized(this){if(running==socket){running=null;waiting=null;}}
            if(!socket.isOutputClosed()) socket.sendClose(1000,"");
        }
    }
}
