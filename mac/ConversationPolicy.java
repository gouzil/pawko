package pawko;

import java.io.*;
import java.nio.file.*;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Uses the same Rust routing rule as both native windows. */
final class ConversationPolicy {
    private static Process process;
    private static BufferedReader reply;
    private static BufferedWriter request;
    static synchronized boolean allows(int source,boolean task){
        try {
            if(process==null||!process.isAlive()){
                String app=System.getProperty("jpackage.app-path");
                Path binary=app==null?Paths.get("build","PawkoPolicy"):Paths.get(app).resolveSibling("PawkoPolicy");
                process=new ProcessBuilder(binary.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start();
                reply=new BufferedReader(new InputStreamReader(process.getInputStream(),UTF_8));
                request=new BufferedWriter(new OutputStreamWriter(process.getOutputStream(),UTF_8));
            }
            request.write(source+","+(task?1:0));request.newLine();request.flush();
            return "1".equals(reply.readLine());
        } catch(IOException|SecurityException ex){return false;}
    }
}
