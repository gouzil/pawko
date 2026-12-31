package pawko;

import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.util.Comparator;
import java.util.concurrent.*;
import static pawko.Engine.*;

/** Local, synthetic paired-device/session probe. No personal input is sent. */
public final class PersonalLinkProbe {
    private static Link.PairedSession waitFor(Link link,Link.PairedSession prior) throws Exception {
        long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(25);
        while(System.nanoTime()<until){
            Link.PairedSession session=link.pairedSession();
            if(session!=null && session!=prior && link.currentPairedSession(session)) return session;
            Thread.sleep(25);
        }
        throw new IOException("paired session unavailable");
    }
    private static void worker(String side,Path dir,int port) throws Exception {
        boolean mac=side.equals("A");String user=mac?"synthetic_A":"synthetic_B";
        char[] password=("test-"+java.util.UUID.randomUUID()).toCharArray();
        BufferedReader input=new BufferedReader(new InputStreamReader(System.in));
        try(Engine engine=new Engine(dir,user,password,mac?MAC:PHONE,true);
            Link link=new Link(engine,prompt->true,port)){
            if(mac){String invite=link.start("127.0.0.1","");System.out.println("INVITE "+invite);System.out.flush();}
            else {String invite=input.readLine();if(invite==null)throw new IOException("missing invitation");link.start("127.0.0.1",invite);}
            Link.PairedSession old=waitFor(link,null);
            if(!engine.paired(old.peerDevice))throw new IOException("peer not paired");
            PersonalConsent consent=new PersonalConsent(link);
            final int[] checks={0};
            PersonalReceiveBoundary gate=null; PersonalConsent.Selection inbound=null;
            if(!mac && System.getenv("PAWKO_RECEIVE_PROBE")!=null){
                gate=new PersonalReceiveBoundary(consent,(session,selection)->{
                    Path probeDir=dir.resolve("receive-probe-"+(checks[0]++));
                    Process p=new ProcessBuilder(System.getenv("PAWKO_RECEIVE_PROBE"),probeDir.toString(),System.getenv("PAWKO_TEST_ROOT"),user).redirectError(ProcessBuilder.Redirect.INHERIT).start();
                    try(BufferedWriter out=new BufferedWriter(new OutputStreamWriter(p.getOutputStream()))){
                        out.write(String.join("\t","CHECK",user,session.localDevice,session.peerDevice,selection.app,Long.toString(selection.build),Long.toString(selection.sequence),selection.packageDigest,selection.inputsDigest));out.newLine();
                    }
                    String status;try(BufferedReader in=new BufferedReader(new InputStreamReader(p.getInputStream()))){status=in.readLine();}
                    try {if(!p.waitFor(20,TimeUnit.SECONDS)||p.exitValue()!=0||!"DENIED writes=0".equals(status))throw new IOException("shared refusal failed");}
                    catch(InterruptedException e){Thread.currentThread().interrupt();throw new IOException(e);}
                });
                inbound=new PersonalConsent.Selection(PersonalConsent.Direction.RECEIVE,user,"com.example.test",1,1,old.localDevice,"a".repeat(64),"b".repeat(64));
                if(gate.inspect(old,inbound)!=PersonalReceiveBoundary.Result.LOCAL_DENIED || checks[0]!=0)throw new IOException("unselected receive reached shared check");
                PersonalConsent.Selection otherIdentity=new PersonalConsent.Selection(PersonalConsent.Direction.RECEIVE,"other_user","com.example.test",1,1,old.localDevice,"a".repeat(64),"b".repeat(64));
                if(consent.choose(old,otherIdentity,true)||gate.inspect(old,otherIdentity)!=PersonalReceiveBoundary.Result.LOCAL_DENIED||checks[0]!=0)throw new IOException("wrong identity reached shared check");
                if(!consent.choose(old,inbound,true)||gate.inspect(old,inbound)!=PersonalReceiveBoundary.Result.SHARED_DENIED||checks[0]!=1)throw new IOException("shared receive failed closed");
                consent.clear();
            }
            PersonalConsent.Selection choice=new PersonalConsent.Selection(user,"com.example.test",1,1,old.peerDevice,"a".repeat(64),"b".repeat(64));
            PersonalConsent.Selection wrongOwner=new PersonalConsent.Selection("other_user","com.example.test",1,1,old.peerDevice,"a".repeat(64),"b".repeat(64));
            PersonalConsent.Selection wrongTarget=new PersonalConsent.Selection(user,"com.example.test",1,1,"00000000-0000-0000-0000-000000000000","a".repeat(64),"b".repeat(64));
            if(consent.locallyApproved(old,choice)||consent.choose(old,choice,false)||consent.choose(old,wrongOwner,true)||consent.choose(old,wrongTarget,true)||!consent.choose(old,choice,true)||!consent.locallyApproved(old,choice))throw new IOException("local selection failed");
            PersonalConsent.Selection changed=new PersonalConsent.Selection(user,"com.example.test",1,1,old.peerDevice,"a".repeat(64),"c".repeat(64));
            if(consent.locallyApproved(old,changed))throw new IOException("changed selection accepted");
            System.out.println("CONNECTED");System.out.flush();
            if(!"NEXT".equals(input.readLine()))throw new IOException("missing command");
            if(!mac){link.close();if(link.currentPairedSession(old))throw new IOException("closed session retained");link.start("127.0.0.1","");}
            Link.PairedSession fresh=waitFor(link,old);
            if(link.currentPairedSession(old)||consent.locallyApproved(old,choice)||consent.locallyApproved(fresh,choice))throw new IOException("old session or approval retained");
            if(gate!=null){
                if(gate.inspect(old,inbound)!=PersonalReceiveBoundary.Result.LOCAL_DENIED||gate.inspect(fresh,inbound)!=PersonalReceiveBoundary.Result.LOCAL_DENIED||checks[0]!=1)throw new IOException("stale receive reached shared check");
                inbound=new PersonalConsent.Selection(PersonalConsent.Direction.RECEIVE,user,"com.example.test",1,1,fresh.localDevice,"a".repeat(64),"b".repeat(64));
                if(!consent.choose(fresh,inbound,true)||gate.inspect(fresh,inbound)!=PersonalReceiveBoundary.Result.SHARED_DENIED||checks[0]!=2)throw new IOException("fresh receive failed closed");
            }
            System.out.println("RECONNECTED");System.out.flush();
            if(!"STOP".equals(input.readLine()))throw new IOException("missing command");
            if(gate!=null && !consent.choose(fresh,inbound,true))throw new IOException("fresh inbound selection failed");
            if(gate==null && !consent.choose(fresh,choice,true))throw new IOException("fresh selection failed");
            engine.revoke();
            if(link.currentPairedSession(fresh)||consent.locallyApproved(fresh,choice))throw new IOException("revoked session retained");
            if(gate!=null && (gate.inspect(fresh,inbound)!=PersonalReceiveBoundary.Result.LOCAL_DENIED || checks[0]!=2))throw new IOException("revoked receive reached shared check");
            link.close();if(link.currentPairedSession(fresh))throw new IOException("session survived close");
            System.out.println("STOPPED");System.out.flush();
        }
    }
    private static String line(ExecutorService executor,BufferedReader reader) throws Exception {
        Future<String> future=executor.submit(reader::readLine);
        String value=future.get(30,TimeUnit.SECONDS);if(value==null)throw new IOException("worker exited");return value;
    }
    private static void send(BufferedWriter out,String value) throws IOException {out.write(value);out.newLine();out.flush();}
    public static void main(String[] args) throws Exception {
        if(args.length==4 && args[0].equals("worker")){worker(args[1],Paths.get(args[2]),Integer.parseInt(args[3]));return;}
        Path base=Files.createTempDirectory("pawko-paired-session-");int port;
        do {try(ServerSocket s=new ServerSocket(0,1,InetAddress.getByName("127.0.0.1"))){port=s.getLocalPort();}}while(port==42615 || port==42616);
        String java=Paths.get(System.getProperty("java.home"),"bin","java").toString();String cp=System.getProperty("java.class.path");
        ExecutorService executor=Executors.newCachedThreadPool();Process a=null,b=null;
        try{
            a=new ProcessBuilder(java,"-cp",cp,"pawko.PersonalLinkProbe","worker","A",base.resolve("A").toString(),String.valueOf(port)).redirectError(ProcessBuilder.Redirect.INHERIT).start();
            BufferedReader ai=new BufferedReader(new InputStreamReader(a.getInputStream()));BufferedWriter ao=new BufferedWriter(new OutputStreamWriter(a.getOutputStream()));
            String invited=line(executor,ai);if(!invited.startsWith("INVITE "))throw new IOException("no test invitation");
            if(args.length==1)
                b=new ProcessBuilder(java,"-cp",args[0],"pawko.PersonalLegacyPeer",base.resolve("B").toString(),String.valueOf(port)).redirectError(ProcessBuilder.Redirect.INHERIT).start();
            else
                b=new ProcessBuilder(java,"-cp",cp,"pawko.PersonalLinkProbe","worker","B",base.resolve("B").toString(),String.valueOf(port)).redirectError(ProcessBuilder.Redirect.INHERIT).start();
            BufferedReader bi=new BufferedReader(new InputStreamReader(b.getInputStream()));BufferedWriter bo=new BufferedWriter(new OutputStreamWriter(b.getOutputStream()));
            send(bo,invited.substring(7));
            if(!"CONNECTED".equals(line(executor,ai)) || !"CONNECTED".equals(line(executor,bi)))throw new IOException("pairing failed");
            send(ao,"NEXT");send(bo,"NEXT");
            if(!"RECONNECTED".equals(line(executor,ai)) || !"RECONNECTED".equals(line(executor,bi)))throw new IOException("reconnect failed");
            send(ao,"STOP");send(bo,"STOP");
            if(!"STOPPED".equals(line(executor,ai)) || !"STOPPED".equals(line(executor,bi)))throw new IOException("close failed");
            if(!a.waitFor(10,TimeUnit.SECONDS)||!b.waitFor(10,TimeUnit.SECONDS)||a.exitValue()!=0||b.exitValue()!=0)throw new IOException("worker failure");
            System.out.println("Two isolated JVMs paired over loopback; "+(args.length==1?"legacy peer; ":"distinct synthetic local users; ")+"old session and local selection rejected after reconnect; no personal payload sent.");
        } finally {
            if(a!=null && a.isAlive()){a.destroyForcibly();a.waitFor(10,TimeUnit.SECONDS);}
            if(b!=null && b.isAlive()){b.destroyForcibly();b.waitFor(10,TimeUnit.SECONDS);}
            executor.shutdownNow();
            try(java.util.stream.Stream<Path> files=Files.walk(base)){files.sorted(Comparator.reverseOrder()).forEach(p->{try{Files.deleteIfExists(p);}catch(IOException ignored){}});}
        }
    }
}
