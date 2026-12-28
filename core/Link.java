package pawko;

import java.io.*;
import java.net.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import javax.crypto.*;
import javax.crypto.spec.SecretKeySpec;
import javax.net.ssl.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static pawko.Engine.*;

/** One Mac listener and one phone dialer. Both can initiate commands on the stream. */
final class Link implements Closeable {
    static final int PORT=42615;
    interface Approval { boolean confirm(String description) throws Exception; }
    private final Engine engine;
    private final boolean mac;
    private final Approval approval;
    private final int port;
    private volatile String invitation="",host="";
    private volatile long expires;
    private volatile boolean closed=true;
    private volatile Socket direct,relay;
    private volatile ServerSocket listener;
    private volatile int version;
    // A transport session proves a paired device only, not the same human user.
    static final class PairedSession {
        final String localDevice,peerDevice;
        private final Socket socket;
        private PairedSession(String localDevice,String peerDevice,Socket socket){ this.localDevice=localDevice;this.peerDevice=peerDevice;this.socket=socket; }
    }
    private PairedSession pairedSession;
    synchronized PairedSession pairedSession(){
        return pairedSession!=null && !closed && !pairedSession.socket.isClosed() && engine.paired(pairedSession.peerDevice) ? pairedSession : null;
    }
    synchronized boolean currentPairedSession(PairedSession session){
        return session!=null && pairedSession()==session;
    }
    synchronized boolean localOwnerIs(PairedSession session,String localOwner){
        return currentPairedSession(session) && engine.user.equals(localOwner);
    }
    volatile String note="未启用连接";
    private final Set<Socket> sockets=ConcurrentHashMap.newKeySet();

