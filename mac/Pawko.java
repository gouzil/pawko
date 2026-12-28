package pawko;

import java.awt.*;
import java.awt.event.*;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.*;
import javax.imageio.ImageReadParam;
import javax.imageio.ImageReader;
import javax.imageio.stream.ImageInputStream;
import java.util.*;
import java.util.List;
import java.util.concurrent.*;
import java.util.regex.*;
import javax.imageio.ImageIO;
import javax.sound.sampled.*;
import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Travel.*;

public final class Pawko implements Desk.UI {
    private final JFrame frame=new JFrame("Pawko  /  旅行工作台");
    private final Color paper=new Color(0xf3f5ef),ink=new Color(0x133d38),accent=new Color(0x15695b);
    private final JTextArea header=text("",14),message=text("",14);
    private final JTextField command=new JTextField();
    private final JPanel column=new JPanel();
    private static final String[] MAC_TABS={"首页","主对话","任务","设备","隐私","技能"};
    private final JButton[] nav=new JButton[MAC_TABS.length];
    private JPanel compose;
    private JButton sendButton;
    private boolean mainChat,switchingConversation;
    private String conversation="";
    private final Map<String,String> drafts=new HashMap<>();
    private final Map<String,List<String>> history=new HashMap<>();
    private final Map<String,String> origins=new HashMap<>();
    private final JLabel conversationLabel=new JLabel();
    private final JTextArea transcript=text("",14);
    private final JScrollPane scroll=new JScrollPane(column);
    private Desk desk;
    private volatile String shown="";
    private volatile TargetDataLine line;
    private volatile Process player;
    private volatile Echo echo;
    private volatile Process windowRead;
    private javax.swing.Timer watcher;
    private final javax.swing.Timer draftSave=new javax.swing.Timer(400,e->saveCurrentDraft());
    private JDialog preview;
    private TrayIcon tray;
    private String trayState="";
    private volatile Process nativeMain;
    private PrintWriter nativeInput;
    private String nativeKey="", nativeSelectedId="", nativeChatKey="";
    private long nativeChatGeneration;
    private long nativeGeneration;
    private String nativeTestReport="";
    private volatile long nativeTestActions,nativeTestRejected,nativeTestCardActions;
    private List<Desk.Card> nativeCards=Collections.emptyList();
    private int nativePage;
    private volatile Process companion;
    private PrintWriter companionInput;
    private volatile boolean voiceSession,voiceMuted;
    private volatile long voiceSessionId;
    private String companionStatus="",companionResult="",companionTestReport="";
    private boolean companionEditing,mainEditRequested;
    private long editHandoff;
    private String pendingConversation;
    private static final Path HOME=Paths.get(System.getProperty("pawko.data.home",Paths.get(System.getProperty("user.home"),"Library","Application Support","Pawko").toString()));
    public static void main(String[] args){
        SwingUtilities.invokeLater(()->new Pawko().open());
    }
    private void open(){
        frame.setDefaultCloseOperation(JFrame.DO_NOTHING_ON_CLOSE);
        frame.setMinimumSize(new Dimension(820,640));frame.setSize(990,795);frame.setLocationRelativeTo(null);
        frame.addWindowListener(new WindowAdapter(){
            public void windowClosing(WindowEvent event){
                if(tray!=null)frame.setVisible(false);else frame.setState(Frame.ICONIFIED);
            }
        });
        if(Desktop.isDesktopSupported()){
            Desktop desktop=Desktop.getDesktop();
            desktop.addAppEventListener(new java.awt.desktop.UserSessionListener(){
                public void userSessionDeactivated(java.awt.desktop.UserSessionEvent e){later(Pawko.this::lock);}
                public void userSessionActivated(java.awt.desktop.UserSessionEvent e){}
            });
            desktop.addAppEventListener(new java.awt.desktop.SystemSleepListener(){
                public void systemAboutToSleep(java.awt.desktop.SystemSleepEvent e){later(Pawko.this::lock);}
                public void systemAwoke(java.awt.desktop.SystemSleepEvent e){}
            });
        }
        column.setLayout(new BoxLayout(column,BoxLayout.Y_AXIS));column.setBackground(paper);
        scroll.setBorder(null);scroll.getVerticalScrollBar().setUnitIncrement(20);
        frame.getRootPane().registerKeyboardAction(e->{if(desk!=null)act(desk::all);},
            KeyStroke.getKeyStroke("control shift PERIOD"),JComponent.WHEN_IN_FOCUSED_WINDOW);
        frame.getRootPane().registerKeyboardAction(e->{if(desk!=null)act(()->desk.type("暂停"));},
            KeyStroke.getKeyStroke("control shift P"),JComponent.WHEN_IN_FOCUSED_WINDOW);
        command.getDocument().addDocumentListener(new DocumentListener(){
            public void insertUpdate(DocumentEvent e){changed();}
            public void removeUpdate(DocumentEvent e){changed();}
            public void changedUpdate(DocumentEvent e){changed();}
            private void changed(){if(!switchingConversation&&desk!=null){drafts.put(conversation,command.getText());draftSave.restart();sendCompanion("draft",command.getText());sendNative("draft",command.getText());}}
        });
        draftSave.setRepeats(false);
        installTray();
        login();
        new javax.swing.Timer(450,e->{refresh();refreshTray();refreshCompanion();refreshNative();}).start();
        frame.setVisible(true);
    }
    private void installTray(){
        if(!SystemTray.isSupported())return;
        BufferedImage icon=new BufferedImage(18,18,BufferedImage.TYPE_INT_ARGB);
        Graphics2D g=icon.createGraphics();
        g.setColor(Color.BLACK);g.fillOval(5,8,8,7);
        g.fillOval(2,5,4,4);g.fillOval(6,2,4,4);g.fillOval(11,2,4,4);g.fillOval(14,5,4,4);g.dispose();
        tray=new TrayIcon(icon,"Pawko");tray.setImageAutoSize(true);
        tray.addActionListener(e->later(this::showMainAndEdit));
        try{SystemTray.getSystemTray().add(tray);refreshTray();}
        catch(AWTException|SecurityException ex){tray=null;}
    }
    private void showMain(){
        if(nativeMain!=null&&nativeMain.isAlive()){sendNative("show","");return;}
        frame.setVisible(true);frame.setState(Frame.NORMAL);frame.toFront();
    }
    private void showMainAndEdit(){
        showMain();
        if(companionEditing&&companion!=null&&companion.isAlive()){
            pendingConversation=null;mainEditRequested=true;sendCompanion("yield",Long.toString(++editHandoff));
        }
    }
    private void sendNative(String kind,String value){
        PrintWriter writer=nativeInput;
        if(writer!=null){writer.println(kind+"\t"+Base64.getEncoder().encodeToString(value.getBytes(UTF_8)));writer.flush();}
    }
    private static String nativeField(String text){return Base64.getEncoder().encodeToString(text.getBytes(UTF_8));}
    private static int nativeRank(Desk.Card card){
        if(card.title.contains(Engine.REVIEW)||card.title.contains(Engine.CHECK)||card.title.contains("待接收"))return 0;
        if(card.title.contains(Engine.RUN))return 1;
        if(card.title.contains(Engine.PAUSE))return 2;
        return 3;
    }
    private void refreshNative(){
        if(nativeMain==null||desk==null)return;
        int page=desk.page;
        List<Desk.Card> cards=new ArrayList<>(desk.cards());
        if(nativePage==0){
            desk.page=1;try{
                List<Desk.Card> jobs=new ArrayList<>();
                for(Desk.Card card:desk.cards())if(!card.title.contains(Engine.DONE))jobs.add(card);
                jobs.sort(Comparator.comparingInt(Pawko::nativeRank));jobs.addAll(cards);cards=jobs;
            }finally{desk.page=page;}
        }
        if(nativePage==3)cards.removeIf(card->!card.title.contains(Engine.DONE));
        String key=nativePage+"/"+cards.toString();
        sendNative("status",desk.header()+"\n"+desk.feedback());
        if(key.equals(nativeKey))return;
        nativeKey=key;nativeSelectedId="";nativeCards=cards;nativeGeneration++;
        sendNative("page",Integer.toString(nativePage));sendNative("begin",Long.toString(nativeGeneration));
        for(Desk.Card card:cards){
            StringBuilder data=new StringBuilder(nativeField(card.title)).append('|').append(nativeField(card.body)).append('|').append(nativeField(card.taskKind)).append('|').append(nativeField(card.jobId));
            for(String action:card.actions.keySet())data.append('|').append(nativeField(action));
            sendNative("card",data.toString());
        }
        sendNative("end","");
    }
    private void startNative(){
        if(Boolean.getBoolean("pawko.legacy.ui"))return;
        Desk owner=desk;
        String app=System.getProperty("jpackage.app-path");
        Path executable=System.getProperty("pawko.main")!=null?Paths.get(System.getProperty("pawko.main")):
            app==null?Paths.get("build","PawkoMain"):Paths.get(app).resolveSibling("PawkoMain");
        try{
            Process main=new ProcessBuilder(executable.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            nativeMain=main;nativeInput=new PrintWriter(new OutputStreamWriter(main.getOutputStream(),UTF_8));nativeKey="";nativeChatKey="";
            Link.background(()->{
                try(BufferedReader in=new BufferedReader(new InputStreamReader(main.getInputStream(),UTF_8))){
                    for(String line;(line=in.readLine())!=null;){
                        String[] fields=line.split("\t",2);if(fields.length!=2||fields[1].length()>65536)continue;
                        String value;try{value=new String(Base64.getDecoder().decode(fields[1]),UTF_8);}catch(IllegalArgumentException ex){continue;}
                        String kind=fields[0];
                        later(()->{
                            if(nativeMain!=main||desk!=owner)return;
                            switch(kind){
                                case "test-report":if(Boolean.getBoolean("pawko.testing"))nativeTestReport=value;break;
                                case "ready":frame.setVisible(false);sendNative("editable",companionEditing?"0":"1");sendNative("contextId",conversation);sendNative("draft",command.getText());showConversation();refreshNative();break;
                                case "nav":
                                    try{int n=Integer.parseInt(value);if(n<0||n>6)break;
                                        nativePage=n;mainChat=n==1;desk.page=n<2?0:n==2||n==3?1:n==4?2:3;
                                        if(n==1&&!conversation.isEmpty())switchConversation("");
                                        nativeKey="";refreshNative();
                                    }catch(NumberFormatException ignored){}break;
                                case "select":
                                    try{
                                        String[] args=value.split(",");long generation=Long.parseLong(args[0]);int index=Integer.parseInt(args[1]);
                                        if(generation!=nativeGeneration||index<0||index>=nativeCards.size())break;
                                        String id=nativeCards.get(index).jobId;nativeSelectedId=id;
                                        if(nativeCards.get(index).taskKind.equals("相册")){
                                            Row job=null;for(Row row:owner.e.rows("job"))if(row.is("id",id)){job=row;break;}
                                            if(job!=null){
                                                String receipt=job.is("state",Engine.DONE)&&!job.s("sha").isEmpty()?"{\"digest\":"+AlbumGuardImpl.quote(job.s("sha"))+"}":"null";
                                                String snapshot="{\"snapshot\":{\"task_id\":"+AlbumGuardImpl.quote(id)+",\"owner_id\":"+AlbumGuardImpl.quote(owner.e.user)+
                                                    ",\"executing_device\":"+AlbumGuardImpl.quote(job.s("exec"))+",\"term\":"+job.n("term")+",\"revision\":"+job.n("v")+
                                                    ",\"view_id\":"+AlbumGuardImpl.quote(owner.e.viewId)+",\"status\":"+AlbumGuardImpl.quote(AlbumGuardImpl.status(job.s("state")))+
                                                    ",\"cover\":"+job.n("cover")+",\"count\":"+job.n("count")+",\"confirmed\":"+job.is("reviewConfirmed","yes")+",\"receipt\":"+receipt+"}}";
                                                try{
                                                    BufferedImage preview=thumbnail(owner.e.coverImage(id));ByteArrayOutputStream encoded=new ByteArrayOutputStream();
                                                    try{ImageIO.write(preview,"png",encoded);}finally{preview.flush();}
                                                    snapshot=snapshot.substring(0,snapshot.length()-1)+",\"preview_data_uri\":"+AlbumGuardImpl.quote("data:image/png;base64,"+Base64.getEncoder().encodeToString(encoded.toByteArray()))+"}";
                                                }catch(Exception unavailable){}
                                                sendNative("album",value+"\t"+snapshot);
                                            }
                                        }
                                        if(id.isEmpty()){sendNative("image",value+",");break;}
                                        BufferedImage image=thumbnail(owner.e.coverImage(id));
                                        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
                                        try{ImageIO.write(image,"png",bytes);}finally{image.flush();}
                                        sendNative("image",value+","+Base64.getEncoder().encodeToString(bytes.toByteArray()));
                                    }catch(Exception ignored){sendNative("image",value+",");}break;
                                case "nsh-action":
                                    try{
                                        String[] args=value.split("\\|",-1);if(args.length!=7)break;
                                        long request=Long.parseLong(args[0]),term=Long.parseLong(args[3]),revision=Long.parseLong(args[4]);
                                        String task=args[2],view=args[5];int cover=Integer.parseInt(args[6]);
                                        boolean selected=nativeSelectedId.equals(task);
                                        if(!selected||!view.equals(owner.e.viewId))throw new IOException("页面已失效");
                                        if(args[1].equals("select"))owner.e.chooseCover(task,cover,term,revision,view);
                                        else if(args[1].equals("confirm"))owner.e.confirmReview(task,term,revision,view);
                                        else throw new IOException("未知操作");
                                        sendNative("nsh-reply",request+",1");nativeKey="";refreshNative();
                                    }catch(Exception ex){if(Boolean.getBoolean("pawko.testing"))nativeTestRejected++;String request=value.split("\\|",2)[0];sendNative("nsh-reply",request+",0");}break;
                                case "action":
                                    try{String[] args=value.split(",");long generation=Long.parseLong(args[0]);int card=Integer.parseInt(args[1]),action=Integer.parseInt(args[2]);
                                        if(generation!=nativeGeneration||card<0||card>=nativeCards.size())break;
                                        List<Desk.Step> steps=new ArrayList<>(nativeCards.get(card).actions.values());
                                        if(action>=0&&action<steps.size())act(steps.get(action));
                                    }catch(RuntimeException ignored){}break;
                                case "chat-select":
                                    try{
                                        int cut=value.indexOf('|');if(cut<0||Long.parseLong(value.substring(0,cut))!=nativeChatGeneration)break;
                                        String target=value.substring(cut+1);
                                        boolean allowed=target.isEmpty()||target.equals(conversation);
                                        if(!allowed&&origins.containsKey(target))for(Row row:owner.e.rows("job"))if(row.is("id",target)){allowed=true;break;}
                                        if(allowed&&!target.equals(conversation))switchConversation(target);
                                    }catch(NumberFormatException ignored){}break;
                                case "draft":
                                    if(companionEditing)break;
                                    int split=value.indexOf('\t');
                                    if(split<0||!conversation.equals(value.substring(0,split)))break;
                                    String text=value.substring(split+1);
                                    if(!command.getText().equals(text))command.setText(text);
                                    break;
                                case "send":
                                    int first=value.indexOf('\t'),second=first<0?-1:value.indexOf('\t',first+1);
                                    String request=second<0?"":value.substring(first+1,second);
                                    try{
                                        if(companionEditing||first<0||!conversation.equals(value.substring(0,first)))break;
                                        if(second<0){if(Boolean.getBoolean("pawko.testing"))submitText(value.substring(first+1),0);}
                                        else if(request.matches("[0-9]{1,20}"))submitText(value.substring(second+1),0);
                                    }finally{if(!request.isEmpty())sendNative("send-complete",request);}
                                    break;
                                case "companion":openCompanion();break;
                            }
                        });
                        if(Boolean.getBoolean("pawko.testing")){
                            if(kind.equals("nsh-action"))nativeTestActions++;
                            if(kind.equals("action"))nativeTestCardActions++;
                        }
                    }
                }catch(IOException ignored){}finally{later(()->{
                    if(nativeMain==main){nativeMain=null;nativeInput=null;if(desk==owner){owner.notice="原生窗口已退出，已恢复旧窗口";showMain();}}
                });}
            });
        }catch(IOException ex){owner.notice="原生窗口不可用，已恢复旧窗口";}
    }
    private void showConversation(){
        String label=conversation.isEmpty()?"主对话":"任务子对话 · "+conversation.substring(0,6);
        conversationLabel.setText(label+" · 语音属于主对话");
        String origin=origins.getOrDefault(conversation,"");
        transcript.setText((origin.isEmpty()?"":"主对话原话："+origin+"\n")+String.join("\n",history.getOrDefault(conversation,Collections.emptyList())));
        sendCompanion("context",label);sendCompanion("history",transcript.getText());
        sendNative("context",label);sendNative("history",transcript.getText());
        if(desk!=null){
            StringBuilder sessions=new StringBuilder("[{\"id\":\"\",\"title\":\"主对话\"}");
            boolean found=conversation.isEmpty();
            for(Row row:desk.e.rows("job")){
                String id=row.s("id");if(!origins.containsKey(id)||id.length()<6)continue;
                sessions.append(",{").append("\"id\":").append(AlbumGuardImpl.quote(id)).append(",\"title\":")
                    .append(AlbumGuardImpl.quote("任务 "+row.s("kind")+" · "+id.substring(0,6))).append('}');
                if(id.equals(conversation))found=true;
            }
            if(!found)sessions.append(",{").append("\"id\":").append(AlbumGuardImpl.quote(conversation))
                .append(",\"title\":").append(AlbumGuardImpl.quote(label)).append('}');
            sessions.append(']');
            String payload="\"current\":"+AlbumGuardImpl.quote(conversation)+",\"title\":"+AlbumGuardImpl.quote(label)+
                ",\"history\":"+AlbumGuardImpl.quote(transcript.getText())+",\"sessions\":"+sessions;
            if(!payload.equals(nativeChatKey)){
                nativeChatKey=payload;nativeChatGeneration++;
                sendNative("chat-state","{\"generation\":\""+nativeChatGeneration+"\","+payload+"}");
            }
        }
    }
    private boolean saveCurrentDraft(){
        if(desk==null)return true;
        try{desk.e.saveDraft(conversation,command.getText());return true;}
        catch(IOException ex){desk.notice="草稿保存失败，请检查存档后重试";return false;}
    }
    private void switchConversation(String id){
        if(companionEditing&&companion!=null&&companion.isAlive()){
            pendingConversation=id;mainEditRequested=true;sendCompanion("yield",Long.toString(++editHandoff));return;
        }
        draftSave.stop();if(!saveCurrentDraft())return;
        drafts.put(conversation,command.getText());conversation=id;
        sendCompanion("contextId",id);sendNative("contextId",id);switchingConversation=true;
        try{command.setText(drafts.getOrDefault(id,""));}finally{switchingConversation=false;}
        sendCompanion("draft",command.getText());sendNative("draft",command.getText());
        mainChat=true;desk.page=0;nativePage=1;nativeKey="";showConversation();shown="";refresh();refreshNative();showMain();
    }
    private void remember(String id,String text) throws IOException {
        desk.e.appendConversation(id,text);
        List<String> items=history.computeIfAbsent(id,k->new ArrayList<>());
        items.add(text);if(conversation.equals(id))showConversation();
    }
    @Override public void heard(String text) throws IOException {
        if(!ConversationPolicy.allows(2,false))throw new IOException("共享会话规则不可用，未执行");
        remember("",text);
    }
    @Override public void taskStarted(String id,String text) throws IOException {
        try{desk.e.taskOrigin(id,text);origins.put(id,text);showConversation();}
        catch(IOException ex){throw new IOException("任务已创建，但原话保存失败，请查看任务记录",ex);}
    }
    private void submitText(String value,int source){
        if(value.isBlank())return;
        if(!ConversationPolicy.allows(source,!conversation.isEmpty())){desk.notice="共享会话规则不可用，未执行";return;}
        String id=conversation;
        try{remember(id,value);}catch(IOException ex){desk.notice="无法保存对话，未执行";return;}
        command.setText("");
        if(id.isEmpty()){act(()->desk.type(value));return;}
        String text=Commands.normalized(value);
        String op=text.matches("暂停|停一下")?"暂停":text.equals("继续")?"继续":
            text.matches("换第二张|换第二张封面")?"换封面":text.matches("换第一张|换第一张封面")?"用首图":"";
        if(op.isEmpty()){desk.notice="未执行：此任务子对话仅支持暂停、继续和更换封面";return;}
        act(()->desk.notice=desk.e.control(id,op));
    }
    private void sendCompanion(String kind,String value){
        PrintWriter writer=companionInput;
        if(writer!=null){writer.println(kind+"\t"+Base64.getEncoder().encodeToString(value.getBytes(UTF_8)));writer.flush();}
    }
    private void refreshCompanion(){
        Desk owner=desk;if(owner==null||companion==null)return;
        String status=voiceSession?(voiceMuted?"语音已静音":"语音会话 · "+owner.e.voice.status):"语音未开启";
        if(!status.equals(companionStatus)){companionStatus=status;sendCompanion("status",status);sendCompanion("voicecontrols",voiceSession?"1":"0");}
        String result=owner.feedback();
        if(!result.equals(companionResult)){companionResult=result;sendCompanion("result",result);}
    }
    private void openCompanion(){
        Desk owner=desk;if(owner==null)return;
        if(companion!=null&&companion.isAlive()){
            boolean switching=!companionEditing;
            pendingConversation=null;mainEditRequested=false;companionEditing=true;command.setEnabled(false);if(sendButton!=null)sendButton.setEnabled(false);sendNative("editable","0");
            sendCompanion("editable","1");if(switching)sendCompanion("draft",command.getText());sendCompanion("show","");return;
        }
        String app=System.getProperty("jpackage.app-path");
        Path executable=System.getProperty("pawko.companion")!=null?Paths.get(System.getProperty("pawko.companion")):
            app==null?Paths.get("build","PawkoCompanion"):Paths.get(app).resolveSibling("PawkoCompanion");
        try{
            Process side=new ProcessBuilder(executable.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            companion=side;companionEditing=true;mainEditRequested=false;command.setEnabled(false);if(sendButton!=null)sendButton.setEnabled(false);sendNative("editable","0");companionInput=new PrintWriter(new OutputStreamWriter(side.getOutputStream(),UTF_8));
            companionStatus="";companionResult="";
            Link.background(()->{
                try(BufferedReader in=new BufferedReader(new InputStreamReader(side.getInputStream(),UTF_8))){
                    for(String line;(line=in.readLine())!=null;){
                        String[] fields=line.split("\t",2);
                        if(fields.length!=2||fields[1].length()>65536)continue;
                        String value;try{value=new String(Base64.getDecoder().decode(fields[1]),UTF_8);}catch(IllegalArgumentException ex){continue;}
                        String kind=fields[0];
                        later(()->{
                            if(companion!=side||desk!=owner)return;
                            switch(kind){
                                case "test-report":if(Boolean.getBoolean("pawko.testing"))companionTestReport=value;break;
                                case "ready":sendCompanion("contextId",conversation);sendCompanion("editable",companionEditing?"1":"0");sendCompanion("draft",command.getText());showConversation();refreshCompanion();break;
                                case "draft":case "send":
                                    if(!companionEditing)break;
                                    int split=value.indexOf('\t');
                                    if(split<0||!conversation.equals(value.substring(0,split)))break;
                                    String text=value.substring(split+1);
                                    if(kind.equals("draft")){if(!command.getText().equals(text))command.setText(text);}else submitText(text,1);
                                    break;
                                case "open":showMainAndEdit();break;
                                case "yielded":
                                    if(mainEditRequested&&value.equals(Long.toString(editHandoff))){
                                        mainEditRequested=false;companionEditing=false;
                                        String target=pendingConversation;pendingConversation=null;
                                        if(target!=null){switchConversation(target);openCompanion();}
                                        else {command.setEnabled(true);if(sendButton!=null)sendButton.setEnabled(true);
                                            sendCompanion("editable","0");sendNative("editable","1");sendNative("draft",command.getText());}
                                    }
                                    break;
                                case "mute":if(voiceToggleMatches(voiceSession,voiceMuted,value))act(this::toggleVoice);break;
                                case "end":stopVoice();break;
                            }
                        });
                    }
                }catch(IOException ignored){}finally{later(()->{if(companion==side){companion=null;companionInput=null;companionEditing=false;mainEditRequested=false;pendingConversation=null;command.setEnabled(true);if(sendButton!=null)sendButton.setEnabled(true);sendNative("editable","1");}});}
            });
        }catch(IOException ex){owner.notice="伴随侧栏启动失败，请使用主窗口";}
    }
    static boolean voiceToggleMatches(boolean active,boolean muted,String intent){
        return active&&((intent.equals("resume")&&muted)||(intent.equals("mute")&&!muted));
    }
    @Override public boolean voiceSession(){return voiceSession;}
    @Override public boolean voiceMuted(){return voiceMuted;}
    private void toggleVoice() throws Exception {
        if(!voiceSession)return;
        if(voiceMuted){listen();return;}
        Desk owner=desk;if(owner==null)return;
        owner.mic=false;owner.e.voice.release();
        TargetDataLine audio=line;line=null;if(audio!=null)audio.close();
        voiceMuted=true;owner.e.voice.status="语音已静音";
    }
    private void stopVoice(){
        Desk owner=desk;if(owner==null||!voiceSession)return;
        owner.mic=false;owner.e.voice.release();
        TargetDataLine audio=line;line=null;if(audio!=null)audio.close();
        voiceSession=false;voiceMuted=false;owner.e.voice.status="语音已结束";
    }
    private void refreshTray(){
        if(tray==null)return;
        Desk current=desk;
        List<Row> jobs=current==null?Collections.emptyList():current.e.rows("job");
        String state=(current==null?"locked":current.e.me+"/"+current.mic+"/"+voiceSession+"/"+voiceMuted+"/"+voiceSessionId)+jobs.toString();
        if(state.equals(trayState))return;
        trayState=state;
        PopupMenu menu=new PopupMenu();
        MenuItem open=new MenuItem("打开 Pawko");open.addActionListener(e->later(this::showMainAndEdit));menu.add(open);
        if(current!=null){
            MenuItem side=new MenuItem("打开伴随侧栏");side.addActionListener(e->later(this::openCompanion));menu.add(side);
            for(Row job:jobs)if(job.is("state",Engine.RUN)||job.is("state",Engine.PAUSE)){
                String id=job.s("id"),op=job.is("state",Engine.RUN)?"暂停":"继续",view=current.e.viewId;
                long term=job.n("term"),revision=job.n("v");
                MenuItem action=new MenuItem(op+" "+job.s("kind")+" · "+current.e.status(job));
                action.addActionListener(e->later(()->{if(desk==current)act(()->current.notice=current.e.controlAt(id,op,term,revision,view));}));
                menu.add(action);
            }
            for(Row job:jobs)if(job.is("state",Engine.REVIEW)&&job.is("exec",current.e.me)){
                String id=job.s("id"),view=current.e.viewId;
                long term=job.n("term"),revision=job.n("v");
                MenuItem confirm=new MenuItem("确认导出 "+job.s("kind")+(job.is("kind",ALBUM)?" · 第 "+job.s("cover")+" 张封面":""));
                confirm.addActionListener(e->later(()->{if(desk==current)act(()->current.e.confirmReview(id,term,revision,view));}));
                menu.add(confirm);
            }
            if(voiceSession){
                long session=voiceSessionId;
                MenuItem interrupt=new MenuItem("打断播报");
                interrupt.addActionListener(e->{long turn=current.e.voice.turn();later(()->{synchronized(current.e.voice){
                    if(desk==current&&voiceSession&&voiceSessionId==session&&current.e.voice.turn()==turn)current.e.voice.interrupt();
                }});});menu.add(interrupt);
                boolean wasMuted=voiceMuted;
                MenuItem mute=new MenuItem(wasMuted?"继续语音":"静音语音");
                mute.addActionListener(e->later(()->{if(desk==current&&voiceSessionId==session&&voiceToggleMatches(voiceSession,voiceMuted,wasMuted?"resume":"mute"))act(this::toggleVoice);}));menu.add(mute);
                MenuItem end=new MenuItem("结束语音");
                end.addActionListener(e->later(()->{if(desk==current&&voiceSessionId==session)stopVoice();}));menu.add(end);
            }
        }
        menu.addSeparator();
        MenuItem quit=new MenuItem("退出 Pawko");
        quit.addActionListener(e->later(()->{logout();SystemTray.getSystemTray().remove(tray);tray=null;frame.dispose();System.exit(0);}));
        menu.add(quit);tray.setPopupMenu(menu);
    }
    private JTextArea text(String s,int size){
        JTextArea t=new JTextArea(s);
        t.setFont(new Font("SansSerif",size>=20?Font.BOLD:Font.PLAIN,size));
        t.setForeground(ink);t.setEditable(false);t.setOpaque(false);t.setLineWrap(true);t.setWrapStyleWord(true);
        return t;
    }
    private JPanel panel(LayoutManager layout,Color bg,int pad){
        JPanel p=new JPanel(layout);p.setBackground(bg);p.setBorder(new EmptyBorder(pad,pad,pad,pad));return p;
    }
    private JButton button(String label,Runnable action){
        JButton b=new JButton(label);b.setForeground(ink);b.setFont(new Font("SansSerif",Font.PLAIN,14));
        b.addActionListener(e->action.run());return b;
    }
    private void login(){
        JPanel root=panel(new GridBagLayout(),paper,30);
        JPanel card=panel(new GridLayout(0,1,0,10),Color.WHITE,38);
        JTextField name=new JTextField(26); JPasswordField pass=new JPasswordField();
        card.add(text("Pawko   /   旅行工作台",25));
        card.add(new JLabel("本地身份 · 本人设备单独设置口令"));
        card.add(name);card.add(new JLabel("口令至少 10 位 · 无云端找回"));card.add(pass);
        JLabel error=new JLabel();error.setForeground(new Color(0x97371b));
        for(boolean create:new boolean[]{false,true}){
            JButton b=button(create?"创建本地身份":"解锁",()->{
                try {
                    Engine e=new Engine(HOME,name.getText().trim(),pass.getPassword(),Engine.MAC,create);
                    int port=Integer.getInteger("pawko.model.port",42616);
                    if(port>0&&port<=65535)e.voice.model=new Omni(port);
                    desk=new Desk(e,this,this::approve);
                    for(Row row:e.conversations()){
                        if(row.is("t","draft"))drafts.put(row.s("id"),row.s("text"));
                        else if(row.is("t","origin"))origins.put(row.s("id"),row.s("text"));
                        else history.computeIfAbsent(row.s("context"),k->new ArrayList<>()).add(row.s("text"));
                    }
                    switchingConversation=true;try{command.setText(drafts.getOrDefault("",""));}finally{switchingConversation=false;}
                    screen();startNative();
                } catch(Exception ex){
                    if(desk!=null){try{desk.close();}catch(IOException ignored){}desk=null;}
                    error.setText("无法打开，请检查身份、口令和占用状态");
                }
                finally{pass.setText("");}
            });
            card.add(b);if(!create)frame.getRootPane().setDefaultButton(b);
        }
        card.add(error);root.add(card);frame.setContentPane(root);frame.revalidate();frame.repaint();
    }
    private void logout(){
        if(desk==null) return;
        draftSave.stop();saveCurrentDraft();
        Desk old=desk;desk=null;
        Process main=nativeMain;nativeMain=null;nativeInput=null;if(main!=null)main.destroy();nativeKey="";nativeChatKey="";nativeCards=Collections.emptyList();nativePage=0;
        Process side=companion;companion=null;companionInput=null;if(side!=null)side.destroy();command.setEnabled(true);if(sendButton!=null)sendButton.setEnabled(true);
        voiceSession=false;voiceMuted=false;companionEditing=false;mainEditRequested=false;pendingConversation=null;companionStatus="";companionResult="";
        try{old.close();}catch(IOException ignored){}
        for(Window w:frame.getOwnedWindows()) w.dispose();
        header.setText("");message.setText("");column.removeAll();command.setText("");shown="";mainChat=false;
        drafts.clear();history.clear();origins.clear();conversation="";transcript.setText("");
    }
    private void lock(){logout();login();}
    private void screen(){
        JPanel root=panel(new BorderLayout(0,14),paper,24);
        JPanel top=panel(new BorderLayout(0,8),paper,0);
        JPanel bar=panel(new BorderLayout(),paper,0);
        bar.add(text("Pawko  /  TRAVEL",24));
        JPanel actions=panel(new FlowLayout(FlowLayout.RIGHT,6,0),paper,0);
        actions.add(button("伴随侧栏",this::openCompanion));
        actions.add(button("暂停感知",()->act(()->desk.pause(false))));
        JButton stop=button("全部停下  ⌃⇧.",()->act(desk::all));
        stop.setForeground(new Color(0xad3324));actions.add(stop);
        actions.add(button("锁定 / 切换",this::lock));bar.add(actions,BorderLayout.EAST);
        top.add(bar,BorderLayout.NORTH);top.add(header,BorderLayout.CENTER);
        JPanel tabs=panel(new GridLayout(1,nav.length,6,0),paper,0);
        for(int i=0;i<nav.length;i++){final int tab=i;nav[i]=button(MAC_TABS[i],()->{
            if(tab==1&&!conversation.isEmpty()){switchConversation("");return;}
            mainChat=tab==1;desk.page=tab<2?0:tab-1;refresh();
        });tabs.add(nav[i]);}
        top.add(tabs,BorderLayout.SOUTH);root.add(top,BorderLayout.NORTH);root.add(scroll);
        JPanel bottom=panel(new BorderLayout(8,6),Color.WHITE,12);compose=bottom;
        message.setRows(3);transcript.setRows(3);
        JPanel info=panel(new BorderLayout(),Color.WHITE,0);
        info.add(conversationLabel,BorderLayout.NORTH);
        info.add(new JScrollPane(transcript));
        info.add(message,BorderLayout.SOUTH);bottom.add(info,BorderLayout.NORTH);
        showConversation();
        bottom.add(command);command.setToolTipText("例如：相册停一下，换第二张做封面");
        JButton send=button("发出指令",()->submitText(command.getText(),0));sendButton=send;
        bottom.add(send,BorderLayout.EAST);frame.getRootPane().setDefaultButton(send);
        root.add(bottom,BorderLayout.SOUTH);frame.setContentPane(root);refresh();frame.revalidate();frame.repaint();
    }
    private void refresh(){
        if(desk==null) return;
        String head=desk.header();
        if(!header.getText().equals(head)) header.setText(head);
        if(!message.getText().equals(desk.feedback())){ message.setText(desk.notice);message.setCaretPosition(0); }
        List<Desk.Card> cards=desk.cards();
        compose.setVisible(mainChat);
        String key=desk.page+"/"+mainChat+cards.toString();
        if(key.equals(shown)) return;
        boolean reset=!shown.startsWith(Integer.toString(desk.page));
        shown=key;
        for(int i=0;i<nav.length;i++){
            boolean selected=i==0?desk.page==0&&!mainChat:i==1?desk.page==0&&mainChat:desk.page==i-1;
            nav[i].setText((selected?"●  ":"")+MAC_TABS[i]);nav[i].setForeground(selected?accent:ink);
        }
        int y=reset?0:scroll.getVerticalScrollBar().getValue();
        column.removeAll();
        for(Desk.Card card:cards){
            JPanel box=panel(new BorderLayout(0,10),Color.WHITE,17);
            box.add(text(card.title,20),BorderLayout.NORTH);
            JTextArea body=text(card.body,15);body.setColumns(64);
            body.setRows(card.body.split("\n").length+1);box.add(body);
            if(!card.actions.isEmpty()){
                JPanel controls=panel(new GridLayout(0,4,5,5),Color.WHITE,0);
                card.actions.forEach((label,step)->controls.add(button(label,()->act(step))));
                box.add(controls,BorderLayout.SOUTH);
            }
            box.setMaximumSize(new Dimension(Integer.MAX_VALUE,box.getPreferredSize().height+8));
            column.add(box);column.add(Box.createVerticalStrut(12));
        }
        column.revalidate();column.repaint();
        later(()->scroll.getVerticalScrollBar().setValue(y));
    }
    private void act(Desk.Step step){if(desk!=null){desk.execute(step);refresh();}}
    @Override public void later(Runnable block){SwingUtilities.invokeLater(block);}
    private boolean yes(String s){return JOptionPane.showConfirmDialog(frame,s,"Pawko",JOptionPane.YES_NO_OPTION)==JOptionPane.YES_OPTION;}
    private boolean approve(String description) throws Exception {
        Desk owner=desk;
        FutureTask<Boolean> wait=new FutureTask<>(()->desk==owner&&owner!=null&&yes(description)&&desk==owner);
        later(wait);return wait.get(3,TimeUnit.MINUTES);
    }
    public void confirm(String description,Desk.Step step){Desk owner=desk;if(yes(description)&&owner==desk) act(step);}
    private File[] select(boolean multiple,boolean folder){
        JFileChooser chooser=new JFileChooser();chooser.setMultiSelectionEnabled(multiple);
        if(folder) chooser.setFileSelectionMode(JFileChooser.DIRECTORIES_ONLY);
        if(chooser.showOpenDialog(frame)!=JFileChooser.APPROVE_OPTION) return new File[0];
        return multiple?chooser.getSelectedFiles():new File[]{chooser.getSelectedFile()};
    }
    static List<Row> photos(File[] files) throws IOException {
        List<Row> rows=new ArrayList<>(); int total=0;
        for(File file:files){
            Path path=file.toPath();
            if(!Files.isRegularFile(path,LinkOption.NOFOLLOW_LINKS)) throw new IOException("请选择普通文件");
            byte[] data=read(Files.newInputStream(path,LinkOption.NOFOLLOW_LINKS),MAX-total);
            total+=data.length;
            rows.add(photo(data,Files.getLastModifiedTime(path).toMillis()));
        }
        validate(ALBUM,rows);return rows;
    }
    @Override public void operationAt(String action,String id,long term,long revision,String view) throws Exception {
        if(!action.equals("另存副本"))throw new IOException("操作不可用");
        Desk owner=desk;if(owner==null)return;
        Engine.CopyRequest request=owner.e.beginCopy(id,term,revision,view);
        try{
            if(!yes("仅写入选择目录的新文件，副本为明文，无法收回。"))return;
            File[] folder=select(false,true);if(folder.length==0||desk!=owner)return;
            Engine.CopyPermit permit=owner.e.bindCopy(request,folder[0].toPath());
            owner.e.saveCopy(permit);
            owner.notice="副本已保存并回读核实";
        }finally{owner.e.cancelCopy(request);}
    }
    public void operation(String action,String id) throws Exception {
        Desk d=desk;
        switch(action){
            case "配对": case "重连":{
                String address=JOptionPane.showInputDialog(frame,"本机局域网 IPv4，配对后可留空仅用已授权中转",Link.localAddress());
                if(address==null) return;
                String code=d.link.start(address.trim(),"");
                if(!code.isEmpty()){
                    JTextArea box=text("在 Android 输入 Mac 地址 "+address+" 和下方配对码，3 分钟内有效。\n"+code,16);
                    box.setColumns(48);box.setRows(3);
                    JOptionPane.showMessageDialog(frame,box,"请勿公开配对码",JOptionPane.PLAIN_MESSAGE);
                }
                break;
            }
            case "改名":{
                String name=JOptionPane.showInputDialog(frame,"设备名称",d.e.setting("name"));
                if(name!=null)d.e.configure("name",name); break;
            }
            case "配置中转":{
                String host=JOptionPane.showInputDialog(frame,"仅填写运营方已授权的 TLS 主机:端口，控制和已授权数据将可经此端点中转");
                if(host==null) return;
                JPasswordField token=new JPasswordField();
                if(JOptionPane.showConfirmDialog(frame,new Object[]{"独立接入令牌，确认启用托管中转",token},"启用",JOptionPane.OK_CANCEL_OPTION)==0)
                    d.link.relay(host.trim(),new String(token.getPassword()));
                break;
            }
            case "本人记录":{
                JTextArea logs=text(new String(d.e.myData(),UTF_8),14);logs.setRows(26);logs.setColumns(68);
                JOptionPane.showMessageDialog(frame,new JScrollPane(logs),"本机记录",JOptionPane.PLAIN_MESSAGE);break;
            }
            case "导出记录": case "另存副本":{
                if(!yes("仅写入选择目录的新文件，副本为明文，无法收回。")) return;
                File[] folder=select(false,true);if(folder.length==0)return;
                Path dir=folder[0].toPath();
                String name="Pawko-"+id+".html";
                if(id.isEmpty()){
                    name="Pawko-"+Row.id()+".txt";
                    Files.write(dir.resolve(name),d.e.myData(),StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE);
                }else d.e.saveCopy(id,dir);
                d.notice="保存于 "+dir.resolve(name); break;
            }
            case "选照片":{File[] files=select(true,false);if(files.length>0)d.c.photos=photos(files);break;}
            case "选清单":{
                File[] files=select(false,false);
                if(files.length>0)d.c.items=lines(new String(read(Files.newInputStream(files[0].toPath(),LinkOption.NOFOLLOW_LINKS),64000),UTF_8));
                break;
            }
            case "预览":preview(d,id);break;
            case "补充要求":later(()->switchConversation(id));break;
            case "单次选窗":
                confirm("仅从系统选择器选一个窗口，读取一次后立即释放。只在本机检查画面，不传模型、不保留。"
                    +"\n将结束现有感知。无系统授权或选窗失效时停止。",()->pickWindow(d));break;
            case "语音会话":confirm("本次麦克风 → 本机 MiniCPM-o 4.5。音量触发插话，建议佩戴耳机。",this::listen);break;
            case "退出语音":case "结束语音":stopVoice();break;
            case "静音语音":if(voiceToggleMatches(voiceSession,voiceMuted,"mute"))toggleVoice();break;
            case "继续语音":if(voiceToggleMatches(voiceSession,voiceMuted,"resume"))toggleVoice();break;
            case "目录事件":{
                if(d.e.setting("mode").matches("禁止|仅指令")) throw new IOException("请先选择建议或自动处理方式");
                File[] files=select(false,true); if(files.length==0)return;
                confirm("仅此目录新 JPG/PNG · "+files[0].getName()+" · 10 分钟\n"+d.e.setting("mode")+
                    " · 允许读取新图制作本机私有副本，无删除与外发。",()->observe(d,files[0].toPath()));break;
            }
        }
    }
    static String windowResult(String size){
        return size.matches("[0-9]{1,4} × [0-9]{1,4}")?"本机单窗 "+size+" · 已释放，未传模型":"窗口结果无效，已暂停";
    }
    static String windowFailure(int code){
        switch(code){
            case 2:return "已取消选窗，未读取画面";
            case 3:return "系统未授权单窗读取，已暂停。可手选文件。";
            case 4:return "系统选窗器启动失败，已暂停";
            case 5:return "当前会话或屏幕不可用，单窗读取已暂停";
            case 6:return "系统已停止共享，单窗读取已暂停";
            case 7:return "选窗已超时，单窗读取已暂停";
            case 8:return "单窗来源已变化或失效，已暂停";
            case 9:return "已选窗口，系统取帧失败，已暂停";
            default:return "选窗助手未返回有效结果，已暂停";
        }
    }
    private void pickWindow(Desk d) throws IOException {
        String app=System.getProperty("jpackage.app-path");
        if(app==null)throw new IOException("请在打包的 Mac 客户端使用系统单窗选择");
        Path executable=Paths.get(app).resolveSibling("PawkoWindow");
        Process process;
        synchronized(d.e){
            if(desk!=d||d.closed)return;
            d.pause(false);
            process=new ProcessBuilder(executable.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            windowRead=process;
            d.senseEnd=System.currentTimeMillis()+60000;
            d.sensing="等待系统选择单个窗口 · 本机一次 · 60 秒内有效";
            d.notice="请选择一个窗口，可按暂停感知撤销";
        }
        Link.background(()->{
            String outcome=windowFailure(-1);
            try{
                int code=process.waitFor();
                if(code==0){
                    String size=new String(read(process.getInputStream(),64),UTF_8).trim();
                    outcome=windowResult(size);
                }else outcome=windowFailure(code);
            }catch(IOException ignored){}catch(InterruptedException ex){Thread.currentThread().interrupt();}
            finally{process.destroyForcibly();}
            String result=outcome;
            later(()->{
                if(desk!=d||windowRead!=process)return;
                windowRead=null;d.senseEnd=0;d.sensing="未授权";d.notice=result;
            });
        });
    }
    private void observe(Desk d,Path dir) throws Exception {
        d.pause(false);
        Path root=dir.toRealPath();
        Object fileKey=Files.getAttribute(root,"basic:fileKey",LinkOption.NOFOLLOW_LINKS);
        Set<Path> seen=new HashSet<>();
        try(DirectoryStream<Path> stream=Files.newDirectoryStream(root)){for(Path p:stream) seen.add(p);}
        d.watch("目录 "+root.getFileName());
        watcher=new javax.swing.Timer(1800,ev->d.execute(()->{
            if(d.closed||d.senseEnd<=System.currentTimeMillis()) return;
            try{
                if(fileKey==null||!fileKey.equals(Files.getAttribute(root,"basic:fileKey",LinkOption.NOFOLLOW_LINKS))){
                    d.pause(false);d.notice="目录来源变化，已暂停感知";return;
                }
            }catch(IOException ex){d.pause(false);throw ex;}
            List<File> fresh=new ArrayList<>();
            try(DirectoryStream<Path> stream=Files.newDirectoryStream(root)){
                for(Path p:stream) if(seen.add(p)&&p.toString().toLowerCase(Locale.ROOT).matches(".*\\.(jpg|jpeg|png)")&&Files.isRegularFile(p,LinkOption.NOFOLLOW_LINKS))fresh.add(p.toFile());
            }catch(IOException ex){d.pause(false);throw ex;}
            if(!fresh.isEmpty()){
                Collections.sort(fresh);
                String key=Vault.hash((fresh.toString()+fresh.get(0).lastModified()).getBytes(UTF_8));
                d.event(key,()->photos(fresh.toArray(new File[0])));
            }
        }));watcher.start();
    }
    static BufferedImage capture(JViewport view){
        BufferedImage pixels=new BufferedImage(view.getWidth(),view.getHeight(),BufferedImage.TYPE_INT_RGB);
        Graphics2D g=pixels.createGraphics();
        try{ view.printAll(g); }finally{g.dispose();}
        return pixels;
    }
    static BufferedImage thumbnail(byte[] bytes) throws IOException {
        try(ImageInputStream source=ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))){
            Iterator<ImageReader> readers=ImageIO.getImageReaders(source);
            if(!readers.hasNext())throw new IOException("图片格式无效");
            ImageReader reader=readers.next();
            try{
                reader.setInput(source);
                int scale=Math.max(1,Math.max(reader.getWidth(0),reader.getHeight(0))/560);
                ImageReadParam options=reader.getDefaultReadParam();
                options.setSourceSubsampling(scale,scale,0,0);
                return reader.read(0,options);
            }finally{reader.dispose();}
        }
    }
    private void preview(Desk d,String id) throws IOException {
        String html=new String(d.e.result(id),UTF_8);
        JDialog window=new JDialog(frame,"本机加密副本 · "+id.substring(0,6),false);
        if(preview!=null) preview.dispose();
        preview=window;
        JPanel content=panel(new GridLayout(0,1,0,12),paper,14);
        Matcher pictures=Pattern.compile("<img alt=\"([^\"]+)\" src=\"data:image/[a-z]+;base64,([A-Za-z0-9+/=]+)\"").matcher(html);
        while(pictures.find()){
            BufferedImage image=thumbnail(Row.bytes(pictures.group(2)));
            if(image==null)throw new IOException("图片解码失败");
            int width=Math.min(450,Math.max(1,550*image.getWidth()/image.getHeight()));
            content.add(new JLabel(pictures.group(1),new ImageIcon(image.getScaledInstance(width,-1,Image.SCALE_SMOOTH)),SwingConstants.CENTER));
        }
        if(content.getComponentCount()==0){
            Matcher items=Pattern.compile("<li>(.*?)</li>").matcher(html);
            while(items.find()) content.add(text(items.group(1).replace("&lt;","<").replace("&gt;",">").replace("&amp;","&"),16));
        }
        JScrollPane page=new JScrollPane(content);
        window.add(text(d.previewInfo(id),14),BorderLayout.NORTH);
        window.add(page);
        window.add(button("仅感知此预览一次 · 本机处理",()->confirm("仅将当前预览可见区绘制到内存，不读取桌面、不发送。",()->{
            if(!window.isShowing()||d!=desk)return;
            JViewport view=page.getViewport();
            BufferedImage pixels=capture(view);
            d.notice="已读取指定预览 "+pixels.getWidth()+" × "+pixels.getHeight()+" · 已释放，未外发";
            pixels.flush();
        })),BorderLayout.SOUTH);
        window.setSize(620,610);window.setLocationRelativeTo(frame);window.setVisible(true);
    }
    private void listen() throws Exception {
        if(voiceSession&&!voiceMuted)return;
        Desk d=desk;
        TargetDataLine audio=AudioSystem.getTargetDataLine(new AudioFormat(16000,16,1,true,false));
        audio.open(new AudioFormat(16000,16,1,true,false));
        try{d.beginMic();audio.start();line=audio;if(!voiceSession)voiceSessionId++;voiceSession=true;voiceMuted=false;}
        catch(Exception e){audio.close();d.mic=false;d.e.voice.release();throw e;}
        Voice.Listener listener=d.listener();
        listener.calibrate();
        Link.background(()->{
            byte[] b=new byte[640];
            try{
                while(line==audio&&d.mic){
                    int n=audio.read(b,0,b.length);
                    if(n<=0) break;
                    Echo ref=echo;
                    if(ref!=null)ref.filter(b,n,(int)((System.nanoTime()-ref.start)/62500));
                    if(d.mic&&line==audio)listener.frame(b,n,ref!=null);
                }
            }finally{audio.close();if(line==audio){line=null;d.mic=false;voiceSession=false;d.e.voice.release();d.e.voice.status="语音已结束";}}
        });
    }
    public void silence(){Process p=player;player=null;echo=null;if(p!=null)p.destroyForcibly();}
    static String speechFailure(int code){
        switch(code){
            case 1:return "播报文字为空或过长";
            case 2:case 3:return "未能合成有效音频";
            case 4:return "播报准备未完成";
            case 5:return "无法启动音频输出设备";
            case 6:return "语音助手超时";
            case 10:return "未找到本机中文音色 Tingting（婷婷）";
            default:return "语音助手未完成播放";
        }
    }
    public void speak(String text){play(text,"--play");}
    void play(String text,String mode){
        silence();
        Desk owner=desk;
        if(owner==null)return;
        String app=System.getProperty("jpackage.app-path");
        Path executable=app==null?Paths.get("build","PawkoSpeech"):Paths.get(app).resolveSibling("PawkoSpeech");
        Process process;
        try{
            process=new ProcessBuilder(executable.toString(),mode).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            player=process;
        }catch(IOException ex){owner.e.voice.status="无法启动语音助手，请查看文字回执";return;}
        Link.background(()->{
            int code=-1;
            try{
                byte[] data;
                try{data=Echo.reference(process,text);}
                catch(IOException ex){
                    if(process.waitFor(500,TimeUnit.MILLISECONDS)&&process.exitValue()!=0)code=process.exitValue();
                    return;
                }
                synchronized(owner.e.voice){
                    if(player!=process)return;
                    echo=new Echo(data);
                    process.getOutputStream().write("ready\n".getBytes(UTF_8));
                    process.getOutputStream().close();
                }
                code=process.waitFor();
            }catch(IOException ignored){}catch(InterruptedException ex){Thread.currentThread().interrupt();}
            finally{
                process.destroyForcibly();
                synchronized(owner.e.voice){
                    if(player==process){
                        echo=null;player=null;
                        if(code!=0)owner.e.voice.status=speechFailure(code)+"，请查看文字回执";
                    }
                }
            }
        });
    }
    public void stopCapture(){
        voiceSession=false;voiceMuted=false;
        Process capture=windowRead;windowRead=null;if(capture!=null)capture.destroyForcibly();
        TargetDataLine audio=line;line=null;if(audio!=null) audio.close();
        if(watcher!=null)watcher.stop();
    }
}
