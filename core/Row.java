package pawko;

import java.io.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Length-delimited records, also used for the encrypted journal. No object deserialization. */
final class Row extends LinkedHashMap<String,String> {
    static final int LIMIT = 24 << 20;
    Row(Object... fields) { set(fields); }
    Row set(Object... fields) {
        for (int i=0; i<fields.length; i+=2) put((String)fields[i], String.valueOf(fields[i+1]));
        return this;
    }
    String s(String key) { return getOrDefault(key, ""); }
    boolean is(String k, String v) { return s(k).equals(v); }
    long n(String k) { return Long.parseLong(getOrDefault(k,"0")); }
    Row pick(String keys) {
        Row out = new Row();
        for (String k:keys.split(" ")) if (containsKey(k)) out.put(k,get(k));
        return out;
    }
    Row copy() { Row out = new Row(); out.putAll(this); return out; }
    static byte[] read(DataInputStream in, int max) throws IOException {
        int size=in.readInt();
        if (size<0 || size>max) throw new IOException("长度超限");
        byte[] b=new byte[size];
        in.readFully(b);
        return b;
    }
    static void write(DataOutputStream out, byte[] b) throws IOException {
        out.writeInt(b.length);
        out.write(b);
    }
    static byte[] encode(Collection<Row> rows) throws IOException {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        try(DataOutputStream out=new DataOutputStream(bytes)){
            for (Row r:rows) {
                out.writeInt(r.size());
                for (Map.Entry<String,String> e:r.entrySet()){
                    write(out,e.getKey().getBytes(UTF_8));
                    write(out,e.getValue().getBytes(UTF_8));
                }
                if(bytes.size()>LIMIT) throw new IOException("数据过大");
            }
        }
        return bytes.toByteArray();
    }
    static List<Row> decode(byte[] bytes) throws IOException {
        DataInputStream in=new DataInputStream(new ByteArrayInputStream(bytes));
        ArrayList<Row> result=new ArrayList<>();
        while(in.available()>0){
            int size=in.readInt();
            if(size<0 || size>1024 || result.size()>10000) throw new IOException("记录超限");
            Row r=new Row();
            for(int i=0;i<size;i++){
                String key=new String(read(in,128),UTF_8);
                if(r.put(key,new String(read(in,in.available()),UTF_8))!=null) throw new IOException("字段重复");
            }
            result.add(r);
        }
        return result;
    }
    static String b64(byte[] b) { return Base64.getEncoder().encodeToString(b); }
    static byte[] bytes(String s) { return Base64.getDecoder().decode(s); }
    static String id() { return UUID.randomUUID().toString(); }
}
