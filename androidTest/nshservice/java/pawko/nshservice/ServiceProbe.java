package pawko.nshservice;

import android.app.Instrumentation;
import android.content.*;
import android.os.*;
import org.json.*;
import java.io.File;
import java.util.concurrent.*;

public final class ServiceProbe extends Instrumentation {
    private String stage;
    static {System.loadLibrary("pawko_personal_service_probe");}
    static native String call(int op,String data);
    static JSONObject invoke(int op,JSONObject data)throws Exception{return new JSONObject(call(op,data.toString()));}
    static void check(boolean value,String error){if(!value)throw new AssertionError(error);}
    private static JSONObject inputs(int a,int b,int c)throws Exception{return new JSONObject().put("total",30000).put("ids",new JSONArray().put("alice").put("bob").put("child")).put("weights",new JSONArray().put(a).put(b).put(c));}
    private static boolean ok(int op,JSONObject data)throws Exception{return invoke(op,data).getBoolean("ok");}
    @Override public void onCreate(Bundle b){super.onCreate(b);stage=b.getString("stage","initial");start();}
    @Override public void onStart(){Bundle out=new Bundle();
        try{
            File dir=new File(getTargetContext().getFilesDir(),"installation");JSONObject path=new JSONObject().put("path",dir.getAbsolutePath()),empty=new JSONObject();
            if("reopen".equals(stage)){
                check(dir.isDirectory()&&ok(0,path),"existing installation unavailable");check(!ok(12,empty),"restart ready without recovery");
                check(ok(11,empty)&&ok(5,empty),"restart recovery or grants");
                check(invoke(2,inputs(1,1,1)).getJSONObject("value").getJSONArray("amounts").toString().equals("[12000,12000,6000]"),"restart lost inputs");
                out.putString("result","EXCLUSIVE_JNI_RESTART_PASS");finish(0,out);return;
            }
            check("initial".equals(stage)&&dir.mkdir(),"installation not fresh");
            check(ok(10,path),"explicit initialize");check(!ok(10,path),"initialization replaced state");check(ok(0,path),"acquire");
            check(!ok(12,empty),"owner was ready without recovery");check(ok(11,empty)&&ok(5,empty),"recover or grants");
            for(int[] weights:new int[][]{{5,10,10},{5,5,10},{5,5,7}}){JSONObject sample=invoke(3,inputs(weights[0],weights[1],weights[2]));check(sample.getBoolean("ok"),"split request denied");JSONArray amounts=sample.getJSONObject("value").getJSONArray("amounts");check(amounts.getInt(0)+amounts.getInt(1)+amounts.getInt(2)==30000,"split conservation");}
            check(!ok(15,inputs(1,1,1))&&!ok(3,inputs(1,1,1)),"unsupported method did not fail closed");check(ok(11,empty)&&ok(5,empty),"recovery after unsupported method");
            JSONObject updated=invoke(3,inputs(2,2,1));check(updated.getBoolean("ok")&&updated.getJSONObject("value").getJSONArray("amounts").toString().equals("[12000,12000,6000]"),"calculation");
            check(ok(7,empty)&&ok(7,empty)&&invoke(8,empty).getInt("value")==1,"duplicate enqueue");
            CountDownLatch ready=new CountDownLatch(1),done=new CountDownLatch(1);Messenger[] remote={null};boolean[] refused={false};
            ServiceConnection conn=new ServiceConnection(){public void onServiceConnected(ComponentName n,android.os.IBinder b){remote[0]=new Messenger(b);ready.countDown();}public void onServiceDisconnected(ComponentName n){}};
            check(getTargetContext().bindService(new Intent(getTargetContext(),PeerService.class),conn,Context.BIND_AUTO_CREATE),"peer bind");
            try{check(ready.await(10,TimeUnit.SECONDS),"peer start");HandlerThread thread=new HandlerThread("result");thread.start();
                Messenger reply=new Messenger(new Handler(thread.getLooper(),m->{refused[0]=m.arg1==1;done.countDown();return true;}));
                Message request=Message.obtain(null,1);request.replyTo=reply;Bundle args=new Bundle();args.putString("path",dir.getAbsolutePath());request.setData(args);remote[0].send(request);
                check(done.await(10,TimeUnit.SECONDS)&&refused[0],"second owner accepted");thread.quitSafely();
            }finally{getTargetContext().unbindService(conn);}
            check(ok(4,empty),"revoke");check(!ok(3,inputs(3,2,1)),"stale write accepted");
            check(!ok(3,inputs(3,2,1)),"new write accepted after revoke");
            check(ok(11,empty)&&!ok(3,inputs(3,2,1)),"old ticket revived on recovery");
            check(ok(11,empty)&&ok(5,empty),"regrant");check(invoke(2,inputs(1,1,1)).getJSONObject("value").getJSONArray("amounts").toString().equals("[12000,12000,6000]"),"saved inputs changed");
            check(ok(6,empty)&&!ok(3,inputs(3,2,1)),"old identity write");check(ok(11,empty)&&ok(5,empty),"new identity grants");
            check(invoke(2,inputs(1,1,1)).getJSONObject("value").getJSONArray("amounts").toString().equals("[10000,10000,10000]"),"cross-user read");
            check(ok(13,empty)&&ok(11,empty)&&ok(5,empty)&&ok(9,empty)&&ok(0,path),"reopen alice");check(!ok(14,inputs(3,2,1)),"old request accepted before recovery");
            check(ok(11,empty)&&!ok(14,inputs(3,2,1)),"old ticket accepted after reopen recovery");
            check(ok(11,empty)&&ok(5,empty),"reopen recover");check(invoke(2,inputs(1,1,1)).getJSONObject("value").getJSONArray("amounts").toString().equals("[12000,12000,6000]"),"reopen data");
            out.putString("result","EXCLUSIVE_JNI_PASS");
        }catch(Throwable e){out.putString("result","EXCLUSIVE_JNI_FAIL "+e.getClass().getSimpleName()+" "+String.valueOf(e.getMessage()));}
        finish(0,out);
    }
}
