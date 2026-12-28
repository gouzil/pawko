package pawko;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Travel.*;

final class Engine implements Closeable {
    static final String RUN="执行中", PAUSE="已暂停", WAIT="等待接手", CHECK="结果待核实",
        DONE="已完成", CANCEL="已取消", AUTH="待授权", FAIL="失败", REVIEW="待确认导出";
    static final String MAC="Mac", PHONE="Android", OFF="连接中断", LAN="局域网直连", RELAY="托管中转";
    static final long MAX_VERSION=9_007_199_254_740_991L;
    static final String SUMMARY="id kind by exec term v state step count cover digest size time why sha offer sort mode plugin reviewConfirmed";
    final Vault vault;
    final String user, side, me;
    final String viewId=Row.id();
    private AlbumGuard albumGuard;
    private Object pendingCopy;
    private final List<Row> journal;
    private final Row config;
    private boolean closed;
    private String sent="";
    synchronized String lastSent(){return sent;}
    private String route=OFF;
    private long lastSync;
    private final Set<String> activeTransfers=new HashSet<>();
    final Voice voice=new Voice();
    Runnable stopSensors=()->{};

    Engine(Path dir,String user,char[] password,String side,boolean create) throws IOException {
        this.user=user;
        this.side=side;
        vault=new Vault(dir,user,password,create);
        if(create){
            journal=new ArrayList<>();
            config=new Row("t","profile","me",Row.id(),"side",side,"name",side,"exporter","画册",
                "mode","仅指令","fence",Row.id(),"sort","原序","sync","否");
            journal.add(config);
            save();
        } else {
            journal=Row.decode(vault.get("state"));
            config=journal.get(0);
            if(!config.is("side",side)) { vault.close(); throw new IOException("平台不匹配"); }
        }
        me=config.s("me");
    }
    private void check() throws IOException { if(closed) throw new IOException("身份已锁定"); }
    private void save() throws IOException {
        check();
        try { vault.put("state",Row.encode(journal)); }
        catch(IOException e){ close(); throw e; } // Never keep a volatile writer after a failed checkpoint.
    }
    private Row find(String t,String id) {
        for(Row row:journal) if(row.is("t",t) && row.is("id",id)) return row;
        return null;
    }
    private void remove(String t,String id){ journal.removeIf(r->r.is("t",t)&&r.is("id",id)); }
    private void replace(Row r){ remove(r.s("t"),r.s("id")); journal.add(r); }
    private Row job(String id) throws IOException {
        check();
        Row j=find("job",id);
        if(j==null) throw new IOException("任务不可用");
        return j;
    }
    private boolean mine(Row j){ return j.is("exec",me); }
    private boolean terminal(Row j){ return j.is("state",DONE)||j.is("state",CANCEL); }
    private String peer(){ return config.s("peer"); }
    synchronized String setting(String key){ return closed?"":config.s(key); }
    synchronized String route(){ return closed||System.currentTimeMillis()-lastSync>4500?OFF:route; }
    synchronized void offline(){ route=OFF; voice.disconnect(); }
    synchronized boolean paired(String id){ return !closed && !id.isEmpty() && peer().equals(id); }
    synchronized void pair(String id,String name,String secret) throws IOException {
        check();
        if(!peer().isEmpty() || id.equals(me) || id.isEmpty() || Row.bytes(secret).length!=32) throw new IOException("请先撤销已有配对");
        config.set("peer",id,"peerName",name,"key",secret,"fence",Row.id(),"remoteFence","","remoteSync","否","stopped","","sync","否");
        save();
    }
    synchronized void revoke() throws IOException {
        check();
        offline();pendingCopy=null;
        config.set("peer","","peerName","","key","","relay","","token","","sync","否","remoteFence","","remoteExport","","remoteModel","","remoteSync","否");
        activeTransfers.clear();
        for(Row r:journal) if(r.is("t","job") && mine(r) && r.is("state",WAIT)) change(r,PAUSE,"配对已撤销");
        journal.removeIf(r->r.is("t","job")?!mine(r):!r.is("t","profile")&&!r.is("t","audit")&&!r.is("t","event")&&!r.is("t","draft")&&!r.is("t","chat")&&!r.is("t","origin"));
        audit(null,"配对撤销 · 已传出的副本无法收回");
        save();
    }
    synchronized void configure(String key,String value) throws IOException {
        check();
        switch(key){
            case "name": require(value.matches("[\\p{L}\\p{N} _-]{1,24}"),"名称无效"); break;
            case "exporter": require(EXPORTS.containsKey(value)||value.equals("停用"),"未知插件"); break;
            case "mode": require(Arrays.asList("禁止","仅指令","先建议","自动通知","静默留记").contains(value),"未知授权"); break;
            case "sync": case "model": case "dnd": require(value.equals("是")||value.equals("否"),"选项无效"); break;
            default: throw new IOException("设置无效");
        }
        boolean exporterChanged=key.equals("exporter")&&!config.is("exporter",value);
        if(exporterChanged) for(Row j:journalCopy("job"))
            if(mine(j)&&j.is("kind",ALBUM)&&!terminal(j)) require(j.n("v")>=0&&j.n("v")<MAX_VERSION,"任务版本已达上限");
        config.set(key,value);
        if(exporterChanged) for(Row j:journalCopy("job"))
            if(mine(j)&&j.is("kind",ALBUM)&&!terminal(j)) change(j,j.s("state"),j.is("state",CHECK)?"导出实现已变，结果仍待核实":"导出实现已变，请重新确认");
        if(key.equals("mode")&&value.equals("禁止")) {
            pendingCopy=null;
            activeTransfers.clear();
            for(Row j:journalCopy("job")) if(mine(j)&&!terminal(j)&&!j.is("state",CHECK)){
                j.set("until",0);
                change(j,AUTH,"本机动作已撤权");
            }
            journal.removeIf(r->r.is("t","receive"));
        }
        if(key.equals("model")&&value.equals("否")) voice.revokeRemote();
        audit(null,key+" · 设置更新");
        save();
    }
    synchronized void relayConfig(String host,String token) throws IOException {
        check();
        require(host.isEmpty() || (!peer().isEmpty()&&host.matches("[a-zA-Z0-9.\\-]+:[0-9]{1,5}")&&token.matches("[A-Za-z0-9_-]{24,128}")),"需先配对并输入主机:端口和接入令牌");
        config.set("relay",host,"token",host.isEmpty()?"":token);
        if(route.equals(RELAY)) offline();
        audit(null,host.isEmpty()?"关闭中转":"允许托管中转，仅传配对密文");
        save();
    }
    private static void require(boolean ok,String why) throws IOException { if(!ok) throw new IOException(why); }
    private List<Row> journalCopy(String type) {
        List<Row> out=new ArrayList<>();
        for(Row r:journal) if(r.is("t",type)) out.add(r);
        return out;
    }
    synchronized List<Row> rows(String type) {
        List<Row> out=new ArrayList<>();
        if(!closed && Arrays.asList("job","audit","request","event","out","receipt","ask").contains(type))
            for(Row r:journalCopy(type)) out.add(r.copy());
        return out;
    }
    synchronized List<Row> conversations() throws IOException {
        check();
        List<Row> result=new ArrayList<>();
        for(Row r:journal)if(r.is("t","draft")||r.is("t","chat")||r.is("t","origin"))result.add(r.copy());
        return result;
    }
    private void checkConversation(String context,String text) throws IOException {
        check();
        require(context.isEmpty()||find("job",context)!=null,"任务会话不可用");
        require(text.getBytes(UTF_8).length<=16384,"文字超过 16 KiB");
    }
    synchronized void saveDraft(String context,String text) throws IOException {
        checkConversation(context,text);
        Row old=find("draft",context);
        if(old!=null&&old.is("text",text))return;
        replace(new Row("t","draft","id",context,"text",text));save();
    }
    synchronized void taskOrigin(String id,String text) throws IOException {
        checkConversation(id,text);
        require(find("origin",id)==null,"任务原话已记录");
        replace(new Row("t","origin","id",id,"text",text));save();
    }
    synchronized void appendConversation(String context,String text) throws IOException {
        checkConversation(context,text);
        require(!text.isBlank(),"内容为空");
        int count=0;
        for(Row r:journal)if(r.is("t","chat"))count++;
        require(count<1000,"对话记录已达上限，请先处理已有记录");
        journal.add(new Row("t","chat","id",Row.id(),"context",context,"text",text));save();
    }
    private void audit(Row j,String what) {
        List<Row> history=journalCopy("audit");
        if(history.size()>=250) journal.remove(history.get(0));
        Row log=new Row("t","audit","time",System.currentTimeMillis(),"device",side,"action",what,
            "via",route(),"version","1","plugin",config.s("exporter"),"policy",config.s("mode"));
        if(j!=null) log.set("id",j.s("id"),"step",j.s("step"),"term",j.s("term"),"state",j.s("state"),
            "actor",j.s("actor"),"until",j.s("until"),"sha",j.s("sha"));
        journal.add(log);
    }
    private static long nextVersion(Row j) {
        long v=j.n("v");
        if(v<0||v>=MAX_VERSION)throw new IllegalStateException("任务版本已达上限");
        return v+1;
    }
    private void change(Row j,String state,String why) {
        j.set("state",state,"why",why,"time",System.currentTimeMillis(),"v",nextVersion(j));
        if(!state.equals(WAIT)) { j.remove("offer"); activeTransfers.remove(j.s("id")); }
        audit(j,state+" · "+why);
    }
    private boolean allowed(Row j){return !config.is("mode","禁止") && j.n("until")>System.currentTimeMillis();}
    private boolean canExport(String kind){return LIST.equals(kind)||EXPORTS.containsKey(config.s("exporter"));}
    synchronized String start(String kind,List<Row> rows,boolean review,boolean reverse,String event) throws IOException {
        return start(kind,rows,review,reverse,event,me,Row.id());
    }
    private String start(String kind,List<Row> rows,boolean review,boolean reverse,String event,String by,String id) throws IOException {
        check();
        require(!config.is("mode","禁止"),"本机副本已禁止");
        if(!event.isEmpty()) {
            Row seen=find("event",event);
            if(seen!=null) return seen.s("job");
        }
        require(find("job",id)==null,"任务已存在");
        String sort=ALBUM.equals(kind)?(reverse?"倒序":config.s("sort")):"原序";
        byte[] data=pack(kind,rows,sort);
        String digest=Vault.hash(data);
        vault.put("src_"+digest,data);
        Row j=new Row("t","job","id",id,"kind",kind,"exec",me,"by",by,"actor",event.isEmpty()?"本人确认":"目录授权",
            "term",1,"step",0,"cover",1,"count",rows.size(),"digest",digest,"size",data.length,"sort",sort,
            "until",System.currentTimeMillis()+3600000,"mode",review?"复核":"自动");
        journal.add(j);
        if(!event.isEmpty()) journal.add(new Row("t","event","id",event,"job",id));
        change(j,RUN,"已导入受控副本");
        save();
        return id;
    }
    private byte[] source(Row j) throws IOException {
        byte[] data=vault.get("src_"+j.s("digest"));
        require(Vault.hash(data).equals(j.s("digest")),"素材摘要不符");
        return data;
    }
    synchronized byte[] coverImage(String id) throws IOException {
        Row j=job(id);
        require(mine(j)&&j.is("kind",ALBUM),"封面仅在执行端可用");
        List<Row> images=Row.decode(source(j));
        int index=(int)j.n("cover")-1;
        require(index>=0&&index<images.size(),"封面不可用");
        return Row.bytes(images.get(index).s("img"));
    }
    synchronized byte[] result(String id) throws IOException {
        Row j=job(id);
        require(mine(j)&&j.is("state",DONE),"结果不可用，请在执行端核对");
        byte[] b=vault.get("out_"+id);
        require(Vault.hash(b).equals(j.s("sha")),"产物校验失败");
        return b;
    }
    static final class CopyRequest {
        private final Engine owner;private final String id,view;private final long term,revision,expires;
        private CopyRequest(Engine owner,String id,long term,long revision,String view){
            this.owner=owner;this.id=id;this.term=term;this.revision=revision;this.view=view;this.expires=System.currentTimeMillis()+180000;
        }
    }
    static final class CopyPermit {
        private final CopyRequest request;private final Path directory;private final long device,inode;
        private CopyPermit(CopyRequest request,Path directory,long device,long inode){this.request=request;this.directory=directory;this.device=device;this.inode=inode;}
    }
    private Row copyTask(CopyRequest request) throws IOException {
        check();
        require(request!=null&&request.owner==this&&viewId.equals(request.view)&&request.expires>=System.currentTimeMillis(),"另存会话已失效");
        Row j=job(request.id);
        require(mine(j)&&j.is("kind",ALBUM)&&j.is("state",DONE)&&j.n("term")==request.term&&j.n("v")==request.revision&&!config.is("mode","禁止"),"任务或授权已变化");
        return j;
    }
    synchronized CopyRequest beginCopy(String id,long term,long revision,String expectedView) throws IOException {
        pendingCopy=null;
        CopyRequest request=new CopyRequest(this,id,term,revision,expectedView);
        copyTask(request);result(id);
        pendingCopy=request;return request;
    }
    synchronized void cancelCopy(CopyRequest request){
        if(pendingCopy==request||(pendingCopy instanceof CopyPermit&&((CopyPermit)pendingCopy).request==request))pendingCopy=null;
    }
    synchronized CopyPermit bindCopy(CopyRequest request,Path folder) throws IOException {
        require(pendingCopy==request,"另存请求已失效");
        try{
            copyTask(request);
            Path root=folder.toRealPath();
            require(Files.isDirectory(root,LinkOption.NOFOLLOW_LINKS)&&Files.isWritable(root),"目标目录不可写");
            long device=((Number)Files.getAttribute(root,"unix:dev",LinkOption.NOFOLLOW_LINKS)).longValue();
            long inode=((Number)Files.getAttribute(root,"unix:ino",LinkOption.NOFOLLOW_LINKS)).longValue();
            CopyPermit permit=new CopyPermit(request,root,device,inode);pendingCopy=permit;return permit;
        }catch(IOException|RuntimeException ex){pendingCopy=null;throw new IOException("无法绑定目标目录",ex);}
    }
    synchronized void saveCopy(CopyPermit permit) throws IOException {
        require(permit!=null&&pendingCopy==permit,"另存授权已失效");
        pendingCopy=null;
        CopyRequest request=permit.request;
        Row current=copyTask(request);
        byte[] data=result(request.id);
        Path root=permit.directory;
        require(Files.isDirectory(root,LinkOption.NOFOLLOW_LINKS)&&Files.isWritable(root),"目标目录权限已失效");
        String resource="dir-"+Vault.hash((root.toString()+"\0"+Long.toUnsignedString(permit.device)+"\0"+Long.toUnsignedString(permit.inode)).getBytes(UTF_8));
        Row j=current.copy().set("guardResource",resource);
        AlbumGuard guard=albumGuard();
        String answer=guard.copy(user,me,viewId,request.view,j,request.term,request.revision,root,permit.device,permit.inode,data,true);
        if("written".equals(answer)){
            try{audit(current,"本人导出 HTML · 回读一致，外部副本无法收回");save();}
            catch(IOException ex){throw new IOException("副本已写入但回执保存失败，请核实",ex);}
            return;
        }
        if("unverified".equals(answer)){
            try{audit(current,"外部副本可能已写入，结果待核实");save();}catch(IOException ignored){}
            throw new IOException("外部副本结果待核实，未重发");
        }
        throw new IOException("另存未执行，请检查目录与授权");
    }
    synchronized void saveCopy(String id,Path folder) throws IOException {
        Row j=job(id);
        require(!j.is("kind",ALBUM),"相册另存需重新选择目录并授权");
        byte[] data=result(id);
        Path dst=folder.resolve("Pawko-"+id+".html");
        Files.write(dst,data,StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE);
        require(Arrays.equals(data,Files.readAllBytes(dst)),"副本校验失败");
        audit(j,"本人导出 HTML · 回读一致，外部副本无法收回");save();
    }
    synchronized void verify(String id) throws IOException {
        Row j=job(id);
        require(mine(j)&&j.is("state",CHECK),"无需核实");
        Path out=vault.path("out_"+id);
        if(Files.exists(out)&&Vault.hash(vault.get("out_"+id)).equals(j.s("sha"))){
            change(j,DONE,"本机回读 SHA-256 一致");
            save();
        } else throw new IOException("结果待核实，暂未重发");
    }
    private String albumCheck(Row j,String action,long term,long revision,String expectedView,int cover) throws IOException {
        boolean permission=mine(j)&&allowed(j)&&Files.isDirectory(vault.root,LinkOption.NOFOLLOW_LINKS)&&Files.isWritable(vault.root);
        return guardCheck(j,action,term,revision,expectedView,cover,permission);
    }
    private void albumWriteCheck(Row j,Exporter exporter) throws IOException {
        require(exporter!=null&&EXPORTS.get(config.s("exporter"))==exporter,"相册导出绑定已变化");
        boolean permission=mine(j)&&allowed(j)&&Files.isDirectory(vault.root,LinkOption.NOFOLLOW_LINKS)&&Files.isWritable(vault.root);
        Row bound=j.copy().set("guardExporter",exporter.id,"guardInterfaceVersion",exporter.interfaceVersion,"guardPackageVersion",exporter.packageVersion);
        guardCheck(bound,"export.write",j.n("term"),j.n("v"),viewId,(int)j.n("cover"),permission);
    }
    private AlbumGuard albumGuard() throws IOException {
        if(albumGuard==null){
            try{albumGuard=(AlbumGuard)Class.forName("pawko.AlbumGuardImpl").getDeclaredConstructor().newInstance();}
            catch(ReflectiveOperationException|LinkageError|RuntimeException ex){throw new IOException("相册共享授权不可用",ex);}
        }
        return albumGuard;
    }
    private String guardCheck(Row j,String action,long term,long revision,String expectedView,int cover,boolean permission) throws IOException {
        check();
        String result=albumGuard().check(user,me,viewId,expectedView,j.copy(),action,term,revision,cover,permission);
        require("apply".equals(result)||("duplicate".equals(result)&&action.equals("export.confirm")&&j.is("reviewConfirmed","yes")),"相册授权、版本或会话已失效");
        return result;
    }
    synchronized void chooseCover(String id,int cover) throws IOException {
        Row j=job(id);chooseCover(id,cover,j.n("term"),j.n("v"),viewId);
    }
    synchronized void chooseCover(String id,int cover,long term,long revision,String expectedView) throws IOException {
        Row j=job(id);
        require(mine(j)&&j.is("kind",ALBUM)&&j.is("state",REVIEW)&&j.s("reviewConfirmed").isEmpty(),"相册不在本机待复核状态");
        require(cover>=1&&cover<=j.n("count"),"封面序号无效");
        albumCheck(j,"cover.select",term,revision,expectedView,cover);
        if(j.n("cover")==cover) return;
        j.set("cover",cover);
        change(j,REVIEW,"已选择封面，等待确认导出");
        save();
    }
    synchronized void confirmReview(String id) throws IOException {
        Row j=job(id);confirmReview(id,j.n("term"),j.n("v"),viewId);
    }
    synchronized void confirmReview(String id,long term,long revision,String expectedView) throws IOException {
        Row j=job(id);
        require(mine(j),"请在执行端确认导出");
        if(j.is("kind",ALBUM)){
            String result=albumCheck(j,"export.confirm",term,revision,expectedView,(int)j.n("cover"));
            if(result.equals("duplicate"))return;
        }else if(j.is("reviewConfirmed","yes")) return;
        require(j.is("state",REVIEW)&&allowed(j)&&canExport(j.s("kind")),"任务不在可确认导出状态");
        j.set("reviewConfirmed","yes","mode","自动");
        change(j,RUN,"已确认导出");
        save();
    }
    synchronized void tick(String id) throws IOException { tick(id,false); }
    synchronized void tick(String id,boolean loseReceipt) throws IOException {
        Row j=job(id);
        if(!mine(j)||!j.is("state",RUN)) return;
        if(!allowed(j)) { change(j,AUTH,"授权已到期或撤销"); save(); return; }
        if(!canExport(j.s("kind"))) { change(j,AUTH,"缺少导出能力，请在技能中重新绑定"); save(); return; }
        try {
            List<Row> rows=Row.decode(source(j));
            int index=(int)j.n("step");
            if(index<rows.size()){
                String selection=select(j.s("kind"),rows.get(index),index+1);
                j.set("step",index+1,"last",Vault.hash(selection.getBytes(UTF_8)));
                if(index+1==rows.size() && j.is("mode","复核")) change(j,REVIEW,"已整理，可交接或继续导出");
                else change(j,RUN,j.is("kind",ALBUM)?"选片":"整理条目");
                save();
                return;
            }
            Exporter exporter=j.is("kind",ALBUM)?EXPORTS.get(config.s("exporter")):null;
            if(j.is("kind",ALBUM))albumWriteCheck(j,exporter);
            String plugin=j.is("kind",ALBUM)?exporter.id:"列表";
            byte[] html=render(j,rows,exporter);
            if(!allowed(j)) { change(j,AUTH,"授权已失效"); save(); return; }
            j.set("sha",Vault.hash(html),"plugin",plugin);
            change(j,CHECK,"已记录提交意图，暂未重发");
            save();
            if(j.is("kind",ALBUM))albumWriteCheck(j,exporter);
            vault.put("out_"+id,html);
            audit(j,"本机写入一次");
            save();
            if(!loseReceipt) verify(id);
        } catch(IOException|RuntimeException e){
            if(closed) throw e;
            if(!j.is("state",CHECK)){ change(j,FAIL,"副本或插件异常，检查后再试"); save(); }
            else throw new IOException("结果待核实，暂未重发",e);
        }
    }
    synchronized void stepAll() throws IOException {
        for(Row j:journalCopy("job")) if(mine(j)&&j.is("state",RUN)){
            try { tick(j.s("id")); }
            catch(IOException e){ if(closed) throw e; }
        }
    }
    synchronized String status(Row j){
        Row pending=find("out",j.s("id"));
        if(!mine(j)){
            if(find("all","")!=null&&!terminal(j)) return "尚未确认停止";
            if(pending!=null && pending.s("op").startsWith("暂停")) return route().equals(OFF)?"尚未确认停止":"暂停中";
            if(find("grant",j.s("id"))!=null) return WAIT+" · 原端已封存";
            if(!terminal(j)&&route().equals(OFF)) return CHECK+" · 最后 "+j.s("state");
            Row receipt=find("receipt",j.s("id"));
            if(receipt!=null&&receipt.s("result").contains("拒绝")&&receipt.n("time")>=j.n("time"))
                return j.s("state")+" · "+receipt.s("result");
        }
        return j.s("state");
    }
    synchronized String controlAt(String id,String op,long term,long revision,String expectedView) throws IOException {
        Row j=job(id);
        require(viewId.equals(expectedView)&&j.n("term")==term&&j.n("v")==revision,"页面已过期，请刷新任务");
        return control(id,op);
    }
    synchronized String control(String id,String op) throws IOException {
        Row j=job(id);
        if(!mine(j)){
            require(paired(j.s("exec")),"设备未配对");
            require(Arrays.asList("暂停","暂停换封面","换封面","用首图","继续","取消","请求交接","接管").contains(op),"须在执行端授权");
            boolean stop=op.startsWith("暂停")||op.equals("接管")||op.equals("取消");
            require(stop || (!route().equals(OFF)&&find("all","")==null&&find("out",id)==null),"先等待执行端回执");
            sent=Row.id();
            replace(new Row("t","out","id",id,"op",op,"cmd",sent,"term",j.s("term"),"v",j.s("v"),
                "fence",config.s("remoteFence"),"expiry",System.currentTimeMillis()+30000));
            audit(j,"发令 · "+op+" · 尚未确认");
            save();
            return stop?"尚未确认停止":"待接收";
        }
        apply(j,op,false);
        save();
        return j.s("state")+" · "+j.s("why");
    }
    private void apply(Row j,String op,boolean remote) throws IOException {
        require(mine(j)&&!terminal(j)&&!j.is("state",CHECK),"任务不可变更");
        String id=j.s("id");
        if(op.contains("换封面")||op.equals("用首图"))
            require(j.s("reviewConfirmed").isEmpty(),"已确认导出，封面不可再修改");
        if(op.contains("换封面")) require(j.is("kind",ALBUM)&&j.n("count")>=2,"缺少第二张");
        if(j.is("kind",ALBUM)&&(op.contains("换封面")||op.equals("用首图")))
            albumCheck(j,"cover.select",j.n("term"),j.n("v"),viewId,op.equals("用首图")?1:2);
        if(j.is("kind",ALBUM)&&j.is("state",REVIEW)&&op.equals("继续")){
            albumCheck(j,"export.confirm",j.n("term"),j.n("v"),viewId,(int)j.n("cover"));
        }
        j.set("actor",remote?"配对端":"本人");
        switch(op){
            case "暂停换封面": j.set("cover",2); change(j,PAUSE,"继续时用第二张"); break;
            case "用首图": case "换封面":
                require(j.is("kind",ALBUM)&&!j.is("state",WAIT),"请选择未交接的相册");
                j.set("cover",op.equals("用首图")?1:2);
                change(j,j.s("state"),op.equals("用首图")?"继续时用第一张":"继续时用第二张");break;
            case "接管": change(j,PAUSE,"已交还控制，需手动继续"); break;
            case "暂停": change(j,PAUSE,"已停止新动作"); break;
            case "取消": change(j,CANCEL,"已取消后续步骤，已发生动作见记录"); break;
            case "撤权":
                require(!remote,"须在执行端管理");
                j.set("until",0); change(j,AUTH,"已撤权"); break;
            case "补授权":
                require(!remote&&!config.is("mode","禁止")&&!j.is("state",WAIT),"需先允许本机副本");
                j.set("until",System.currentTimeMillis()+3600000); change(j,PAUSE,"本机副本一小时，待继续"); break;
            case "继续":
                require(!j.is("state",WAIT)&&allowed(j)&&canExport(j.s("kind")),"待补授权、绑定导出或取消交接");
                if(j.is("kind",ALBUM)&&!j.is("state",REVIEW)&&j.is("mode","复核")&&j.s("reviewConfirmed").isEmpty()&&j.n("step")==j.n("count")){
                    change(j,REVIEW,"已恢复，等待确认导出");break;
                }
                if(j.is("kind",ALBUM)&&j.is("state",REVIEW))j.set("reviewConfirmed","yes");
                if(j.n("step")==j.n("count")) j.set("mode","自动");
                change(j,RUN,"按已有进度继续"); break;
            case "请求交接": change(j,PAUSE,"对端请求接手，请确认传副本"); break;
            case "交接":
                require(j.s("reviewConfirmed").isEmpty(),"已确认导出，请先完成或核实结果");
                require(!remote&&!peer().isEmpty()&&allowed(j),"需本机确认配对与副本授权");
                j.set("offer",Row.id(),"transferRoute",route().equals(OFF)?LAN:route());
                change(j,WAIT,"原端已暂停，等待对端检查副本");
                activeTransfers.add(id);
                break;
            default: throw new IOException("不支持的动作");
        }
    }
    synchronized void acceptAt(String id,long term,long revision,String expectedView) throws IOException {
        Row j=job(id);
        require(viewId.equals(expectedView)&&j.n("term")==term&&j.n("v")==revision,"页面已过期，请刷新任务");
        accept(id);
    }
    synchronized void accept(String id) throws IOException {
        Row j=job(id);
        require(!mine(j)&&j.is("state",WAIT)&&!j.s("offer").isEmpty()&&find("grant",id)==null,"暂无交接请求");
        require(!route().equals(OFF)&&!config.is("mode","禁止")&&canExport(j.s("kind")),"检查连接、授权和导出插件");
        require(vault.root.toFile().getUsableSpace()>j.n("size")*4+(4<<20),"本机空间不足");
        replace(new Row("t","receive","id",id,"offer",j.s("offer"),"route",route(),"until",System.currentTimeMillis()+3600000));
        audit(j,"同意接收副本和本机执行一小时");
        save();
    }
    synchronized String request(String kind) throws IOException {
        check();
        require(!peer().isEmpty()&&!route().equals(OFF)&&find("all","")==null,"请先连接");
        require(kind.equals(ALBUM)||kind.equals(LIST),"无效任务");
        for(Row r:journalCopy("ask")) if(r.is("kind",kind)) return r.s("id");
        Row r=new Row("t","ask","id",Row.id(),"kind",kind,"fence",config.s("remoteFence"));
        journal.add(r);
        save();
        return r.s("id");
    }
    synchronized void answer(String id,List<Row> copies,boolean review) throws IOException {
        Row r=find("request",id);
        require(r!=null,"请求已失效");
        if(copies!=null) start(r.s("kind"),copies,review,false,"",peer(),id);
        remove("request",id);
        replace(new Row("t","answer","id",id,"op",copies==null?"拒绝":"确认"));
        save();
    }
    private void stopHere() {
        for(Row j:journalCopy("job")) if(mine(j)&&!terminal(j)&&!j.is("state",CHECK)){
            j.set("actor","全停"); change(j,PAUSE,"全停回执 · 已禁止新步骤");
        }
        for(Row r:journalCopy("request")) replace(new Row("t","answer","id",r.s("id"),"op","全停取消"));
        journal.removeIf(r->r.is("t","request")||r.is("t","out")||r.is("t","ask")||r.is("t","receive"));
        config.set("fence",Row.id());
        voice.interrupt();
    }
    synchronized String stopAll() throws IOException {
        check();
        stopHere();
        if(!peer().isEmpty()) replace(new Row("t","all","id","","cmd",Row.id()));
        save();
        return stopReport();
    }
    synchronized String stopReport(){
        StringBuilder text=new StringBuilder(side+" 已停止新动作");
        if(!peer().isEmpty()) text.append(" · ").append(config.s("peerName")).append(find("all","")==null?" "+config.s("stopped"):" 尚未确认停止");
        for(Row j:journalCopy("job")) text.append("\n").append(j.s("kind")).append(" ").append(j.s("id"),0,6).append(" ").append(status(j));
        return text.toString();
    }
    synchronized void preference(String sort) throws IOException {
        check();
        require(Arrays.asList("原序","日期","倒序","遗忘").contains(sort),"偏好无效");
        config.set("sort",sort.equals("遗忘")?"原序":sort,"deleted",sort.equals("遗忘")?"是":"否",
            "source",side,"updated",System.currentTimeMillis(),"conflict","",side,config.n(side)+1);
        save();
    }
    private void mergePreference(Row r){
        if(!config.is("sync","是")) return;
        boolean newer=r.n(MAC)>config.n(MAC)||r.n(PHONE)>config.n(PHONE);
        boolean older=r.n(MAC)<config.n(MAC)||r.n(PHONE)<config.n(PHONE);
        if(!newer) return;
        if(older&&!r.is("deleted","是")&&!config.is("deleted","是")&&!r.is("sort",config.s("sort"))){
            config.set("conflict",r.s("sort"),MAC,Math.max(config.n(MAC),r.n(MAC)),PHONE,Math.max(config.n(PHONE),r.n(PHONE)));
            return;
        }
        if(!older||!config.is("deleted","是")) config.putAll(r.pick("sort deleted source updated"));
        config.set(MAC,Math.max(config.n(MAC),r.n(MAC)),PHONE,Math.max(config.n(PHONE),r.n(PHONE)),"conflict","");
    }
    synchronized String preferenceInfo(){
        return (config.is("deleted","是")?"已遗忘":config.s("sort"))+" · "+config.s("source")+" "+config.s("updated")+
            (config.s("conflict").isEmpty()?"":" · 冲突，请选择 "+config.s("sort")+" 或 "+config.s("conflict"))+
            (config.is("sync","是")?(route().equals(OFF)||!config.is("remoteSync","是")?" · 待同步":" · 双端同步已开"):" · 仅本机");
    }
    synchronized byte[] myData() throws IOException {
        check();
        StringBuilder text=new StringBuilder("Pawko · "+user+" · "+preferenceInfo()+"\n");
        for(String t:Arrays.asList("job","audit")) for(Row r:rows(t))
            text.append(r.pick(SUMMARY+" device action via actor until policy version")).append("\n");
        return text.toString().getBytes(UTF_8);
    }
    synchronized void eraseRecords() throws IOException {
        check();
        require(peer().isEmpty(),"请先撤销配对");
        for(Row j:journalCopy("job")) require(terminal(j),"请先取消或核实未完成任务");
        journal.removeIf(r->r!=config);
        preference("遗忘");
        try(DirectoryStream<Path> files=Files.newDirectoryStream(vault.root)){
            for(Path p:files) if(p.getFileName().toString().matches("(src|out)_[A-Za-z0-9_-]+")) Files.delete(p);
        }
    }
    synchronized void pauseSensing(boolean everywhere) throws IOException {
        check();
        stopSensors.run();
        voice.interrupt();
        if(everywhere&&!peer().isEmpty()) replace(new Row("t","mute","id","","cmd",Row.id()));
        audit(null,"暂停本机感知，已传出数据无法收回");
        save();
    }
    synchronized boolean sensorPending(){ return find("mute","")!=null; }

