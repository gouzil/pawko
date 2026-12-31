package pawko;

import java.io.*;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Runs the Rust policy in a private process, including on an x86 JVM on Apple Silicon. */
final class AlbumGuardImpl implements AlbumGuard {
    static String quote(String value){
        StringBuilder b=new StringBuilder("\"");
        for(int i=0;i<value.length();i++){
            char c=value.charAt(i);
            if(c=='"'||c=='\\')b.append('\\').append(c);
            else if(c<32)b.append(String.format("\\u%04x",(int)c));
            else b.append(c);
        }
        return b.append('"').toString();
    }
    static String status(String s){
        switch(s){
            case Engine.REVIEW:return "review";case Engine.RUN:return "running";case Engine.PAUSE:return "paused";
            case Engine.CHECK:return "verifying";case Engine.DONE:return "done";case Engine.WAIT:return "waiting_transfer";
            case Engine.AUTH:return "authorization_required";case Engine.CANCEL:return "cancelled";default:return "failed";
        }
    }
    private static String request(String user,String device,String currentView,String expectedView,Row job,String action,long term,long revision,int cover,boolean allowed,String copy){
        String id=job.s("id"),type=action.equals("cover.select")?"select_cover":"confirm_export";
        String intent=(action.equals("export.write")||action.equals("export.copy"))?"null":"{\"type\":"+quote(type)+",\"task_id\":"+quote(id)+
            ",\"expected_term\":"+term+",\"expected_revision\":"+revision+",\"view_id\":"+quote(expectedView)+
            (action.equals("cover.select")?",\"cover\":"+cover:"")+"}";
        String receipt=job.is("state",Engine.DONE)&&!job.s("sha").isEmpty()?"{\"digest\":"+quote(job.s("sha"))+"}":"null";
        return "{\"exporter\":"+quote(job.s("guardExporter"))+",\"exporter_version\":"+job.n("guardInterfaceVersion")+",\"exporter_package_version\":"+quote(job.s("guardPackageVersion"))+",\"allowed\":"+allowed+",\"scope\":{\"user\":"+quote(user)+",\"device\":"+quote(device)+
            ",\"page\":\"album\",\"action\":"+quote(action)+",\"task\":"+quote(id)+",\"resource\":"+quote(job.s("guardResource").isEmpty()?"private-album":job.s("guardResource"))+"},"+
            "\"snapshot\":{\"task_id\":"+quote(id)+",\"owner_id\":"+quote(user)+",\"executing_device\":"+quote(job.s("exec"))+
            ",\"term\":"+job.n("term")+",\"revision\":"+job.n("v")+",\"view_id\":"+quote(currentView)+",\"status\":"+quote(status(job.s("state")))+
            ",\"cover\":"+job.n("cover")+",\"count\":"+job.n("count")+",\"confirmed\":"+job.is("reviewConfirmed","yes")+",\"receipt\":"+receipt+"},\"intent\":"+intent+
            ",\"expected_term\":"+term+",\"expected_revision\":"+revision+",\"expected_view\":"+quote(expectedView)+",\"copy\":"+copy+"}";
    }
    private static String run(String request,boolean write){
        Process p=null;boolean sent=false;
        try{
            String app=System.getProperty("jpackage.app-path");
            Path executable=app==null?Paths.get("build","PawkoAlbumGate"):Paths.get(app).resolveSibling("PawkoAlbumGate");
            p=new ProcessBuilder(executable.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            try(OutputStream out=p.getOutputStream()){sent=true;out.write((request+"\n").getBytes(UTF_8));}
            if(!p.waitFor(8,TimeUnit.SECONDS))return write?"unverified":"deny";
            try(BufferedReader in=new BufferedReader(new InputStreamReader(p.getInputStream(),UTF_8))){
                String result=in.readLine();
                if(p.exitValue()==0&&("apply".equals(result)||"duplicate".equals(result)||"written".equals(result)||"unverified".equals(result)||"deny".equals(result)))return result;
                return write?"unverified":"deny";
            }
        }catch(IOException|InterruptedException|RuntimeException ex){
            if(ex instanceof InterruptedException)Thread.currentThread().interrupt();
            return write&&sent?"unverified":"deny";
        }finally{if(p!=null&&p.isAlive())p.destroyForcibly();}
    }
    public String check(String user,String device,String currentView,String expectedView,Row job,String action,long term,long revision,int cover,boolean allowed){
        return run(request(user,device,currentView,expectedView,job,action,term,revision,cover,allowed,"null"),false);
    }
    public String copy(String user,String device,String currentView,String expectedView,Row job,long term,long revision,
                       Path directory,long directoryDevice,long directoryInode,byte[] data,boolean allowed){
        String copy="{\"directory\":"+quote(directory.toString())+",\"device\":"+Long.toUnsignedString(directoryDevice)+
            ",\"inode\":"+Long.toUnsignedString(directoryInode)+",\"name\":"+quote("Pawko-"+job.s("id")+".html")+
            ",\"data\":"+quote(Row.b64(data))+"}";
        return run(request(user,device,currentView,expectedView,job,"export.copy",term,revision,(int)job.n("cover"),allowed,copy),true);
    }
}
