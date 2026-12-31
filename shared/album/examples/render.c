#include "pawko_album.h"
#include <stdio.h>
#include <string.h>
int main(void) {
    static const uint8_t png[]={137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,68,174,66,96,130};
    PawkoBinding binding={0};
    if (pawko_album_binding(1,&binding)!=0 || binding.interface_version!=1 || binding.package_major!=1) return 3;
    PawkoPhoto photo={png,sizeof(png)}; PawkoBuffer out={0};
    if (pawko_album_render(&photo,1,1,1,1,&out)!=0 || !out.data || out.len==0) return 1;
    fwrite(out.data,1,out.len,stdout);
    pawko_album_buffer_free(out);
    if (pawko_album_render(&photo,1,1,1,2,&out)!=1 || out.data) return 2;
    return 0;
}
