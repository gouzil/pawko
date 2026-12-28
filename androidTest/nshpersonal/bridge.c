#include <jni.h>
#include <stdint.h>
#include <stddef.h>
extern int64_t personal_probe_invoke(int32_t op,const uint8_t *data,size_t len);
JNIEXPORT jlong JNICALL Java_pawko_nshpersonal_PersonalProbe_nativeCall(JNIEnv *env,jclass cls,jint op,jbyteArray data){
    (void)cls;if(!data)return 0;jsize len=(*env)->GetArrayLength(env,data);if(len<0||len>100000)return 0;
    jbyte *bytes=(*env)->GetByteArrayElements(env,data,0);if(!bytes)return 0;
    jlong result=personal_probe_invoke(op,(const uint8_t*)bytes,(size_t)len);
    (*env)->ReleaseByteArrayElements(env,data,bytes,JNI_ABORT);return result;
}
