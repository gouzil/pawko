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
            String id,oldView;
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
                Path copy=Files.createDirectory(dir.resolve("copy"));
                mac.saveCopy(id,copy);
                check(java.util.Arrays.equals(Files.readAllBytes(copy.resolve("Pawko-"+id+".html")),mac.result(id)));
                denied(()->mac.saveCopy(id,copy));
                Path blocked=Files.createDirectory(dir.resolve("blocked"));
                mac.configure("mode","禁止");denied(()->mac.saveCopy(id,blocked));
                check(!Files.exists(blocked.resolve("Pawko-"+id+".html")));
                mac.configure("mode","仅指令");
                String revoked=add(mac,ALBUM,true);run(mac,12);
                Row pending=get(mac,revoked);
                mac.confirmReview(revoked,pending.n("term"),pending.n("v"),mac.viewId);
                Thread writer;
                synchronized(mac){
                    writer=new Thread(()->{try{mac.tick(revoked);}catch(Exception e){throw new RuntimeException(e);}});
                    writer.start();
                    mac.control(revoked,"撤权");
                }
                writer.join();
                check(writes(mac,revoked)==0&&get(mac,revoked).is("state",AUTH));
                denied(()->mac.confirmReview(revoked,pending.n("term"),pending.n("v"),mac.viewId));
            }
            try(Engine mac=new Engine(dir,"alpha",pass(),MAC,false)){
                Row done=get(mac,id);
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
