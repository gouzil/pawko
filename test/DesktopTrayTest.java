package pawko;

import java.awt.*;
import java.awt.event.*;
import java.nio.file.*;
import javax.swing.*;
import static pawko.MacUiTest.*;

/** Interacts only with this process and a temporary identity; no audio or screen capture. */
public final class DesktopTrayTest {
    public static void main(String[] args) throws Exception {
        System.setProperty("user.home",Files.createTempDirectory("pawko-desktop-ui-").toString());
        try {
            Pawko app=new Pawko();
            java.lang.reflect.Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{open.invoke(app);}catch(Exception ex){throw new RuntimeException(ex);}});
            identity();
            java.lang.reflect.Field deskField=Pawko.class.getDeclaredField("desk");deskField.setAccessible(true);
            ((Desk)deskField.get(app)).c.photos=Travel.sample(Travel.ALBUM);
            java.lang.reflect.Field inputField=Pawko.class.getDeclaredField("command");inputField.setAccessible(true);
            JTextField input=(JTextField)inputField.get(app);
            if(input.isShowing())throw new AssertionError("首页不应显示输入框");
            tap("主对话");type("制作旅行相册");tap("任务");see("待确认导出");
            tap("选第二张封面");see("第 2 张封面");
            until("菜单栏确认第二张",()->{
                TrayIcon[] icons=SystemTray.getSystemTray().getTrayIcons();
                if(icons.length!=1)return false;
                PopupMenu menu=icons[0].getPopupMenu();
                if(menu==null)return false;
                for(int i=0;i<menu.getItemCount();i++){
                    MenuItem item=menu.getItem(i);
                    if(item.getLabel().contains("确认导出")&&item.getLabel().contains("第 2 张")){
                        for(Window w:Window.getWindows())if(w instanceof JFrame&&w.isShowing())
                            w.dispatchEvent(new WindowEvent(w,WindowEvent.WINDOW_CLOSING));
                        if(((JFrame)Window.getWindows()[0]).isVisible())throw new AssertionError("窗口未收起");
                        for(ActionListener action:item.getActionListeners()){
                            action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,"confirm"));
                            action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,"confirm"));
                        }
                        return true;
                    }
                }
                return false;
            });
            until("菜单栏恢复主窗口",()->{
                PopupMenu menu=SystemTray.getSystemTray().getTrayIcons()[0].getPopupMenu();
                MenuItem item=menu.getItem(0);
                for(ActionListener action:item.getActionListeners())action.actionPerformed(new ActionEvent(item,ActionEvent.ACTION_PERFORMED,"open"));
                return true;
            });
            see("已完成");
            java.lang.reflect.Field field=Pawko.class.getDeclaredField("desk");field.setAccessible(true);
            Desk desk=(Desk)field.get(app);
            Row job=desk.e.rows("job").get(0);
            if(job.n("cover")!=2||Regression.writes(desk.e,job.s("id"))!=1||
                !new String(desk.e.result(job.s("id")),java.nio.charset.StandardCharsets.UTF_8).contains("封面 · 第 2 张"))
                throw new AssertionError("回读或写入次数错误");
            if(desk.e.rows("job").stream().anyMatch(j->j.is("state",Engine.REVIEW)))throw new AssertionError("待确认未移除");
            String task=desk.e.start(Travel.ALBUM,Travel.sample(Travel.ALBUM),true,false,"");
            java.lang.reflect.Method change=Pawko.class.getDeclaredMethod("switchConversation",String.class);change.setAccessible(true);
            if(System.getProperty("pawko.companion")!=null){
                JTextField draft=input;
                SwingUtilities.invokeAndWait(()->draft.setText("未发送的主对话"));
                tap("伴随侧栏");
                java.lang.reflect.Method send=Pawko.class.getDeclaredMethod("sendCompanion",String.class,String.class);send.setAccessible(true);
                until("原生侧栏启动",()->!draft.isEnabled());
                SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-edit","侧栏草稿");}catch(Exception ex){throw new RuntimeException(ex);}});
                until("侧栏草稿同步",()->draft.getText().equals("侧栏草稿"));
                SwingUtilities.invokeAndWait(()->{try{change.invoke(app,task);send.invoke(app,"test-edit","侧栏任务草稿");}catch(Exception ex){throw new RuntimeException(ex);}});
                until("侧栏任务草稿同步",()->draft.getText().equals("侧栏任务草稿"));
                SwingUtilities.invokeAndWait(()->{try{change.invoke(app,"");}catch(Exception ex){throw new RuntimeException(ex);}});
                until("侧栏切回主对话",()->draft.getText().equals("侧栏草稿"));
                SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-close","");}catch(Exception ex){throw new RuntimeException(ex);}});
                until("侧栏关闭保留草稿",()->draft.isEnabled()&&draft.getText().equals("侧栏草稿"));
            }
            SwingUtilities.invokeAndWait(()->{try{change.invoke(app,task);input.setText("子任务草稿");change.invoke(app,"");}catch(Exception ex){throw new RuntimeException(ex);}});
            if(!input.getText().equals("侧栏草稿"))throw new AssertionError("主对话草稿丢失");
            SwingUtilities.invokeAndWait(()->{try{change.invoke(app,task);}catch(Exception ex){throw new RuntimeException(ex);}});
            if(!input.getText().equals("子任务草稿"))throw new AssertionError("子任务草稿丢失");
            java.lang.reflect.Field transcriptField=Pawko.class.getDeclaredField("transcript");transcriptField.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{change.invoke(app,"");}catch(Exception ex){throw new RuntimeException(ex);}});
            if(!((JTextArea)transcriptField.get(app)).getText().contains("制作旅行相册"))throw new AssertionError("原话丢失");
            System.out.println("Desktop tray UI PASS: hide, select, confirm twice, reopen, isolated drafts");System.exit(0);
        } catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
