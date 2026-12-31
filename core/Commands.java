package pawko;

import java.io.*;
import java.util.*;
import static pawko.Travel.*;

final class Commands {
    final Engine engine;
    volatile String focus="";
    String preview="";
    volatile boolean review=true,reverse;
    List<Row> photos,items;
    private long lastAt;
    private String last="";
    private final boolean examples;
    Commands(Engine e){this(e,true);}
    Commands(Engine e,boolean examples){engine=e;this.examples=examples;}
    List<Row> input(String kind) throws IOException {
        List<Row> copies=kind.equals(ALBUM)?photos:items;
        if(copies==null&&!examples)throw new IOException("请先选择输入文件");
        return copies==null?sample(kind):copies;
    }
    String start(String kind) throws IOException {
        focus=engine.start(kind,input(kind),review,reverse,"");
        if(kind.equals(ALBUM)) reverse=false;
        return "本机"+kind+"已开始";
    }
    private String task(String kind) throws IOException {
        String found="";
        for(Row j:engine.rows("job")){
            if(j.is("state",Engine.CANCEL)||j.is("state",Engine.DONE)) continue;
            if(!kind.isEmpty()&&!j.is("kind",kind)) continue;
            if(j.is("id",focus)) return focus;
            if(!found.isEmpty()) found="多项"; else found=j.s("id");
        }
        if(found.isEmpty()||found.equals("多项")) throw new IOException("请在任务卡上选中具体任务");
        return found;
    }
    String previewId() throws IOException {
        String id="";
        for(Row job:engine.rows("job")){
            if(!job.is("state",Engine.DONE)||!job.is("exec",engine.me)) continue;
            if(job.is("id",focus)){id=focus;break;}
            if(focus.isEmpty())id=id.isEmpty()?job.s("id"):"多项";
        }
        if(id.isEmpty()||id.equals("多项"))throw new IOException("请在任务卡选择已完成的本机副本预览");
        return id;
    }
    static String normalized(String text){
        return text.toLowerCase(Locale.ROOT).replaceAll("[\\p{P}\\s]","").replaceFirst("^(你好|好的|请|帮我|我|已)+","");
    }
    static boolean isPreview(String s){return s.matches("给我看(一下|看)(先别发)?|预览(先别发)?");}
    String issue(String text) throws IOException {
        String s=normalized(text);
        if(s.matches("嗯+|啊|哦|好")) return "继续聆听";
        if(s.matches("(先)?(别说了|别说话|停止播报|安静)")) { engine.voice.interrupt(); return "已停播，任务继续"; }
        if(s.matches("全部停(下|止)?|全停|停止全部任务")) return engine.stopAll();
        if(s.contains("只教我")||s.startsWith("教我")) return "在任务卡点暂停，再选第二张，检查后点继续。";
        if(s.matches(".*(删除|分享|发送|覆盖|发群|外发).*")) throw new IOException("未授权删除、覆盖或外发");
        if(isPreview(s)){
            preview=previewId();
            return "本机预览，不外发";
        }
        if(s.matches("进度|问进度|现在进度怎么样")){
            StringBuilder b=new StringBuilder("当前任务状态");
            if(engine.rows("job").isEmpty())return "当前没有任务。你可以在任务页查看执行记录。";
            for(Row j:engine.rows("job")) b.append(" · ").append(j.s("kind")).append(" ").append(engine.status(j)).append(" ").append(j.s("step")).append("/").append(j.s("count"));
            return b.toString();
        }
        if(s.matches("以后(把)?相册按(拍摄)?日期排序")) { engine.preference("日期"); return "已记住日期排序"; }
        if(s.equals("这次倒序")) {reverse=true;return "仅下一个相册倒序";}
        if(s.contains("不")||s.contains("别")) throw new IOException("未执行，请明确目标");
        if(s.matches("mac做旅行相册手机整理清单|电脑做旅行相册手机整理清单")){
            if(engine.route().equals(Engine.OFF)) throw new IOException("需要已配对的在线设备");
            String local=engine.side.equals(Engine.MAC)?ALBUM:LIST;
            if(engine.side.equals(Engine.MAC))input(local);
            engine.request(local.equals(ALBUM)?LIST:ALBUM);
            return start(local)+"，另一端待本人确认";
        }
        if(s.matches("(开始|制作|做|创建|整理)(旅行)?(相册|清单)")) return start(s.endsWith(ALBUM)?ALBUM:LIST);
        if(s.matches("(相册)?(改用|换|换成|改成|改回|会用|用)第(一|1)张((照片|图片)?(做|作|作为|当)?封面)?")){
            focus=task(ALBUM);
            return engine.control(focus,"用首图");
        }
        if(s.matches("(相册(停一下|暂停)?)?(改用|换|换成|改成|改回|会用|用)第(二|2)张((照片|图片)?(做|作|作为|当)?封面)?")){
            focus=task(ALBUM);
            return engine.control(focus,s.contains("停")?"暂停换封面":"换封面");
        }
        if(s.matches("(交给|转给)(手机|mac|电脑)(继续)?")){
            String id=task("");
            for(Row j:engine.rows("job")) if(j.is("id",id)){
                boolean toThis=(s.contains("手机")==engine.side.equals(Engine.PHONE));
                if(toThis==j.is("exec",engine.me))return "该任务已经在目标设备，请在任务卡继续";
                if(j.is("exec",engine.me)) return "请在任务卡确认接收设备和副本范围后交接";
                if(j.is("state",Engine.WAIT)) return "请检查大小并点接手授权";
                return engine.control(id,"请求交接");
            }
        }
        String kind=s.contains(ALBUM)?ALBUM:s.contains(LIST)?LIST:"";
        String action=s.replaceFirst("(旅行)?(相册|清单)","");
        if(action.matches("停一下|等一下|暂停|暂停一下|继续|取消|接管")){
            String op=action.matches("继续|取消|接管")?action:"暂停";
            String id=task(kind); focus=id;
            return engine.control(id,op);
        }
        throw new IOException("未识别，未执行。可说“暂停相册”或使用任务卡");
    }
    synchronized String command(String text,boolean fromVoice) throws IOException {
        preview="";
        if(fromVoice&&engine.side.equals(Engine.MAC)&&normalized(text).matches("停一下|等一下|暂停|暂停一下|继续|取消|接管"))
            throw new IOException("请明确指定任务");
        long now=System.currentTimeMillis();
        if(fromVoice&&last.equals(text)&&now-lastAt<3000) return "已处理本次语音";
        if(fromVoice){last=text;lastAt=now;}
        return issue(text);
    }
}
