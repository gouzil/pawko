package pawko;

import android.Manifest;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.*;
import android.media.*;
import android.media.audiofx.AcousticEchoCanceler;
import android.net.Uri;
import android.os.*;
import android.provider.*;
import android.speech.tts.TextToSpeech;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Travel.*;

public final class PawkoActivity extends Activity implements Desk.UI {
    private static final int PHOTO=11,TEXT=12,TREE=13,MIC=14;
    private final Handler loop=new Handler(Looper.getMainLooper());
    private final int paper=0xfff3f5ef,ink=0xff133d38,accent=0xff15695b;
    private volatile Desk desk;
    private Desk picking;
    private LinearLayout content;
    private AlbumShell album;
    private TaskShell tasks;
    private ScrollView scroll;
    private TextView header,message;
    private final Button[] nav=new Button[Desk.TABS.length];
    private String shown="";
    private boolean foreground;
    private TextToSpeech tts;
    private boolean offlineVoice;
    private volatile AudioRecord recorder;
    private Runnable watcher;
    private long backgroundAt;
    private final Set<AlertDialog> dialogs=new HashSet<>();

    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        login();
        loop.post(new Runnable(){public void run(){if(foreground) refresh();loop.postDelayed(this,550);}});
    }
    protected void onResume(){
        super.onResume();
        foreground=true;
        if(desk!=null&&backgroundAt!=0&&SystemClock.elapsedRealtime()-backgroundAt>120000&&picking==null) lock();
        backgroundAt=0;
        getWindow().getDecorView().setVisibility(View.VISIBLE);
        refresh();
    }
    protected void onPause(){
        foreground=false;
        Desk d=desk;
        if(d!=null) d.execute(()->d.pause(false));
        super.onPause();
    }
    protected void onStop(){
        backgroundAt=SystemClock.elapsedRealtime();
        getWindow().getDecorView().setVisibility(View.INVISIBLE);
        if(((KeyguardManager)getSystemService(KEYGUARD_SERVICE)).isKeyguardLocked()) lock();
        super.onStop();
    }
    protected void onDestroy(){
        logout();loop.removeCallbacksAndMessages(null);
        if(tts!=null)tts.shutdown();
        super.onDestroy();
    }
    private int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    private LinearLayout box(boolean row,int color,int pad){
        LinearLayout b=new LinearLayout(this);b.setOrientation(row?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
        b.setBackgroundColor(color);b.setPadding(dp(pad),dp(pad),dp(pad),dp(pad));return b;
    }
    private void install(LinearLayout root){
        root.setOnApplyWindowInsetsListener((v,insets)->{
            android.graphics.Insets pad=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.ime()|WindowInsets.Type.displayCutout());
            v.setPadding(dp(12)+pad.left,dp(8)+pad.top,dp(12)+pad.right,dp(8)+pad.bottom);return insets;
        });
        setContentView(root);root.requestApplyInsets();
    }
    private TextView label(String s,int size){
        TextView t=new TextView(this);t.setText(s);t.setTextSize(size);t.setTextColor(ink);
        t.setPadding(dp(4),dp(3),dp(4),dp(3)); if(size>=18)t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }
    private Button button(String title,Runnable action){
        Button b=new Button(this);b.setAllCaps(false);b.setText(title);b.setTextSize(14);b.setTextColor(ink);
        b.setMinWidth(0);b.setMinimumWidth(0);b.setPadding(dp(5),dp(4),dp(5),dp(4));
        b.setOnClickListener(v->action.run());return b;
    }
    private EditText field(String hint,boolean secret){
        EditText f=new EditText(this);f.setHint(hint);f.setSingleLine();f.setTextSize(15);
        f.setSaveEnabled(false);f.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        if(secret)f.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);return f;
    }
    private void cell(LinearLayout row,View v){row.addView(v,new LinearLayout.LayoutParams(0,-2,1));}
    private void login(){
        LinearLayout root=box(false,paper,16);root.setGravity(Gravity.CENTER_VERTICAL);
        root.addView(label("Pawko   /   旅行工作台",25));
        root.addView(label("本地身份  ·  每台设备单独设置口令",15));
        EditText name=field("身份名称",false),pass=field("口令至少 10 位，无云端找回",true);
        root.addView(name);root.addView(pass);
        TextView error=label("",14);
        for(boolean create:new boolean[]{false,true}) root.addView(button(create?"创建本地身份":"解锁",()->{
            try{
                Engine e=new Engine(getFilesDir().toPath(),name.getText().toString().trim(),pass.getText().toString().toCharArray(),Engine.PHONE,create);
                desk=new Desk(e,this,this::approve);screen();
            }catch(Exception ex){error.setText("无法打开，请检查身份、口令和占用状态");}
            finally{pass.setText("");}
        }));
        root.addView(error);install(root);
    }
    private void logout(){
        closeAlbum();closeTasks();
        Desk old=desk;desk=null;picking=null;shown="";
        for(AlertDialog dialog:new ArrayList<>(dialogs)) dialog.dismiss();
        if(old!=null) try{old.close();}catch(IOException ignored){}
        if(content!=null)content.removeAllViews();
        if(header!=null)header.setText("");if(message!=null)message.setText("");
    }
    private void lock(){logout();login();}
    private void screen(){
        LinearLayout root=box(false,paper,10),bar=box(true,paper,0);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        cell(bar,label("Pawko",20));
        bar.addView(button("停感知",()->act(()->desk.pause(false))));
        Button stop=button("全部停下",()->act(desk::all));stop.setTextColor(0xffa72c18);bar.addView(stop);
        try{Class.forName("pawko.AlbumPage",false,getClassLoader());bar.addView(button("相册",this::openAlbum));}
        catch(ClassNotFoundException|LinkageError ignored){}
        try{Class.forName("pawko.TaskPage",false,getClassLoader());bar.addView(button("任务页",this::openTasks));}
        catch(ClassNotFoundException|LinkageError ignored){}
        bar.addView(button("锁定",this::lock));root.addView(bar);
        header=label("",12);root.addView(header);
        LinearLayout tabs=box(true,paper,0);
        for(int i=0;i<nav.length;i++){
            final int n=i;
            nav[i]=button(Desk.TABS[i],()->{closeAlbum();closeTasks();desk.page=n;refresh();});cell(tabs,nav[i]);
        }
        root.addView(tabs);
        scroll=new ScrollView(this);content=box(false,paper,0);scroll.addView(content);
        root.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        message=label("",14);message.setMaxLines(3);message.setTextIsSelectable(true);
        message.setOnClickListener(v->detail("回执",desk.notice));root.addView(message);
        LinearLayout compose=box(true,Color.WHITE,3);
        EditText input=field("例如 暂停相册",false);
        cell(compose,input);compose.addView(button("发令",()->act(()->{
            String s=input.getText().toString();input.setText("");desk.type(s);
        })));
        root.addView(compose);install(root);refresh();
    }
    private void refresh(){
        Desk d=desk;if(d==null||!foreground) return;
        String info=d.header();
        if(!info.contentEquals(header.getText()))header.setText(info);
        if(!d.feedback().contentEquals(message.getText()))message.setText(d.notice);
        if(album!=null){album.sync();return;}
        if(tasks!=null){tasks.sync();return;}
        List<Desk.Card> cards=d.cards();
        String next=d.page+cards.toString();
        if(next.equals(shown))return;
        int y=shown.startsWith(Integer.toString(d.page))?scroll.getScrollY():0;
        shown=next;
        for(int i=0;i<nav.length;i++){nav[i].setText((i==d.page?"•":"")+Desk.TABS[i]);nav[i].setTextColor(i==d.page?accent:ink);}
        content.removeAllViews();
        for(Desk.Card card:cards){
            LinearLayout panel=box(false,Color.WHITE,12);
            panel.addView(label(card.title,18));
            TextView body=label(card.body,14);body.setTextIsSelectable(true);panel.addView(body);
            LinearLayout row=null;
            for(Map.Entry<String,Desk.Step> entry:card.actions.entrySet()){
                if(entry.getKey().equals("另存副本") && !copyVisible(card))continue;
                if(row==null||row.getChildCount()==2){row=box(true,Color.WHITE,0);panel.addView(row);}
                cell(row,button(entry.getKey(),()->{if(d==desk) act(entry.getValue());}));
            }
            content.addView(panel);content.addView(new Space(this),-1,dp(10));
        }
        scroll.post(()->scroll.scrollTo(0,y));
    }
    private void closeAlbum(){
        if(album!=null){album.close();album=null;shown="";}
    }
    private void closeTasks(){if(tasks!=null){tasks.close();tasks=null;shown="";}}
    private void openTasks(){
        Desk d=desk;if(d==null)return;
        if(tasks!=null){closeTasks();refresh();return;}
        closeAlbum();d.page=1;
        try{tasks=(TaskShell)Class.forName("pawko.TaskPage").getDeclaredConstructor(PawkoActivity.class,Desk.class).newInstance(this,d);}
        catch(ReflectiveOperationException|LinkageError|RuntimeException ex){d.notice="任务页面不可用，请使用原生任务入口";shown="";refresh();}
    }
    private void openAlbum(){
        Desk d=desk;
        if(d==null)return;
        closeTasks();
        if(album!=null){closeAlbum();refresh();return;}
        String id=d.c.focus;
        if(id.isEmpty()){d.notice="请先在任务中选中本机相册";refresh();return;}
        try{
            AlbumShell next=(AlbumShell)Class.forName("pawko.AlbumPage").getDeclaredConstructor(PawkoActivity.class,Desk.class,String.class).newInstance(this,d,id);
            album=next;
        }catch(ReflectiveOperationException|LinkageError|RuntimeException ex){d.notice="相册页面不可用，请返回任务";shown="";refresh();}
    }
    boolean ownsDesk(Desk expected){return desk==expected;}
    void showAlbum(AlbumShell owner,View view){
        content.removeAllViews();content.addView(view,new LinearLayout.LayoutParams(-1,dp(600)));
    }
    void showTasks(TaskShell owner,View view){content.removeAllViews();content.addView(view,new LinearLayout.LayoutParams(-1,dp(600)));}
    void tasksError(TaskShell owner){runOnUiThread(()->{if(tasks==owner){closeTasks();if(desk!=null)desk.notice="任务页面不可用，请使用原生任务入口";refresh();}});}
    void albumError(AlbumShell owner){
        runOnUiThread(()->{if(album==owner){closeAlbum();if(desk!=null)desk.notice="相册页面不可用，请返回任务";refresh();}});
    }
    static boolean copyVisible(Desk.Card card){
        try{return LIST.equals(card.getClass().getDeclaredField("taskKind").get(card));}
        catch(ReflectiveOperationException|RuntimeException ex){return false;}
    }
    private void act(Desk.Step a){Desk d=desk;if(d!=null){d.execute(a);refresh();}}
    public void later(Runnable block){loop.post(block);}
    private AlertDialog show(AlertDialog.Builder builder){
        AlertDialog dialog=builder.create();
        dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialogs.add(dialog);dialog.setOnDismissListener(d->dialogs.remove(dialog));
        dialog.show();return dialog;
    }
    public void confirm(String text,Desk.Step approved){
        Desk owner=desk;
        show(new AlertDialog.Builder(this).setMessage(text).setNegativeButton("取消",null)
            .setPositiveButton("确认",(d,i)->{if(desk==owner&&foreground)act(approved);}));
    }
    private boolean approve(String description) throws Exception {
        Desk owner=desk;
        CompletableFuture<Boolean> choice=new CompletableFuture<>();
        later(()->{
            if(!foreground||owner==null||desk!=owner){choice.complete(false);return;}
            AlertDialog dialog=show(new AlertDialog.Builder(this).setMessage(description)
                .setNegativeButton("拒绝",(d,i)->choice.complete(false))
                .setPositiveButton("确认配对",(d,i)->choice.complete(desk==owner&&foreground)));
            dialog.setOnCancelListener(d->choice.complete(false));
        });
        return choice.get(3,TimeUnit.MINUTES);
    }
    private void detail(String title,String value){
        TextView body=label(value,14);body.setTextIsSelectable(true);
        ScrollView pane=new ScrollView(this);pane.addView(body);
        show(new AlertDialog.Builder(this).setTitle(title).setView(pane).setPositiveButton("关闭",null));
    }
    private void configure(String action){
        Desk d=desk;
        boolean relay=action.equals("配置中转"),rename=action.equals("改名");
        LinearLayout form=box(false,paper,16);
        EditText host=field(rename?"设备名称":relay?"授权的 TLS 主机:端口":"Mac 局域网 IPv4",false);
        EditText secret=field(relay?"独立接入令牌":"临时配对码",true);
        form.addView(host);
        if(relay||action.equals("配对")) form.addView(secret);
        if(action.equals("重连"))form.addView(label("留空仅走已授权中转",13));
        if(relay)form.addView(label("允许托管中转传输配对密文，须另行授权副本和语音。",14));
        show(new AlertDialog.Builder(this).setTitle(action).setView(form).setNegativeButton("取消",null)
            .setPositiveButton("确认",(dialog,i)->act(()->{
                if(d!=desk)return;
                String addr=host.getText().toString().trim(),value=secret.getText().toString().trim();
                if(rename)d.e.configure("name",addr);
                else if(relay)d.link.relay(addr,value);
                else Link.background(()->d.execute(()->d.link.start(addr,value)));
            })));
    }
    public void operation(String action,String id) throws Exception {
        Desk d=desk;
        switch(action){
            case "配对":case "重连":case "改名":case "配置中转":configure(action);break;
            case "本人记录":detail("本机记录",new String(d.e.myData(),UTF_8));break;
            case "导出记录":
                confirm("新建明文副本到 Download/Pawko，无法收回。",()->saveCopy(d,id));break;
            case "另存副本":
                requireCopyAllowed(d,id);
                confirm("新建明文副本到 Download/Pawko，无法收回。",()->saveCopy(d,id));break;
            case "预览":preview(d,id);break;
            case "选照片":case "选清单":{
                boolean photos=action.equals("选照片");
                Intent intent=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(photos?"image/*":"text/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE,photos).putExtra(Intent.EXTRA_LOCAL_ONLY,true);
                picking=d;startActivityForResult(intent,photos?PHOTO:TEXT);break;
            }
            case "目录事件":
                if(d.e.setting("mode").matches("禁止|仅指令"))throw new IOException("请先选择建议或自动处理方式");
                confirm("仅所选目录新增图片 · 10 分钟 · "+d.e.setting("mode")+
                    " · 允许读取新图制作本机副本，不删除或分享。",()->{
                    picking=d;startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).putExtra(Intent.EXTRA_LOCAL_ONLY,true),TREE);
                });break;
            case "语音会话":
                confirm("本次录音仅通过 "+d.e.route()+" 交给 "+d.peer()+" 的本机模型，建议佩戴耳机。",()->{
                    if(checkSelfPermission(Manifest.permission.RECORD_AUDIO)==PackageManager.PERMISSION_GRANTED) listen();
                    else{picking=d;requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO},MIC);}
                });break;
            case "退出语音":d.pause(false);break;
        }
    }
    public void onRequestPermissionsResult(int code,String[] names,int[] results){
        super.onRequestPermissionsResult(code,names,results);
        if(code==MIC&&desk!=null&&desk==picking){
            picking=null;
            if(results.length>0&&results[0]==PackageManager.PERMISSION_GRANTED)act(this::listen);
            else desk.notice="未授权麦克风，可继续打字";
        }
    }
    protected void onActivityResult(int code,int result,Intent data){
        super.onActivityResult(code,result,data);
        Desk d=picking;picking=null;
        if(d==null||d!=desk||result!=RESULT_OK||data==null)return;
        act(()->{
            if(code==TREE){observe(d,data.getData());return;}
            if(code==TEXT){d.c.items=lines(new String(read(getContentResolver().openInputStream(data.getData()),64000),UTF_8));return;}
            List<Uri> files=new ArrayList<>();
            if(data.getClipData()!=null) for(int i=0;i<data.getClipData().getItemCount();i++) files.add(data.getClipData().getItemAt(i).getUri());
            else files.add(data.getData());
            d.c.photos=photos(files);
        });
    }
    private List<Row> photos(List<Uri> files) throws IOException {
        List<Row> rows=new ArrayList<>();int total=0;
        ContentResolver resolver=getContentResolver();
        for(Uri uri:files){
            if(uri==null||!"content".equals(uri.getScheme())) throw new IOException("请选择本机图片");
            byte[] bytes=read(resolver.openInputStream(uri),MAX-total);
            total+=bytes.length;
            long stamp=0;
            try(Cursor cur=resolver.query(uri,new String[]{DocumentsContract.Document.COLUMN_LAST_MODIFIED},null,null,null)){
                if(cur!=null&&cur.moveToFirst()) stamp=cur.getLong(0);
            }
            rows.add(photo(bytes,stamp));
        }
        validate(ALBUM,rows);return rows;
    }
    private List<Uri> list(Uri tree) throws IOException {
        List<Uri> files=new ArrayList<>();
        Uri children=DocumentsContract.buildChildDocumentsUriUsingTree(tree,DocumentsContract.getTreeDocumentId(tree));
        try(Cursor cursor=getContentResolver().query(children,new String[]{DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_MIME_TYPE},null,null,null)){
            if(cursor==null)throw new IOException("目录授权失效");
            while(cursor.moveToNext())if("image/jpeg".equals(cursor.getString(1))||"image/png".equals(cursor.getString(1)))
                files.add(DocumentsContract.buildDocumentUriUsingTree(tree,cursor.getString(0)));
        }
        return files;
    }
    private void observe(Desk d,Uri tree) throws Exception {
        Set<Uri> seen=new HashSet<>(list(tree));
        d.watch("所选目录新图片");
        watcher=new Runnable(){public void run(){
            if(watcher!=this||d!=desk||d.closed||d.senseEnd<=System.currentTimeMillis()) return;
            d.execute(()->{
                List<Uri> now;
                try{now=list(tree);}catch(Exception ex){d.pause(false);throw ex;}
                now.removeAll(seen);seen.addAll(now);
                if(!now.isEmpty())d.event(Vault.hash(now.toString().getBytes(UTF_8)),()->photos(now));
            });
            if(watcher==this)loop.postDelayed(this,2500);
        }};
        loop.postDelayed(watcher,2500);
    }
    private void requireCopyAllowed(Desk d,String id) throws IOException {
        if(d==null || d!=desk || d.closed)throw new IOException("会话已结束");
        if(id.isEmpty())return;
        for(Row job:d.e.rows("job"))if(job.is("id",id)){
            if(job.is("kind",ALBUM))throw new IOException("相册另存暂不可用");
            return;
        }
        throw new IOException("任务不可用");
    }
    private void saveCopy(Desk d,String id) throws Exception {
        requireCopyAllowed(d,id);
        byte[] bytes=id.isEmpty()?d.e.myData():d.e.result(id);
        String name="Pawko-"+(id.isEmpty()?Row.id()+".txt":id+".html");
        ContentValues v=new ContentValues();
        ContentResolver resolver=getContentResolver();
        if(!id.isEmpty()){
            try(Cursor prior=resolver.query(MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                    new String[]{MediaStore.Downloads._ID},
                    MediaStore.Downloads.DISPLAY_NAME+"=? AND "+MediaStore.Downloads.RELATIVE_PATH+"=?",
                    new String[]{name,Environment.DIRECTORY_DOWNLOADS+"/Pawko/"},null)){
                if(prior==null)throw new IOException("无法核实原副本，暂未重发");
                if(prior.moveToFirst()){
                    Uri existing=ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI,prior.getLong(0));
                    if(!Arrays.equals(bytes,read(resolver.openInputStream(existing),bytes.length)))throw new IOException("已有不同副本，拒绝覆盖");
                    d.notice="已有相同副本，已校验 Download/Pawko/"+name;
                    return;
                }
            }
        }
        v.put(MediaStore.Downloads.DISPLAY_NAME,name);
        v.put(MediaStore.Downloads.MIME_TYPE,id.isEmpty()?"text/plain":"text/html");
        v.put(MediaStore.Downloads.RELATIVE_PATH,Environment.DIRECTORY_DOWNLOADS+"/Pawko");
        v.put(MediaStore.Downloads.IS_PENDING,1);
        Uri dst=resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI,v);
        if(dst==null) throw new IOException("无法创建副本");
        try{
            try(OutputStream out=resolver.openOutputStream(dst)){if(out==null)throw new IOException("无法写入");out.write(bytes);}
            if(!Arrays.equals(bytes,read(resolver.openInputStream(dst),bytes.length)))throw new IOException("副本校验失败");
            v.clear();v.put(MediaStore.Downloads.IS_PENDING,0);
            if(resolver.update(dst,v,null,null)!=1)throw new IOException("副本未公开");
            d.notice="已校验 Download/Pawko/"+name;
        }catch(Exception ex){resolver.delete(dst,null,null);throw ex;}
    }
    private void preview(Desk d,String id) throws Exception {
        String html=new String(d.e.result(id),UTF_8);
        ScrollView pane=new ScrollView(this);
        LinearLayout page=box(false,paper,10);pane.addView(page);
        page.addView(label(d.previewInfo(id),14));
        Matcher images=Pattern.compile("<img alt=\"([^\"]+)\" src=\"data:image/[a-z]+;base64,([A-Za-z0-9+/=]+)\"").matcher(html);
        while(images.find()){
            byte[] data=Row.bytes(images.group(2));
            BitmapFactory.Options opts=new BitmapFactory.Options();opts.inSampleSize=1;opts.inJustDecodeBounds=true;
            BitmapFactory.decodeByteArray(data,0,data.length,opts);
            while(Math.max(opts.outWidth,opts.outHeight)/opts.inSampleSize>600 && opts.inSampleSize>0) opts.inSampleSize*=2;
            opts.inJustDecodeBounds=false;
            Bitmap image=BitmapFactory.decodeByteArray(data,0,data.length,opts);
            if(image==null)throw new IOException("图片解码失败");
            ImageView view=new ImageView(this);view.setImageBitmap(image);view.setAdjustViewBounds(true);view.setContentDescription(images.group(1));
            page.addView(label(images.group(1),15));page.addView(view);
        }
        Matcher items=Pattern.compile("<li>(.*?)</li>").matcher(html);
        while(items.find())page.addView(label(items.group(1).replace("&lt;","<").replace("&gt;",">").replace("&amp;","&"),17));
        AlertDialog dialog=show(new AlertDialog.Builder(this).setTitle("私有副本 · "+id.substring(0,6)).setView(pane)
            .setNeutralButton("仅感知本窗口一次",null).setPositiveButton("关闭",null));
        dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v->{
            if(!foreground||!dialog.isShowing()||desk!=d)return;
            Bitmap shot=Bitmap.createBitmap(pane.getWidth(),pane.getHeight(),Bitmap.Config.ARGB_8888);
            pane.draw(new Canvas(shot));shot.recycle();
            Toast.makeText(this,"仅本预览 · 本机处理后已释放",Toast.LENGTH_SHORT).show();
        });
    }
    private void listen() throws Exception {
        Desk d=desk;
        if(tts==null)tts=new TextToSpeech(getApplicationContext(),status->{
            if(status!=TextToSpeech.SUCCESS||tts==null||tts.getVoices()==null)return;
            for(android.speech.tts.Voice voice:tts.getVoices()) if(voice.getLocale().getLanguage().equals("zh")&&!voice.isNetworkConnectionRequired()){
                offlineVoice=tts.setVoice(voice)==TextToSpeech.SUCCESS;break;
            }
        });
        int size=AudioRecord.getMinBufferSize(16000,AudioFormat.CHANNEL_IN_MONO,AudioFormat.ENCODING_PCM_16BIT);
        AudioRecord audio=new AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION,16000,AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,Math.max(6400,size*2));
        if(audio.getState()!=AudioRecord.STATE_INITIALIZED){audio.release();d.mic=false;throw new IOException("录音不可用");}
        AcousticEchoCanceler aec=AcousticEchoCanceler.isAvailable()?AcousticEchoCanceler.create(audio.getAudioSessionId()):null;
        if(aec!=null)aec.setEnabled(true);
        try{d.beginMic();audio.startRecording();recorder=audio;}
        catch(Exception ex){if(aec!=null)aec.release();audio.release();d.mic=false;d.e.voice.release();throw ex;}
        Voice.Listener listener=d.listener();
        Link.background(()->{
            byte[] bytes=new byte[640];
            try{
                while(recorder==audio&&d.mic){
                    int n=audio.read(bytes,0,bytes.length);
                    if(n<=0)break;
                    if(recorder==audio&&d.mic)listener.frame(bytes,n);
                }
            } finally{if(aec!=null)aec.release();audio.release();if(recorder==audio){recorder=null;d.mic=false;d.e.voice.release();}}
        });
    }
    public void stopCapture(){
        if(watcher!=null)loop.removeCallbacks(watcher);watcher=null;
        AudioRecord r=recorder;recorder=null;
        if(r!=null)try{r.stop();}catch(IllegalStateException ignored){}
    }
    public void silence(){if(tts!=null)tts.stop();}
    public void speak(String text){
        if(tts!=null&&offlineVoice)tts.speak(text,TextToSpeech.QUEUE_FLUSH,null,Row.id());
        else if(desk!=null)desk.notice+=" · 请安装离线中文语音包";
    }
}
