package pawko;

import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.file.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Independent synthetic probe of the one-shot copy contract in 71bfd0b. */
public final class N0571Probe {
    static long count(Path p) throws IOException { try(java.util.stream.Stream<Path> s=Files.list(p)){return s.count();} }
    static void mustDeny(String label, Action a, Path... dirs) throws Exception {
        long[] before=new long[dirs.length];for(int i=0;i<dirs.length;i++)before[i]=count(dirs[i]);
        try {a.run();throw new AssertionError(label+" unexpectedly succeeded");}
        catch(IOException e) { for(int i=0;i<dirs.length;i++)check(count(dirs[i])==before[i]);
            System.out.println(label+" denied="+e.getMessage()+" new_files=0"); }
    }
    static String resource(Path p,long dev,long ino) throws IOException {
        return "dir-"+Vault.hash((p.toRealPath()+"\0"+Long.toUnsignedString(dev)+"\0"+Long.toUnsignedString(ino)).getBytes(UTF_8));
    }
    static long attr(Path p,String name) throws IOException {return ((Number)Files.getAttribute(p,"unix:"+name,LinkOption.NOFOLLOW_LINKS)).longValue();}
    public static void main(String[] args) throws Exception {
        Path root=Files.createTempDirectory("pawko-n05-71-");
        try {
            byte[] data="synthetic verified output".getBytes(UTF_8);
            AlbumGuard guard=new AlbumGuardImpl();
            Path target=Files.createDirectory(root.resolve("guard")).toRealPath();
            long dev=attr(target,"dev"),ino=attr(target,"ino");
            Row job=new Row("id","00000000-0000-4000-8000-000000000001","exec","device","state",DONE,"term",1,"v",4,"cover",1,"count",3,
                            "sha",Vault.hash(data),"reviewConfirmed","yes","guardResource",resource(target,dev,ino));
            check(guard.check("user","device","now","old",job,"export.copy",1,4,1,true).equals("deny"));
            check(guard.check("user","device","now","now",job.copy().set("guardResource","private-album"),"export.copy",1,4,1,true).equals("deny"));
            Row running=job.copy().set("state",RUN,"guardResource","private-album");
            check(guard.check("user","device","now","old",running,"export.write",1,4,1,true).equals("deny"));
            check(guard.check("user","device","now","now",running,"export.write",1,4,1,true).equals("apply"));
            check(guard.copy("user","device","now","old",job,1,4,target,dev,ino,data,true).equals("deny"));
            check(guard.copy("user","device","now","now",job,1,4,target,dev,ino,data,false).equals("deny"));
            check(guard.copy("user","device","now","now",job.copy().set("guardResource","private-album"),1,4,target,dev,ino,data,true).equals("deny"));
            check(guard.copy("user","device","now","now",job.copy().set("guardResource","dir-"+"a".repeat(43)),1,4,target,dev,ino,data,true).equals("deny"));
            check(guard.copy("user","device","now","now",job.copy().set("sha",""),1,4,target,dev,ino,data,true).equals("deny"));
            check(guard.copy("user","device","now","now",job,1,4,target,dev,ino,new byte[]{1},true).equals("deny"));
            check(count(target)==0);
            AlbumGuard defaultGuard=(u,d,cv,ev,j,act,t,r,c,ok)->"apply";
            check(defaultGuard.copy("user","device","now","now",job,1,4,target,dev,ino,data,true).equals("deny"));
            Desk.UI defaultUi=new Desk.UI(){
                public void later(Runnable b){} public void confirm(String d,Desk.Step y){}
                public void operation(String a,String i){throw new AssertionError("unguarded UI operation");}
                public void silence(){} public void speak(String t){} public void stopCapture(){}
            };
            mustDeny("default UI copy",()->defaultUi.operationAt("另存副本","task",1,4,"now"),target);
            String answer=guard.copy("user","device","now","now",job,1,4,target,dev,ino,data,true);
            check(answer.equals("written"));Path direct=target.resolve("Pawko-00000000-0000-4000-8000-000000000001.html");
            check(Arrays.equals(data,Files.readAllBytes(direct))&&count(target)==1);
            check(guard.copy("user","device","now","now",job,1,4,target,dev,ino,data,true).equals("deny"));
            check(count(target)==1&&Arrays.equals(data,Files.readAllBytes(direct)));
            System.out.println("adapter positive=written count=1 verified=true; old-view, revoked, internal, mismatch, missing-digest, corrupt and duplicate denied; prior preserved");
            Path home=Files.createDirectory(root.resolve("engine"));
            Engine.CopyPermit stalePermit; String id, oldView;
            try(Engine e=new Engine(home,"n05-test",pass(),MAC,true)) {
                id=add(e,ALBUM,true);run(e,12);Row review=get(e,id);
                e.confirmReview(id,review.n("term"),review.n("v"),e.viewId);run(e,2);
                Row done=get(e,id); byte[] original=e.result(id); oldView=e.viewId;
                Path good=Files.createDirectory(root.resolve("engine-good"));
                Engine.CopyRequest req=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
                Engine.CopyPermit permit=e.bindCopy(req,good);e.saveCopy(permit);
                Path file=good.resolve("Pawko-"+id+".html");
                check(count(good)==1&&Arrays.equals(original,Files.readAllBytes(file))&&writes(e,id)==1);
                mustDeny("engine duplicate token",()->e.saveCopy(permit),good);
                mustDeny("engine legacy entry",()->e.saveCopy(id,good),good);
                mustDeny("engine old view",()->e.beginCopy(id,done.n("term"),done.n("v"),"old-view"),good);
                mustDeny("engine old version",()->e.beginCopy(id,done.n("term"),done.n("v")-1,e.viewId),good);
                Path replacement=Files.createDirectory(root.resolve("replacement"));
                req=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
                Engine.CopyPermit replaced=e.bindCopy(req,replacement);
                Path moved=root.resolve("moved");Files.move(replacement,moved);Files.createDirectory(replacement);
                mustDeny("engine directory replaced",()->e.saveCopy(replaced),replacement,moved);
                Path revoked=Files.createDirectory(root.resolve("revoked"));
                req=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
                Engine.CopyPermit blocked=e.bindCopy(req,revoked);e.configure("mode","禁止");
                mustDeny("engine revoked",()->e.saveCopy(blocked),revoked);
                e.configure("mode","仅指令");
                Path version=Files.createDirectory(root.resolve("version"));
                Engine.CopyRequest selecting=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
                Method jobMethod=Engine.class.getDeclaredMethod("job",String.class);jobMethod.setAccessible(true);
                Row actual=(Row)jobMethod.invoke(e,id);actual.set("v",done.n("v")+1);
                mustDeny("engine version changed while selecting",()->e.bindCopy(selecting,version),version);
                actual.set("v",done.n("v"));
                Path cancel=Files.createDirectory(root.resolve("cancel"));
                Engine.CopyRequest cancelled=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);e.cancelCopy(cancelled);
                mustDeny("engine cancelled",()->e.bindCopy(cancelled,cancel),cancel);
                String pending=add(e,ALBUM,true);run(e,12);Row pendingReview=get(e,pending);
                e.confirmReview(pending,pendingReview.n("term"),pendingReview.n("v"),e.viewId);
                e.tick(pending,true);Row uncertain=get(e,pending);
                check(uncertain.is("state",CHECK)&&writes(e,pending)==1);
                Path unchecked=Files.createDirectory(root.resolve("unchecked"));
                mustDeny("engine unverified receipt",()->e.beginCopy(pending,uncertain.n("term"),uncertain.n("v"),e.viewId),unchecked);
                System.out.println("engine unverified prior_internal_writes="+writes(e,pending));
                Path stale=Files.createDirectory(root.resolve("stale"));
                Engine.CopyRequest old=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
                stalePermit=e.bindCopy(old,stale);
                check(Arrays.equals(original,Files.readAllBytes(file)));
                System.out.println("engine legal copy one file, bytes match, existing file unchanged");
            }
            Engine.CopyRequest oldSelection;
            try(Engine e=new Engine(home,"n05-test",pass(),MAC,false)) {
                check(!e.viewId.equals(oldView));Path stale=root.resolve("stale");
                mustDeny("engine session restarted",()->e.saveCopy(stalePermit),stale);
                Row done=get(e,id);oldSelection=e.beginCopy(id,done.n("term"),done.n("v"),e.viewId);
            }
            try(Engine e=new Engine(home,"n05-test",pass(),MAC,false)) {
                Path stale=root.resolve("stale");
                mustDeny("engine session changed while selecting",()->e.bindCopy(oldSelection,stale),stale);
            }
            System.out.println("N05-71 independent PASS; filesystem permission changes not exercised");
        } finally {
            try(java.util.stream.Stream<Path> paths=Files.walk(root)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator) Files.delete(p);
            }
        }
    }
}
