package pawko;

/** Platform adapter to the shared Rust album policy. Input is trusted host state, never page data. */
interface AlbumGuard {
    String check(String user,String device,String currentView,String expectedView,Row job,String action,long term,long revision,int cover,boolean allowed);
    default String copy(String user,String device,String currentView,String expectedView,Row job,long term,long revision,
                        java.nio.file.Path directory,long directoryDevice,long directoryInode,byte[] data,boolean allowed){return "deny";}
}
