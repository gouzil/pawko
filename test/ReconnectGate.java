package pawko;

/** Test-only one-shot interruption bound to a private run and deadline. */
final class ReconnectGate {
    private final String round;
    private final long deadline;
    private boolean used;
    ReconnectGate(String round,long deadline){
        if(round==null||!round.matches("[a-f0-9]{32}"))throw new IllegalArgumentException("invalid round");
        this.round=round;this.deadline=deadline;
    }
    synchronized boolean consume(String value,long now,boolean current){
        if(used||now>=deadline||!current||!("DISCONNECT "+round).equals(value))return false;
        used=true;return true;
    }
    static void selfTest(){
        String round="0123456789abcdef0123456789abcdef";
        ReconnectGate gate=new ReconnectGate(round,100);
        if(gate.consume("DISCONNECT wrong",1,true)||gate.consume("DISCONNECT "+round,1,false)||gate.consume("DISCONNECT "+round,100,true))throw new AssertionError("invalid interruption");
        if(!gate.consume("DISCONNECT "+round,2,true)||gate.consume("DISCONNECT "+round,3,true))throw new AssertionError("interruption not once");
    }
}
