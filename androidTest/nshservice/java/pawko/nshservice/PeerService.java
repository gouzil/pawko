package pawko.nshservice;
import android.app.Service;
import android.content.Intent;
import android.os.*;
import org.json.JSONObject;
public final class PeerService extends Service {
    private final Messenger messenger=new Messenger(new Handler(Looper.getMainLooper(),m->{
        try{JSONObject p=new JSONObject().put("path",m.getData().getString("path"));boolean refused=!ServiceProbe.invoke(0,p).getBoolean("ok")&&!ServiceProbe.invoke(12,new JSONObject()).getBoolean("ok");Message reply=Message.obtain(null,1);reply.arg1=refused?1:0;m.replyTo.send(reply);}catch(Exception ignored){}return true;
    }));
    @Override public IBinder onBind(Intent i){return messenger.getBinder();}
}
