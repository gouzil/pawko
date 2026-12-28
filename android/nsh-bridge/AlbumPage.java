package pawko;

import com.longbridge.nsh.NshCacheOptions;
import java.io.File;
import com.longbridge.nsh.NshView;
import com.longbridge.nsh.NshHostReply;
import org.json.JSONObject;
import java.io.IOException;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Renders the shared album page; all mutations go through the authenticated Engine. */
final class AlbumPage implements AlbumShell {
    private final PawkoActivity activity;
    private final Desk desk;
    private final String id;
    private final NshView view;
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private volatile boolean closed;
    private String last="";

    AlbumPage(PawkoActivity activity,Desk desk,String id) throws IOException {
        this.activity=activity;this.desk=desk;this.id=id;
        Row job=job();
        if(job==null || !job.is("exec",desk.e.me))throw new IOException("本机相册不可用");
        view=new NshView(activity);
        view.setErrorListener(error->activity.albumError(this));
        if(!view.setGrantedCapabilities("{\"host\":[\"album.snapshot\",\"album.intent\"]}")){view.destroy();worker.shutdownNow();throw new IOException("权限配置失败");}
        view.setLimits(16,512,1000,100,1000);
        view.setCacheOptions(NshCacheOptions.builder().noDiskCache().build());
        File storage=new File(activity.getCacheDir(),"nsh-session-"+desk.e.viewId);
        if(!storage.isDirectory()&&!storage.mkdirs()){view.destroy();worker.shutdownNow();throw new IOException("存储不可用");}
        view.setStorageDirectory(storage);
        view.handle("album.snapshot",(data,reply)->worker.execute(()->{
            try{answer(reply,snapshot());}catch(Exception ex){reply.reject("相册不可用");}
        }));
        view.handle("album.intent",(data,reply)->worker.execute(()->{
            try{
                JSONObject request=data instanceof JSONObject?(JSONObject)data:data instanceof Map?new JSONObject((Map<?,?>)data):null;
                apply(request);
                answer(reply,null);activity.runOnUiThread(()->{if(!closed)view.send("album.changed",null);});
            }catch(Exception ex){reply.reject("相册操作未完成");}
        }));
        if(!view.loadAssetBundle("album")){view.destroy();worker.shutdownNow();throw new IOException("页面加载失败");}
        activity.showAlbum(this,view);
    }
    void apply(JSONObject request) throws Exception {
        synchronized(desk.e){
            if(request==null || closed || desk.closed || !activity.ownsDesk(desk) || !id.equals(request.optString("task_id")))throw new IOException("任务不可用");
            long term=request.getLong("expected_term"), revision=request.getLong("expected_revision");
            String session=request.getString("view_id");
            switch(request.getString("type")){
                case "select_cover": desk.e.chooseCover(id,request.getInt("cover"),term,revision,session);break;
                case "confirm_export": desk.e.confirmReview(id,term,revision,session);break;
                default: throw new IOException("操作不可用");
            }
        }
    }
    private Row job(){
        for(Row row:desk.e.rows("job"))if(row.is("id",id)&&row.is("kind","相册"))return row;
        return null;
    }
    private JSONObject snapshot() throws Exception {
        synchronized(desk.e){
            if(closed || desk.closed || !activity.ownsDesk(desk))throw new IOException("会话已结束");
            Row j=job();if(j==null || !j.is("exec",desk.e.me))return null;
            String status=AlbumGuardImpl.status(j.s("state"));
            JSONObject state=new JSONObject().put("task_id",id).put("owner_id",desk.e.user).put("executing_device",desk.e.me)
                .put("term",j.n("term")).put("revision",j.n("v")).put("view_id",desk.e.viewId)
                .put("status",status).put("cover",j.n("cover")).put("count",j.n("count"))
                .put("confirmed",j.is("reviewConfirmed","yes"))
                .put("receipt",j.is("state","已完成")&&!j.s("sha").isEmpty()?new JSONObject().put("digest",j.s("sha")):JSONObject.NULL);
            JSONObject result=new JSONObject().put("snapshot",state);
            return result;
        }
    }
    public void sync(){
        Row j=job();String next=j==null?"missing":j.s("v")+"/"+j.s("term")+"/"+j.s("exec");
        if(!next.equals(last)){last=next;view.send("album.changed",null);}
    }
    private synchronized void answer(NshHostReply reply,Object value){
        if(closed)reply.reject("会话已结束");else reply.resolve(value);
    }
    public synchronized void close(){closed=true;view.destroy();worker.shutdownNow();}
}
