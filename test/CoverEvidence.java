package pawko;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;

/** Synthetic-fixture evidence only; never prints image bytes or task identity. */
final class CoverEvidence {
    static String digest(byte[] bytes) {
        try {
            byte[] hash=MessageDigest.getInstance("SHA-256").digest(bytes);StringBuilder out=new StringBuilder();
            for(byte b:hash)out.append(String.format("%02x",b&255));return out.toString();
        }catch(NoSuchAlgorithmException impossible){throw new IllegalStateException(impossible);}
    }
    static String firstImageDigest(byte[] output) throws IOException {
        String html=new String(output,StandardCharsets.UTF_8);int image=html.indexOf("<img "),end=html.indexOf('>',image);
        if(image<0||end<0)throw new IOException("first image unavailable");
        String tag=html.substring(image,end);int start=tag.indexOf(";base64,");
        if(start<0)throw new IOException("first image unavailable");start+=";base64,".length();
        int stop=tag.indexOf('"',start);if(stop<0)throw new IOException("first image unavailable");
        try{return digest(Row.bytes(tag.substring(start,stop)));}catch(IllegalArgumentException invalid){throw new IOException("invalid image",invalid);}
    }
    static boolean transferSummary(Row row,String id,String peer,long previousTerm,boolean grantPending,boolean hadOffer){
        return hadOffer&&!grantPending&&row.is("id",id)&&row.is("exec",peer)&&row.n("term")==previousTerm+1;
    }
}
