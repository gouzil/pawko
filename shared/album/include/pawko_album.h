#ifndef PAWKO_ALBUM_H
#define PAWKO_ALBUM_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct { const uint8_t *data; size_t len; } PawkoPhoto;
typedef struct { uint8_t *data; size_t len; } PawkoBuffer;
typedef struct { uint32_t package, interface_version, package_major, package_minor, package_patch; } PawkoBinding;
/* Returns 0 and registry metadata for a known package; no implementation is started. */
uint32_t pawko_album_binding(uint32_t package, PawkoBinding *out);
/* Caller supplies authorized copies and valid pointers; cover is 1-based.
 * package: 1 = album, 2 = compact; interface_version is currently 1.
 * 0 = rendered, 1 = denied/invalid, 2 = internal error. No file I/O occurs. */
uint32_t pawko_album_render(const PawkoPhoto *photos, size_t count, size_t cover,
                            uint32_t package, uint32_t interface_version, PawkoBuffer *out);
/* Denies by default until a trusted source-grant backend exists. Experimental isolated builds only:
 * read-only regular-file descriptors remain owned by the host; this reads bounded copies. */
uint32_t pawko_album_render_fds(const int32_t *fds, size_t count, size_t cover,
                                uint32_t package, uint32_t interface_version, PawkoBuffer *out);
/* Only release an unmodified successful result, exactly once. */
void pawko_album_buffer_free(PawkoBuffer buffer);
#ifdef __cplusplus
}
#endif
#endif
