package pawko;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import javax.imageio.ImageIO;

/** Disposable Mac JVM Engine peer; not the macOS native application. */
public final class MacSocketPeer {
    public static void main(String[] args) throws Exception {
        Path work=Paths.get(args[0]);
        BufferedImage image=new BufferedImage(2,2,BufferedImage.TYPE_INT_RGB);
        image.setRGB(0,0,0xffff0000);ByteArrayOutputStream first=new ByteArrayOutputStream();ImageIO.write(image,"png",first);
        image.setRGB(0,0,0xff0000ff);ByteArrayOutputStream second=new ByteArrayOutputStream();ImageIO.write(image,"png",second);
        Files.writeString(work.resolve("second-sha"),Vault.hash(second.toByteArray()));
        try(Engine mac=new Engine(work.resolve("mac"),"isolated-user","isolated-test-password".toCharArray(),Engine.MAC,true);
            Link link=new Link(mac,description->true,42785)){
            Files.writeString(work.resolve("invite"),link.start("127.0.0.1",""));
            long limit=System.currentTimeMillis()+100000;
            while(mac.setting("peer").isEmpty()&&System.currentTimeMillis()<limit)Thread.sleep(100);
            if(mac.setting("peer").isEmpty())throw new AssertionError("pair timed out");
            String id=mac.start(Travel.ALBUM,Arrays.asList(Travel.photo(first.toByteArray(),1),Travel.photo(second.toByteArray(),2)),false,false,"");
            mac.stepAll();mac.control(id,"暂停换封面");mac.control(id,"交接");
            boolean forward=false,accepted=false;
            String reverse="";
            while(System.currentTimeMillis()<limit){
                mac.stepAll();
                for(Row job:mac.rows("job")){
                    if(job.is("id",id)&&job.is("state",Engine.DONE)&&!job.is("exec",mac.me)){
                        long writes=mac.rows("audit").stream().filter(r->r.is("id",id)&&r.is("action","本机写入一次")).count();
                        if(writes!=0||job.n("cover")!=2)throw new AssertionError("origin write or cover wrong");
                        forward=true;
                    } else if(!job.is("id",id)&&job.is("kind",Travel.ALBUM)&&job.is("state",Engine.WAIT)&&!accepted){
                        reverse=job.s("id");mac.accept(reverse);accepted=true;
                    }
                }
                if(forward&&accepted){
                    final String reverseId=reverse;
                    Row received=mac.rows("job").stream().filter(r->r.is("id",reverseId)).findFirst().orElseThrow();
                    if(received.is("state",Engine.DONE)&&received.is("exec",mac.me)){
                        long writes=mac.rows("audit").stream().filter(r->r.is("id",reverseId)&&r.is("action","本机写入一次")).count();
                        if(writes!=1||received.n("cover")!=2)throw new AssertionError("reverse write or cover wrong");
                        String html=new String(mac.result(reverseId),java.nio.charset.StandardCharsets.UTF_8);
                        java.util.regex.Matcher match=java.util.regex.Pattern.compile("<img alt=\"第 2 张\" src=\"data:image/png;base64,([^\"]+)\"").matcher(html);
                        if(!match.find())throw new AssertionError("reverse image missing");
                        Files.writeString(work.resolve("reverse-sha"),Vault.hash(java.util.Base64.getDecoder().decode(match.group(1))));
                        Files.writeString(work.resolve("peer-pass"),"forward origin 0; reverse target 1; cover bytes read back");
                        Thread.sleep(2000);return;
                    }
                }
                Thread.sleep(100);
            }
            throw new AssertionError("handoff timed out: "+link.note);
        }
    }
}
