package pawko;

import com.longbridge.nsh.NshCacheOptions;
import com.longbridge.nsh.NshHostReply;
import com.longbridge.nsh.NshView;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONObject;

/** Trusted task display: selection never authorizes an operation. */
final class TaskPage implements TaskShell {
    private final PawkoActivity activity;
    private final Desk desk;
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private final Field cardId;
    private volatile boolean closed;
    private NshView view;
    private long generation,notified;
    private volatile long epoch;
    private volatile String mode="list";
    private String selected="",fingerprint="";

    TaskPage(PawkoActivity activity,Desk desk) throws Exception {
        this.activity=activity;this.desk=desk;
        cardId=Desk.Card.class.getDeclaredField("jobId");cardId.setAccessible(true);
        render();
    }
    private void render() throws IOException {
        if(closed)return;
        final long current;final String scope;synchronized(desk.e){current=++epoch;scope=mode;}
        NshView next=new NshView(activity);
        next.setErrorListener(error->activity.tasksError(this));
        String granted="{\"host\":[\"tasks.snapshot\",\"tasks."+(scope.equals("list")?"select":"action")+"\"]}";
        if(!next.setGrantedCapabilities(granted)){next.destroy();throw new IOException("任务权限配置失败");}
        next.setLimits(16,512,1000,100,1000);next.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
        File storage=new File(activity.getCacheDir(),"nsh-tasks-"+desk.e.viewId+"-"+current);
        if(!storage.isDirectory()&&!storage.mkdirs()){next.destroy();throw new IOException("任务存储不可用");}
        next.setStorageDirectory(storage);
        next.handle("tasks.snapshot",(data,reply)->worker.execute(()->{
            try{if(reply.isPost())throw new IOException("不支持消息");synchronized(desk.e){check(current,scope);reply.resolve(snapshot());}}
            catch(Exception ex){reply.reject("任务不可用");}
        }));
        String method=scope.equals("list")?"tasks.select":"tasks.action";
        next.handle(method,(data,reply)->worker.execute(()->{
            try{
                if(reply.isPost())throw new IOException("不支持消息");
                JSONObject request=data instanceof JSONObject?(JSONObject)data:data instanceof Map?new JSONObject((Map<?,?>)data):null;
                synchronized(desk.e){
                    check(current,scope);JSONObject state=snapshot();
                    if(request==null||NshAlbumBridge.call(scope.equals("list")?7:8,new JSONObject().put("state",state).put("request",request).toString())!=1)throw new IOException("任务已变化");
                    String id=request.getString("id");Row job=job(id);if(job==null)throw new IOException("任务不可用");
                    if(scope.equals("list")){selected=id;mode="detail";fingerprint="";}
                    else {
                        Desk.Card card=card(id);Desk.Step select=card==null?null:card.actions.get("选中");
                        if(select==null||request.getInt("action")!=0||!id.equals(selected))throw new IOException("操作不可用");
                        select.run();fingerprint="";
                    }
                    reply.resolve(null);
                }
                if(scope.equals("list"))activity.runOnUiThread(()->{try{if(!closed&&epoch==current)render();}catch(IOException ex){activity.tasksError(this);}});
                else activity.runOnUiThread(this::sync);
            }catch(Exception ex){reply.reject("任务已变化，请重新选择");}
        }));
        if(!next.loadAssetBundle("tasks")){next.destroy();throw new IOException("任务页面加载失败");}
        NshView old=view;view=next;notified=0;activity.showTasks(this,next);if(old!=null)old.destroy();
    }
    private void check(long current,String expected) throws IOException {
        if(closed||desk.closed||!activity.ownsDesk(desk)||desk.page!=1||epoch!=current||!mode.equals(expected))throw new IOException("会话已结束");
    }
    private Row job(String id){for(Row row:desk.e.rows("job"))if(row.is("id",id))return row;return null;}
    private String id(Desk.Card card) throws Exception {Object value=cardId.get(card);return value instanceof String?(String)value:"";}
    private Desk.Card card(String id) throws Exception {for(Desk.Card card:desk.cards())if(id.equals(id(card)))return card;return null;}
    private JSONObject snapshot() throws Exception {
        List<Desk.Card> cards=new ArrayList<>();for(Desk.Card card:desk.cards())if(!id(card).isEmpty()&&job(id(card))!=null)cards.add(card);
        int index=0;boolean found=selected.isEmpty();JSONArray basis=new JSONArray();
        for(int i=0;i<cards.size();i++){
            Desk.Card card=cards.get(i);String id=id(card);Row job=job(id);
            if(id.equals(selected)){index=i;found=true;}
            basis.put(new JSONObject().put("id",id).put("title",card.title).put("body",card.body).put("term",job.n("term")).put("revision",job.n("v")).put("exec",job.s("exec")).put("select",card.actions.containsKey("选中")));
        }
        if(!found&&mode.equals("detail"))throw new IOException("所选任务已消失");
        String next=mode+"/"+selected+"/"+desk.e.viewId+"/"+basis;
        if(!next.equals(fingerprint)){if(generation==Long.MAX_VALUE)throw new IOException("任务代次已满");generation++;fingerprint=next;}
        JSONArray output=new JSONArray();
        for(int i=0;i<cards.size();i++){
            Desk.Card card=cards.get(i);boolean detail=mode.equals("detail")&&i==index;
            JSONArray actions=new JSONArray();if(detail&&card.actions.containsKey("选中"))actions.put("选中");
            output.put(new JSONObject().put("id",id(card)).put("title",card.title).put("group","").put("body",detail?card.body:"").put("actions",actions));
        }
        JSONObject result=new JSONObject().put("generation",Long.toString(generation)).put("mode",mode).put("selected",index).put("cards",output);
        if(NshAlbumBridge.call(6,new JSONObject().put("state",result).toString())!=1)throw new IOException("任务快照无效");
        return result;
    }
    public void sync(){
        if(closed)return;
        try{synchronized(desk.e){check(epoch,mode);snapshot();if(notified!=generation&&view!=null){view.send("tasks.changed",null);notified=generation;}}}
        catch(Exception ex){activity.tasksError(this);}
    }
    public synchronized void close(){synchronized(desk.e){closed=true;epoch++;}if(view!=null){view.destroy();view=null;}worker.shutdownNow();}
}
