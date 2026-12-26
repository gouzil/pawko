package pawko;

import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.*;
import javax.imageio.ImageIO;

public class Fixtures {
    public static void main(String[] args) throws IOException {
        File dir=new File(args[0],"travel");
        dir.mkdirs();
        for(int i=1;i<=12;i++){
            BufferedImage photo=new BufferedImage(480,320,BufferedImage.TYPE_INT_RGB);
            Graphics2D g=photo.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON);
            g.setColor(new Color(0xf6dfb8)); g.fillRect(0,0,480,320);
            g.setColor(new Color(0xe97e54)); g.fillOval(120+i*14,44,105,105);
            for(int j=0;j<3;j++){
                g.setColor(new Color(42+28*(2-j),92+22*(2-j),89+24*(2-j)));
                g.fillPolygon(new int[]{0,120+j*86,480,480,0},new int[]{160+j*38,80+j*52+i*2,180+j*30,320,320},5);
            }
            g.setFont(new Font("SansSerif",Font.BOLD,45)); g.setColor(Color.WHITE);
            g.drawString("TRIP  /  "+(i<10?"0":"")+i,24,284);
            g.dispose();
            ImageIO.write(photo,"png",new File(dir,i+".png"));
        }
    }
}
