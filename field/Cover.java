package verify;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;

/** Keep personal apps out of the foreground during the background/resume check. */
public final class Cover extends Activity {
    public void onCreate(Bundle state){
        super.onCreate(state);
        TextView label=new TextView(this);
        label.setText("Pawko · 正在测试后台恢复，稍后自动返回");
        setContentView(label);
        label.postDelayed(this::finish,2600);
    }
}
