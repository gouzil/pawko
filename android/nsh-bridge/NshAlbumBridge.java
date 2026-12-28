package pawko;

import java.nio.charset.StandardCharsets;

/** JNI test boundary. No page or executor is connected to this class yet. */
final class NshAlbumBridge {
    static { System.loadLibrary("pawko_album_bridge"); }
    private static native long invoke(int operation, byte[] request);
    static long call(int operation, String request) {
        return invoke(operation, request.getBytes(StandardCharsets.UTF_8));
    }
}
