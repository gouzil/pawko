#include "pawko_album.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define REQUIRE(x) do { if (!(x)) { fprintf(stderr,"native album assertion failed at line %d\n",__LINE__); return 1; } } while (0)

int main(void) {
    static const uint8_t red[]={137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,68,174,66,96,130};
    static const uint8_t blue[]={137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,222,0,0,0,12,73,68,65,84,120,156,99,96,96,248,15,0,1,3,1,0,8,137,194,236,0,0,0,0,73,69,78,68,174,66,96,130};
    static const char *red64="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
    static const char *blue64="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC";
    PawkoPhoto photos[]={{red,sizeof(red)},{blue,sizeof(blue)}};PawkoBuffer out={0};PawkoBinding binding={0};
    REQUIRE(pawko_album_binding(0,&binding)==1);
    REQUIRE(pawko_album_binding(1,NULL)==1);
    for(uint32_t package=1;package<=2;package++){
        REQUIRE(pawko_album_binding(package,&binding)==0 && binding.package==package && binding.interface_version>0);
        REQUIRE(binding.package_major==1 && binding.package_minor==0 && binding.package_patch==0);
        REQUIRE(pawko_album_render(photos,2,2,package,binding.interface_version,&out)==0 && out.data && out.len>0);
        char *html=malloc(out.len+1);REQUIRE(html!=NULL);memcpy(html,out.data,out.len);html[out.len]='\0';
        const char *first=strstr(html,blue64),*second=strstr(html,red64);
        REQUIRE(first && second && first<second && strstr(html,package==1?"<figcaption>":"<small>"));
        free(html);pawko_album_buffer_free(out);out=(PawkoBuffer){0};
        REQUIRE(pawko_album_render(photos,2,2,package,binding.interface_version+1,&out)==1 && !out.data && out.len==0);
    }
    REQUIRE(pawko_album_render(photos,0,1,1,binding.interface_version,&out)==1 && !out.data);
    REQUIRE(pawko_album_render(photos,61,1,1,binding.interface_version,&out)==1 && !out.data);
    REQUIRE(pawko_album_render(photos,2,0,1,binding.interface_version,&out)==1 && !out.data);
    REQUIRE(pawko_album_render(photos,2,3,1,binding.interface_version,&out)==1 && !out.data);
    REQUIRE(pawko_album_render(NULL,2,1,1,binding.interface_version,&out)==1 && !out.data);
    REQUIRE(pawko_album_render(photos,2,1,1,binding.interface_version,NULL)==1);
    const size_t limit=6u*1024u*1024u;uint8_t *bytes=calloc(limit+1,1);REQUIRE(bytes!=NULL);
    memcpy(bytes,red,sizeof(red));PawkoPhoto big={bytes,limit};
    REQUIRE(pawko_album_render(&big,1,1,1,binding.interface_version,&out)==0 && out.data);
    pawko_album_buffer_free(out);out=(PawkoBuffer){0};big.len=limit+1;
    REQUIRE(pawko_album_render(&big,1,1,1,binding.interface_version,&out)==1 && !out.data && out.len==0);
    free(bytes);puts("NATIVE_ALBUM_ABI_PASS layouts=2 cover=2 boundary=6MiB frees=3");return 0;
}
