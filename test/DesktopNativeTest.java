package pawko;

import java.awt.*;
import java.awt.event.*;
import java.lang.reflect.*;
import java.nio.file.*;
import javax.swing.*;
import static pawko.MacUiTest.*;

/** Tests only this process, fixture data and a test-compiled native window. */
public final class DesktopNativeTest {
    public static void main(String[] args) throws Exception {
        System.setProperty("user.home",Files.createTempDirectory("pawko-native-test-").toString());
        try {
            Pawko app=new Pawko();
            Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{open.invoke(app);}catch(Exception ex){throw new RuntimeException(ex);}});
            until("本地身份",()->views().stream().anyMatch(c->text(c).contains("本地身份")));
            SwingUtilities.invokeAndWait(()->{
                for(Component c:views()){
                    if(c instanceof JPasswordField)((JPasswordField)c).setText("temporary-test-only");
                    else if(c instanceof JTextField)((JTextField)c).setText("native-test");
                }
            });
            tap("创建本地身份");
            Field deskField=Pawko.class.getDeclaredField("desk");deskField.setAccessible(true);
            Field processField=Pawko.class.getDeclaredField("nativeMain");processField.setAccessible(true);
            until("原生主窗口启动",()->processField.get(app)!=null&&((Process)processField.get(app)).isAlive());
            Desk desk=(Desk)deskField.get(app);
            String id=desk.e.start(Travel.ALBUM,Travel.sample(Travel.ALBUM),true,false,"");
            until("相册待确认",()->Regression.get(desk.e,id).is("state",Engine.REVIEW));
            Method send=Pawko.class.getDeclaredMethod("sendNative",String.class,String.class);send.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","2");}catch(Exception e){throw new RuntimeException(e);}});
            Thread.sleep(700);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-action","选第二张封面");}catch(Exception e){throw new RuntimeException(e);}});
            until("原生窗口选择封面",()->Regression.get(desk.e,id).n("cover")==2);
            until("菜单栏确认",()->{
                TrayIcon[] icons=SystemTray.getSystemTray().getTrayIcons();if(icons.length!=1)return false;
                PopupMenu menu=icons[0].getPopupMenu();if(menu==null)return false;
                for(int i=0;i<menu.getItemCount();i++){
                    MenuItem item=menu.getItem(i);
                    if(item.getLabel().contains("确认导出")&&item.getLabel().contains("第 2 张")){
                        for(ActionListener action:item.getActionListeners()){
                            action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,"confirm"));
                            action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,"confirm"));
                        }
                        return true;
                    }
                }return false;
            });
            until("结果完成",()->Regression.get(desk.e,id).is("state",Engine.DONE));
            if(Regression.writes(desk.e,id)!=1||!new String(desk.e.result(id),java.nio.charset.StandardCharsets.UTF_8).contains("封面 · 第 2 张"))throw new AssertionError("回读或写入次数错误");
            System.out.println("Desktop native PASS: native task action, tray confirmation twice, result readback");System.exit(0);
        }catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
