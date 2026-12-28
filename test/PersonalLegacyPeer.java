package pawko;

import java.io.*;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import static pawko.Engine.*;

/** Old-protocol test peer. It has no personal-app delivery capability. */
public final class PersonalLegacyPeer {
    private static void waitConnected(Engine engine) throws Exception {
        long deadline=System.nanoTime()+TimeUnit.SECONDS.toNanos(25);
        while(System.nanoTime()<deadline){if(engine.route().equals(LAN))return;Thread.sleep(25);}
        throw new IOException("legacy route unavailable");
    }
    public static void main(String[] args) throws Exception {
        Path dir=Paths.get(args[0]);int port=Integer.parseInt(args[1]);
        BufferedReader in=new BufferedReader(new InputStreamReader(System.in));
        char[] password=("test-"+java.util.UUID.randomUUID()).toCharArray();
        try(Engine engine=new Engine(dir,"synthetic_B",password,PHONE,true);
            Link link=new Link(engine,prompt->true,port)){
            String invite=in.readLine();if(invite==null)throw new IOException("no invitation");
            link.start("127.0.0.1",invite);waitConnected(engine);System.out.println("CONNECTED");System.out.flush();
            if(!"NEXT".equals(in.readLine()))throw new IOException("no command");
            link.close();link.start("127.0.0.1","");waitConnected(engine);System.out.println("RECONNECTED");System.out.flush();
            if(!"STOP".equals(in.readLine()))throw new IOException("no command");
            engine.revoke();link.close();System.out.println("STOPPED");System.out.flush();
        }
    }
}