    Link(Engine e,Approval approval,int port){
        engine=e; mac=e.side.equals(MAC); this.approval=approval; this.port=port;
    }
    static InetAddress local(String value) throws IOException {
        if(!value.matches("[0-9]{1,3}(\\.[0-9]{1,3}){3}")) throw new IOException("请输入局域网 IPv4 地址");
        InetAddress address=InetAddress.getByName(value);
        if(!(address.isSiteLocalAddress()||address.isLoopbackAddress())) throw new IOException("直连仅允许局域网地址");
        return address;
    }
    static String localAddress() {
        try {
            for(NetworkInterface nic:Collections.list(NetworkInterface.getNetworkInterfaces())){
                if(!nic.isUp()||nic.isVirtual()||nic.isLoopback()) continue;
                for(InetAddress a:Collections.list(nic.getInetAddresses()))
                    if(a instanceof Inet4Address&&a.isSiteLocalAddress()) return a.getHostAddress();
            }
        } catch(SocketException ignored){}
        return "";
    }
    synchronized String start(String address,String code) throws IOException {
        if(!address.isEmpty()) local(address);
        boolean pairing=engine.setting("key").isEmpty();
        if(pairing&&address.isEmpty()) throw new IOException("首次配对需要局域网地址");
        if(pairing&&!mac&&!code.matches("[A-Za-z0-9_-]{43}")) throw new IOException("请输入 Mac 临时配对码");
        close();
        host=address;
        closed=false;
        version++;
        invitation=pairing?(mac?Base64.getUrlEncoder().withoutPadding().encodeToString(Vault.random(32)):code):"";
        expires=System.currentTimeMillis()+180000;
        note=pairing?"等待双端核对 · 3 分钟":"正在重连";
        int epoch=version;
        if(!address.isEmpty()) background(()->directLoop(epoch));
        background(()->relayLoop(epoch));
        return invitation;
    }
    static void background(Runnable block){
        Thread t=new Thread(block,"Pawko link"); t.setDaemon(true); t.start();
    }
    private boolean live(int epoch){return epoch==version&&!closed;}
    private void directLoop(int epoch){
        while(live(epoch)){
            if(!invitation.isEmpty()&&System.currentTimeMillis()>expires){note="配对码已过期";return;}
            try{
                if(mac){
                    try(ServerSocket server=new ServerSocket()){
                        server.setReuseAddress(true);
                        server.bind(new InetSocketAddress(local(host),port),2);
                        synchronized(this){ if(!live(epoch)) return; listener=server; }
                        while(live(epoch)){
                            Socket s=server.accept();
                            if(!s.getInetAddress().isSiteLocalAddress()&&!s.getInetAddress().isLoopbackAddress()){s.close();continue;}
                            session(s,LAN,epoch);
                        }
                    }
                } else {
                    try(Socket s=new Socket()){
                        s.connect(new InetSocketAddress(local(host),port),1300);
                        session(s,LAN,epoch);
                    }
                }
            } catch(Exception e){ if(live(epoch)&&relay==null) note="直连不可用 · 检查地址、配对或权限"; }
            rest(relay==null?1200:4000);
        }
    }
    private void relayLoop(int epoch){
        while(live(epoch)){
            String endpoint=engine.setting("relay");
            if(endpoint.isEmpty()||engine.setting("key").isEmpty()||direct!=null){rest(500);continue;}
            try(SSLSocket s=(SSLSocket)SSLSocketFactory.getDefault().createSocket()){
                synchronized(this){ if(!live(epoch)||!engine.setting("relay").equals(endpoint)) continue; relay=s; sockets.add(s); }
                String[] parts=endpoint.split(":");
                SSLParameters params=s.getSSLParameters();
                params.setEndpointIdentificationAlgorithm("HTTPS");
                s.setSSLParameters(params);
                s.connect(new InetSocketAddress(parts[0],Integer.parseInt(parts[1])),3500);
                s.setSoTimeout(12000);
                s.startHandshake();
                synchronized(this){
                    if(!live(epoch)||direct!=null||!engine.setting("relay").equals(endpoint)) continue;
                    DataOutputStream out=new DataOutputStream(s.getOutputStream());
                    out.writeUTF(engine.setting("token"));
                    out.writeUTF(Vault.hash(derive(Row.bytes(engine.setting("key")),"room")));
                    out.writeBoolean(mac); out.flush();
                }
                if(s.getInputStream().read()!=1) throw new IOException("中转未就绪");
                session(s,RELAY,epoch);
            } catch(Exception e){ if(live(epoch)&&direct==null&&!engine.setting("relay").isEmpty()) note="中转不可用 · 等待两端或检查证书与凭据"; }
            finally { synchronized(this){ sockets.removeIf(Socket::isClosed); if(live(epoch)) relay=null; } }
            rest(1200);
        }
    }
    private static void rest(int ms){
        try{Thread.sleep(ms);} catch(InterruptedException e){ Thread.currentThread().interrupt(); }
    }
    static byte[] derive(byte[] secret,String context) throws GeneralSecurityException {
        Mac mac=Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(secret,"HmacSHA256"));
        return mac.doFinal(("pawko/1/"+context).getBytes(UTF_8));
    }
    private static final class Channel {
        final DataInputStream in;
        final DataOutputStream out;
        final boolean host;
        final byte[] key;
        long sent,received;
        Channel(Socket s,boolean mac,byte[] secret) throws Exception {
            host=mac;
            in=new DataInputStream(new BufferedInputStream(s.getInputStream()));
            out=new DataOutputStream(new BufferedOutputStream(s.getOutputStream()));
            byte[] nonce=Vault.random(32),other=new byte[32];
            out.write(nonce);out.flush();in.readFully(other);
            String context=Row.b64(mac?nonce:other)+"."+Row.b64(mac?other:nonce);
            key=derive(secret,"channel/"+context);
        }
        void write(List<Row> rows) throws IOException {
            byte[] encrypted=Vault.seal(key,(host?"mac":"phone")+sent++,Row.encode(rows));
            Row.write(out,encrypted);
            out.flush();
        }
        List<Row> read(int max) throws IOException {
            byte[] frame=Row.read(in,max+28);
            return Row.decode(Vault.open(key,(host?"phone":"mac")+received++,frame));
        }
        Row swap(Row row) throws IOException {write(Collections.singletonList(row));return read(4096).get(0);}
    }
    private void session(Socket s,String via,int epoch){
        boolean authenticated=false;
        PairedSession observed=null;
        try(Socket owned=s){
            sockets.add(owned);
            if(!live(epoch)) return;
            s.setTcpNoDelay(true);
            String secret=engine.setting("key"),code=invitation;
            boolean pairing=secret.isEmpty();
            if(pairing&&(!via.equals(LAN)||code.isEmpty()||System.currentTimeMillis()>expires)) return;
            s.setSoTimeout(5000);
            Channel c=new Channel(s,mac,pairing?Base64.getUrlDecoder().decode(code):Row.bytes(secret));
            Row identity=c.swap(new Row("id",engine.me,"side",engine.side,"name",engine.setting("name"),"new",pairing));
            String other=identity.s("id");
            if(!identity.is("side",mac?PHONE:MAC)||!identity.is("new",String.valueOf(pairing))
                    ||!other.matches("[a-f0-9-]{36}")||!identity.s("name").matches("[\\p{L}\\p{N} _-]{1,24}")) return;
            if(pairing){
                String sas=Vault.hash(derive(c.key,"compare")).substring(0,9);
                s.setSoTimeout(180000);
                boolean accept=approval.confirm(identity.s("name")+" · "+identity.s("side")+"\n核对两端校验码 "+sas+
                    "\n仅与自己的设备配对，允许同步任务摘要和控制。");
                Row reply=c.swap(new Row("approve",accept));
                synchronized(this){
                    if(!accept||!reply.is("approve","true")||!live(epoch)||!code.equals(invitation)||System.currentTimeMillis()>expires){
                        if(live(epoch)) {invitation="";note="配对被拒绝或已过期，请重新生成";} return;
                    }
                    engine.pair(other,identity.s("name"),Row.b64(derive(c.key,"paired")));
                    invitation="";
                }
            }
            synchronized(this){
                if(!live(epoch)||!engine.paired(other)) return;
                if(via.equals(LAN)){ direct=s; shut(relay); }
                else if(direct!=null || engine.setting("relay").isEmpty()) return;
                authenticated=true;
                observed=new PairedSession(engine.me,other,s);
                pairedSession=observed;
            }
            s.setSoTimeout(9000);
            while(live(epoch)&&engine.paired(other)&&(via.equals(LAN)?direct==s:relay==s&&direct==null)){
                if(!mac) c.write(engine.send(other,via));
                List<Row> packet=c.read(Row.LIMIT);
                if(!live(epoch)||s.isClosed()||(via.equals(RELAY)&&direct!=null)) break;
                engine.receive(other,via,packet);
                if(mac) c.write(engine.send(other,via));
                note="已确认 · "+via;
                if(!mac) rest(350);
            }
        } catch(Exception e){
            if(live(epoch)&&(via.equals(LAN)?relay==null:direct==null)) note=authenticated?"连接中断 · 保留进度":"身份校验未通过或连接超时";
        } finally {
            sockets.remove(s);
            synchronized(this){
                if(pairedSession==observed) pairedSession=null;
                if(direct==s) direct=null;
                if(authenticated&&live(epoch)&&engine.route().equals(via)) engine.offline();
            }
        }
    }
    synchronized void relay(String endpoint,String token) throws IOException {
        engine.relayConfig(endpoint,token);
        Socket prior=relay;
        relay=null;
        shut(prior);
    }
    private static void shut(Closeable c){
        // TLS close_notify writes to the network, which Android disallows on the UI thread.
        if(c instanceof SSLSocket)background(()->closeSocket(c));
        else if(c!=null)closeSocket(c);
    }
    private static void closeSocket(Closeable c){try{c.close();}catch(IOException ignored){}}
    @Override public synchronized void close(){
        closed=true;
        version++;
        invitation="";
        pairedSession=null;
        shut(listener);listener=null;
        for(Socket s:sockets) shut(s);
        relay=null;direct=null;
        engine.offline();
        note="连接已关闭";
    }
}
