package pawko;

import java.awt.*;
import java.awt.event.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.util.concurrent.atomic.AtomicInteger;
import javax.swing.*;
import static pawko.MacUiTest.*;

/** Isolated host-failure probe; no microphone, playback or other process is used. */
public final class DesktopFaultTest {
    private static MenuItem menu(String label) {
        for (TrayIcon icon : SystemTray.getSystemTray().getTrayIcons()) {
            PopupMenu menu=icon.getPopupMenu();if(menu==null)continue;
            for(int i=0;i<menu.getItemCount();i++)if(menu.getItem(i).getLabel().equals(label))return menu.getItem(i);
        }
        return null;
    }
    private static void tray(String label) throws Exception {
        until("系统菜单 " + label, () -> {
            MenuItem item=menu(label);if(item==null)return false;
            for(ActionListener action:item.getActionListeners())action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,label));
            return true;
        });
    }
    public static void main(String[] args) throws Exception {
        System.setProperty("user.home",Files.createTempDirectory("pawko-native-fault-").toString());
        System.setProperty("pawko.testing","true");
        try {
            Pawko app=new Pawko();
            Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{open.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("本地身份",()->views().stream().anyMatch(c->text(c).contains("本地身份")));
            SwingUtilities.invokeAndWait(()->{for(Component c:views()){
                if(c instanceof JPasswordField)((JPasswordField)c).setText("temporary-test-only");
                else if(c instanceof JTextField)((JTextField)c).setText("fault-test");
            }});
            tap("创建本地身份");
            Field deskField=Pawko.class.getDeclaredField("desk"),mainField=Pawko.class.getDeclaredField("nativeMain");
            Field session=Pawko.class.getDeclaredField("voiceSession"),muted=Pawko.class.getDeclaredField("voiceMuted");
            for(Field f:new Field[]{deskField,mainField,session,muted})f.setAccessible(true);
            until("本次原生窗口启动",()->mainField.get(app)!=null&&((Process)mainField.get(app)).isAlive());
            Desk desk=(Desk)deskField.get(app);
            String id=Regression.add(desk.e,Travel.ALBUM,true);
            until("相册待确认",()->Regression.get(desk.e,id).is("state",Engine.REVIEW));
            Row before=Regression.get(desk.e,id);
            long step=before.n("step"),cover=before.n("cover"),version=before.n("v");
            AtomicInteger silences=new AtomicInteger();
            SwingUtilities.invokeAndWait(()->{try{
                desk.e.voice.silence=silences::incrementAndGet;desk.mic=true;session.setBoolean(app,true);
            }catch(Exception e){throw new RuntimeException(e);}});
            long turn=desk.e.voice.turn();
            Process own=(Process)mainField.get(app);own.destroy();
            until("自身原生窗口退出",()->!own.isAlive()&&mainField.get(app)==null);
            until("旧会话菜单就绪",()->menu("打断播报")!=null);
            Field sessionId=Pawko.class.getDeclaredField("voiceSessionId");sessionId.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{
                MenuItem old=menu("打断播报");sessionId.setLong(app,sessionId.getLong(app)+1);
                for(ActionListener action:old.getActionListeners())action.actionPerformed(new ActionEvent(old,ActionEvent.ACTION_PERFORMED,"stale"));
            }catch(Exception e){throw new RuntimeException(e);}});
            SwingUtilities.invokeAndWait(()->{});
            if(desk.e.voice.turn()!=turn||silences.get()!=0)throw new AssertionError("旧会话菜单打断了新会话");
            until("新会话菜单就绪",()->{
                try { Method refresh=Pawko.class.getDeclaredMethod("refreshTray");refresh.setAccessible(true);refresh.invoke(app);return menu("打断播报")!=null; }
                catch(Exception e){throw new RuntimeException(e);}
            });
            SwingUtilities.invokeAndWait(()->{
                MenuItem old=menu("打断播报");
                for(ActionListener action:old.getActionListeners())action.actionPerformed(new ActionEvent(old,ActionEvent.ACTION_PERFORMED,"queued"));
                desk.e.voice.interrupt();
            });
            SwingUtilities.invokeAndWait(()->{});
            if(desk.e.voice.turn()!=turn+1||silences.get()!=1)throw new AssertionError("过期打断作用于新语音轮次");
            tray("打断播报");
            until("打断但保留会话",()->desk.e.voice.turn()>turn+1&&silences.get()==2&&desk.mic&&session.getBoolean(app)&&!muted.getBoolean(app));
            tray("静音语音");
            until("静音",()->muted.getBoolean(app)&&!desk.mic&&session.getBoolean(app)&&silences.get()==3);
            tray("结束语音");
            until("结束",()->!session.getBoolean(app)&&!muted.getBoolean(app)&&!desk.mic&&silences.get()==4);
            Row after=Regression.get(desk.e,id);
            if(!after.is("state",Engine.REVIEW)||after.n("step")!=step||after.n("cover")!=cover||after.n("v")!=version||Regression.writes(desk.e,id)!=0)
                throw new AssertionError("原生窗口退出或语音控制改变了相册");
            System.out.println("Desktop native fault PASS: tray interrupt, mute, stop and pending album");System.exit(0);
        }catch(Throwable e){e.printStackTrace();System.exit(1);}
    }
}
