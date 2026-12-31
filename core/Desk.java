package pawko;

import java.io.*;
import java.text.SimpleDateFormat;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.*;
import static pawko.Engine.*;
import static pawko.Travel.*;

final class Desk implements Closeable {
    interface Step { void run() throws Exception; }
    interface Load { List<Row> photos() throws Exception; }
    interface UI {
        void later(Runnable block);
        void confirm(String description,Step onYes);
        void operation(String action,String id) throws Exception;
        default void operationAt(String action,String id,long term,long revision,String view) throws Exception {
            throw new IOException("此平台尚未接入安全另存");
        }
        void silence();
        void speak(String text);
        void stopCapture();
        default void heard(String text) throws IOException {}
        default void taskStarted(String id,String text) throws IOException {}
        default boolean voiceSession(){return false;}
        default boolean voiceMuted(){return false;}
    }
    static final String[] TABS={"对话","任务","设备","隐私","技能"};
    final class Card {
        final String title,body,taskKind;
        String jobId="",stamp="";
        final LinkedHashMap<String,Step> actions=new LinkedHashMap<>();
        Card(String title,String body){this(title,body,"");}
        Card(String title,String body,String kind){
            this.title=title;this.body=body;this.taskKind=ALBUM.equals(kind)||LIST.equals(kind)?kind:"";
        }
        Card add(String label,Step action){actions.put(label,action);return this;}
        Card button(String name){ return add(name,()->ui.operation(name,"")); }
        Card buttonFor(String label,String id){return add(label,()->ui.operation(label,id));}
        Card toggle(String label,String key){
            String value=e.setting(key).equals("是")?"否":"是";
            return add(label,()->e.configure(key,value));
        }
        public String toString(){return jobId+stamp+title+body+taskKind+actions.keySet();}
    }
    final UI ui;
    final Engine e;
    final Commands c;
    final Link link;
    volatile String notice="先确认副本来源。未选择文件时使用 12 张编号图和 16 行清单。";
    volatile boolean closed,mic;
    volatile String sensing="未授权",micRoute="";
    volatile long senseEnd;
    final ScheduledExecutorService clock=Executors.newSingleThreadScheduledExecutor();
    private volatile String suggestion="";
    private String stopNotice="",waitingFor="";
    private Step onAccept;
    private volatile Card speechApproval;
    private long approvalTurn;
    private final Set<String> offered=new HashSet<>();
    int page;
    Desk(Engine e,UI ui,Link.Approval approval){
        this.e=e; this.ui=ui; c=new Commands(e,!e.side.equals(MAC));
        if(e.side.equals(MAC))notice="请先选择输入文件并确认副本来源。";
        link=new Link(e,approval,Link.PORT);
        e.stopSensors=()->{
            mic=false;
            speechApproval=null;
            e.voice.release();
            senseEnd=0;
            sensing="未授权";
            onAccept=null;suggestion="";
            ui.stopCapture();
        };
        e.voice.silence=ui::silence;
        e.voice.speak=ui::speak;
        e.voice.heard=(n,text)->ui.later(()->{
            if(closed||!mic||!e.voice.current(n)) return;
            execute(()->{
                ui.heard(text);
                notice="听到「"+text+"」";
                String s=Commands.normalized(text);
                boolean preview=Commands.isPreview(s);
                if(preview||s.matches(".*(制作|开始|整理|创建|取消|做旅行|做相册|做清单|以后|交给|转给).*")&&!s.contains("封面"))
                    offerSpeech(n,text,preview);
                else respond(n,text);
            });
        });
        clock.scheduleWithFixedDelay(()->{
            try{
                if(senseEnd!=0&&System.currentTimeMillis()>senseEnd) e.pauseSensing(false);
                if(mic&&!e.side.equals(MAC)&&!micRoute.equals(e.route())) e.pauseSensing(false);
                e.stepAll();
            }catch(Exception ex){notice="本机存档异常，停止执行，请重新解锁";}
        },1,1,TimeUnit.SECONDS);
    }
    // A modal prompt can outlive its turn while the microphone accepts another command.
    private void offerSpeech(long n,String text,boolean preview) throws IOException {
        String target=preview?c.previewId():"";
        String focus=c.focus,originalScope=scope();
        List<Row> photos=c.photos,items=c.items;
        boolean reverse=c.reverse;
        String info=preview?"仅打开本机副本 "+target.substring(0,6)+"，不外发。":originalScope;
        Card card=new Card("语音待确认 · "+n,notice+"\n"+info+"\n新语音或暂停感知会取消本次确认。");
        card.add("确认口令",()->{
            if(speechApproval!=card||!mic||!e.voice.current(n))return;
            speechApproval=null;
            if(!focus.equals(c.focus)||photos!=c.photos||items!=c.items||reverse!=c.reverse||!originalScope.equals(scope())
                ||preview&&!target.equals(c.previewId()))throw new IOException("目标或范围已变化，未执行");
            respond(n,text);
        }).add("忽略口令",()->{
            if(speechApproval==card){speechApproval=null;notice="已忽略本次口令";}
        });
        approvalTurn=n;
        speechApproval=card;
    }
    void execute(Step step){
        if(closed) return;
        try { step.run(); }
        catch(Exception ex){ notice=ex instanceof IOException && ex.getClass()==IOException.class && ex.getMessage()!=null?
            ex.getMessage():"操作未完成，请检查选择、空间与授权"; }
    }
    private String issue(String text,boolean spoken) throws IOException {
        Set<String> before=new HashSet<>();
        if(e.side.equals(MAC))for(Row j:e.rows("job"))before.add(j.s("id"));
        String answer=c.command(text,spoken);
        if(e.side.equals(MAC)&&!c.focus.isEmpty()&&!before.contains(c.focus))
            for(Row j:e.rows("job"))if(j.is("id",c.focus)&&j.is("by",e.me))ui.taskStarted(j.s("id"),text);
        track(answer);
        if(!c.preview.isEmpty()){
            String id=c.preview;
            c.preview="";
            try{ui.operation("预览",id);}catch(Exception ex){throw new IOException("副本预览失败，未外发",ex);}
        }
        return answer;
    }
    private void track(String answer){
        waitingFor=answer.equals("尚未确认停止")||answer.equals("待接收")?e.lastSent():"";
    }
    private void respond(long n,String text) throws IOException {
        String answer;
        try{answer=issue(text,true);}
        catch(IOException ex){
            if(!"请在任务卡上选中具体任务".equals(ex.getMessage()))throw ex;
            answer=ex.getMessage();
        }
        notice="听到「"+text+"」 · "+answer;
        if(!answer.equals("继续聆听")&&!e.setting("dnd").equals("是")) e.voice.say(n,answer);
        if(answer.startsWith(e.side+" 已停止新动作"))stopNotice=notice;
    }
    void type(String text) throws IOException {
        e.voice.interrupt();
        notice=issue(text,false);
        if(notice.startsWith(e.side+" 已停止新动作"))stopNotice=notice;
    }
    void beginMic() throws IOException {
        micRoute=e.route();
        if(e.side.equals(PHONE)&&(micRoute.equals(OFF)||!e.setting("remoteModel").equals("是")))
            throw new IOException("请先在配对 Mac 允许本机语音推理");
        if(!e.voice.reserve())throw new IOException("配对端正在交互，请稍后再试");
        mic=true;
        e.voice.status="聆听中 · 可插话";
    }
    Voice.Listener listener(){
        return new Voice.Listener(e.voice,(turn,pcm)->{
            if(!mic||closed) return;
            if(e.side.equals(PHONE)&&!e.route().equals(micRoute)){ e.voice.interrupt(); return; }
            e.voice.submit(turn,pcm,e.side.equals(MAC),micRoute);
        });
    }
    void pause(boolean all) throws IOException {
        e.pauseSensing(all);
        notice=all&&e.sensorPending()?"本机已暂停，对端未确认":"感知已暂停，独立任务继续";
    }
    void all() throws IOException {notice=stopNotice=e.stopAll();}
    String feedback(){
        if(!waitingFor.isEmpty()&&(notice.equals("尚未确认停止")||notice.equals("待接收")||
            notice.startsWith("听到「")&&(notice.contains("」 · 尚未确认停止")||notice.contains("」 · 待接收")))){
            for(Row receipt:e.rows("receipt"))if(receipt.is("cmd",waitingFor)){
                notice=peer()+" 回执 · "+receipt.s("result")+" · "+time(receipt.s("time"));
                waitingFor="";break;
            }
        }
        if(notice.equals(stopNotice)&&!stopNotice.isEmpty()){
            String current=e.stopReport();
            if(!current.contains("尚未确认停止")){notice=current;stopNotice="";}
        }
        if(notice.startsWith("本机已暂停，对端未确认")&&!e.sensorPending())notice="对端已确认暂停感知";
        return notice;
    }
    String scope(){
        return e.user+" · "+e.side+" · "+(c.photos==null?(e.side.equals(MAC)?"未选图片":"编号示例图"):c.photos.size()+" 张选定图片")+"、"+
            (c.items==null?(e.side.equals(MAC)?"未选清单":"示例清单"):c.items.size()+" 行选定清单")+
            "\n读取选中输入并在本机私有目录制作副本，有效 1 小时。"+(c.review?"导出前等待继续。":"自动导出到本机。");
    }
    String previewInfo(String id){
        StringBuilder info=new StringBuilder("本机私有目录 / out_").append(id).append(" · 加密保存，未外发");
        for(Row j:e.rows("job"))if(j.is("kind",LIST)&&!j.is("id",id)&&!j.is("state",CANCEL))
            info.append("\n清单 ").append(j.s("id"),0,6).append(" · ").append(j.is("exec",e.me)?e.side:peer())
                .append(" · ").append(e.status(j)).append(" ").append(j.s("step")).append("/").append(j.s("count"));
        return info.toString();
    }
    String header(){
        return e.user+"  /  "+e.setting("name")+"   ·   "+deviceRoute()+"   ·   推理 "+(e.side.equals(MAC)?"本机 Mac":"授权后由配对 Mac")+
            "\n"+(mic?"● 麦克风开启  ":"麦克风关  ")+e.voice.status+"  ·  感知 "+sensing+(e.sensorPending()?" · 对端未确认":"");
    }
    private String deviceRoute(){return e.setting("peer").isEmpty()?"未配对 · 仅本机":e.route();}
    String peer(){return e.setting("peerName").isEmpty()?"未配对":e.setting("peerName");}
    String time(String value){
        if(value.isEmpty()) return "—";
        return new SimpleDateFormat("MM-dd HH:mm:ss",Locale.CHINA).format(new Date(Long.parseLong(value)));
    }
    String sourceInfo(){return time(Long.toString(senseEnd))+" 到期 · 本机处理 · 仅当前身份";}
    void watch(String label){ sensing=label; senseEnd=System.currentTimeMillis()+600000; }
    void event(String key,Load load) throws Exception {
        if(closed||senseEnd<=System.currentTimeMillis()||offered.contains(key)) return;
        String policy=e.setting("mode");
        if(policy.equals("禁止")||policy.equals("仅指令")) return;
        offered.add(key);
        Step action=()->{
            if(closed||senseEnd<=System.currentTimeMillis()||!policy.equals(e.setting("mode"))) return;
            List<Row> copies=load.photos();
            if(closed||senseEnd<=System.currentTimeMillis()||!policy.equals(e.setting("mode"))) return;
            String id=e.start(ALBUM,copies,false,false,key);
            if(!policy.equals("静默留记")&&!e.setting("dnd").equals("是")) notice="目录副本已排队 "+id.substring(0,6);
        };
        if(policy.equals("先建议")){
            suggestion="发现新照片，是否仅为此批生成本机副本？";
            onAccept=action;
        }else action.run();
    }
    List<Card> cards(){
        List<Card> cards=new ArrayList<>();
        Card approval=speechApproval;
        if(approval!=null){
            if(mic&&e.voice.current(approvalTurn))cards.add(approval);
            else speechApproval=null;
        }
        if(!suggestion.isEmpty()&&onAccept!=null) cards.add(new Card("目录事件",suggestion)
            .add("仅这次",()->{Step a=onAccept;onAccept=null;suggestion="";if(a!=null)a.run();})
            .add("忽略",()->{onAccept=null;suggestion="";})
            .add("不再建议",()->{onAccept=null;suggestion="";e.configure("mode","仅指令");}));
        if(page==0){
            Card inputs=new Card("旅行工作台",scope()).button("选照片").button("选清单");
            if(!e.side.equals(MAC))inputs.add("用示例副本",()->{c.photos=null;c.items=null;});
            cards.add(inputs.add(c.review?"改为自动导出":"改为导出前复核",()->c.review=!c.review));
            Card create=new Card("从这里开始","同一身份，可两端各做一项。默认只在执行端保留原料和结果。");
            for(String kind:new String[]{ALBUM,LIST}) create.add("本机"+kind,()->ui.confirm(scope(),()->{
                notice=c.start(kind);page=1;
            }));
            create.add("Mac 相册 + 手机清单",()->ui.confirm(scope()+"\n对端另行确认输入。",()->{
                type("Mac做旅行相册，手机整理清单");page=1;
            }));
            cards.add(create);
            Card voiceCard=new Card("指令与语音","可说“暂停相册”“换第二张做封面”“别说话”“全部停下”。明确指定任务，交接在卡片上确认。"+
                "\n已选 "+(c.focus.isEmpty()?"无":c.focus.substring(0,6))+" · 麦克风仅当次，云推理关闭");
            if(e.side.equals(MAC)&&ui.voiceSession())voiceCard.button(ui.voiceMuted()?"继续语音":"静音语音").button("结束语音");
            else voiceCard.button(mic?"退出语音":"语音会话");
            cards.add(voiceCard.add("先别说话",()->type("别说话"))
                .add("解除选中",()->c.focus="").add("查看进度",()->type("进度")));
        } else if(page==1){
            for(Row r:e.rows("request")) cards.add(new Card(peer()+" 请求本机制作"+r.s("kind"),scope())
                .add("确认执行",()->e.answer(r.s("id"),c.input(r.s("kind")),c.review))
                .add("拒绝",()->e.answer(r.s("id"),null,false)));
            for(Row r:e.rows("ask")) cards.add(new Card(r.s("kind")+" · 待接收","等待 "+peer()+" 确认"));
            List<Row> jobs=e.rows("job");
            Collections.reverse(jobs);
            for(Row j:jobs) cards.add(jobCard(j));
            if(cards.isEmpty()) cards.add(new Card("还没有任务",e.side.equals(MAC)?"在首页选择输入文件。":"在对话页选照片或直接使用编号示例。").add("去对话",()->page=0));
        } else if(page==2){
            cards.add(new Card("我的设备 · "+e.setting("name"),e.side+" · "+link.note+"\n"+peer()+" · "+deviceRoute()+
                    " · 最近导出插件 "+e.setting("remoteExport")+" · Mac 推理授权 "+e.setting("remoteModel"))
                .button(e.setting("peer").isEmpty()?"配对":"重连").button("改名")
                .add("断开",link::close)
                .add("撤销配对",()->ui.confirm("撤销 "+peer()+" 的读写和连接，清除本机远端摘要。已传副本无法收回。",()->{
                    e.revoke();link.close();c.focus="";notice="已撤销";
                })));
            Card relay=new Card("Pawko 托管中转 · "+(e.setting("relay").isEmpty()?"已关闭":"已允许"),
                "优先局域网。中转可见地址、时间、流量和不透明房间号。传输加密的任务摘要、控制、已批准的数据。无云推理。")
                .button("配置中转").add("关闭中转",()->link.relay("",""));
            cards.add(relay);
            Card sense=new Card("处理位置",e.side.equals(MAC)?"本机 MiniCPM-o 4.5 · 127.0.0.1:42616\n配对端可用 "+e.setting("model"):
                "语音仅在已配对 Mac 推理，传输当次语音需授权。文件由本机直接处理。");
            if(e.side.equals(MAC)) sense.toggle("切换配对端语音授权","model");
            cards.add(sense);
        } else if(page==3){
            Card sources=new Card("感知范围",sensing+(senseEnd==0?"":" · "+sourceInfo())+"\n仅授权目录与单次窗口。禁用全屏、摄像头与后台录音。")
                .button("目录事件").add("全端暂停感知",()->pause(true)).toggle("免打扰 · "+e.setting("dnd"),"dnd");
            if(e.side.equals(MAC))sources.button("单次选窗");
            cards.add(sources);
            Card policy=new Card("本机副本 · "+e.setting("mode"),"目录策略不含删除、分享、覆盖。自动模式只在单独授权目录后生效。");
            for(String mode:new String[]{"禁止","仅指令","先建议","自动通知","静默留记"}) policy.add(mode,()->{
                if(senseEnd!=0) pause(false); e.configure("mode",mode);
            });
            cards.add(policy);
            Card memory=new Card("相册排序",e.preferenceInfo()+"\n日期优先 JPEG 拍摄时间，缺失时用文件时间。一次倒序仅用于下一个相册。");
            for(String mode:new String[]{"原序","日期","倒序","遗忘"}) memory.add(mode,()->e.preference(mode));
            cards.add(memory.toggle("偏好同步 · "+e.setting("sync"),"sync").add("这次倒序",()->type("这次倒序")));
            cards.add(new Card("本地数据","存档已加密。导出记录不含语音、图片和凭据。外部副本须另行处理。")
                .button("本人记录").button("导出记录").add("删除记录",()->ui.confirm("删除本机任务、产物、记录并遗忘偏好，不影响外部副本。",()->{
                    e.eraseRecords();c.focus="";c.photos=null;c.items=null;notice="本机记录已删除";
                })));
        } else {
            Card plugin=new Card("旅行相册 · 内置 v1","选片 → 排版 → 导出 HTML\n当前导出 "+e.setting("exporter")+
                " · 仅使用任务内副本。清单独立导出。替换不改变授权。第三方插件尚未开放。");
            for(String name:new String[]{"画册","紧凑","停用"}) plugin.add(name,()->e.configure("exporter",name));
            cards.add(plugin);
        }
        return cards;
    }
    private Card jobCard(Row j){
        String id=j.s("id"),kind=j.s("kind"),view=e.viewId;
        long term=j.n("term"),revision=j.n("v");
        boolean mine=j.is("exec",e.me);
        String owner=mine?e.side:peer();
        String details=e.user+" · 执行 "+owner+" · 发起 "+(j.is("by",e.me)?e.side:peer())+" · "+time(j.s("time"))+
            "\n"+j.s("step")+"/"+j.s("count")+" · "+j.s("why")+
            (kind.equals(ALBUM)?" · 第 "+j.s("cover")+" 张封面 · "+j.s("sort"):"")+
            (j.s("sha").isEmpty()?"":"\nSHA-256 "+j.s("sha"))+
            (mine&&!j.s("until").isEmpty()?"\n副本授权至 "+time(j.s("until")):"")+
            (mine&&j.is("state",DONE)?"\n本机私有目录 / out_"+id+" · 加密保存":"");
        Card card=new Card((id.equals(c.focus)?"● ":"")+kind+"  "+id.substring(0,6)+" · "+e.status(j),details,kind);
        card.jobId=id;card.stamp=term+"/"+revision+"/"+view;
        if(j.is("state",DONE)){
            if(e.side.equals(MAC))card.add("查看原话",()->ui.operation("补充要求",id));
            if(mine){
                card.buttonFor("预览",id);
                if(kind.equals(ALBUM))card.add("另存副本",()->ui.operationAt("另存副本",id,term,revision,view));
                else card.buttonFor("另存副本",id);
            }
            return card;
        }
        if(j.is("state",CHECK)||j.is("state",CANCEL)){
            if(mine&&j.is("state",CHECK)) card.add("核实结果",()->e.verify(id));
            return card;
        }
        if(e.side.equals(MAC)&&mine&&j.is("state",REVIEW)){
            if(kind.equals(ALBUM)){
                card.add("选第一张封面",()->e.chooseCover(id,1,term,revision,view));
                if(j.n("count")>=2) card.add("选第二张封面",()->e.chooseCover(id,2,term,revision,view));
            }
            card.add("确认导出",()->e.confirmReview(id,term,revision,view));
        }
        if(e.side.equals(MAC))card.add("补充要求",()->ui.operation("补充要求",id));
        card.add("选中",()->{c.focus=id;notice="已选中"+kind;});
        for(String op:new String[]{"暂停","继续","接管","取消"}) card.add(op,()->{
            if(op.equals("取消")) ui.confirm("取消此任务后续步骤，保留已发生动作。",()->{notice=e.controlAt(id,op,term,revision,view);track(notice);});
            else {notice=e.controlAt(id,op,term,revision,view);track(notice);}
        });
        if(kind.equals(ALBUM)) card.add("暂停换第二张",()->{notice=e.controlAt(id,"暂停换封面",term,revision,view);track(notice);});
        String size=" · "+(j.n("size")+1023)/1024+" KiB · "+deviceRoute();
        if(mine){
            card.add(j.is("state",AUTH)?"补授权":"撤权",()->notice=e.controlAt(id,j.is("state",AUTH)?"补授权":"撤权",term,revision,view));
            if(!e.setting("peer").isEmpty()) card.add(j.is("state",WAIT)?"重新交接":"交接",()->ui.confirm("暂停并授权将"+kind+
                "副本（可能含图片元数据）交给 "+peer()+size+"。可点暂停取消待确认交接。",()->notice=e.controlAt(id,"交接",term,revision,view)));
        } else if(j.is("state",WAIT)) card.add("接手",()->ui.confirm("接收 "+peer()+" "+kind+size+"，在本机继续执行一小时内有效。",()->{
            e.acceptAt(id,term,revision,view);notice="已确认，正在检查素材和写入权";
        }));
        else card.add("请求接手",()->{notice=e.controlAt(id,"请求交接",term,revision,view);track(notice);});
        return card;
    }
    public void close() throws IOException {
        closed=true;
        clock.shutdownNow();link.close();e.close();c.photos=null;c.items=null;
    }
}
