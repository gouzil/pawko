package pawko;

import java.awt.Component;
import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;
import javax.swing.*;
import static pawko.MacUiTest.*;

/** Test-only client: normal controls and dialogs, synthetic input and read-only assertions. */
public final class CooperativeMacTest {
    private static Pawko app;
    private static Field deskField, processField, cardsField, reportField;
    private static Method send;
    private static String stage="START";
    private static void signal(String name){System.out.println("SIGNAL "+name);System.out.flush();}
    private static void await(String label,Callable<Boolean> test) throws Exception {until(label,test);}
    private static void awaitPeer(Callable<Boolean> test) throws Exception {
        long end=System.nanoTime()+TimeUnit.MINUTES.toNanos(3);
        while(System.nanoTime()<end){FutureTask<Boolean> probe=new FutureTask<>(test);SwingUtilities.invokeLater(probe);if(probe.get(4,TimeUnit.SECONDS))return;Thread.sleep(150);}
        throw new IOException("peer did not reach expected state");
    }
    private static void nativeSend(String type,String value) throws Exception {
        if(SwingUtilities.isEventDispatchThread()){send.invoke(app,type,value);return;}
        SwingUtilities.invokeAndWait(()->{try{send.invoke(app,type,value);}catch(Exception e){throw new RuntimeException(e);}});
    }
    private static Desk desk() throws Exception {return (Desk)deskField.get(app);}
    private static void page(int n) throws Exception {
        nativeSend("test-nav",Integer.toString(n));
        await("测试页面就绪",()->{Field f=Pawko.class.getDeclaredField("nativePage");f.setAccessible(true);return f.getInt(app)==n;});
    }
    @SuppressWarnings("unchecked")
    private static void action(String name) throws Exception {
        await("测试操作就绪",()->((List<Desk.Card>)cardsField.get(app)).stream().anyMatch(c->c.actions.containsKey(name)));
        Field current=Pawko.class.getDeclaredField("nativeGeneration");current.setAccessible(true);
        await("原生视图版本同步",()->{nativeSend("test-sync","");return ("generation:"+current.getLong(app)).equals(reportField.get(app));});
        reportField.set(app,"");nativeSend("test-action",name);
        await("原生测试按钮响应",()->("action:"+name).equals(reportField.get(app)));
    }
    @SuppressWarnings("unchecked")
    private static void selectTask(String id) throws Exception {
        Field generation=Pawko.class.getDeclaredField("nativeGeneration");generation.setAccessible(true);
        List<Desk.Card> cards=(List<Desk.Card>)cardsField.get(app);int index=-1;
        for(int i=0;i<cards.size();i++)if(cards.get(i).jobId.equals(id)){index=i;break;}
        if(index<0)throw new IOException("test task card unavailable");
        nativeSend("test-select",generation.getLong(app)+","+index);
    }
    private static String visibleText(String contains) {
        for(Component c:views()){String s=text(c);if(s!=null&&s.contains(contains))return s;}
        return "";
    }
    private static void click(String label) throws Exception {
        if(label==null||label.isEmpty())throw new IOException("test button label unavailable");
        await("测试按钮可用",()->{for(Component c:views())if(c instanceof JButton&&label.equals(text(c))&&c.isEnabled()){
            SwingUtilities.invokeLater(()->((JButton)c).doClick());return true;
        }return false;});
    }
    private static void confirm(String expected) throws Exception {
        await("测试确认窗口",()->!visibleText(expected).isEmpty());
        click(UIManager.getString("OptionPane.yesButtonText"));
    }
    private static void ok() throws Exception {click(UIManager.getString("OptionPane.okButtonText"));}
    private static Path fifo(String env) throws Exception {
        Path path=Paths.get(Objects.requireNonNull(System.getenv(env),env));
        int mode=((Number)Files.getAttribute(path,"unix:mode",LinkOption.NOFOLLOW_LINKS)).intValue();
        if((mode&0170000)!=0010000||(mode&077)!=0)throw new IOException("test channel is not a private FIFO");
        return path;
    }
    private static <T> T timed(Callable<T> call) throws Exception {
        FutureTask<T> task=new FutureTask<>(call);Thread t=new Thread(task,"isolated-test-channel");t.setDaemon(true);t.start();
        return task.get(150,TimeUnit.SECONDS);
    }
    private static void sendSecret(Path pipe,String value) throws Exception {
        timed(()->{try(BufferedWriter out=Files.newBufferedWriter(pipe,StandardCharsets.UTF_8)){out.write(value);out.newLine();}return null;});
    }
    private static String readSecret(Path pipe) throws Exception {
        return timed(()->{try(BufferedReader in=Files.newBufferedReader(pipe,StandardCharsets.UTF_8)){return in.readLine();}});
    }
    private static void pair() throws Exception {
        Path code=fifo("PAWKO_TEST_CODE_FIFO"), own=fifo("PAWKO_TEST_SAS_FIFO"), peer=fifo("PAWKO_TEST_PEER_SAS_FIFO");
        page(4);action("配对");
        await("本机测试地址",()->!visibleText("本机局域网 IPv4").isEmpty());
        SwingUtilities.invokeAndWait(()->{for(Component c:views())if(c instanceof JTextField&&!(c instanceof JPasswordField))((JTextField)c).setText("127.0.0.1");});
        ok();
        final String[] invitation={""};
        await("配对提示",()->{String s=visibleText("在 Android 输入 Mac 地址");Matcher m=Pattern.compile("(?m)^([A-Za-z0-9_-]{43})$").matcher(s);if(m.find()){invitation[0]=m.group(1);return true;}return false;});
        sendSecret(code,invitation[0]);invitation[0]="";ok();
        final String[] sas={""};
        awaitPeer(()->{String s=visibleText("核对两端校验码");Matcher m=Pattern.compile("核对两端校验码\\s+([A-Za-z0-9_-]{9})").matcher(s);if(m.find()){sas[0]=m.group(1);return true;}return false;});
        sendSecret(own,sas[0]);String other=readSecret(peer);
        if(!sas[0].equals(other)){click(UIManager.getString("OptionPane.noButtonText"));throw new IOException("test verification mismatch");}
        sas[0]="";confirm("核对两端校验码");
        awaitPeer(()->!desk().e.setting("peer").isEmpty()&&!desk().e.route().equals(Engine.OFF));
        signal("PAIR_CONFIRMED");
    }
    private static byte[] verifyPhotos(Path photos) throws Exception {
        Path first=photos.resolve("1.png"),second=photos.resolve("2.png");
        if(!Files.isRegularFile(first,LinkOption.NOFOLLOW_LINKS)||!Files.isRegularFile(second,LinkOption.NOFOLLOW_LINKS))throw new IOException("missing synthetic images");
        byte[] secondImage=null;
        for(int i=1;i<=2;i++)try(InputStream fixture=CooperativeMacTest.class.getResourceAsStream("/travel/"+i+".png")){
            byte[] actual=Files.readAllBytes(photos.resolve(i+".png"));
            if(fixture==null||!Arrays.equals(fixture.readAllBytes(),actual))throw new IOException("synthetic fixture mismatch");
            if(i==2)secondImage=actual;
        }
        return secondImage;
    }
    @SuppressWarnings("unchecked")
    private static String createAlbum(Path photos) throws Exception {
        verifyPhotos(photos);
        Path first=photos.resolve("1.png"),second=photos.resolve("2.png");
        stage="ALBUM_PICKER";page(0);action("选照片");
        await("测试文件选择器",()->views().stream().anyMatch(c->c instanceof JFileChooser));
        SwingUtilities.invokeAndWait(()->{for(Component c:views())if(c instanceof JFileChooser){JFileChooser f=(JFileChooser)c;f.setCurrentDirectory(photos.toFile());f.setSelectedFiles(new File[]{first.toFile(),second.toFile()});f.approveSelection();break;}});
        await("测试照片选择",()->desk().c.photos!=null&&desk().c.photos.size()==2);
        await("测试照片页面更新",()->((List<Desk.Card>)cardsField.get(app)).stream().anyMatch(c->c.body.contains("2 张选定图片")));
        stage="ALBUM_CREATE";action("本机相册");confirm("副本");
        await("测试相册待复核",()->desk().e.rows("job").stream().anyMatch(j->j.is("kind",Travel.ALBUM)&&j.is("state",Engine.REVIEW)));
        String id=desk().e.rows("job").stream().filter(j->j.is("kind",Travel.ALBUM)&&j.is("state",Engine.REVIEW)).findFirst().orElseThrow().s("id");
        stage="ALBUM_COVER";page(2);selectTask(id);
        await("测试 NSH 页面",()->{nativeSend("test-nsh","");return "nsh-snapshot-requested".equals(reportField.get(app));});
        await("测试第二张控件",()->{nativeSend("test-nsh-press","选择第 2 张封面");return "nsh-pressed".equals(reportField.get(app));});
        await("测试第二张状态",()->Regression.get(desk().e,id).n("cover")==2);
        byte[] original=Files.readAllBytes(second);
        if(!Arrays.equals(original,desk().e.coverImage(id)))throw new IOException("selected fixture mismatch");
        System.out.println("SIGNAL SYNTHETIC_MAC_SECOND_SHA256="+CoverEvidence.digest(original));System.out.flush();
        return id;
    }
    private static void handoff(String id) throws Exception {
        page(2);action("交接");confirm("暂停并授权将");
        await("本机已交接",()->Regression.get(desk().e,id).is("state",Engine.WAIT));
        Row offered=Regression.get(desk().e,id);long term=offered.n("term");boolean hadOffer=!offered.s("offer").isEmpty(),observed=false;
        signal("MAC_HANDOFF_PENDING");
        long end=System.nanoTime()+TimeUnit.MINUTES.toNanos(5);
        while(System.nanoTime()<end){Row j=Regression.get(desk().e,id);
            boolean pending=desk().e.status(j).contains("原端已封存");
            if(!observed&&CoverEvidence.transferSummary(j,id,desk().e.setting("peer"),term,pending,hadOffer)){
                observed=true;signal("TRANSFER_SUMMARY_OBSERVED");
            }
            if(observed&&j.is("state",Engine.DONE)&&!j.s("exec").equals(desk().e.me)){
                if(Regression.writes(desk().e,id)!=0)throw new IOException("unexpected local write");signal("REMOTE_COMPLETION_OBSERVED");return;}
            Thread.sleep(250);
        }
        signal("REMOTE_RECEIPT_UNCONFIRMED");throw new IOException("remote receipt not observed");
    }
    private static void confirmOnNsh(String task,boolean selftest) throws Exception {
        if(!Regression.get(desk().e,task).is("state",Engine.REVIEW)||Regression.get(desk().e,task).n("cover")!=2||writes(desk().e,task)!=0)
            throw new IOException("review state unavailable");
        page(2);selectTask(task);
        await("NSH 待确认状态",()->{nativeSend("test-nsh-has","待确认");return "nsh-found".equals(reportField.get(app));});
        signal(selftest?"SELFTEST_NSH_REVIEW_ZERO_WRITES":"TARGET_NSH_REVIEW_ZERO_WRITES");
        reportField.set(app,"");
        await("NSH 确认控件",()->{nativeSend("test-nsh-press","确认导出");return "nsh-pressed".equals(reportField.get(app));});
        signal(selftest?"SELFTEST_NSH_CONFIRM_PRESSED":"TARGET_NSH_CONFIRM_PRESSED");
    }
    private static long writes(Engine e,String task){return Regression.writes(e,task);}
    private static void receive(String previous,Path photos,byte[] expectedSecond) throws Exception {
        long end=System.nanoTime()+TimeUnit.MINUTES.toNanos(5);String id="";
        while(System.nanoTime()<end&&id.isEmpty()){
            for(Row j:desk().e.rows("job"))if(!j.is("id",previous)&&j.is("kind",Travel.ALBUM)&&j.is("state",Engine.WAIT)&&!j.is("exec",desk().e.me)){id=j.s("id");break;}
            if(id.isEmpty())Thread.sleep(250);
        }
        if(id.isEmpty())throw new IOException("no incoming test handoff");
        final String task=id;Row incoming=Regression.get(desk().e,task);long term=incoming.n("term");
        if(incoming.s("offer").isEmpty())throw new IOException("missing test offer");
        page(2);action("接手");confirm("接收");
        await("本机收到相册",()->{Row j=Regression.get(desk().e,task);return j.is("exec",desk().e.me)&&j.n("term")==term+1;});
        signal("LOCAL_TRANSFER_GRANTED");
        await("本机相册到达执行节点",()->{Row j=Regression.get(desk().e,task);return j.is("state",Engine.REVIEW)||j.is("state",Engine.DONE)||j.is("state",Engine.CHECK)||j.is("state",Engine.AUTH)||j.is("state",Engine.FAIL);});
        if(!Regression.get(desk().e,task).is("state",Engine.REVIEW))throw new IOException("target review not observed");
        if(expectedSecond!=null){
            if(Files.exists(desk().e.vault.path("out_"+task),LinkOption.NOFOLLOW_LINKS))throw new IOException("target output exists before confirmation");
            if(!Arrays.equals(desk().e.coverImage(task),expectedSecond))throw new IOException("target fixture mismatch");
            signal("TARGET_FIXTURE_SECOND_MATCH");
        }
        confirmOnNsh(task,false);
        await("本机执行结果",()->Regression.get(desk().e,task).is("state",Engine.DONE));
        byte[] output=desk().e.result(task),cover=desk().e.coverImage(task);
        String resultDigest=CoverEvidence.firstImageDigest(output);
        if(expectedSecond!=null&&!Files.isRegularFile(desk().e.vault.path("out_"+task),LinkOption.NOFOLLOW_LINKS))throw new IOException("missing target output");
        if(Regression.writes(desk().e,task)!=1||Regression.get(desk().e,task).n("cover")!=2||!Arrays.equals(cover,expectedSecond==null?Files.readAllBytes(photos.resolve("2.png")):expectedSecond)||!resultDigest.equals(CoverEvidence.digest(cover)))throw new IOException("local readback failed");
        System.out.println("SIGNAL SYNTHETIC_MAC_RESULT_FIRST_SHA256="+resultDigest);System.out.flush();
        signal("EXEC_RECEIPT_OK");
    }
    public static void main(String[] args) {
        boolean paired=false;
        try {
            if(!Boolean.getBoolean("pawko.testing")||!"0".equals(System.getProperty("pawko.model.port")))throw new IOException("isolated test settings required");
            Path home=Paths.get(System.getProperty("pawko.data.home"));if(Files.exists(home))throw new IOException("fresh test data required");
            Path photos=Paths.get(Objects.requireNonNull(System.getenv("PAWKO_TEST_PHOTOS"))).toRealPath();
            String mode=Objects.requireNonNull(System.getenv("PAWKO_TEST_CROSS_MODE"));if(!mode.equals("selftest")&&!mode.equals("cross")&&!mode.equals("receive")&&!mode.equals("receive-selftest"))throw new IOException("invalid test mode");
            app=new Pawko();Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
            deskField=Pawko.class.getDeclaredField("desk");processField=Pawko.class.getDeclaredField("nativeMain");cardsField=Pawko.class.getDeclaredField("nativeCards");reportField=Pawko.class.getDeclaredField("nativeTestReport");send=Pawko.class.getDeclaredMethod("sendNative",String.class,String.class);
            for(AccessibleObject f:new AccessibleObject[]{deskField,processField,cardsField,reportField,send})f.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{open.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            await("本地身份",()->!visibleText("本地身份").isEmpty());signal("LOGIN_READY");stage="LOGIN";
            String temporarySecret=UUID.randomUUID().toString();
            SwingUtilities.invokeAndWait(()->{for(Component c:views())if(c instanceof JPasswordField)((JPasswordField)c).setText(temporarySecret);else if(c instanceof JTextField)((JTextField)c).setText("isolated-mac");});
            click("创建本地身份");Field generation=Pawko.class.getDeclaredField("nativeGeneration");generation.setAccessible(true);
            await("主窗口",()->processField.get(app)!=null&&((Process)processField.get(app)).isAlive()&&desk()!=null&&generation.getLong(app)>0);signal("MAIN_READY");
            if(mode.equals("receive")||mode.equals("receive-selftest")){
                stage="RECEIVE_SETUP";byte[] expectedSecond=verifyPhotos(photos);
                if(!desk().e.rows("job").isEmpty())throw new IOException("unexpected local task");
                signal("RECEIVER_NO_LOCAL_TASK");
                if(mode.equals("receive-selftest")){
                    signal("PAIR_NOT_RUN");signal("RECEIVE_NOT_RUN");signal("EXEC_RECEIPT_NOT_RUN");signal("RECEIVE_SELFTEST_OK");System.exit(0);
                }
                stage="PAIR";pair();paired=true;signal("RECEIVER_READY");
                stage="EXEC";receive("",photos,expectedSecond);System.exit(0);
            }
            if(mode.equals("cross")){stage="PAIR";pair();paired=true;}else signal("PAIR_NOT_RUN");
            stage="ALBUM";String id=createAlbum(photos);
            if(mode.equals("selftest")){
                confirmOnNsh(id,true);await("本机测试结果",()->Regression.get(desk().e,id).is("state",Engine.DONE));
                if(writes(desk().e,id)!=1||!CoverEvidence.firstImageDigest(desk().e.result(id)).equals(CoverEvidence.digest(Files.readAllBytes(photos.resolve("2.png")))))throw new IOException("selftest readback failed");
                signal("SELFTEST_LOCAL_CONFIRM_PASS");signal("EXEC_RECEIPT_NOT_RUN");signal("SELFTEST_OK");System.exit(0);
            }
            stage="REMOTE";handoff(id);stage="EXEC";receive(id,photos,null);System.exit(0);
        }catch(Throwable failure){
            if(stage.equals("START")){signal("LOGIN_REJECTED");signal("MAIN_NOT_RUN");signal("PAIR_NOT_RUN");signal("EXEC_RECEIPT_NOT_RUN");}
            if(stage.equals("LOGIN")){signal("MAIN_REJECTED");signal("PAIR_NOT_RUN");signal("EXEC_RECEIPT_NOT_RUN");}
            if(!paired&&stage.equals("PAIR")){signal("PAIR_REJECTED");signal("EXEC_RECEIPT_NOT_RUN");}
            if(stage.startsWith("ALBUM")||stage.equals("RECEIVE_SETUP")||stage.equals("REMOTE")||stage.equals("EXEC"))signal("EXEC_RECEIPT_UNCONFIRMED");
            System.err.println("TEST_STOP "+stage+" "+failure.getClass().getSimpleName()+(failure instanceof AssertionError?" "+failure.getMessage():""));System.exit(1);
        }
    }
}
