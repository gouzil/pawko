package pawko;

import javax.net.ssl.*;
import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Bounded, non-persistent TLS rendezvous. No endpoint keys or message decoder. */
public final class Relay implements Closeable {
    private final SSLServerSocket server;
    private final byte[] token;
    private final Map<String,Socket> waiting=new HashMap<>();
    private final Semaphore capacity=new Semaphore(64);
    private final Set<Socket> clients=ConcurrentHashMap.newKeySet();
    Relay(SSLContext tls,InetAddress bind,int port,String secret) throws IOException {
        if(!secret.matches("[A-Za-z0-9_-]{24,128}")) throw new IOException("配置独立接入令牌，至少 24 位");
        token=secret.getBytes(UTF_8);
        server=(SSLServerSocket)tls.getServerSocketFactory().createServerSocket(port,32,bind);
        server.setEnabledProtocols(new String[]{"TLSv1.3"});
    }
    int port(){return server.getLocalPort();}
    void serve() throws IOException {
        while(!server.isClosed()){
            Socket s=server.accept();
            if(!capacity.tryAcquire()){s.close();continue;}
            clients.add(s);
            if(server.isClosed()){clients.remove(s);s.close();capacity.release();break;}
            Thread t=new Thread(()->{
                try(Socket client=s){ join(client); }
                catch(Exception ignored){} finally{clients.remove(s);capacity.release();}
            });
            t.setDaemon(true);t.start();
        }
    }
    private void join(Socket s) throws Exception {
        s.setSoTimeout(5000);
        DataInputStream input=new DataInputStream(s.getInputStream());
        if(!MessageDigest.isEqual(token,input.readUTF().getBytes(UTF_8))) return;
        String room=input.readUTF();
        if(!room.matches("[A-Za-z0-9_-]{43}")) return;
        boolean host=input.readBoolean();
        Socket other;
        synchronized(waiting){
            String key=room+host;
            other=waiting.remove(room+!host);
            if(other==null){
                if(waiting.putIfAbsent(key,s)!=null) return;
                long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(9);
                try {
                    while(waiting.get(key)==s&&System.nanoTime()<end) waiting.wait(250);
                    if(waiting.get(key)==s) return;
                } finally {waiting.remove(key,s);}
                other=mates.remove(s);
            } else { mates.put(other,s);waiting.notifyAll(); }
        }
        if(other==null) return;
        try(Socket peer=other){
            s.setSoTimeout(15000);
            s.setTcpNoDelay(true);
            synchronized(s){
                s.getOutputStream().write(1);s.getOutputStream().flush();
                ready.add(s);s.notifyAll();
            }
            synchronized(peer){
                while(!ready.contains(peer)&&!peer.isClosed()) peer.wait(100);
            }
            byte[] buffer=new byte[32768];
            OutputStream dest=peer.getOutputStream();
            for(int n;(n=input.read(buffer))!=-1;){dest.write(buffer,0,n);dest.flush();}
        } finally {ready.remove(s);}
    }
    private final Map<Socket,Socket> mates=new HashMap<>();
    private final Set<Socket> ready=ConcurrentHashMap.newKeySet();
    public void close() throws IOException {
        server.close();
        for(Socket client:clients)try{client.close();}catch(IOException ignored){}
    }
    static SSLContext tls(Path store,char[] password) throws Exception {
        KeyStore keys=KeyStore.getInstance("PKCS12");
        try(InputStream file=Files.newInputStream(store)){keys.load(file,password);}
        KeyManagerFactory factory=KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        factory.init(keys,password);Arrays.fill(password,'\0');
        SSLContext ctx=SSLContext.getInstance("TLS");
        ctx.init(factory.getKeyManagers(),null,null);
        return ctx;
    }
    public static void main(String[] args) throws Exception {
        if(args.length!=3) throw new IllegalArgumentException("Relay <bind> <port> <PKCS12>");
        try(Relay service=new Relay(tls(Paths.get(args[2]),System.getenv("PAWKO_STORE_PASSWORD").toCharArray()),
                InetAddress.getByName(args[0]),Integer.parseInt(args[1]),System.getenv("PAWKO_RELAY_TOKEN"))){
            service.serve();
        }
    }
}
