package pawko;

import java.util.Objects;

/** Local selection only; this is neither remote-owner proof nor permission to send. */
final class PersonalConsent {
    static final class Selection {
        final String localOwner,app,targetDevice,packageDigest,inputsDigest;
        final long build,sequence;
        Selection(String localOwner,String app,long build,long sequence,String targetDevice,String packageDigest,String inputsDigest){
            this.localOwner=localOwner;this.app=app;this.build=build;this.sequence=sequence;this.targetDevice=targetDevice;
            this.packageDigest=packageDigest;this.inputsDigest=inputsDigest;
        }
        boolean valid(){return localOwner!=null&&!localOwner.isEmpty()&&app!=null&&app.matches("[A-Za-z0-9._-]{1,160}")&&build>0&&sequence>0&&targetDevice!=null&&targetDevice.matches("[a-f0-9-]{36}")&&packageDigest!=null&&packageDigest.matches("[a-f0-9]{64}")&&inputsDigest!=null&&inputsDigest.matches("[a-f0-9]{64}");}
        @Override public boolean equals(Object value){
            if(!(value instanceof Selection))return false;Selection s=(Selection)value;
            return build==s.build&&sequence==s.sequence&&Objects.equals(localOwner,s.localOwner)&&Objects.equals(app,s.app)&&Objects.equals(targetDevice,s.targetDevice)&&Objects.equals(packageDigest,s.packageDigest)&&Objects.equals(inputsDigest,s.inputsDigest);
        }
        @Override public int hashCode(){return Objects.hash(localOwner,app,build,sequence,targetDevice,packageDigest,inputsDigest);}
    }
    private final Link link;
    private Link.PairedSession session;
    private Selection selected;
    PersonalConsent(Link link){this.link=link;}
    /** The trusted local host calls this only after an explicit per-transfer user decision. */
    synchronized boolean choose(Link.PairedSession current,Selection choice,boolean locallyApproved){
        clear();
        if(!locallyApproved || current==null || choice==null || !choice.valid() || !choice.targetDevice.equals(current.peerDevice) || !link.localOwnerIs(current,choice.localOwner))return false;
        session=current;selected=choice;return true;
    }
    synchronized boolean locallyApproved(Link.PairedSession current,Selection choice){
        if(session==null || !link.localOwnerIs(session,selected.localOwner)){clear();return false;}
        return session==current && selected.equals(choice);
    }
    synchronized void clear(){session=null;selected=null;}
}
