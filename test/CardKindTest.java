package pawko;

import java.nio.file.*;
import java.util.*;
import static pawko.Engine.*;
import static pawko.Regression.*;
import static pawko.Travel.*;

public final class CardKindTest {
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("pawko-card-kind-");
        try(Engine engine=new Engine(dir,"fixture",pass(),MAC,true);
            Desk desk=new Desk(engine,new Acceptance.TestUi(),text->false)){
            add(engine,ALBUM,true);add(engine,LIST,true);desk.page=1;
            java.util.List<Desk.Card> cards=desk.cards();
            check(cards.stream().filter(c->c.taskKind.equals(ALBUM)).count()==1);
            check(cards.stream().filter(c->c.taskKind.equals(LIST)).count()==1);
            check(desk.new Card("清单","",ALBUM).taskKind.equals(ALBUM));
            check(desk.new Card("相册","",LIST).taskKind.equals(LIST));
            check(desk.new Card("相册","").taskKind.isEmpty());
            check(desk.new Card("清单","","unknown").taskKind.isEmpty());
            System.out.println("Card kind PASS: trusted task type, unknown and non-task cards");
        }finally{
            try(java.util.stream.Stream<Path> paths=Files.walk(dir)){
                for(Path p:(Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator)Files.delete(p);
            }
        }
    }
}
