package pawko;

import java.io.*;
import java.nio.channels.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import javax.crypto.*;
import javax.crypto.spec.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static java.nio.file.StandardOpenOption.*;

final class Vault implements Closeable {
    final Path root;
    private final FileChannel lock;
    private final byte[] key;
    private boolean closed;
    private static final SecureRandom RNG = new SecureRandom();
    static byte[] random(int n) { byte[] b=new byte[n]; RNG.nextBytes(b); return b; }
    static String hash(byte[] b) {
        try {
            return Base64.getUrlEncoder().withoutPadding().encodeToString(MessageDigest.getInstance("SHA-256").digest(b));
        } catch (GeneralSecurityException e) { throw new IllegalStateException(e); }
    }
    static byte[] seal(byte[] key, String purpose, byte[] data) throws IOException {
        try {
            Cipher c=Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE,new SecretKeySpec(key,"AES"),new GCMParameterSpec(128,random(12)));
            c.updateAAD(purpose.getBytes(UTF_8));
            ByteArrayOutputStream out=new ByteArrayOutputStream();
            out.write(c.getIV());
            out.write(c.doFinal(data));
            return out.toByteArray();
        } catch (GeneralSecurityException e){ throw new IOException("加密失败",e); }
    }
    static byte[] open(byte[] key,String purpose,byte[] data) throws IOException {
        if(data.length<28) throw new IOException("无效密文");
        try {
            Cipher c=Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE,new SecretKeySpec(key,"AES"),new GCMParameterSpec(128,data,0,12));
            c.updateAAD(purpose.getBytes(UTF_8));
            return c.doFinal(data,12,data.length-12);
        } catch(GeneralSecurityException e) { throw new IOException("口令错误或数据未通过校验",e); }
    }
    Vault(Path home,String user,char[] pass,boolean create) throws IOException {
        if(!user.matches("[\\p{L}\\p{N}_-]{1,30}") || pass.length<10) throw new IOException("用户名限中英文、数字、横线与下划线，口令至少 10 位");
        root=home.resolve(hash(user.getBytes(UTF_8)));
        if(create) {
            Files.createDirectories(home);
            if(Files.exists(root)) throw new IOException("身份已存在，请解锁");
            Files.createDirectory(root);
            Files.write(root.resolve("salt"),random(32),CREATE_NEW,WRITE);
        }
        if(!Files.exists(root.resolve("salt"))) throw new IOException("请先创建身份");
        lock=FileChannel.open(root.resolve("lock"),CREATE,WRITE);
        try {
            if(lock.tryLock()==null) throw new IOException("此身份已打开");
            PBEKeySpec spec=new PBEKeySpec(pass,Files.readAllBytes(root.resolve("salt")),600000,256);
            key=SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();
            spec.clearPassword();
            if(!create) get("state");
        } catch(Exception e) {
            lock.close();
            throw new IOException("身份已打开、口令错误或存档异常",e);
        } finally { Arrays.fill(pass,'\0'); }
    }
    Path path(String name) throws IOException {
        if(closed || !name.matches("[A-Za-z0-9_-]{1,90}")) throw new IOException("存储已锁定或名称无效");
        return root.resolve(name);
    }
    byte[] get(String name) throws IOException {
        Path p=path(name);
        if(Files.size(p)>Row.LIMIT+28) throw new IOException("副本超限");
        return open(key,name,Files.readAllBytes(p));
    }
    void put(String name,byte[] data) throws IOException {
        Path dest=path(name);
        if(!name.equals("state") && Files.exists(dest)) {
            if(!Arrays.equals(get(name),data)) throw new IOException("已有不同副本，拒绝覆盖");
            return;
        }
        Path tmp=Files.createTempFile(root,"write",null);
        try {
            try(FileOutputStream stream=new FileOutputStream(tmp.toFile())){
                stream.write(seal(key,name,data));
                stream.getFD().sync();
            }
            Files.move(tmp,dest,StandardCopyOption.ATOMIC_MOVE);
        } finally { Files.deleteIfExists(tmp); }
    }
    @Override public void close() throws IOException {
        closed=true;
        Arrays.fill(key,(byte)0);
        lock.close();
    }
}
