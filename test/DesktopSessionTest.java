package pawko;

import java.nio.file.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

public final class DesktopSessionTest {
    public static void main(String[] args) throws Exception {
        if(!ConversationPolicy.allows(0,true)||!ConversationPolicy.allows(1,true)||
           !ConversationPolicy.allows(2,false)||ConversationPolicy.allows(2,true))throw new AssertionError("Rust routing rule");
        if(!Pawko.voiceToggleMatches(true,false,"mute")||Pawko.voiceToggleMatches(true,true,"mute")||
           !Pawko.voiceToggleMatches(true,true,"resume")||Pawko.voiceToggleMatches(false,true,"resume"))
            throw new AssertionError("stale voice intent");
        Path dir=Files.createTempDirectory("pawko-session-test-");
        try {
            String task;
            try(Engine a=new Engine(dir,"alpha",pass(),MAC,true);Engine b=new Engine(dir,"beta",pass(),MAC,true)){
                task=add(a,ALBUM,true);
                String list=add(a,LIST,true);
                Commands voice=new Commands(a,false);voice.focus=task;
                denied(()->voice.command("暂停",true));
                denied(()->voice.command("暂停访谈转写",true));
                check(get(a,task).is("state",RUN)&&get(a,list).is("state",RUN));
                denied(()->b.coverImage(task));
                a.saveDraft("","main secret draft");a.saveDraft(task,"task secret draft");
                a.appendConversation("","original secret request");a.taskOrigin(task,"original secret request");
                denied(()->b.saveDraft(task,"wrong identity"));
                check(b.conversations().isEmpty());
                check(!new String(Files.readAllBytes(a.vault.path("state")),UTF_8).contains("secret"));
                a.pair(Row.id(),"other",Row.b64(Vault.random(32)));a.revoke();
                check(a.conversations().size()==4);
            }
            try(Engine a=new Engine(dir,"alpha",pass(),MAC,false);Engine b=new Engine(dir,"beta",pass(),MAC,false)){
                List<Row> rows=a.conversations();
                check(rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id","")&&r.is("text","main secret draft")));
                check(rows.stream().anyMatch(r->r.is("t","draft")&&r.is("id",task)&&r.is("text","task secret draft")));
                check(rows.stream().anyMatch(r->r.is("t","chat")&&r.is("text","original secret request")));
                check(rows.stream().anyMatch(r->r.is("t","origin")&&r.is("id",task)&&r.is("text","original secret request")));
                check(b.conversations().isEmpty());
            }
            System.out.println("Desktop session PASS: encrypted drafts and history survive reopen and remain identity scoped");
        } finally {
            try(java.util.stream.Stream<Path> paths=Files.walk(dir)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator)Files.delete(p);
            }
        }
    }
}