    // Both transports use the same authenticated stream. Summaries never contain source bytes.
    synchronized List<Row> send(String target,String via) throws IOException {
        check();
        require(paired(target)&&(!via.equals(RELAY)||!config.s("relay").isEmpty()),"路径或配对已撤销");
        List<Row> out=new ArrayList<>();
        out.add(new Row("t","hello","me",me,"peer",target,"name",config.s("name"),"fence",config.s("fence"),
            "exporter",config.s("exporter"),"model",config.s("model"),"sync",config.s("sync")));
        for(String t:Arrays.asList("all","mute","ack","grant","out","ask","answer"))
            for(Row r:journalCopy(t)) out.add(r.copy());
        if(config.is("sync","是")&&config.is("remoteSync","是"))
            out.add(config.pick("sort deleted source updated Mac Android").set("t","pref"));
        for(Row j:journalCopy("job")) if(mine(j)) out.add(j.pick(SUMMARY).set("t","summary"));
        for(Row r:journalCopy("receive")) if(r.is("route",via)&&r.n("until")>System.currentTimeMillis())
            out.add(r.pick("id offer ready").set("t","need"));
        for(Row r:journalCopy("provide")){
            Row j=find("job",r.s("id"));
            if(j!=null&&mine(j)&&j.is("state",WAIT)&&j.is("offer",r.s("offer"))&&allowed(j)
                    &&activeTransfers.contains(j.s("id"))&&j.is("transferRoute",via)){
                out.add(r.copy().set("data",Row.b64(source(j))));
                break;
            }
        }
        voice.append(out,via);
        return out;
    }
    private void acceptSummary(Row msg) throws IOException {
        String id=msg.s("id");
        Row j=find("job",id);
        require(id.matches("[0-9a-f-]{36}")&&msg.is("exec",peer())&&(msg.is("kind",ALBUM)||msg.is("kind",LIST))
            &&msg.n("count")>0&&msg.n("count")<=60&&msg.n("size")>0&&msg.n("size")<=10<<20
            &&msg.n("term")>0&&msg.n("term")<=MAX_VERSION&&msg.n("v")>0&&msg.n("v")<=MAX_VERSION,"摘要无效");
        if(j!=null && (mine(j)||j.n("term")!=msg.n("term")||j.n("v")>msg.n("v"))) return;
        if(j==null && msg.n("term")<1) return;
        if(j==null) {j=new Row(); journal.add(j);}
        j.clear();
        j.putAll(msg.pick(SUMMARY).set("t","job"));
        remove("grant",id);
        Row receive=find("receive",id);
        if(receive!=null&&!receive.is("offer",j.s("offer"))) remove("receive",id);
        remove("ask",id);
    }
    private void transfer(Row msg,String via,boolean stop) throws IOException {
        String id=msg.s("id");
        Row j=find("job",id);
        if(j==null || !j.is("state",WAIT)||!j.is("offer",msg.s("offer"))||msg.s("offer").isEmpty()) return;
        Row rec=find("receive",id);
        if(msg.is("t","grant")&&!mine(j)&&msg.n("term")==j.n("term")+1){
            boolean ready=rec!=null&&rec.is("ready","是")&&rec.is("offer",j.s("offer"))&&rec.is("route",via);
            j.set("exec",me,"term",msg.n("term"),"until",ready?rec.n("until"):0,"actor","接手确认");
            remove("receive",id);
            if(!ready||!allowed(j)||!canExport(j.s("kind"))) change(j,AUTH,"接手后需重新授权或绑定导出");
            else if(stop||find("all","")!=null) change(j,PAUSE,"接手时全停");
            else if(j.is("kind",ALBUM)&&j.is("mode","复核")&&j.s("reviewConfirmed").isEmpty()&&j.n("step")==j.n("count"))
                change(j,REVIEW,"已接手，等待确认导出");
            else {
                if(j.n("step")==j.n("count")) j.set("mode","自动");
                change(j,RUN,"接手确认 · 复用已选副本");
            }
        } else if(!stop && msg.is("t","need")&&mine(j)&&allowed(j)&&activeTransfers.contains(id)&&j.is("transferRoute",via)){
            if(!msg.is("ready","是")) replace(msg.pick("id offer").set("t","provide"));
            else if(find("provide",id)!=null){
                // Persist the old writer's fence before the grant can leave this device.
                require(j.n("term")<MAX_VERSION,"任务接力版本已达上限");
                j.set("exec",peer(),"term",j.n("term")+1,"v",nextVersion(j),"why","原端封存，待接手回执");
                replace(j.pick("id offer term").set("t","grant"));
                remove("provide",id);
                activeTransfers.remove(id);
                audit(j,"写入权已交出");
            }
        } else if(!stop && msg.is("t","provide")&&!mine(j)&&rec!=null&&rec.is("route",via)
            &&rec.is("offer",j.s("offer"))&&allowed(rec)&&canExport(j.s("kind"))){
            byte[] b=Row.bytes(msg.s("data"));
            require(b.length==j.n("size")&&Vault.hash(b).equals(j.s("digest")),"副本摘要不符");
            List<Row> rows=Row.decode(b);
            validate(j.s("kind"),rows);
            require(rows.size()==j.n("count")&&j.n("step")<=rows.size(),"选片不完整");
            vault.put("src_"+j.s("digest"),b);
            rec.set("ready","是");
        }
    }
    private void remoteCommand(Row m){
        String id=m.s("id");
        Row receipt=find("ack",id);
        if(receipt!=null&&receipt.is("cmd",m.s("cmd"))) return;
        String result="旧指令已拒绝";
        Row j=find("job",id);
        String op=m.s("op");
        boolean stopping=(op.startsWith("暂停")&&!op.contains("换封面"))||op.equals("接管")||op.equals("取消");
        if(j!=null&&mine(j)&&j.is("term",m.s("term"))&&config.is("fence",m.s("fence"))
            &&(stopping||(j.n("v")==m.n("v")&&m.n("expiry")>=System.currentTimeMillis()))){
            try { apply(j,op,true); result=j.s("state"); }
            catch(IOException e){ result="操作已拒绝"; }
        }
        replace(m.pick("cmd id").set("t","ack","result",result,"time",System.currentTimeMillis()));
    }
    synchronized void receive(String from,String via,List<Row> packet) throws IOException {
        check();
        require(paired(from)&&!packet.isEmpty()&&(!via.equals(RELAY)||!config.s("relay").isEmpty()),"连接已撤销");
        Row hello=packet.get(0);
        require(hello.is("t","hello")&&hello.is("me",from)&&hello.is("peer",me),"身份不符");
        List<Row> previous=new ArrayList<>();
        for(Row r:journal) previous.add(r.copy());
        route=via;
        lastSync=System.currentTimeMillis();
        config.set("remoteFence",hello.s("fence"),"peerName",hello.s("name"),"remoteExport",hello.s("exporter"),
            "remoteModel",hello.s("model"),"remoteSync",hello.s("sync"));
        boolean stopping=false;
        for(Row m:packet) if(m.is("t","all")||m.is("t","mute")){
            String kind=m.s("t");
            Row ack=find("ack",kind);
            if(kind.equals("all")) stopping=true;
            if(ack!=null&&ack.is("cmd",m.s("cmd"))) continue;
            if(kind.equals("all")) stopHere(); else {stopSensors.run(); voice.interrupt();}
            replace(new Row("t","ack","id",kind,"cmd",m.s("cmd"),"result","已停止","time",System.currentTimeMillis()));
        }
        for(Row m:packet) if(m.is("t","pref")) mergePreference(m);
        for(Row m:packet) if(m.is("t","summary")) acceptSummary(m);
        for(Row m:packet){
            String id=m.s("id");
            switch(m.s("t")){
                case "need": case "provide": case "grant": transfer(m,via,stopping); break;
                case "out": if(!stopping) remoteCommand(m); break;
                case "ack":
                    boolean special=id.equals("all")||id.equals("mute");
                    Row req=find(special?id:"out",special?"":id);
                    if(req!=null&&req.is("cmd",m.s("cmd"))){
                        journal.remove(req);
                        replace(m.pick("id result time cmd").set("t","receipt"));
                        if(id.equals("all")) config.set("stopped","已回执 "+m.s("time"));
                        audit(find("job",id),"回执 · "+m.s("result"));
                    }
                    break;
                case "ask":
                    if(!stopping&&config.is("fence",m.s("fence"))&&id.matches("[0-9a-f-]{36}")&&find("answer",id)==null
                        &&find("request",id)==null&&find("job",id)==null&&(m.is("kind",LIST)||m.is("kind",ALBUM)))
                        journal.add(m.pick("id kind").set("t","request"));
                    break;
                case "answer":
                    if(find("ask",id)!=null){remove("ask",id); audit(null,"协作请求 · "+m.s("op"));}
                    break;
            }
        }
        if(!stopping) voice.receive(packet,via,side.equals(MAC)&&config.is("model","是"));
        if(!previous.equals(journal)) save();
    }
    @Override public synchronized void close() throws IOException {
        if(closed) return;
        closed=true;pendingCopy=null;
        voice.interrupt();
        stopSensors.run();
        journal.clear();
        config.clear();
        vault.close();
    }
}
