package pawko;
interface TaskShell extends AutoCloseable {
    void sync();
    void close();
}
