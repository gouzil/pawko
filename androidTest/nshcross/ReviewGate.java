package pawko;

/** Test-only one-shot authorization for a single review and test round. */
final class ReviewGate {
    private final String round;
    private final long deadline;
    private boolean consumed;
    ReviewGate(String round,long deadline){
        if(round==null||!round.matches("[a-f0-9]{32}"))throw new IllegalArgumentException("invalid round");
        this.round=round;this.deadline=deadline;
    }
    synchronized boolean release(String value,long now,boolean valid,Runnable click){
        if(consumed||now>=deadline||!valid||!round.equals(value))return false;
        consumed=true;click.run();return true;
    }
    static void selfTest(){
        String id="0123456789abcdef0123456789abcdef",wrong="1123456789abcdef0123456789abcdef";
        int[] clicks={0};Runnable click=()->clicks[0]++;
        ReviewGate gate=new ReviewGate(id,100);
        if(gate.release(wrong,1,true,click)||gate.release(id,1,false,click)||gate.release(id,100,true,click)||clicks[0]!=0)throw new AssertionError("invalid release");
        if(!gate.release(id,2,true,click)||gate.release(id,3,true,click)||clicks[0]!=1)throw new AssertionError("release not once");
        ReviewGate timeout=new ReviewGate(id,100);
        if(timeout.release(id,101,true,click)||clicks[0]!=1)throw new AssertionError("expired release");
    }
}
