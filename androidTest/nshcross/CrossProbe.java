package pawko;

import android.app.*;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.widget.*;
import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;

/** Test-only instrumentation; never included in the normal APK. */
public final class CrossProbe extends Instrumentation {
    private PawkoActivity activity;
    private static void check(boolean ok,String message){if(!ok)throw new AssertionError(message);}
    private static void collect(View v,Class<?> type,List<View> out){
        if(type.isInstance(v))out.add(v);
        if(v instanceof ViewGroup){ViewGroup group=(ViewGroup)v;for(int i=0;i<group.getChildCount();i++)collect(group.getChildAt(i),type,out);}
    }
    private static List<View> views(View root,Class<?> type){List<View> out=new ArrayList<>();collect(root,type,out);return out;}
    private void click(View root,String label){
        for(View v:views(root,Button.class))if(label.contentEquals(((Button)v).getText())&&v.isShown()&&v.isEnabled()){((Button)v).performClick();return;}
        throw new AssertionError("missing button "+label);
    }
    private AlertDialog dialog() throws Exception {
        Field f=PawkoActivity.class.getDeclaredField("dialogs");f.setAccessible(true);
        @SuppressWarnings("unchecked") Set<AlertDialog> ds=(Set<AlertDialog>)f.get(activity);
        for(AlertDialog d:ds)if(d.isShowing())return d;return null;
    }
    private void waitFor(java.util.concurrent.Callable<Boolean> predicate) throws Exception {
        long end=System.currentTimeMillis()+20000;
        while(System.currentTimeMillis()<end){if(predicate.call())return;Thread.sleep(100);}throw new AssertionError("timed out waiting for control");
    }
    @Override public void onCreate(Bundle args){super.onCreate(args);start();}
    @Override public void onStart(){
        Bundle result=new Bundle();ExecutorService pool=Executors.newSingleThreadExecutor();
        try{
            activity=(PawkoActivity)startActivitySync(new Intent(getTargetContext(),PawkoActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            runOnMainSync(()->{List<View> edits=views(activity.getWindow().getDecorView(),EditText.class);check(edits.size()==2,"login fields");
                ((EditText)edits.get(0)).setText("isolated-mac");((EditText)edits.get(1)).setText(UUID.randomUUID().toString());
                click(activity.getWindow().getDecorView(),"创建本地身份");});
            Field desk=PawkoActivity.class.getDeclaredField("desk");desk.setAccessible(true);waitFor(()->desk.get(activity)!=null);
            runOnMainSync(()->click(activity.getWindow().getDecorView(),"设备"));
            waitFor(()->{for(View v:views(activity.getWindow().getDecorView(),Button.class))if("配对".contentEquals(((Button)v).getText())&&v.isShown())return true;return false;});
            runOnMainSync(()->click(activity.getWindow().getDecorView(),"配对"));
            waitFor(()->dialog()!=null);AlertDialog input=dialog();
            List<View> fields=views(input.getWindow().getDecorView(),EditText.class);check(fields.size()==2,"pair fields");
            Future<String> received=pool.submit(()->{try(BufferedReader in=new BufferedReader(new InputStreamReader(new FileInputStream(new File(getTargetContext().getDataDir(),"cross-probe/code")),StandardCharsets.UTF_8))){return in.readLine();}});
            String value=received.get(30,TimeUnit.SECONDS);check(value!=null&&!value.isEmpty(),"empty test value");
            runOnMainSync(()->{EditText code=(EditText)fields.get(1);code.setText(value);check(value.contentEquals(code.getText()),"pair field readback");input.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();});
            // Exercise the exact approval dialog and rejection callback using a synthetic mismatch.
            String local=UUID.randomUUID().toString(),other=UUID.randomUUID().toString();check(!local.equals(other),"synthetic mismatch");
            Method approve=PawkoActivity.class.getDeclaredMethod("approve",String.class);approve.setAccessible(true);
            Future<Boolean> decision=pool.submit(()->(Boolean)approve.invoke(activity,"核对两端校验码 "+local));
            waitFor(()->{AlertDialog d=dialog();return d!=null&&d.getButton(AlertDialog.BUTTON_POSITIVE)!=null&&"确认配对".contentEquals(d.getButton(AlertDialog.BUTTON_POSITIVE).getText());});AlertDialog confirmation=dialog();
            runOnMainSync(()->{TextView message=confirmation.findViewById(android.R.id.message);check(message!=null&&message.getText().toString().equals("核对两端校验码 "+local),"local confirmation display");
                String displayed=message.getText().toString().substring("核对两端校验码 ".length());check(!displayed.equals(other),"unexpected match");confirmation.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();});
            check(!decision.get(10,TimeUnit.SECONDS),"mismatch accepted");result.putString("result","CROSS_CONTROL_PASS");
        }catch(Throwable e){result.putString("result","CROSS_CONTROL_FAIL "+e.getClass().getSimpleName()+" "+String.valueOf(e.getMessage()));}
        finally{pool.shutdownNow();if(activity!=null)runOnMainSync(activity::finish);}
        finish(0,result);
    }
}
