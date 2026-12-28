#include <jni.h>
#include <stdint.h>
#include <stddef.h>

extern int64_t pawko_android_album_invoke(int32_t op, const uint8_t *data, size_t len);
JNIEXPORT jlong JNICALL Java_pawko_NshAlbumBridge_invoke(JNIEnv *env, jclass cls, jint op, jbyteArray data) {
    (void) cls;
    if (!data) return -1;
    jsize len = (*env)->GetArrayLength(env, data);
    if (len < 0 || len > 1000000) return -1;
    jbyte *bytes = (*env)->GetByteArrayElements(env, data, NULL);
    if (!bytes) return -1;
    jlong result = pawko_android_album_invoke(op, (const uint8_t *)bytes, (size_t)len);
    (*env)->ReleaseByteArrayElements(env, data, bytes, JNI_ABORT);
    return result;
}
