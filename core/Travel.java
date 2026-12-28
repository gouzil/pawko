package pawko;

import java.io.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Only the host reads files. Built-ins transform bounded, validated copies in memory. */
final class Travel {
    static final String ALBUM="相册", LIST="清单";
    static final int MAX=6<<20;
    static final class Exporter {
        final String id, packageVersion;
        final int interfaceVersion;
        final java.util.function.BiFunction<String,Integer,String> layout;
        Exporter(String id,String packageVersion,int interfaceVersion,java.util.function.BiFunction<String,Integer,String> layout){
            this.id=id;this.packageVersion=packageVersion;this.interfaceVersion=interfaceVersion;this.layout=layout;
        }
        String layout(String item,int number){return layout.apply(item,number);}
    }
    static final Map<String,Exporter> EXPORTS = Map.of(
        "画册", new Exporter("画册","1.0.0",1,(item,n)->"<figure>"+item+"<figcaption>旅行 · "+n+"</figcaption></figure>"),
        "紧凑", new Exporter("紧凑","1.0.0",1,(item,n)->"<div>"+item+"<small>#"+n+"</small></div>"));
    static final String[] ITEMS={"护照","车票","充电器","水壶","药盒","耳机","帽子","雨伞","防晒霜","相机","地图","毛巾","外套","洗漱包","零钱包","转换插头"};
    static byte[] read(InputStream in,int max) throws IOException {
        if(in==null) throw new IOException("缺少输入");
        try(InputStream stream=in; ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] b=new byte[8192];
            for(int n;(n=stream.read(b))!=-1;){
                if(out.size()+n>max) throw new IOException("输入超限，请选较小副本");
                out.write(b,0,n);
            }
            return out.toByteArray();
        }
    }
    static List<Row> sample(String kind) throws IOException {
        if(LIST.equals(kind)) return lines(String.join("\n",ITEMS));
        List<Row> rows=new ArrayList<>();
        for(int i=1;i<=12;i++) rows.add(photo(read(Travel.class.getResourceAsStream("/travel/"+i+".png"),MAX),1700000000000L+i));
        return rows;
    }
    static List<Row> lines(String text) throws IOException {
        List<Row> out=new ArrayList<>();
        for(String s:new LinkedHashSet<>(Arrays.asList(text.split("\\r?\\n"))))
            if(!s.trim().isEmpty()) out.add(new Row("text",s.trim()));
        validate(LIST,out);
        return out;
    }
    // Only DateTimeOriginal is read. A missing or malformed EXIF block falls back to the selected file time.
    static long taken(byte[] jpeg,long fallback){
        try{
            java.nio.ByteBuffer b=java.nio.ByteBuffer.wrap(jpeg);
            int p=2;
            while(p+10<jpeg.length&&jpeg[p]==(byte)255){
                int marker=jpeg[p+1]&255;
                int length=b.getShort(p+2)&65535;
                if(marker==218||marker==217||length<2||p+2+length>jpeg.length)break;
                if(marker==225&&length>=16&&b.getInt(p+4)==0x45786966&&b.getShort(p+8)==0){
                    b.position(p+10);b.limit(p+2+length);
                    java.nio.ByteBuffer tiff=b.slice();
                    if(tiff.getShort(0)==0x4949)tiff.order(java.nio.ByteOrder.LITTLE_ENDIAN);
                    else if(tiff.getShort(0)!=0x4d4d)return fallback;
                    if(tiff.getShort(2)!=42)return fallback;
                    int exif=tag(tiff,tiff.getInt(4),0x8769);
                    int date=tag(tiff,exif,0x9003);
                    byte[] raw=new byte[19];
                    tiff.position(date);tiff.get(raw);
                    java.text.SimpleDateFormat fmt=new java.text.SimpleDateFormat("yyyy:MM:dd HH:mm:ss",Locale.ROOT);
                    fmt.setTimeZone(TimeZone.getTimeZone("UTC"));fmt.setLenient(false);
                    return fmt.parse(new String(raw,UTF_8)).getTime();
                }
                p+=length+2;
            }
        }catch(IndexOutOfBoundsException|IllegalArgumentException|java.nio.BufferUnderflowException|java.text.ParseException ignored){}
        return fallback;
    }
    private static int tag(java.nio.ByteBuffer data,int offset,int wanted){
        int count=data.getShort(offset)&65535;
        for(int i=0;i<count;i++){
            int pos=offset+2+i*12;
            if((data.getShort(pos)&65535)==wanted)return data.getInt(pos+8);
        }
        throw new IllegalArgumentException();
    }
    static Row photo(byte[] b,long date) throws IOException {
        boolean jpg=b.length>4 && (b[0]&255)==255 && (b[1]&255)==216 && (b[2]&255)==255;
        boolean png=b.length>8 && Arrays.equals(Arrays.copyOf(b,8),new byte[]{-119,80,78,71,13,10,26,10});
        if(!jpg && !png) throw new IOException("只接受 JPEG 或 PNG");
        return new Row("img",Row.b64(b),"date",jpg?taken(b,date):date,"type",jpg?"jpeg":"png");
    }
    static void validate(String kind,List<Row> rows) throws IOException {
        if(rows.isEmpty() || rows.size()>60 || !(ALBUM.equals(kind)||LIST.equals(kind))) throw new IOException("需要 1–60 项");
        int size=0;
        for(Row r:rows) {
            if(ALBUM.equals(kind)){
                byte[] b=Row.bytes(r.s("img"));
                size+=b.length;
                if(!photo(b,r.n("date")).equals(r) || size>MAX) throw new IOException("图片副本异常或总量超过 6 MiB");
            } else if(r.size()!=1 || r.s("text").isEmpty() || r.s("text").length()>512) throw new IOException("清单行无效");
        }
    }
    static byte[] pack(String kind,List<Row> rows,String sort) throws IOException {
        validate(kind,rows);
        List<Row> copy=new ArrayList<>(rows);
        if(sort.equals("日期")) copy.sort(Comparator.comparingLong(r->r.n("date")));
        if(sort.equals("倒序")) Collections.reverse(copy);
        return Row.encode(copy);
    }
    static String select(String kind,Row item,int index) {
        if(LIST.equals(kind)) return "<li>□ "+item.s("text").replace("&","&amp;").replace("<","&lt;").replace(">","&gt;")+"</li>";
        return "<img alt=\"第 "+index+" 张\" src=\"data:image/"+item.s("type")+";base64,"+item.s("img")+"\">";
    }
    static byte[] render(Row task,List<Row> rows,Exporter exporter) throws IOException {
        String kind=task.s("kind");
        validate(kind,rows);
        boolean album=kind.equals(ALBUM);
        int cover=(int)task.n("cover");
        if(cover<1 || cover>rows.size() || (album && (exporter==null || EXPORTS.get(exporter.id)!=exporter))) throw new IOException("缺少封面或导出能力");
        StringBuilder html=new StringBuilder("<!doctype html><html lang=zh><meta charset=utf-8>"
            +"<meta name=viewport content=\"width=device-width,initial-scale=1\">"
            +"<meta http-equiv=Content-Security-Policy content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\">"
            +"<title>旅行"+kind+"</title><style>body{max-width:780px;margin:3em auto;padding:1rem;background:#faf8f3;"
            +"color:#163f39;font:18px/1.8 system-ui}img{width:100%;border-radius:16px}div{display:inline-block;"
            +"vertical-align:top;width:46%;margin:2%}figure{margin:1em 0}li{list-style:none}</style><h1>旅行"+kind+"</h1>");
        if(album) html.append("<header>封面 · 第 ").append(cover).append(" 张</header>");
        else html.append("<ul>");
        for(int j=0;j<rows.size();j++){
            int i=album?(j==0?cover-1:j<cover?j-1:j):j;
            String content=select(kind,rows.get(i),i+1);
            html.append(album?exporter.layout(content,i+1):content);
        }
        return html.append(album?"</html>":"</ul></html>").toString().getBytes(UTF_8);
    }
}
