package pawko;

import java.io.IOException;

/** Refusal-only adapter until a real cross-device user/approval authority exists. */
final class PersonalReceiveBoundary {
    interface SharedCheck { void verifyDenied(Link.PairedSession session,PersonalConsent.Selection selection) throws IOException; }
    enum Result { LOCAL_DENIED, SHARED_DENIED }
    private final PersonalConsent consent;
    private final SharedCheck shared;
    PersonalReceiveBoundary(PersonalConsent consent,SharedCheck shared){this.consent=consent;this.shared=shared;}
    Result inspect(Link.PairedSession session,PersonalConsent.Selection selection) throws IOException {
        if(selection==null || selection.direction!=PersonalConsent.Direction.RECEIVE || !consent.locallyApproved(session,selection))return Result.LOCAL_DENIED;
        // This boundary cannot return permission, even if a test helper misbehaves.
        shared.verifyDenied(session,selection);
        return Result.SHARED_DENIED;
    }
}
