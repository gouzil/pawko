package pawko;

import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

/** Isolated core regression; does not exercise native windows or hardware. */
public final class DesktopReviewTest {
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("pawko-desktop-review-");
        try {
            String id;
            try(Engine e=new Engine(dir,"test",pass(),MAC,true)) {
                denied(()->new Commands(e,false).input(ALBUM));
                id=add(e,ALBUM,true);
                Commands commands=new Commands(e,false);commands.focus=id;
                denied(()->commands.command("暂停",true));
                check(get(e,id).is("state",RUN));
                try(Engine other=new Engine(dir,"other",pass(),MAC,true)) {
                    denied(()->other.chooseCover(id,2));
                    denied(()->other.confirmReview(id));
                }
                run(e,12);
                check(get(e,id).is("state",REVIEW));
                denied(()->e.chooseCover(id,13));
                e.chooseCover(id,2);
                check(get(e,id).n("cover")==2);
                ExecutorService pool=Executors.newFixedThreadPool(2);
                try {
                    Future<?> a=pool.submit(()->{try{e.confirmReview(id);}catch(Exception ex){throw new RuntimeException(ex);}});
                    Future<?> b=pool.submit(()->{try{e.confirmReview(id);}catch(Exception ex){throw new RuntimeException(ex);}});
                    a.get();b.get();
                } finally { pool.shutdownNow(); }
                denied(()->e.chooseCover(id,1));
                denied(()->e.control(id,"用首图"));
                try { e.control(id,"交接"); throw new AssertionError("confirmed transfer accepted"); }
                catch(java.io.IOException ex) { check(ex.getMessage().contains("已确认导出")); }
                run(e,3);
                check(get(e,id).is("state",DONE)&&writes(e,id)==1);
                String html=new String(e.result(id),UTF_8);
                check(html.contains("封面 · 第 2 张")&&html.indexOf(sample(ALBUM).get(1).s("img"))<html.indexOf(sample(ALBUM).get(0).s("img")));
                e.confirmReview(id);
                check(writes(e,id)==1);
            }
            try(Engine e=new Engine(dir,"test",pass(),MAC,false)) {
                e.confirmReview(id);
                run(e,2);
                check(get(e,id).n("cover")==2&&writes(e,id)==1);
            }
            System.out.println("Desktop review core PASS: concurrent confirmation, cover readback, reopen");
        } finally {
            try(java.util.stream.Stream<Path> paths=Files.walk(dir)) {
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator) Files.delete(p);
            }
        }
    }
}
