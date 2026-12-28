package pawko;

import java.nio.file.*;
import java.util.*;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Isolated persisted-version, revocation and write-boundary checks. */
public final class AlbumGuardTest {
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("pawko-album-guard-");
        try {
            String id,oldView;Engine.CopyPermit oldSessionPermit;
            try(Engine mac=new Engine(dir,"alpha",pass(),MAC,true);Engine phone=new Engine(dir,"phone",pass(),PHONE,true)){
                String key=Row.b64(Vault.random(32));mac.pair(phone.me,"phone",key);phone.pair(mac.me,"mac",key);
                id=add(mac,ALBUM,true);run(mac,12);
                Row review=get(mac,id);long term=review.n("term"),revision=review.n("v");oldView=mac.viewId;
                mac.chooseCover(id,2,term,revision,oldView);
                denied(()->mac.confirmReview(id,term,revision,oldView));
                Row selected=get(mac,id);long selectedRevision=selected.n("v");
                denied(()->mac.confirmReview(id,term,selectedRevision,"old-session"));
                denied(()->mac.confirmReview(id,term+1,selectedRevision,oldView));
                mac.confirmReview(id,term,selectedRevision,oldView);
                mac.confirmReview(id,term,selectedRevision,oldView);
                send(mac,phone);
                check(get(phone,id).is("reviewConfirmed","yes"));
                run(mac,2);
                check(get(mac,id).is("state",DONE)&&writes(mac,id)==1);
                Row fake=get(mac,id).copy().set("guardResource","private-album");
                AlbumGuard direct=new AlbumGuardImpl();
                check(direct.check(mac.user,mac.me,mac.viewId,mac.viewId,fake,"export.copy",fake.n("term"),fake.n("v"),1,true).equals("deny"));
                fake.set("guardResource","dir-"+"a".repeat(43));
                check(direct.check(mac.user,mac.me,mac.viewId,mac.viewId,fake,"export.copy",fake.n("term"),fake.n("v"),1,true).equals("deny"));
                fake.set("state",RUN,"guardResource","private-album");
                check(direct.check(mac.user,mac.me,mac.viewId,"old-session",fake,"export.write",fake.n("term"),fake.n("v"),1,true).equals("deny"));
                Path copy=Files.createDirectory(dir.resolve("copy"));
                Row done=get(mac,id);
                denied(()->mac.beginCopy(id,done.n("term"),done.n("v")-1,mac.viewId));
                denied(()->mac.beginCopy(id,done.n("term"),done.n("v"),"old-session"));
                Engine.CopyRequest copyRequest=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit copyPermit=mac.bindCopy(copyRequest,copy);mac.saveCopy(copyPermit);
                byte[] saved=Files.readAllBytes(copy.resolve("Pawko-"+id+".html"));
                check(java.util.Arrays.equals(saved,mac.result(id)));
                denied(()->mac.saveCopy(copyPermit));denied(()->mac.saveCopy(id,copy));
                Engine.CopyRequest repeat=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit existing=mac.bindCopy(repeat,copy);denied(()->mac.saveCopy(existing));
                check(java.util.Arrays.equals(saved,Files.readAllBytes(copy.resolve("Pawko-"+id+".html"))));
                Path cancelled=Files.createDirectory(dir.resolve("cancelled"));
                Engine.CopyRequest cancel=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                mac.cancelCopy(cancel);denied(()->mac.bindCopy(cancel,cancelled));
                Path first=Files.createDirectory(dir.resolve("first")),second=Files.createDirectory(dir.resolve("second"));
                long device=((Number)Files.getAttribute(second,"unix:dev",LinkOption.NOFOLLOW_LINKS)).longValue();
                long inode=((Number)Files.getAttribute(second,"unix:ino",LinkOption.NOFOLLOW_LINKS)).longValue();
                Row forged=get(mac,id).copy().set("guardResource","dir-"+"a".repeat(43));
                check(direct.copy(mac.user,mac.me,mac.viewId,mac.viewId,forged,done.n("term"),done.n("v"),second,device,inode,mac.result(id),true).equals("deny"));
                check(!Files.exists(second.resolve("Pawko-"+id+".html")));
                String resource="dir-"+Vault.hash((second.toRealPath().toString()+"\0"+Long.toUnsignedString(device)+"\0"+Long.toUnsignedString(inode)).getBytes(java.nio.charset.StandardCharsets.UTF_8));
                forged.set("guardResource",resource);
                check(direct.copy(mac.user,mac.me,mac.viewId,mac.viewId,forged,done.n("term"),done.n("v"),second,device,inode,new byte[]{1,2,3},true).equals("deny"));
                check(!Files.exists(second.resolve("Pawko-"+id+".html")));
                Engine.CopyRequest old=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit oldPermit=mac.bindCopy(old,first);
                denied(()->phone.saveCopy(oldPermit));
                Engine.CopyRequest newer=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit newerPermit=mac.bindCopy(newer,second);
                denied(()->mac.saveCopy(oldPermit));mac.cancelCopy(newer);denied(()->mac.saveCopy(newerPermit));
                Path replaced=Files.createDirectory(dir.resolve("replaced"));
                Engine.CopyRequest change=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit changed=mac.bindCopy(change,replaced);
                Path moved=dir.resolve("moved");Files.move(replaced,moved);Files.createDirectory(replaced);
                denied(()->mac.saveCopy(changed));
                check(!Files.exists(replaced.resolve("Pawko-"+id+".html"))&&!Files.exists(moved.resolve("Pawko-"+id+".html")));
                Path blocked=Files.createDirectory(dir.resolve("blocked"));
                Engine.CopyRequest pendingCopy=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit revokedCopy=mac.bindCopy(pendingCopy,blocked);
                mac.configure("mode","禁止");denied(()->mac.saveCopy(revokedCopy));
                check(!Files.exists(blocked.resolve("Pawko-"+id+".html")));
                mac.configure("mode","仅指令");
                Path osDenied=Files.createDirectory(dir.resolve("os-denied"));
                Engine.CopyRequest osRequest=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                Engine.CopyPermit osPermit=mac.bindCopy(osRequest,osDenied);
                Set<java.nio.file.attribute.PosixFilePermission> prior=Files.getPosixFilePermissions(osDenied);
                try{
                    Files.setPosixFilePermissions(osDenied,java.util.Collections.emptySet());
                    if(!Files.isWritable(osDenied))denied(()->mac.saveCopy(osPermit));
                    else throw new AssertionError("test requires a non-root account");
                    check(!Files.exists(osDenied.resolve("Pawko-"+id+".html")));
                }finally{Files.setPosixFilePermissions(osDenied,prior);}
                check(!Files.exists(osDenied.resolve("Pawko-"+id+".html")));
                String unverified=add(mac,ALBUM,true);run(mac,12);
                Row unverifiedReview=get(mac,unverified);
                mac.confirmReview(unverified,unverifiedReview.n("term"),unverifiedReview.n("v"),mac.viewId);
                mac.tick(unverified,true);
                Row uncertain=get(mac,unverified);
                check(uncertain.is("state",CHECK)&&writes(mac,unverified)==1);
                denied(()->mac.beginCopy(unverified,uncertain.n("term"),uncertain.n("v"),mac.viewId));
                String corrupt=add(mac,ALBUM,true);run(mac,12);Row corruptReview=get(mac,corrupt);
                mac.confirmReview(corrupt,corruptReview.n("term"),corruptReview.n("v"),mac.viewId);run(mac,2);
                Path encrypted=mac.vault.path("out_"+corrupt);byte[] altered=Files.readAllBytes(encrypted);altered[altered.length-1]^=1;
                Files.write(encrypted,altered,StandardOpenOption.TRUNCATE_EXISTING);
                Row corruptDone=get(mac,corrupt);
                denied(()->mac.beginCopy(corrupt,corruptDone.n("term"),corruptDone.n("v"),mac.viewId));
                String revoked=add(mac,ALBUM,true);run(mac,12);
                Row pending=get(mac,revoked);
                mac.confirmReview(revoked,pending.n("term"),pending.n("v"),mac.viewId);
                Thread writer;java.util.concurrent.atomic.AtomicReference<Throwable> failure=new java.util.concurrent.atomic.AtomicReference<>();
                synchronized(mac){
                    writer=new Thread(()->{try{mac.tick(revoked);}catch(Exception e){failure.set(e);}});
                    writer.start();
                    mac.control(revoked,"撤权");
                }
                writer.join();check(failure.get()==null);
                check(writes(mac,revoked)==0&&get(mac,revoked).is("state",AUTH));
                denied(()->mac.confirmReview(revoked,pending.n("term"),pending.n("v"),mac.viewId));
                Path staleDir=Files.createDirectory(dir.resolve("stale-session"));
                Engine.CopyRequest oldSession=mac.beginCopy(id,done.n("term"),done.n("v"),mac.viewId);
                oldSessionPermit=mac.bindCopy(oldSession,staleDir);
            }
            try(Engine mac=new Engine(dir,"alpha",pass(),MAC,false)){
                Row done=get(mac,id);
                denied(()->mac.saveCopy(oldSessionPermit));
                denied(()->mac.confirmReview(id,done.n("term"),done.n("v"),oldView));
                mac.confirmReview(id,done.n("term"),done.n("v"),mac.viewId);
                check(writes(mac,id)==1);
            }
            System.out.println("Album guard PASS: stale view/version, revoke before write, duplicate and handoff summary");
        } finally {
            try(java.util.stream.Stream<Path> paths=Files.walk(dir)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator)Files.delete(p);
            }
        }
    }
}
