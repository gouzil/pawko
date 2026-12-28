package pawko;

import android.app.Activity;
import android.content.Intent;

/** Counts only the test picker's result; never retains URIs or image content. */
final class PickerCallbackEvidence {
    static volatile int callbacks, count=-1,requests;static volatile boolean ok,action,multiple,image;
    static Intent observe(Intent intent){action=Intent.ACTION_OPEN_DOCUMENT.equals(intent.getAction());multiple=intent.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE,false);image="image/*".equals(intent.getType());requests++;return intent;}
    static void record(int request,int result,Intent data){
        if(request!=11)return;
        ok=result==Activity.RESULT_OK&&data!=null;
        count=!ok?0:data.getClipData()!=null?data.getClipData().getItemCount():data.getData()!=null?1:0;
        callbacks++;
    }
}
