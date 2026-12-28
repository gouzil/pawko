package pawko.nshsplit;

import android.os.Bundle;
import android.util.Base64;
import com.longbridge.nsh.NshPackage;
import com.longbridge.nsh.NshTrust;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.Arrays;

/** Imported signed fixture and private per-session storage, not the production personal-app manager. */
public final class OfflineProbe extends SplitProbe {
    private String stage,package64,root64;
    private static void check(boolean value,String why){if(!value)throw new AssertionError(why);}
    private static String hash(byte[] value) throws Exception {
        byte[] digest=MessageDigest.getInstance("SHA-256").digest(value);StringBuilder result=new StringBuilder();
        for(byte b:digest)result.append(String.format("%02x",b&255));return result.toString();
    }
    @Override public void onCreate(Bundle args){
        stage=args.getString("stage","");package64=args.getString("package","");root64=args.getString("root","");super.onCreate(args);
    }
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            byte[] root=Base64.decode(root64,Base64.DEFAULT);
            check(hash(root).equals("8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1"),"root digest");
            File dir=new File(getTargetContext().getFilesDir(),"imported-module");check(dir.isDirectory()||dir.mkdirs(),"cache directory");
            File cached=new File(dir,"verified.nshpkg"),pending=new File(dir,"candidate.tmp");
            storageName="imported-storage";expectedTotal="Total 300.00";
            try(NshTrust trust=new NshTrust(new File(getTargetContext().getFilesDir(),"import-trust"))){
                check(trust.addRoot(new String(root,java.nio.charset.StandardCharsets.UTF_8)),"root rejected");
                if("import".equals(stage)){
                    check(!cached.exists()&&!pending.exists(),"test import was not fresh");
                    byte[] bytes=Base64.decode(package64,Base64.DEFAULT);
                    check(hash(bytes).equals("909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7"),"source digest");
                    Files.write(pending.toPath(),bytes);
                    try(NshPackage verified=trust.openPackage(pending)){check(verified.build==2,"wrong build");}
                    Files.move(pending.toPath(),cached.toPath(),StandardCopyOption.ATOMIC_MOVE);
                    check(hash(Files.readAllBytes(cached.toPath())).equals(hash(bytes)),"cache digest");
                    showWithoutInitialTotal(trust,cached,out,"import");
                    int[] before=waitAmounts();gesture("Adult A weight",true);int[] after=waitAmounts();
                    check(!Arrays.equals(before,after)&&after[0]+after[1]+after[2]==30000,"local configuration did not change");
                    getTargetContext().getSharedPreferences("test-expectation",0).edit().putInt("a",after[0]).putInt("b",after[1]).putInt("c",after[2]).commit();
                    out.putString("before_config",Arrays.toString(before));out.putString("after_config",Arrays.toString(after));
                    Thread.sleep(1500);closeView();
                }else if("reopen".equals(stage)){
                    check(package64.isEmpty()&&cached.isFile()&&!pending.exists(),"unexpected package source");
                    check(hash(Files.readAllBytes(cached.toPath())).equals("909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7"),"cached digest");
                    showWithoutInitialTotal(trust,cached,out,"reopen_cache");
                    android.content.SharedPreferences p=getTargetContext().getSharedPreferences("test-expectation",0);
                    int[] expected={p.getInt("a",-1),p.getInt("b",-1),p.getInt("c",-1)};
                    check(Arrays.equals(expected,waitAmounts()),"local configuration not persisted");
                    out.putString("reopened_config",Arrays.toString(waitAmounts()));closeView();
                }else throw new AssertionError("unknown stage");
                out.putString("result","OFFLINE_"+stage.toUpperCase()+"_PASS");
            }
        }catch(Throwable ex){out.putString("result","OFFLINE_"+stage.toUpperCase()+"_FAIL "+ex);}
        finally{closeView();}
        finish(0,out);
    }
}
