package pawko;

import java.security.MessageDigest;
import java.util.Base64;

/** Hex is the cross-client test representation; Vault's Base64URL is unchanged. */
final class SyntheticHash {
    static boolean valid(String hex){return hex!=null&&hex.matches("[0-9a-f]{64}");}
    static String hex(byte[] bytes){
        try{StringBuilder out=new StringBuilder();for(byte b:MessageDigest.getInstance("SHA-256").digest(bytes))out.append(String.format(java.util.Locale.ROOT,"%02x",b&255));return out.toString();}
        catch(java.security.GeneralSecurityException e){throw new IllegalStateException(e);}
    }
    static boolean matches(byte[] bytes,String expected){return bytes!=null&&valid(expected)&&hex(bytes).equals(expected);}
    static void selfTest(){
        byte[] first="synthetic-one".getBytes(java.nio.charset.StandardCharsets.UTF_8),second="synthetic-two".getBytes(java.nio.charset.StandardCharsets.UTF_8);
        byte[] url=Base64.getUrlDecoder().decode(Vault.hash(first));StringBuilder converted=new StringBuilder();for(byte b:url)converted.append(String.format(java.util.Locale.ROOT,"%02x",b&255));
        if(!converted.toString().equals(hex(first))||!matches(first,hex(first))||matches(second,hex(first))||matches(first,"")||matches(first,"not-a-digest")||matches(null,hex(first)))throw new AssertionError("synthetic digest self-test");
    }
}
