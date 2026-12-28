package pawko;

import java.awt.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.util.*;
import java.util.List;
import java.util.concurrent.*;
import javax.swing.*;
import javax.swing.text.JTextComponent;

/** Only interacts with this process's Swing component tree, never the desktop. */
public final class MacUiTest {
    static List<Component> views(){
        List<Component> out=new ArrayList<>();
        for(Window w:Window.getWindows())if(w.isShowing())visit(w,out);
        return out;
    }
    static void visit(Component node,List<Component> out){
        if(!node.isVisible())return;
        out.add(node);
        if(node instanceof Container)for(Component child:((Container)node).getComponents())visit(child,out);
    }
    static String text(Component c){
        if(c instanceof JLabel)return ((JLabel)c).getText();
        if(c instanceof JTextComponent&&!(c instanceof JPasswordField))return ((JTextComponent)c).getText();
        if(c instanceof JButton)return ((JButton)c).getText();
        return "";
    }
    static void until(String title,Callable<Boolean> condition) throws Exception {
        long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(28);
        while(System.nanoTime()<end){
            FutureTask<Boolean> wait=new FutureTask<>(condition);
            SwingUtilities.invokeLater(wait);
            if(wait.get(4,TimeUnit.SECONDS)){System.out.println("Mac UI · "+title);return;}
            Thread.sleep(150);
        }
        throw new AssertionError("未出现 "+title);
    }
    static void see(String s) throws Exception { until(s,()->views().stream().anyMatch(c->text(c).contains(s))); }
    static void tap(String s) throws Exception {
        until(s,()->{
            for(Component c:views())if(c instanceof JButton&&text(c).equals(s)){
                SwingUtilities.invokeLater(()->((JButton)c).doClick());
                return true;
            }
            return false;
        });
        Thread.sleep(250);
    }
    static void identity() throws Exception {
        until("本地身份",()->{
            boolean filled=false;
            for(Component c:views()){
                if(c instanceof JPasswordField){((JPasswordField)c).setText(UUID.randomUUID().toString());filled=true;}
                else if(c instanceof JTextField)((JTextField)c).setText("UI"+UUID.randomUUID().toString().substring(0,8));
            }
            return filled;
        });
        tap("创建本地身份");see("从这里开始");
    }
    static void type(String value) throws Exception {
        SwingUtilities.invokeAndWait(()->{
            for(Component c:views())if(c instanceof JTextField)((JTextField)c).setText(value);
        });
        tap("发出指令");
    }
    public static void main(String[] args) throws Exception {
        System.setProperty("user.home",Files.createTempDirectory("pawko-ui").toString());
        try {
            Pawko app=new Pawko();
            Method open=Pawko.class.getDeclaredMethod("open");open.setAccessible(true);
            SwingUtilities.invokeAndWait(()->{try{open.invoke(app);}catch(Exception ex){throw new RuntimeException(ex);}});
            identity();
            Field desk=Pawko.class.getDeclaredField("desk");desk.setAccessible(true);
            ((Desk)desk.get(app)).c.photos=Travel.sample(Travel.ALBUM);
            tap("主对话");type("制作旅行相册");tap("任务");see("执行中");
            tap("暂停换第二张"); see("继续时用第二张");tap("接管");see("已交还控制");
            tap("继续");see("待确认导出");tap("继续");see("已完成");tap("预览");see("第 2 张");
            tap("仅感知此预览一次 · 本机处理");tap(UIManager.getString("OptionPane.yesButtonText"));see("已读取指定预览");
            tap("锁定 / 切换");identity();tap("任务");see("还没有任务");
            System.out.println("Mac UI PASS");
            System.exit(0);
        }catch(Throwable ex){ex.printStackTrace();System.exit(1);}
    }
}
