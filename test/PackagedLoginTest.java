package pawko;

import java.awt.Component;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import javax.swing.JButton;
import javax.swing.JPasswordField;
import javax.swing.JTextField;
import javax.swing.SwingUtilities;
import static pawko.MacUiTest.*;

/** Exercises Pawko's ordinary login in this process with a fresh isolated home. */
public final class PackagedLoginTest {
    public static void main(String[] args) throws Exception {
        Path home=Paths.get(System.getProperty("pawko.data.home"));
        if(Files.exists(home))throw new AssertionError("test data home must be absent");
        try {
            Pawko.main(new String[0]);
            until("本地身份窗口可见",()->views().stream().anyMatch(c->text(c).contains("本地身份")));
            until("登录控件可操作",()->{
                boolean name=false,password=false,create=false;
                for(Component c:views()){
                    if(c instanceof JPasswordField)password=c.isShowing()&&c.isEnabled();
                    else if(c instanceof JTextField)name=c.isShowing()&&c.isEnabled();
                    else if(c instanceof JButton&&text(c).equals("创建本地身份"))create=c.isShowing()&&c.isEnabled();
                }
                return name&&password&&create;
            });
            SwingUtilities.invokeAndWait(()->{for(Component c:views()){
                if(c instanceof JPasswordField)((JPasswordField)c).setText("short");
                else if(c instanceof JTextField)((JTextField)c).setText("isolated-login-check");
            }});
            tap("创建本地身份");
            until("无效口令显示反馈",()->views().stream().anyMatch(c->text(c).contains("无法打开")));
            if(Files.exists(home))throw new AssertionError("invalid login created data");
            System.out.println("Packaged login PASS: ordinary login visible, controls and validation work");
            System.exit(0);
        }catch(Throwable failure){failure.printStackTrace();System.exit(1);}
    }
}
