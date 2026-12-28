package pawko;

import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import static pawko.Engine.*;
import static pawko.Travel.*;

/** In-process packet replay with real engines, Rust gate and synthetic data only. */
public final class AlbumHandoffReviewTest {
    private static void check(boolean value,String label){if(!value)throw new AssertionError(label);}
    private static Row row(Engine e,String id){return e.rows("job").stream().filter(j->j.is("id",id)).findFirst().orElseThrow();}
    private static long writes(Engine e,String id){return e.rows("audit").stream().filter(j->j.is("id",id)&&j.is("action","本机写入一次")).count();}
    private static void send(Engine a,Engine b) throws Exception {b.receive(a.me,LAN,a.send(b.me,LAN));}
    private static void ticks(Engine e,int count) throws Exception {for(int i=0;i<count;i++)e.stepAll();}
    private static void denied(RunnableWithError action) throws Exception {try{action.run();throw new AssertionError("expected refusal");}catch(java.io.IOException expected){}}
    interface RunnableWithError {void run() throws Exception;}
    private static void transfer(Engine from,Engine to,String id) throws Exception {
        Row source=row(from,id);
        denied(()->from.controlAt(id,"交接",source.n("term"),source.n("v")+1,from.viewId));
        from.controlAt(id,"交接",source.n("term"),source.n("v"),from.viewId);send(from,to);
        Row offer=row(to,id);
        denied(()->to.controlAt(id,"请求交接",offer.n("term"),offer.n("v")+1,to.viewId));
        denied(()->to.acceptAt(id,offer.n("term"),offer.n("v")+1,to.viewId));
        denied(()->to.acceptAt(id,offer.n("term"),offer.n("v"),"stale-view"));
        to.acceptAt(id,offer.n("term"),offer.n("v"),to.viewId);
        send(to,from);send(from,to);send(to,from);
        List<Row> grant=from.send(to.me,LAN);to.receive(from.me,LAN,grant);to.receive(from.me,LAN,grant);send(to,from);
        check(row(to,id).is("exec",to.me),"transfer not accepted");
    }
    private static void review(boolean reverse,boolean choose,boolean cancel) throws Exception {
        Path dir=Files.createTempDirectory("pawko-review-handoff-");
        String first=reverse?PHONE:MAC,second=reverse?MAC:PHONE;
        try(Engine from=new Engine(dir,"source",Regression.pass(),first,true)){
            Engine to=new Engine(dir,"target",Regression.pass(),second,true);
            try {
                String key=Row.b64(Vault.random(32));from.pair(to.me,"target",key);to.pair(from.me,"source",key);send(from,to);send(to,from);
                String id=from.start(ALBUM,sample(ALBUM),true,false,"");ticks(from,12);
                check(row(from,id).is("state",REVIEW),"source review");if(choose)from.chooseCover(id,2);
                transfer(from,to,id);
                ticks(to,3);
                check(row(to,id).is("state",REVIEW),"handoff must preserve pending review; state="+row(to,id).s("state")+" sourceWrites="+writes(from,id)+" targetWrites="+writes(to,id));
                check(writes(from,id)==0&&writes(to,id)==0,"no write before confirmation");
                check(row(to,id).n("cover")== (choose?2:1),"cover preserved");
                to.close();to=new Engine(dir,"target",Regression.pass(),second,false);
                check(row(to,id).is("state",REVIEW)&&writes(to,id)==0,"reopen preserves review");
                to.control(id,"撤权");to.close();to=new Engine(dir,"target",Regression.pass(),second,false);
                check(row(to,id).is("state",AUTH)&&writes(to,id)==0,"reopen preserves revoked state");
                to.control(id,"补授权");to.control(id,"继续");ticks(to,2);
                check(row(to,id).is("state",REVIEW)&&writes(to,id)==0,"reauthorization must restore review");
                check(row(to,id).n("cover")== (choose?2:1),"reauthorization preserves cover");
                if(cancel){to.control(id,"取消");ticks(to,2);check(row(to,id).is("state",CANCEL)&&writes(to,id)==0&&writes(from,id)==0,"review cancellation does not write");return;}
                Row review=row(to,id);to.confirmReview(id,review.n("term"),review.n("v"),to.viewId);
                to.confirmReview(id,review.n("term"),review.n("v"),to.viewId);ticks(to,3);
                check(row(to,id).is("state",DONE)&&writes(to,id)==1&&writes(from,id)==0,"confirm once");
                check(new String(to.result(id),StandardCharsets.UTF_8).contains("封面 · 第 "+(choose?2:1)+" 张"),"readback");
            }finally{to.close();}
        }
    }
    private static void auto(boolean incomplete) throws Exception {
        Path dir=Files.createTempDirectory("pawko-auto-handoff-");
        try(Engine from=new Engine(dir,"source",Regression.pass(),MAC,true);Engine to=new Engine(dir,"target",Regression.pass(),PHONE,true)){
            String key=Row.b64(Vault.random(32));from.pair(to.me,"target",key);to.pair(from.me,"source",key);send(from,to);send(to,from);
            String id=from.start(ALBUM,sample(ALBUM),false,false,"");ticks(from,incomplete?3:12);transfer(from,to,id);ticks(to,16);
            check(row(to,id).is("state",DONE)&&writes(to,id)==1&&writes(from,id)==0,"automatic handoff unchanged");
        }
    }
    private static void incompleteReview() throws Exception {
        Path dir=Files.createTempDirectory("pawko-incomplete-review-");
        try(Engine from=new Engine(dir,"source",Regression.pass(),MAC,true);Engine to=new Engine(dir,"target",Regression.pass(),PHONE,true)){
            String key=Row.b64(Vault.random(32));from.pair(to.me,"target",key);to.pair(from.me,"source",key);send(from,to);send(to,from);
            String id=from.start(ALBUM,sample(ALBUM),true,false,"");ticks(from,3);transfer(from,to,id);ticks(to,16);
            check(row(to,id).is("state",REVIEW)&&writes(to,id)==0&&writes(from,id)==0,"incomplete review must wait");
            to.control(id,"取消");ticks(to,2);check(row(to,id).is("state",CANCEL)&&writes(to,id)==0,"cancel does not write");
        }
    }
    private static void rejectAndConfirmed() throws Exception {
        Path dir=Files.createTempDirectory("pawko-handoff-denied-");
        try(Engine from=new Engine(dir,"source",Regression.pass(),MAC,true);Engine to=new Engine(dir,"target",Regression.pass(),PHONE,true)){
            String key=Row.b64(Vault.random(32));from.pair(to.me,"target",key);to.pair(from.me,"source",key);send(from,to);send(to,from);
            String id=from.start(ALBUM,sample(ALBUM),true,false,"");ticks(from,12);from.control(id,"交接");send(from,to);
            to.configure("mode","禁止");denied(()->to.accept(id));ticks(from,2);ticks(to,2);check(writes(from,id)==0&&writes(to,id)==0,"denied handoff no write");
            String confirmed=from.start(ALBUM,sample(ALBUM),true,false,"");ticks(from,12);from.confirmReview(confirmed);denied(()->from.control(confirmed,"交接"));
        }
    }
    private static void run(String label,RunnableWithError test) throws Exception {test.run();System.out.println(label+" PASS");}
    public static void main(String[] args) throws Exception {
        run("Mac to Android review and second cover",()->review(false,true,false));
        run("Android to Mac review and second cover",()->review(true,true,false));
        run("Unchanged first cover",()->review(false,false,false));
        run("Cancel pending review",()->review(false,true,true));
        run("Incomplete review",AlbumHandoffReviewTest::incompleteReview);
        run("Automatic task at end",()->auto(false));
        run("Automatic task before end",()->auto(true));
        run("Refused authorization and confirmed source",AlbumHandoffReviewTest::rejectAndConfirmed);
        System.out.println("Album handoff review PASS: directions, reauthorization, reopen, refusal, duplicate and automatic mode");
    }
}
