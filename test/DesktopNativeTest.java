package pawko;

import java.awt.*;
import java.awt.event.*;
import java.lang.reflect.*;
import java.nio.file.*;
import javax.swing.*;
import static pawko.MacUiTest.*;

/** Tests only this process, fixture data and a test-compiled native window. */
public final class DesktopNativeTest {
    @SuppressWarnings("unchecked")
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
                    return !task.isEmpty()&&rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",task)&&r.is("text","task draft final"))&&
                        rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id","")&&r.is("text","main draft"))&&
                        rows.stream().anyMatch(r->r.is("t","draft")&&r.is("text","second task draft"))&&
                        rows.stream().anyMatch(r->r.is("t","origin")&&r.is("text","制作旅行清单"));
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
            Field voiceSession=Pawko.class.getDeclaredField("voiceSession"),voiceMuted=Pawko.class.getDeclaredField("voiceMuted");
            voiceSession.setAccessible(true);voiceMuted.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{voiceSession.setBoolean(app,true);desk.mic=true;}catch(Exception e){throw new RuntimeException(e);}});
            Method voiceSide=Pawko.class.getDeclaredMethod("openCompanion");voiceSide.setAccessible(true);
            Method voiceSideSend=Pawko.class.getDeclaredMethod("sendCompanion",String.class,String.class);voiceSideSend.setAccessible(true);
            Field sideReport=Pawko.class.getDeclaredField("companionTestReport");sideReport.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{voiceSide.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            Field commandField=Pawko.class.getDeclaredField("command");commandField.setAccessible(true);
            JTextField voiceDraft=(JTextField)commandField.get(app);
            until("语音侧栏打开",()->!voiceDraft.isEnabled());
            Field cardsField=Pawko.class.getDeclaredField("nativeCards");cardsField.setAccessible(true);
            until("主窗静音控件",()->((java.util.List<Desk.Card>)cardsField.get(app)).stream().anyMatch(c->c.actions.containsKey("静音语音")));
            Field report=Pawko.class.getDeclaredField("nativeTestReport");report.setAccessible(true);report.set(app,"");
            until("NSH 语音卡片",()->{
                for(Desk.Card card:(java.util.List<Desk.Card>)cardsField.get(app))if(card.actions.containsKey("静音语音")){
                    send.invoke(app,"test-list-press","任务 "+card.title);break;
                }
                return "list-pressed".equals(report.get(app));
            });
            report.set(app,"");
            until("NSH 静音后状态一致",()->{send.invoke(app,"test-detail-press","操作 静音语音");return voiceMuted.getBoolean(app)&&!desk.mic&&
                ((java.util.List<Desk.Card>)cardsField.get(app)).stream().anyMatch(c->c.actions.containsKey("继续语音")&&c.actions.containsKey("结束语音"));});
            until("菜单显示继续语音",()->{
                for(TrayIcon icon:SystemTray.getSystemTray().getTrayIcons())if(icon.getPopupMenu()!=null)
                    for(int i=0;i<icon.getPopupMenu().getItemCount();i++)if(icon.getPopupMenu().getItem(i).getLabel().equals("继续语音"))return true;
                return false;
            });
            until("侧栏显示静音",()->{voiceSideSend.invoke(app,"test-voice-state","");return "语音已静音|1|1".equals(sideReport.get(app));});
            report.set(app,"");
            until("NSH 结束语音",()->{send.invoke(app,"test-detail-press","操作 结束语音");return !voiceSession.getBoolean(app)&&!voiceMuted.getBoolean(app);});
            until("侧栏显示结束",()->{voiceSideSend.invoke(app,"test-voice-state","");return "语音未开启|0|0".equals(sideReport.get(app));});
            SwingUtilities.invokeAndWait(()->{try{voiceSideSend.invoke(app,"test-close","");}catch(Exception e){throw new RuntimeException(e);}});
            until("语音侧栏关闭",voiceDraft::isEnabled);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-send","制作旅行相册");}catch(Exception e){throw new RuntimeException(e);}});
            until("主对话拆出相册",()->!desk.e.rows("job").isEmpty());
            String id=desk.e.rows("job").get(0).s("id");
            until("相册待确认",()->Regression.get(desk.e,id).is("state",Engine.REVIEW));
            desk.c.items=Travel.sample(Travel.LIST);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-send","制作旅行清单");}catch(Exception e){throw new RuntimeException(e);}});
            until("主对话拆出第二个任务",()->desk.e.rows("job").stream().anyMatch(r->r.is("kind",Travel.LIST)));
            String otherTask=desk.e.rows("job").stream().filter(r->r.is("kind",Travel.LIST)).findFirst().orElseThrow().s("id");
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","2");}catch(Exception e){throw new RuntimeException(e);}});
            Field selected=Pawko.class.getDeclaredField("nativeSelectedId");selected.setAccessible(true);
            for(String task:new String[]{otherTask,id}){
                report.set(app,"");
                until("NSH 任务列表选择",()->{
                    for(Desk.Card card:(java.util.List<Desk.Card>)cardsField.get(app))if(card.jobId.equals(task)){
                        send.invoke(app,"test-list-press","任务 "+card.title);break;
                    }
                    return "list-pressed".equals(report.get(app));
                });
                until("任务详情对应选择",()->task.equals(selected.get(app)));
                if(task.equals(otherTask)){
                    Field cardActions=Pawko.class.getDeclaredField("nativeTestCardActions");cardActions.setAccessible(true);report.set(app,"");
                    until("NSH 清单撤权控件",()->{send.invoke(app,"test-detail-has","操作 撤权");return "list-pressed".equals(report.get(app));});
                    SwingUtilities.invokeAndWait(()->{try{
                        long before=cardActions.getLong(app);send.invoke(app,"test-detail-press","操作 撤权");
                        long deadline=System.nanoTime()+java.util.concurrent.TimeUnit.SECONDS.toNanos(8);
                        while(cardActions.getLong(app)==before&&System.nanoTime()<deadline)Thread.sleep(10);
                        if(cardActions.getLong(app)==before)throw new AssertionError("旧清单操作未到宿主");
                        desk.e.control(otherTask,"暂停");
                    }catch(Exception e){throw new RuntimeException(e);}});
                    until("旧详情操作拒绝",()->desk.notice.contains("页面已过期")&&Regression.get(desk.e,otherTask).is("state",Engine.PAUSE));
                }
            }
            until("NSH 页面请求状态",()->{send.invoke(app,"test-nsh","");return "nsh-snapshot-requested".equals(report.get(app));});
            until("NSH 无障碍按钮选第二张",()->{send.invoke(app,"test-nsh-press","选择第 2 张封面");return "nsh-pressed".equals(report.get(app));});
            until("原生窗口选择封面",()->Regression.get(desk.e,id).n("cover")==2);
            Field actions=Pawko.class.getDeclaredField("nativeTestActions"),rejected=Pawko.class.getDeclaredField("nativeTestRejected");actions.setAccessible(true);rejected.setAccessible(true);
            long rejectedBefore=rejected.getLong(app);
            until("复核页就绪",()->{send.invoke(app,"test-nsh-has","确认导出");return "nsh-found".equals(report.get(app));});
            SwingUtilities.invokeAndWait(()->{try{
                long before=actions.getLong(app);send.invoke(app,"test-nsh-press","确认导出");
                long deadline=System.nanoTime()+java.util.concurrent.TimeUnit.SECONDS.toNanos(8);
                while(actions.getLong(app)==before&&System.nanoTime()<deadline)Thread.sleep(10);
                if(actions.getLong(app)==before)throw new AssertionError("旧页面确认未到宿主");
                desk.e.control(id,"撤权");
            }catch(Exception e){throw new RuntimeException(e);}});
            until("撤权后旧页面不能写",()->rejected.getLong(app)>rejectedBefore&&Regression.get(desk.e,id).is("state",Engine.AUTH)&&Regression.writes(desk.e,id)==0&&
                !Files.exists(desk.e.vault.path("out_"+id),LinkOption.NOFOLLOW_LINKS));
            desk.e.control(id,"补授权");desk.e.control(id,"继续");
            until("重新授权后仍需复核",()->Regression.get(desk.e,id).is("state",Engine.REVIEW));
            Method refreshTray=Pawko.class.getDeclaredMethod("refreshTray");refreshTray.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{refreshTray.invoke(app);send.invoke(app,"test-hide","");}catch(Exception e){throw new RuntimeException(e);}});
            until("主窗收起",()->{send.invoke(app,"test-visible","");return "hidden".equals(report.get(app));});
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
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"show","");}catch(Exception e){throw new RuntimeException(e);}});
            until("主窗重开",()->{send.invoke(app,"test-visible","");return "visible".equals(report.get(app));});
            if(Regression.writes(desk.e,id)!=1||!new String(desk.e.result(id),java.nio.charset.StandardCharsets.UTF_8).contains("封面 · 第 2 张")||
               !java.util.Arrays.equals(desk.e.coverImage(id),Row.bytes(Travel.sample(Travel.ALBUM).get(1).s("img"))))
                throw new AssertionError("回读或写入次数错误");
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","3");}catch(Exception e){throw new RuntimeException(e);}});
            Field nativePage=Pawko.class.getDeclaredField("nativePage");nativePage.setAccessible(true);report.set(app,"");
            until("记录列表选择结果",()->{
                if(nativePage.getInt(app)!=3)return false;
                for(Desk.Card card:(java.util.List<Desk.Card>)cardsField.get(app))if(card.jobId.equals(id)){
                    send.invoke(app,"test-list-press","任务 "+card.title);break;
                }
                return "list-pressed".equals(report.get(app));
            });
            until("记录关联原相册",()->id.equals(selected.get(app)));
            until("NSH 页面显示完成状态",()->{send.invoke(app,"test-nsh-has","已完成");return "nsh-found".equals(report.get(app));});
            until("原生窗口显示结果与封面",()->{
                send.invoke(app,"test-report","");
                String value=(String)report.get(app);return value.contains("已完成|yes");
            });
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-resize","700");}catch(Exception e){throw new RuntimeException(e);}});
            until("窄屏导航退让",()->{send.invoke(app,"test-layout","");return "compact".equals(report.get(app));});
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-resize","1080");}catch(Exception e){throw new RuntimeException(e);}});
            until("恢复宽屏",()->{send.invoke(app,"test-layout","");return "wide".equals(report.get(app));});
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","1");}catch(Exception e){throw new RuntimeException(e);}});
            until("NSH 主对话历史",()->{send.invoke(app,"test-chat-has","对话历史");return "chat-found".equals(report.get(app));});
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-native-send-twice","查看进度");}catch(Exception e){throw new RuntimeException(e);}});
            until("原生发送控件只提交一次",()->desk.e.conversations().stream().filter(r->r.is("t","chat")&&r.is("context","")&&r.is("text","查看进度")).count()==1);
            Method side=Pawko.class.getDeclaredMethod("openCompanion");side.setAccessible(true);
            Method sideSend=Pawko.class.getDeclaredMethod("sendCompanion",String.class,String.class);sideSend.setAccessible(true);
            Method change=Pawko.class.getDeclaredMethod("switchConversation",String.class);change.setAccessible(true);
            Field inputField=Pawko.class.getDeclaredField("command");inputField.setAccessible(true);
            JTextField draft=(JTextField)inputField.get(app);
            SwingUtilities.invokeAndWait(()->{draft.setText("main draft");try{side.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏打开",()->!draft.isEnabled());
            sideReport.set(app,"");
            until("侧栏就绪",()->{sideSend.invoke(app,"test-voice-state","");return "语音未开启|0|0".equals(sideReport.get(app));});
            Field conversationField=Pawko.class.getDeclaredField("conversation");conversationField.setAccessible(true);
            until("NSH 切换相册会话",()->{
                if(id.equals(conversationField.get(app)))return true;
                send.invoke(app,"test-chat-press","会话 任务 相册 · "+id.substring(0,6));return false;
            });
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-edit","task draft");side.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏子任务草稿",()->draft.getText().equals("task draft"));
            until("重复打开不覆盖侧栏草稿",()->{sideSend.invoke(app,"test-draft-state","");return "task draft".equals(sideReport.get(app));});
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-open","");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏交回主窗编辑",draft::isEnabled);
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-edit","main window task draft");}catch(Exception e){throw new RuntimeException(e);}});
            until("主窗继续子任务草稿",()->draft.getText().equals("main window task draft"));
            SwingUtilities.invokeAndWait(()->{try{side.invoke(app);}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏取回编辑",()->!draft.isEnabled());
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-edit","task draft");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏继续子任务草稿",()->draft.getText().equals("task draft"));
            until("NSH 切换清单会话",()->{
                if(otherTask.equals(conversationField.get(app)))return true;
                send.invoke(app,"test-chat-press","会话 任务 清单 · "+otherTask.substring(0,6));return false;
            });
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-edit","second task draft");}catch(Exception e){throw new RuntimeException(e);}});
            until("第二子任务草稿",()->draft.getText().equals("second task draft"));
            until("NSH 切回相册会话",()->{
                if(id.equals(conversationField.get(app)))return true;
                send.invoke(app,"test-chat-press","会话 任务 相册 · "+id.substring(0,6));return false;
            });
            until("第一子任务草稿保留",()->draft.getText().equals("task draft"));
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-edit","task draft final");app.heard("simulated main voice");}catch(Exception e){throw new RuntimeException(e);}});
            until("NSH 切回主对话",()->{
                if("".equals(conversationField.get(app)))return true;
                send.invoke(app,"test-chat-press","会话 主对话");return false;
            });
            until("侧栏主对话草稿",()->draft.getText().equals("main draft"));
            SwingUtilities.invokeAndWait(()->{try{sideSend.invoke(app,"test-close","");}catch(Exception e){throw new RuntimeException(e);}});
            until("侧栏关闭",draft::isEnabled);
            java.util.List<Row> saved=desk.e.conversations();
            if(saved.stream().noneMatch(r->r.is("t","origin")&&r.is("id",id)&&r.is("text","制作旅行相册"))||
               saved.stream().noneMatch(r->r.is("t","chat")&&r.is("context","")&&r.is("text","simulated main voice"))||
               saved.stream().anyMatch(r->r.is("t","chat")&&r.is("context",id)&&r.is("text","simulated main voice")))
                throw new AssertionError("原话或语音归属错误");
            String staleTask=Regression.add(desk.e,Travel.ALBUM,true);
            until("身份切换测试复核任务",()->Regression.get(desk.e,staleTask).is("state",Engine.REVIEW));
            SwingUtilities.invokeAndWait(()->{try{send.invoke(app,"test-nav","2");}catch(Exception e){throw new RuntimeException(e);}});
            report.set(app,"");
            until("身份切换测试相册列表",()->{
                for(Desk.Card card:(java.util.List<Desk.Card>)cardsField.get(app))if(card.jobId.equals(staleTask)){
                    send.invoke(app,"test-list-press","任务 "+card.title);break;
                }
                return "list-pressed".equals(report.get(app));
            });
            until("身份切换测试相册详情",()->staleTask.equals(selected.get(app)));
            until("身份切换测试复核页",()->{send.invoke(app,"test-nsh-has","确认导出");return "nsh-found".equals(report.get(app));});
            Path staleOutput=desk.e.vault.path("out_"+staleTask);
            Method lock=Pawko.class.getDeclaredMethod("lock");lock.setAccessible(true);
            Method show=Pawko.class.getDeclaredMethod("showMain");show.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{
                long before=actions.getLong(app);send.invoke(app,"test-nsh-press","确认导出");
                long deadline=System.nanoTime()+java.util.concurrent.TimeUnit.SECONDS.toNanos(8);
                while(actions.getLong(app)==before&&System.nanoTime()<deadline)Thread.sleep(10);
                if(actions.getLong(app)==before)throw new AssertionError("旧身份页面确认未到宿主");
                lock.invoke(app);show.invoke(app);
            }catch(Exception e){throw new RuntimeException(e);}});
            if(Files.exists(staleOutput,LinkOption.NOFOLLOW_LINKS))throw new AssertionError("旧身份页面写入");
            until("切换身份",()->views().stream().anyMatch(c->text(c).contains("本地身份")));
            SwingUtilities.invokeAndWait(()->{for(Component c:views()){
                if(c instanceof JPasswordField)((JPasswordField)c).setText("temporary-test-only");
                else if(c instanceof JTextField)((JTextField)c).setText("other-test");
            }});
            tap("创建本地身份");
            until("第二身份启动",()->deskField.get(app)!=null&&processField.get(app)!=null&&((Process)processField.get(app)).isAlive());
            Desk other=(Desk)deskField.get(app);
            if(!other.e.conversations().isEmpty()||!draft.getText().isEmpty())throw new AssertionError("切换身份泄露会话");
            SwingUtilities.invokeAndWait(()->draft.setText("other identity draft"));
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
                return Regression.writes(restored.e,staleTask)==0&&Regression.get(restored.e,staleTask).is("state",Engine.REVIEW)&&
                    !Files.exists(staleOutput,LinkOption.NOFOLLOW_LINKS)&&rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",id)&&r.is("text","task draft final"))&&
                    rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id","")&&r.is("text","main draft"))&&
                    rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",otherTask)&&r.is("text","second task draft"))&&
                    rows.stream().anyMatch(r->r.is("t","origin")&&r.is("id",otherTask)&&r.is("text","制作旅行清单"))&&
                    rows.stream().anyMatch(r->r.is("t","origin")&&r.is("id",id)&&r.is("text","制作旅行相册"));
            });
            System.out.println("Desktop native PASS: task, tray, B readback, C drafts, voice ownership and reopen");System.exit(0);
        }catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
