#include <jni.h>
#include <stdint.h>
extern char *service_probe_call(int32_t,const char *);
extern void service_probe_free(char *);
JNIEXPORT jstring JNICALL Java_pawko_nshservice_ServiceProbe_call(JNIEnv *e,jclass c,jint op,jstring data){
    (void)c;if(!data)return 0;const char *in=(*e)->GetStringUTFChars(e,data,0);if(!in)return 0;
    char *out=service_probe_call(op,in);(*e)->ReleaseStringUTFChars(e,data,in);if(!out)return 0;
    jstring result=(*e)->NewStringUTF(e,out);service_probe_free(out);return result;
}
