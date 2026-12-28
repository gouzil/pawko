package pawko;

import java.nio.charset.StandardCharsets;

/** Positive and negative evidence checks on synthetic bytes; no device or network. */
public final class CoverEvidenceTest {
    public static void main(String[] args) throws Exception {
        byte[] first={1,2,3},second={4,5,6};
        byte[] html=("<img src=\"data:image/png;base64,"+Row.b64(second)+"\"><img src=\"data:image/png;base64,"+Row.b64(first)+"\">").getBytes(StandardCharsets.UTF_8);
        String actual=CoverEvidence.firstImageDigest(html);
        if(!actual.equals(CoverEvidence.digest(second))||actual.equals(CoverEvidence.digest(first)))throw new AssertionError("cover comparison");
        try{CoverEvidence.firstImageDigest("<img>".getBytes(StandardCharsets.UTF_8));throw new AssertionError("invalid image accepted");}catch(java.io.IOException expected){}
        Row row=new Row("id","task","exec","peer","term",2);
        if(!CoverEvidence.transferSummary(row,"task","peer",1,false,true)||
           CoverEvidence.transferSummary(row,"other","peer",1,false,true)||
           CoverEvidence.transferSummary(row,"task","peer",1,true,true)||
           CoverEvidence.transferSummary(row,"task","peer",1,false,false)||
           CoverEvidence.transferSummary(row,"task","peer",2,false,true))throw new AssertionError("transfer summary association");
        System.out.println("Synthetic cover and transfer summary evidence PASS");
    }
}
