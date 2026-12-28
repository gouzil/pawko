package pawko;

interface AlbumShell extends AutoCloseable {
    void sync();
    void close();
}
