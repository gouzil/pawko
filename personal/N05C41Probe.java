package pawko;

import java.io.IOException;
import java.nio.file.*;
import java.util.*;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Observes c41's adapter and Engine using synthetic data and a disposable tree. */
public final class N05C41Probe {
    static int unexpected;
    static void adapter(Path base, String label, String action, String targetResource,
                        String expectedView, boolean allowed, String state, String digest,
                        boolean shouldApply) throws Exception {
        Row job = new Row("id", "test-task", "exec", "device", "state", state, "term", 1,
                          "v", 4, "cover", 1, "count", 3, "sha", digest,
                          "reviewConfirmed", "yes", "guardResource", targetResource);
        String decision = new AlbumGuardImpl().check("test-user", "device", "current-view", expectedView,
                                                      job, action, 1, 4, 1, allowed);
        Path folder = Files.createDirectory(base.resolve(label));
        Path file = folder.resolve("synthetic.txt");
        if (decision.equals("apply")) Files.write(file, new byte[]{1,2,3}, StandardOpenOption.CREATE_NEW);
        boolean wrote = Files.exists(file);
        System.out.println("adapter " + label + " decision=" + decision + " new_files=" + (wrote ? 1 : 0)
                           + " expected_apply=" + shouldApply);
        if (wrote != shouldApply) unexpected++;
    }
    static long count(Path dir) throws IOException {
        try (java.util.stream.Stream<Path> entries = Files.list(dir)) { return entries.count(); }
    }
    public static void main(String[] args) throws Exception {
        Path root=Files.createTempDirectory("pawko-n05-c41-");
        try {
            adapter(root,"copy-positive","export.copy","dir-good","current-view",true,DONE,"digest",true);
            adapter(root,"copy-revoked","export.copy","dir-good","current-view",false,DONE,"digest",false);
            adapter(root,"copy-old-view","export.copy","dir-good","old-view",true,DONE,"digest",false);
            adapter(root,"copy-private","export.copy","private-album","current-view",true,DONE,"digest",false);
            adapter(root,"copy-mismatch-host-denied","export.copy","dir-other","current-view",false,DONE,"digest",false);
            adapter(root,"copy-mismatch-host-allows","export.copy","dir-other","current-view",true,DONE,"digest",false);
            adapter(root,"copy-no-receipt","export.copy","dir-good","current-view",true,DONE,"",false);
            adapter(root,"write-positive","export.write","private-album","current-view",true,RUN,"",true);
            adapter(root,"write-revoked","export.write","private-album","current-view",false,RUN,"",false);
            adapter(root,"write-old-view","export.write","private-album","old-view",true,RUN,"",false);
            Path home=Files.createDirectory(root.resolve("engine"));
            try(Engine engine=new Engine(home,"n05-test",pass(),MAC,true)) {
                String id=add(engine,ALBUM,true); run(engine,12);
                Row before=get(engine,id);
                engine.confirmReview(id,before.n("term"),before.n("v"),engine.viewId);
                run(engine,2);
                check(get(engine,id).is("state",DONE)&&writes(engine,id)==1);
                byte[] original=engine.result(id);
                Path correct=Files.createDirectory(root.resolve("engine-positive"));
                engine.saveCopy(id,correct);
                Path file=correct.resolve("Pawko-"+id+".html");
                check(Arrays.equals(original,Files.readAllBytes(file)));
                System.out.println("engine copy-positive new_files=1 content_matches=true internal_writes="+writes(engine,id));
                Path denied=Files.createDirectory(root.resolve("engine-revoked"));
                engine.configure("mode","禁止");
                try { engine.saveCopy(id,denied); throw new AssertionError("expected denied"); }
                catch(IOException e) { System.out.println("engine copy-revoked reason="+e.getMessage()+" new_files="+count(denied)); }
                engine.configure("mode","仅指令");
                String pending=add(engine,ALBUM,true); run(engine,12);
                Row review=get(engine,pending);
                engine.confirmReview(pending,review.n("term"),review.n("v"),engine.viewId);
                engine.tick(pending,true);
                check(get(engine,pending).is("state",CHECK)&&writes(engine,pending)==1);
                Path unchecked=Files.createDirectory(root.resolve("engine-unverified"));
                try { engine.saveCopy(pending,unchecked); throw new AssertionError("expected unverified rejection"); }
                catch(IOException e) { System.out.println("engine copy-unverified reason="+e.getMessage()+" new_files="+count(unchecked)+" prior_internal_writes="+writes(engine,pending)); }
                Path encrypted=engine.vault.path("out_"+id);
                byte[] altered=Files.readAllBytes(encrypted); altered[altered.length-1]^=1;
                Files.write(encrypted,altered,StandardOpenOption.TRUNCATE_EXISTING);
                Path bad=Files.createDirectory(root.resolve("engine-bad-digest"));
                try { engine.saveCopy(id,bad); throw new AssertionError("expected digest rejection"); }
                catch(IOException e) { System.out.println("engine copy-bad-digest reason="+e.getMessage()+" new_files="+count(bad)); }
                check(Arrays.equals(original,Files.readAllBytes(file)));
                System.out.println("engine prior-copy-preserved=true old-view-copy-api=unavailable internal-resource-copy-api=unavailable");
            }
            System.out.println("unexpected_adapter_cases="+unexpected);
            if(unexpected!=0) throw new AssertionError("shared adapter did not reject expected boundary cases");
        } finally {
            try(java.util.stream.Stream<Path> paths=Files.walk(root)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator) Files.delete(p);
            }
        }
    }
}
