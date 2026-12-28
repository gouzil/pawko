package pawko;

import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;

public final class HostProbe extends Instrumentation {
    private String invite, expectedSha;
    private static void check(boolean ok,String message){if(!ok)throw new AssertionError(message);}
    private static Row job(Engine e,String id){return e.rows("job").stream().filter(r->r.is("id",id)).findFirst().orElseThrow();}
    private AccessibilityNodeInfo find(AccessibilityNodeInfo n,String text){
        if(n==null)return null;
        if(text.contentEquals(n.getText()==null?"":n.getText()) || text.contentEquals(n.getContentDescription()==null?"":n.getContentDescription()))return n;
        for(int i=0;i<n.getChildCount();i++){AccessibilityNodeInfo c=find(n.getChild(i),text);if(c!=null)return c;}
        return null;
    }
    private void describe(AccessibilityNodeInfo n,StringBuilder out){
        if(n==null)return;
        if(n.getText()!=null)out.append('[').append(n.getText()).append(']');
        if(n.getContentDescription()!=null)out.append('{').append(n.getContentDescription()).append('}');
        for(int i=0;i<n.getChildCount();i++)describe(n.getChild(i),out);
    }
    private void tap(String label) throws Exception {
        AccessibilityNodeInfo node=null;
        for(int i=0;i<80 && node==null;i++){node=find(getUiAutomation().getRootInActiveWindow(),label);if(node==null)Thread.sleep(250);}
        if(node==null){StringBuilder dump=new StringBuilder();describe(getUiAutomation().getRootInActiveWindow(),dump);throw new AssertionError("missing "+label+" tree="+dump); }
        android.graphics.Rect box=new android.graphics.Rect();node.getBoundsInScreen(box);
        long now=SystemClock.uptimeMillis();
        sendPointerSync(MotionEvent.obtain(now,now,MotionEvent.ACTION_DOWN,box.centerX(),box.centerY(),0));
        sendPointerSync(MotionEvent.obtain(now,now+50,MotionEvent.ACTION_UP,box.centerX(),box.centerY(),0));
    }
    private static void waitCover(Engine e,String id) throws Exception {
        for(int i=0;i<80;i++){if(job(e,id).n("cover")==2)return;Thread.sleep(250);}throw new AssertionError("cover did not change");
    }
    private int copies(String id){
        android.net.Uri uri=android.provider.MediaStore.setIncludePending(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI);
        try(android.database.Cursor c=getTargetContext().getContentResolver().query(uri,new String[]{android.provider.MediaStore.Downloads._ID},
            android.provider.MediaStore.Downloads.DISPLAY_NAME+"=? AND "+android.provider.MediaStore.Downloads.RELATIVE_PATH+"=?",
            new String[]{"Pawko-"+id+".html",android.os.Environment.DIRECTORY_DOWNLOADS+"/Pawko/"},null)){
            if(c==null)throw new AssertionError("cannot query pending copies");return c.getCount();
        }
    }
    private java.util.Map<String,android.net.Uri> copiesInTestDirectory(){
        java.util.Map<String,android.net.Uri> result=new java.util.HashMap<>();
        android.net.Uri base=android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI;
        try(android.database.Cursor c=getTargetContext().getContentResolver().query(android.provider.MediaStore.setIncludePending(base),
            new String[]{android.provider.MediaStore.Downloads._ID,android.provider.MediaStore.Downloads.DISPLAY_NAME},
            android.provider.MediaStore.Downloads.RELATIVE_PATH+"=?",new String[]{android.os.Environment.DIRECTORY_DOWNLOADS+"/Pawko/"},null)){
            if(c==null)throw new AssertionError("cannot query test directory");
            while(c.moveToNext())result.put(c.getString(1),android.content.ContentUris.withAppendedId(base,c.getLong(0)));
        }
        return result;
    }
    private void invokeCopy(PawkoActivity activity,Desk desk,String id) throws Exception {
        Method copy=PawkoActivity.class.getDeclaredMethod("saveCopy",Desk.class,String.class);copy.setAccessible(true);
        try{copy.invoke(activity,desk,id);}catch(java.lang.reflect.InvocationTargetException ex){throw new AssertionError("copy failed",ex.getCause());}
    }
    private byte[] read(android.net.Uri uri) throws Exception {
        try(java.io.InputStream in=getTargetContext().getContentResolver().openInputStream(uri)){return in.readAllBytes();}
    }
    private void deniedCopy(PawkoActivity activity,Desk desk,String id) throws Exception {
        try{activity.operation("另存副本",id);throw new AssertionError("UI copy accepted");}catch(java.io.IOException expected){}
        Method copy=PawkoActivity.class.getDeclaredMethod("saveCopy",Desk.class,String.class);copy.setAccessible(true);
        try{copy.invoke(activity,desk,id);throw new AssertionError("old callback accepted");}
        catch(java.lang.reflect.InvocationTargetException ex){check(ex.getCause() instanceof java.io.IOException,"wrong copy failure");}
    }
    private static void sync(Engine origin,Engine target) throws Exception {
        target.receive(origin.me,Engine.LAN,origin.send(target.me,Engine.LAN));
        origin.receive(target.me,Engine.LAN,target.send(origin.me,Engine.LAN));
    }
    private static long writes(Engine e,String id){
        return e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();
    }
    private static void inProcessHandoff(Engine target,File root,List<Row> rows,byte[] second) throws Exception {
        File peerRoot=new File(root,"independent-peer");check(peerRoot.mkdir(),"peer root");
        try(Engine origin=new Engine(peerRoot.toPath(),"isolated-user","isolated-test-password".toCharArray(),Engine.MAC,true)){
            String key=Row.b64(Vault.random(32));origin.pair(target.me,"test-phone",key);target.pair(origin.me,"test-peer",key);
            sync(origin,target);sync(origin,target);
            String id=origin.start(Travel.ALBUM,rows,false,false,"");origin.stepAll();
            String checklist=target.start(Travel.LIST,Travel.lines("一\n二\n三\n四\n五\n六\n七\n八\n九\n十"),false,false,"");
            target.stepAll();long before=job(target,checklist).n("step");
            origin.control(id,"暂停换封面");target.stepAll();
            check(job(origin,id).is("state",Engine.PAUSE)&&job(origin,id).n("cover")==2,"pause/cover");
            check(job(target,checklist).n("step")>before,"checklist interrupted");
            origin.offline();target.offline();origin.control(id,"交接");sync(origin,target);sync(origin,target);
            target.accept(id);sync(origin,target);
            List<Row> repeated=target.send(origin.me,Engine.LAN);
            sync(origin,target);origin.receive(target.me,Engine.LAN,repeated);sync(origin,target);sync(origin,target);
            for(int i=0;i<15;i++){origin.stepAll();target.stepAll();}
            sync(origin,target);
            check(job(target,id).is("state",Engine.DONE)&&job(origin,id).is("exec",target.me),"handoff incomplete");
            check(writes(origin,id)==0&&writes(target,id)==1,"handoff duplicate write");
            String html=new String(target.result(id),StandardCharsets.UTF_8);
            java.util.regex.Matcher image=java.util.regex.Pattern.compile("<img alt=\"第 2 张\" src=\"data:image/png;base64,([^\"]+)\"").matcher(html);
            check(image.find()&&Arrays.equals(second,android.util.Base64.decode(image.group(1),android.util.Base64.DEFAULT)),"handoff cover bytes");
        }
    }
    private void socketHandoff(File root,List<Row> rows) throws Exception {
        File phoneRoot=new File(root,"socket-phone");check(phoneRoot.mkdir(),"socket root");
        try(Engine phone=new Engine(phoneRoot.toPath(),"isolated-user","isolated-test-password".toCharArray(),Engine.PHONE,true);
            Link link=new Link(phone,description->true,42785)){
            check(invite!=null&&expectedSha!=null,"socket fixture missing");
            link.start("127.0.0.1",invite);
            long until=System.currentTimeMillis()+70000;Row waiting=null;
            while(System.currentTimeMillis()<until){
                for(Row row:phone.rows("job"))if(row.is("kind",Travel.ALBUM)&&row.is("state",Engine.WAIT))waiting=row;
                if(waiting!=null)break;Thread.sleep(100);
            }
            check(waiting!=null,"socket transfer offer missing: "+link.note);
            String id=waiting.s("id");
            link.close();phone.offline();link.start("127.0.0.1","");
            while(phone.route().equals(Engine.OFF)&&System.currentTimeMillis()<until)Thread.sleep(100);
            check(!phone.route().equals(Engine.OFF),"socket reconnect failed");
            phone.accept(id);
            while(System.currentTimeMillis()<until){
                phone.stepAll();Row row=job(phone,id);
                if(row.is("state",Engine.DONE))break;
                Thread.sleep(100);
            }
            check(job(phone,id).is("state",Engine.DONE)&&writes(phone,id)==1,"socket target not completed once");
            String html=new String(phone.result(id),StandardCharsets.UTF_8);
            java.util.regex.Matcher image=java.util.regex.Pattern.compile("<img alt=\"第 2 张\" src=\"data:image/png;base64,([^\"]+)\"").matcher(html);
            check(image.find()&&Vault.hash(android.util.Base64.decode(image.group(1),android.util.Base64.DEFAULT)).equals(expectedSha),"socket second image bytes");
            Thread.sleep(1800);
            String reverse=phone.start(Travel.ALBUM,rows,false,false,"");
            phone.stepAll();phone.control(reverse,"暂停换封面");phone.control(reverse,"交接");
            while(System.currentTimeMillis()<until){
                phone.stepAll();Row row=job(phone,reverse);
                if(row.is("state",Engine.DONE)&&!row.is("exec",phone.me))break;
                Thread.sleep(100);
            }
            check(job(phone,reverse).is("state",Engine.DONE)&&!job(phone,reverse).is("exec",phone.me),"reverse target not completed");
            check(writes(phone,reverse)==0,"reverse origin wrote");
        }
    }
    @Override public void onCreate(Bundle args){super.onCreate(args);invite=args.getString("invite");expectedSha=args.getString("expected");start();}
    @Override public void onStart(){
        Bundle output=new Bundle();Engine e=null;PawkoActivity a=null;android.net.Uri sentinel=null;
        java.util.List<android.net.Uri> created=new java.util.ArrayList<>();
        try{
            File root=new File(getTargetContext().getFilesDir(),"independent-host-fixture");
            check(root.mkdirs(),"fixture directory exists");
            e=new Engine(root.toPath(),"isolated-user","isolated-test-password".toCharArray(),Engine.PHONE,true);
            android.graphics.Bitmap bitmap=android.graphics.Bitmap.createBitmap(2,2,android.graphics.Bitmap.Config.ARGB_8888);
            bitmap.eraseColor(android.graphics.Color.RED);
            java.io.ByteArrayOutputStream first=new java.io.ByteArrayOutputStream();
            check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,first),"first PNG failed");
            bitmap.eraseColor(android.graphics.Color.BLUE);
            java.io.ByteArrayOutputStream second=new java.io.ByteArrayOutputStream();
            check(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,second),"second PNG failed");bitmap.recycle();
            byte[] firstPng=first.toByteArray(),secondPng=second.toByteArray();
            check(!Arrays.equals(firstPng,secondPng),"fixture images identical");
            List<Row> rows=Arrays.asList(Travel.photo(firstPng,1),Travel.photo(secondPng,2));
            String id=e.start(Travel.ALBUM,rows,true,false,"");
            for(int i=0;i<3;i++)e.stepAll();
            check(job(e,id).is("state",Engine.REVIEW),"not in review");
            a=(PawkoActivity)startActivitySync(new Intent(getTargetContext(),PawkoActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            PawkoActivity activity=a;Engine engine=e;Desk desk=new Desk(engine,activity,(description)->false);desk.c.focus=id;
            check(PawkoActivity.copyVisible(desk.new Card("相册标题","",Travel.LIST)),"list visibility depends on title");
            check(!PawkoActivity.copyVisible(desk.new Card("清单标题","",Travel.ALBUM)),"album visibility depends on title");
            check(!PawkoActivity.copyVisible(desk.new Card("清单标题","","unknown")),"unknown type visible");
            runOnMainSync(()->{try{
                Field f=PawkoActivity.class.getDeclaredField("desk");f.setAccessible(true);f.set(activity,desk);
                Method screen=PawkoActivity.class.getDeclaredMethod("screen");screen.setAccessible(true);screen.invoke(activity);
                Method open=PawkoActivity.class.getDeclaredMethod("openAlbum");open.setAccessible(true);open.invoke(activity);
            }catch(Exception ex){throw new RuntimeException(ex);}});
            Field af=PawkoActivity.class.getDeclaredField("album");af.setAccessible(true);
            Object page=af.get(activity);check(page!=null,"album shell unavailable");
            Method snap=page.getClass().getDeclaredMethod("snapshot");snap.setAccessible(true);
            output.putString("snapshot",String.valueOf(snap.invoke(page)));
            Row staleRow=job(e,id);
            org.json.JSONObject staleIntent=new org.json.JSONObject().put("type","select_cover").put("task_id",id)
                .put("expected_term",staleRow.n("term")).put("expected_revision",staleRow.n("v")).put("view_id",e.viewId).put("cover",2);
            java.util.concurrent.atomic.AtomicReference<Throwable> staleResult=new java.util.concurrent.atomic.AtomicReference<>();
            Thread staleCall=new Thread(()->{try{((AlbumPage)page).apply(staleIntent);staleResult.set(new AssertionError("stale callback applied"));}catch(Throwable ex){staleResult.set(ex);}});
            Field foreground=PawkoActivity.class.getDeclaredField("foreground");foreground.setAccessible(true);
            runOnMainSync(()->{try{foreground.setBoolean(activity,false);}catch(Exception ex){throw new RuntimeException(ex);}});
            synchronized(e){
                staleCall.start();
                for(int i=0;i<100&&staleCall.getState()!=Thread.State.BLOCKED;i++)Thread.sleep(10);
                check(staleCall.getState()==Thread.State.BLOCKED,"stale callback did not reach Engine lock");
                runOnMainSync(()->{try{Method close=PawkoActivity.class.getDeclaredMethod("closeAlbum");close.setAccessible(true);close.invoke(activity);}catch(Exception ex){throw new RuntimeException(ex);}});
            }
            staleCall.join(3000);check(staleResult.get() instanceof java.io.IOException,"closed callback not rejected");
            check(job(e,id).n("cover")==1,"closed callback changed cover");
            runOnMainSync(()->{try{
                foreground.setBoolean(activity,true);Method open=PawkoActivity.class.getDeclaredMethod("openAlbum");open.setAccessible(true);open.invoke(activity);
            }catch(Exception ex){throw new RuntimeException(ex);}});
            tap("选择第 2 张封面");waitCover(e,id);
            Row selected=job(e,id);long term=selected.n("term"),revision=selected.n("v");String view=e.viewId;
            tap("确认导出");
            for(int i=0;i<80 && !job(e,id).is("reviewConfirmed","yes");i++)Thread.sleep(250);
            check(job(e,id).is("reviewConfirmed","yes"),"confirmation missing");
            try{e.confirmReview(id,term,revision,view);}catch(java.io.IOException expected){}
            for(int i=0;i<10&&!job(e,id).is("state",Engine.DONE);i++)e.stepAll();
            check(job(e,id).is("state",Engine.DONE),"write did not finish");
            String html=new String(e.result(id),StandardCharsets.UTF_8);
            check(html.indexOf("<img alt=\"第 2 张\"")>=0 && html.indexOf("<img alt=\"第 2 张\"")<html.indexOf("<img alt=\"第 1 张\""),"cover output incorrect");
            java.util.regex.Matcher imageData=java.util.regex.Pattern.compile("<img alt=\"第 2 张\" src=\"data:image/png;base64,([^\"]+)\"").matcher(html);
            check(imageData.find()&&Arrays.equals(secondPng,android.util.Base64.decode(imageData.group(1),android.util.Base64.DEFAULT)),"cover actual bytes incorrect");
            long writes=e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();
            check(writes==1,"write count "+writes);
            runOnMainSync(()->{try{
                Method close=PawkoActivity.class.getDeclaredMethod("closeAlbum");close.setAccessible(true);close.invoke(activity);
                desk.page=1;
                Method refresh=PawkoActivity.class.getDeclaredMethod("refresh");refresh.setAccessible(true);refresh.invoke(activity);
            }catch(Exception ex){throw new RuntimeException(ex);}});
            Thread.sleep(500);
            check(find(getUiAutomation().getRootInActiveWindow(),"另存副本")==null,"album copy remains visible");
            check(find(getUiAutomation().getRootInActiveWindow(),"预览")!=null,"preview missing");
            runOnMainSync(()->{try{activity.operation("预览",id);}catch(Exception ex){throw new RuntimeException(ex);}});
            tap("关闭");
            check(copies(id)==0,"unexpected preexisting fixture");
            android.content.ContentValues values=new android.content.ContentValues();
            values.put(android.provider.MediaStore.Downloads.DISPLAY_NAME,"Pawko-"+id+".html");
            values.put(android.provider.MediaStore.Downloads.MIME_TYPE,"text/html");
            values.put(android.provider.MediaStore.Downloads.RELATIVE_PATH,android.os.Environment.DIRECTORY_DOWNLOADS+"/Pawko");
            values.put(android.provider.MediaStore.Downloads.IS_PENDING,1);
            sentinel=getTargetContext().getContentResolver().insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,values);
            check(sentinel!=null,"sentinel insert failed");
            byte[] marker="independent-sentinel".getBytes(StandardCharsets.UTF_8);
            try(java.io.OutputStream out=getTargetContext().getContentResolver().openOutputStream(sentinel)){out.write(marker);}
            values.clear();values.put(android.provider.MediaStore.Downloads.IS_PENDING,0);
            check(getTargetContext().getContentResolver().update(sentinel,values,null,null)==1,"sentinel publish failed");
            check(copies(id)==1,"sentinel missing");
            deniedCopy(activity,desk,id);
            check(copies(id)==1,"copy inserted record");
            try(java.io.InputStream in=getTargetContext().getContentResolver().openInputStream(sentinel)){check(Arrays.equals(marker,in.readAllBytes()),"sentinel changed");}
            String list=e.start(Travel.LIST,Travel.lines("独立清单甲\n独立清单乙"),false,false,"");
            for(int i=0;i<8 && !job(e,list).is("state",Engine.DONE);i++)e.stepAll();
            check(job(e,list).is("state",Engine.DONE),"list incomplete");
            byte[] listBytes=e.result(list);
            java.util.Map<String,android.net.Uri> beforeList=copiesInTestDirectory();
            invokeCopy(activity,desk,list);
            java.util.Map<String,android.net.Uri> afterList=copiesInTestDirectory();
            String listName="Pawko-"+list+".html";
            check(!beforeList.containsKey(listName)&&afterList.size()==beforeList.size()+1&&afterList.containsKey(listName),"list copy count");
            android.net.Uri listCopy=afterList.get(listName);created.add(listCopy);
            check(Arrays.equals(listBytes,read(listCopy)),"list copy content");
            invokeCopy(activity,desk,list);
            check(copiesInTestDirectory().size()==afterList.size()&&Arrays.equals(listBytes,read(listCopy)),"list duplicate changed");
            byte[] records=e.myData();
            java.util.Map<String,android.net.Uri> beforeRecords=copiesInTestDirectory();
            invokeCopy(activity,desk,"");
            java.util.Map<String,android.net.Uri> afterRecords=copiesInTestDirectory();
            java.util.Set<String> added=new java.util.HashSet<>(afterRecords.keySet());added.removeAll(beforeRecords.keySet());
            check(added.size()==1&&afterRecords.size()==beforeRecords.size()+1,"records copy count");
            String recordName=added.iterator().next();check(recordName.endsWith(".txt"),"records copy type");
            android.net.Uri recordCopy=afterRecords.get(recordName);created.add(recordCopy);
            check(Arrays.equals(records,read(recordCopy)),"records copy content");
            check(copies(id)==1&&Arrays.equals(marker,read(sentinel)),"nonalbum copy altered sentinel");
            String uiList=e.start(Travel.LIST,Travel.lines("界面确认甲\n界面确认乙"),false,false,"");
            for(int i=0;i<8 && !job(e,uiList).is("state",Engine.DONE);i++)e.stepAll();
            byte[] uiListBytes=e.result(uiList);
            runOnMainSync(()->{try{desk.page=1;Method refresh=PawkoActivity.class.getDeclaredMethod("refresh");refresh.setAccessible(true);refresh.invoke(activity);}catch(Exception ex){throw new RuntimeException(ex);}});
            Thread.sleep(500);
            tap("另存副本");tap("取消");check(copies(uiList)==0,"cancelled list inserted");
            tap("另存副本");tap("确认");
            for(int i=0;i<40&&copies(uiList)==0;i++)Thread.sleep(250);
            check(copies(uiList)==1,"confirmed list count");
            android.net.Uri uiListCopy=copiesInTestDirectory().get("Pawko-"+uiList+".html");created.add(uiListCopy);
            check(Arrays.equals(uiListBytes,read(uiListCopy)),"confirmed list content");
            runOnMainSync(()->{try{
                desk.page=3;Method refresh=PawkoActivity.class.getDeclaredMethod("refresh");refresh.setAccessible(true);refresh.invoke(activity);
                Field sf=PawkoActivity.class.getDeclaredField("scroll");sf.setAccessible(true);((android.widget.ScrollView)sf.get(activity)).fullScroll(android.view.View.FOCUS_DOWN);
            }catch(Exception ex){throw new RuntimeException(ex);}});
            Thread.sleep(500);
            runOnMainSync(()->{try{Field sf=PawkoActivity.class.getDeclaredField("scroll");sf.setAccessible(true);((android.widget.ScrollView)sf.get(activity)).fullScroll(android.view.View.FOCUS_DOWN);}catch(Exception ex){throw new RuntimeException(ex);}});
            Thread.sleep(300);
            java.util.Map<String,android.net.Uri> beforeUiRecord=copiesInTestDirectory();
            tap("导出记录");tap("取消");check(copiesInTestDirectory().size()==beforeUiRecord.size(),"cancelled records inserted");
            byte[] uiRecords=e.myData();
            tap("导出记录");tap("确认");
            java.util.Map<String,android.net.Uri> afterUiRecord=copiesInTestDirectory();
            for(int i=0;i<40&&afterUiRecord.size()==beforeUiRecord.size();i++){Thread.sleep(250);afterUiRecord=copiesInTestDirectory();}
            java.util.Set<String> uiAdded=new java.util.HashSet<>(afterUiRecord.keySet());uiAdded.removeAll(beforeUiRecord.keySet());
            check(uiAdded.size()==1&&afterUiRecord.size()==beforeUiRecord.size()+1,"confirmed records count");
            android.net.Uri uiRecord=afterUiRecord.get(uiAdded.iterator().next());created.add(uiRecord);
            check(Arrays.equals(uiRecords,read(uiRecord)),"confirmed records content");
            inProcessHandoff(e,root,rows,secondPng);
            output.putString("reverse_expected",Vault.hash(secondPng));
            socketHandoff(root,rows);
            String next=e.start(Travel.ALBUM,rows,true,false,"");for(int i=0;i<3;i++)e.stepAll();
            Row old=job(e,next);String oldView=e.viewId;e.configure("mode","禁止");
            try{e.chooseCover(next,2,old.n("term"),old.n("v"),oldView);throw new AssertionError("revoked action accepted");}catch(java.io.IOException expected){}
            check(e.rows("audit").stream().noneMatch(r->r.is("id",next)&&r.is("action","本机写入一次")),"revoked wrote");
            check(copies(next)==0,"unexpected revoked fixture");
            deniedCopy(activity,desk,next);
            check(copies(next)==0,"revoked copy created record");
            Field deskField=PawkoActivity.class.getDeclaredField("desk");deskField.setAccessible(true);
            runOnMainSync(()->{try{deskField.set(activity,null);}catch(Exception ex){throw new RuntimeException(ex);}});
            deniedCopy(activity,desk,id);
            check(copies(id)==1 && copies(next)==0,"old session created record");
            try(java.io.InputStream in=getTargetContext().getContentResolver().openInputStream(sentinel)){check(Arrays.equals(marker,in.readAllBytes()),"old session altered sentinel");}
            desk.close();
            output.putString("result","ANDROID_HOST_ALBUM_PASS");
            output.putString("evidence","cover 2; confirmation once; output first image 2 and bytes verified; internal writes 1; revoked 0; closed page callback denied under Engine lock; old copy callbacks denied; pending-inclusive MediaStore counts unchanged; sentinel unchanged; list and records dialog cancel 0, confirm 1 and read back; in-process transfer origin 0 target 1, second image bytes, checklist progressed; independent Mac JVM peer loopback reconnect forward target 1, reverse origin 0");
        }catch(Throwable ex){output.putString("result","ANDROID_HOST_ALBUM_FAIL "+ex);}
        finally{for(android.net.Uri uri:created)getTargetContext().getContentResolver().delete(uri,null,null);if(sentinel!=null)getTargetContext().getContentResolver().delete(sentinel,null,null);if(a!=null){PawkoActivity activity=a;runOnMainSync(activity::finish);}if(e!=null)try{e.close();}catch(Exception ignored){}}
        finish(0,output);
    }
}
