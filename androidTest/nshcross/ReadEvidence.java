package pawko;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** Read-only, test-only assertions; unknown never implies a receipt or a write. */
final class ReadEvidence {
    static String format(String stage,String state,String writes,String readback,String second,String receipt){
        if(!Arrays.asList("accepted","preconfirm","afterconfirm","exit","synthetic").contains(stage))throw new IllegalArgumentException();
        return "stage="+stage+" state="+state+" writes="+writes+" readback="+readback+" second="+second+" receipt="+receipt;
    }
    static String snapshot(Engine e,String id,String stage,String expectedHash){
        String state="unknown",writes="unknown",readback="unknown",second="unknown";
        try{synchronized(e){
            Row job=e.rows("job").stream().filter(j->j.is("id",id)).findFirst().orElse(null);
            if(job!=null){
                state=job.is("state",Engine.REVIEW)?"review":job.is("state",Engine.DONE)?"done":"other";
                writes=Long.toString(e.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count());
                if(job.is("exec",e.me)&&job.is("state",Engine.DONE)){
                    byte[] cover=e.coverImage(id),result=e.result(id);String html=new String(result,StandardCharsets.UTF_8);
                    int first=html.indexOf("<img "),end=html.indexOf('>',first);
                    readback=Boolean.toString(first>=0&&end>first&&html.substring(first,end).contains("base64,"+Row.b64(cover)+"\""));
                    second=SyntheticHash.valid(expectedHash)?Boolean.toString(job.n("cover")==2&&SyntheticHash.matches(cover,expectedHash)):"invalid";
                }
            }
        }}catch(Exception ignored){}
        return format(stage,state,writes,readback,second,"unknown");
    }
}
