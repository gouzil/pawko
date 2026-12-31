#include "pawko_album.h"
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>
int main(int argc,char **argv) {
    if (argc!=2) return 2;
    int fd=open(argv[1],O_RDONLY|O_NOFOLLOW|O_CLOEXEC);
    if (fd<0) return 3;
    int32_t source=fd; PawkoBuffer out={0};
    uint32_t result=pawko_album_render_fds(&source,1,1,2,1,&out);
    close(fd);
    if (result!=0) return 4;
    fwrite(out.data,1,out.len,stdout);
    pawko_album_buffer_free(out);
    return 0;
}
