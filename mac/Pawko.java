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
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Travel.*;

public final class Pawko implements Desk.UI {
    private final JFrame frame=new JFrame("Pawko  /  旅行工作台");
    private final Color paper=new Color(0xf3f5ef),ink=new Color(0x133d38),accent=new Color(0x15695b);
    private final JTextArea header=text("",14),message=text("",14);
    private final JTextField command=new JTextField();
    private final JPanel column=new JPanel();
    private final JButton[] nav=new JButton[Desk.TABS.length];
    private final JScrollPane scroll=new JScrollPane(column);
    private Desk desk;
    private volatile String shown="";
    private volatile TargetDataLine line;
    private volatile Process player;
    private volatile Echo echo;
    private volatile Process windowRead;
    private javax.swing.Timer watcher;
    private JDialog preview;
    private static final Path HOME=Paths.get(System.getProperty("user.home"),"Library","Application Support","Pawko");
    public static void main(String[] args){
        SwingUtilities.invokeLater(()->new Pawko().open());
    }
    private void open(){
        frame.setDefaultCloseOperation(JFrame.DISPOSE_ON_CLOSE);
        frame.setMinimumSize(new Dimension(820,640));frame.setSize(990,795);frame.setLocationRelativeTo(null);
        frame.addWindowListener(new WindowAdapter(){
            public void windowClosed(WindowEvent event){logout();System.exit(0);}
            public void windowDeactivated(WindowEvent event){
                if(desk!=null && event.getOppositeWindow()==null){desk.e.voice.interrupt();if(desk.mic) desk.execute(()->desk.pause(false));}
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
        login();
        new javax.swing.Timer(450,e->refresh()).start();
        frame.setVisible(true);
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
                    e.voice.model=new Omni(42616);
                    desk=new Desk(e,this,this::approve);
                    screen();
                } catch(Exception ex){error.setText("无法打开，请检查身份、口令和占用状态");}
                finally{pass.setText("");}
            });
            card.add(b);if(!create)frame.getRootPane().setDefaultButton(b);
        }
        card.add(error);root.add(card);frame.setContentPane(root);frame.revalidate();frame.repaint();
    }
    private void logout(){
        if(desk==null) return;
        Desk old=desk;desk=null;
        try{old.close();}catch(IOException ignored){}
        for(Window w:frame.getOwnedWindows()) w.dispose();
        header.setText("");message.setText("");column.removeAll();command.setText("");shown="";
    }
    private void lock(){logout();login();}
    private void screen(){
        JPanel root=panel(new BorderLayout(0,14),paper,24);
        JPanel top=panel(new BorderLayout(0,8),paper,0);
        JPanel bar=panel(new BorderLayout(),paper,0);
        bar.add(text("Pawko  /  TRAVEL",24));
        JPanel actions=panel(new FlowLayout(FlowLayout.RIGHT,6,0),paper,0);
        actions.add(button("暂停感知",()->act(()->desk.pause(false))));
        JButton stop=button("全部停下  ⌃⇧.",()->act(desk::all));
        stop.setForeground(new Color(0xad3324));actions.add(stop);
        actions.add(button("锁定 / 切换",this::lock));bar.add(actions,BorderLayout.EAST);
        top.add(bar,BorderLayout.NORTH);top.add(header,BorderLayout.CENTER);
        JPanel tabs=panel(new GridLayout(1,5,6,0),paper,0);
        for(int i=0;i<nav.length;i++){final int page=i;nav[i]=button(Desk.TABS[i],()->{desk.page=page;refresh();});tabs.add(nav[i]);}
        top.add(tabs,BorderLayout.SOUTH);root.add(top,BorderLayout.NORTH);root.add(scroll);
        JPanel bottom=panel(new BorderLayout(8,6),Color.WHITE,12);
        message.setRows(3);
        JScrollPane log=new JScrollPane(message);log.setBorder(null);bottom.add(log,BorderLayout.NORTH);
        bottom.add(command);command.setToolTipText("例如：相册停一下，换第二张做封面");
        JButton send=button("发出指令",()->act(()->{String s=command.getText();command.setText("");desk.type(s);}));
        bottom.add(send,BorderLayout.EAST);frame.getRootPane().setDefaultButton(send);
        root.add(bottom,BorderLayout.SOUTH);frame.setContentPane(root);refresh();frame.revalidate();frame.repaint();
    }
    private void refresh(){
        if(desk==null) return;
        String head=desk.header();
        if(!header.getText().equals(head)) header.setText(head);
        if(!message.getText().equals(desk.feedback())){ message.setText(desk.notice);message.setCaretPosition(0); }
        List<Desk.Card> cards=desk.cards();
        String key=desk.page+cards.toString();
        if(key.equals(shown)) return;
        boolean reset=!shown.startsWith(Integer.toString(desk.page));
        shown=key;
        for(int i=0;i<nav.length;i++){
            nav[i].setText((desk.page==i?"●  ":"")+Desk.TABS[i]);nav[i].setForeground(desk.page==i?accent:ink);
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
            case "单次选窗":
                confirm("仅从系统选择器选一个窗口，读取一次后立即释放。只在本机检查画面，不传模型、不保留。"
                    +"\n将结束现有感知。无系统授权或选窗失效时停止。",()->pickWindow(d));break;
            case "语音会话":confirm("本次麦克风 → 本机 MiniCPM-o 4.5。音量触发插话，建议佩戴耳机。",this::listen);break;
            case "退出语音":d.pause(false);break;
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
        Desk d=desk;
        TargetDataLine audio=AudioSystem.getTargetDataLine(new AudioFormat(16000,16,1,true,false));
        audio.open(new AudioFormat(16000,16,1,true,false));
        try{d.beginMic();audio.start();line=audio;}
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
            }finally{audio.close();if(line==audio){line=null;d.mic=false;d.e.voice.release();}}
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
        Process capture=windowRead;windowRead=null;if(capture!=null)capture.destroyForcibly();
        TargetDataLine audio=line;line=null;if(audio!=null) audio.close();
        if(watcher!=null)watcher.stop();
    }
}
