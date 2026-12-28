package pawko;

/** Test-only state machine; socket objects and peer identity never leave the process. */
final class LinkObservation {
    private final Object original;
    private final long baseline;
    private boolean down;
    LinkObservation(Object socket,long sync,boolean paired,boolean online){
        if(socket==null||sync<=0||!paired||!online)throw new IllegalArgumentException("connection not ready");
        original=socket;baseline=sync;
    }
    boolean down(Object socket,boolean paired,boolean offline,boolean interrupted){
        if(!down&&socket==null&&paired&&offline&&interrupted){down=true;return true;}return false;
    }
    boolean restored(Object socket,long sync,boolean paired,boolean online,boolean confirmed){
        return down&&socket!=null&&socket!=original&&sync>baseline&&paired&&online&&confirmed;
    }
    static void selfTest(){
        Object first=new Object(),second=new Object();LinkObservation o=new LinkObservation(first,5,true,true);
        if(o.restored(second,6,true,true,true)||o.down(first,true,true,true)||o.down(null,true,false,true)||o.down(null,true,true,false))throw new AssertionError("false disconnect");
        if(!o.down(null,true,true,true)||o.down(null,true,true,true))throw new AssertionError("disconnect state");
        if(o.restored(first,6,true,true,true)||o.restored(second,5,true,true,true)||o.restored(second,6,false,true,true)||o.restored(second,6,true,true,false)||!o.restored(second,6,true,true,true))throw new AssertionError("false reconnect");
    }
}
