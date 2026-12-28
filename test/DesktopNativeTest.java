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
        System.setProperty("pawko.testing","true");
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
            if(Boolean.getBoolean("pawko.reopen.check")){
                tap("解锁");
                Field reopened=Pawko.class.getDeclaredField("desk");reopened.setAccessible(true);
                until("新进程恢复加密会话",()->{
                    Desk d=(Desk)reopened.get(app);if(d==null)return false;
                    java.util.List<Row> rows=d.e.conversations();
                    String task=rows.stream().filter(r->r.is("t","origin")&&r.is("text","制作旅行相册"))
                        .map(r->r.s("id")).findFirst().orElse("");
                    return !task.isEmpty()&&rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",task)&&r.is("text","task draft"))&&
                        rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id","")&&r.is("text","main draft"));
                });
                System.out.println("Desktop packaged restart PASS: encrypted original and independent drafts");System.exit(0);
            }
            tap("创建本地身份");
            Field deskField=Pawko.class.getDeclaredField("desk");deskField.setAccessible(true);
            Field processField=Pawko.class.getDeclaredField("nativeMain");processField.setAccessible(true);
            until("原生主窗口启动",()->processField.get(app)!=null&&((Process)processField.get(app)).isAlive());
            Desk desk=(Desk)deskField.get(app);
            desk.c.photos=Travel.sample(Travel.ALBUM);
            Method send=Pawko.class.getDeclaredMethod("sendNative",String.class,String.class);send.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-send","制作旅行相册");}catch(Exception e){throw new RuntimeException(e);}});
            until("主对话拆出相册",()->!desk.e.rows("job").isEmpty());
            String id=desk.e.rows("job").get(0).s("id");
            until("相册待确认",()->Regression.get(desk.e,id).is("state",Engine.REVIEW));
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","2");}catch(Exception e){throw new RuntimeException(e);}});
            Field report=Pawko.class.getDeclaredField("nativeTestReport");report.setAccessible(true);
            until("NSH 页面请求状态",()->{send.invoke(app,"test-nsh","");return "nsh-snapshot-requested".equals(report.get(app));});
            until("NSH 无障碍按钮选第二张",()->{send.invoke(app,"test-nsh-press","选择第 2 张封面");return "nsh-pressed".equals(report.get(app));});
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
            if(Regression.writes(desk.e,id)!=1||!new String(desk.e.result(id),java.nio.charset.StandardCharsets.UTF_8).contains("封面 · 第 2 张")||
               !java.util.Arrays.equals(desk.e.coverImage(id),Row.bytes(Travel.sample(Travel.ALBUM).get(1).s("img"))))
                throw new AssertionError("回读或写入次数错误");
            until("NSH 页面显示完成状态",()->{send.invoke(app,"test-nsh-has","已完成");return "nsh-found".equals(report.get(app));});
            until("原生窗口显示结果与封面",()->{
                send.invoke(app,"test-report","");
                String value=(String)report.get(app);return value.contains("已完成|yes");
            });
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-resize","700");}catch(Exception e){throw new RuntimeException(e);}});
            until("窄屏导航退让",()->{send.invoke(app,"test-layout","");return "compact".equals(report.get(app));});
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-resize","1080");}catch(Exception e){throw new RuntimeException(e);}});
            until("恢复宽屏",()->{send.invoke(app,"test-layout","");return "wide".equals(report.get(app));});
            Method side=Pawko.class.getDeclaredMethod("openCompanion");side.setAccessible(true);
            Method sideSend=Pawko.class.getDeclaredMethod("sendCompanion",String.class,String.class);sideSend.setAccessible(true);
            Method change=Pawko.class.getDeclaredMethod("switchConversation",String.class);change.setAccessible(true);
            Field inputField=Pawko.class.getDeclaredField("command");inputField.setAccessible(true);
            JTextField draft=(JTextField)inputField.get(app);
            SwingUtilities.invokeAndWait(()->{draft.setText("main draft");try{side.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏打开",()->!draft.isEnabled());
            SwingUtilities.invokeAndWait(()->{try{change.invoke(app,id);sideSend.invoke(app,"test-edit","task draft");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏子任务草稿",()->draft.getText().equals("task draft"));
            SwingUtilities.invokeAndWait(()->{try{app.heard("simulated main voice");change.invoke(app,"");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏主对话草稿",()->draft.getText().equals("main draft"));
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-close","");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏关闭",draft::isEnabled);
            java.util.List<Row> saved=desk.e.conversations();
            if(saved.stream().noneMatch(r->r.is("t","origin")&&r.is("id",id)&&r.is("text","制作旅行相册"))||
               saved.stream().noneMatch(r->r.is("t","chat")&&r.is("context","")&&r.is("text","simulated main voice"))||
               saved.stream().anyMatch(r->r.is("t","chat")&&r.is("context",id)&&r.is("text","simulated main voice")))
                throw new AssertionError("原话或语音归属错误");
            Method lock=Pawko.class.getDeclaredMethod("lock");lock.setAccessible(true);
            Method show=Pawko.class.getDeclaredMethod("showMain");show.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{lock.invoke(app);show.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("重新解锁身份",()->views().stream().anyMatch(c->text(c).contains("本地身份")));
            SwingUtilities.invokeAndWait(()->{for(Component c:views()){
                if(c instanceof JPasswordField)((JPasswordField)c).setText("temporary-test-only");
                else if(c instanceof JTextField)((JTextField)c).setText("native-test");
            }});
            tap("解锁");
            until("重启会话恢复",()->{
                Desk restored=(Desk)deskField.get(app);if(restored==null)return false;
                java.util.List<Row> rows=restored.e.conversations();
                return rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",id)&&r.is("text","task draft"))&&
                    rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id","")&&r.is("text","main draft"))&&
                    rows.stream().anyMatch(r->r.is("t","origin")&&r.is("id",id)&&r.is("text","制作旅行相册"));
            });
            System.out.println("Desktop native PASS: task, tray, B readback, C drafts, voice ownership and reopen");System.exit(0);
        }catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
