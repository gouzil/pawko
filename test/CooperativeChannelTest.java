package pawko;

import java.lang.reflect.*;
import java.nio.file.*;
import java.util.UUID;
import java.util.concurrent.*;

/** In-process FIFO test: no network, no application instance and no secret output. */
public final class CooperativeChannelTest {
    public static void main(String[] args) throws Exception {
        Method path=CooperativeMacTest.class.getDeclaredMethod("fifo",String.class);
        Method write=CooperativeMacTest.class.getDeclaredMethod("sendSecret",Path.class,String.class);
        Method read=CooperativeMacTest.class.getDeclaredMethod("readSecret",Path.class);
        path.setAccessible(true);write.setAccessible(true);read.setAccessible(true);
        Path fifo=(Path)path.invoke(null,"PAWKO_TEST_CODE_FIFO");
        try{path.invoke(null,"PAWKO_TEST_BAD_FIFO");throw new AssertionError("ordinary file accepted");}
        catch(InvocationTargetException expected){if(!(expected.getCause() instanceof java.io.IOException))throw expected;}
        String value=UUID.randomUUID().toString();
        FutureTask<String> reader=new FutureTask<>(()->(String)read.invoke(null,fifo));
        Thread thread=new Thread(reader,"private-fifo-test");thread.setDaemon(true);thread.start();
        write.invoke(null,fifo,value);
        if(!value.equals(reader.get(5,TimeUnit.SECONDS)))throw new AssertionError("FIFO mismatch");
        System.out.println("Private FIFO PASS: streamed and ordinary file rejected");
    }
}
