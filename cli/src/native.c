#include <stdint.h>
#include <stdio.h>
#include <webp/encode.h>
#include <webp/mux.h>
#include <turbojpeg.h>

// Buffer lifetime ends in the caller via the corresponding codec allocator.
void kp_free(uint8_t *buf, int jpeg) {
#ifdef tj3Init
    if (jpeg) tj3Free(buf); else WebPFree(buf);
#else
    if (jpeg) tjFree(buf); else WebPFree(buf);
#endif
}
size_t kp_optimize(const uint8_t *src, size_t len, int progressive, uint8_t **out){
#ifdef tj3Init
    tjhandle h=tj3Init(TJINIT_TRANSFORM);
    if (!h) return 0;
    size_t size=0;
    tjtransform t={0};
    t.options=TJXOPT_OPTIMIZE | (progressive?TJXOPT_PROGRESSIVE:0);
    int rc=tj3Transform(h,src,len,1,out,&size,&t);
    tj3Destroy(h);
    return rc==0 ? size : 0;
#else
    (void)progressive;
    tjhandle h=tjInitTransform();
    if (!h) return 0;
    unsigned long size=0;
    tjtransform t={0};
#ifdef TJXOPT_OPTIMIZE
    t.options |= TJXOPT_OPTIMIZE;
#endif
#ifdef TJXOPT_PROGRESSIVE
    if (progressive) t.options |= TJXOPT_PROGRESSIVE;
#endif
    int rc=tjTransform(h,src,(unsigned long)len,1,out,&size,&t,0);
    tjDestroy(h);
    return rc==0 ? (size_t)size : 0;
#endif
}
size_t kp_webp(const uint8_t *src,int width,int height,int quality,int level,
               const uint8_t *icc,size_t icc_len,const uint8_t *exif,size_t exif_len,uint8_t **out){
    WebPConfig cfg;
    WebPPicture pic;
    if (!WebPConfigInit(&cfg)||!WebPPictureInit(&pic)) return 0;
    if (level) {
        if(!WebPConfigLosslessPreset(&cfg,level))return 0;
        cfg.exact=1;
    } else {
        cfg.quality=quality;
        cfg.method=6;
        cfg.pass=6;
        cfg.autofilter=1;
        cfg.preprocessing=2;
        cfg.use_sharp_yuv=1;
    }
    // Single-threaded for 100% bit-exact determinism across all Mac models.
    cfg.thread_level=0;
    cfg.low_memory=0;
    if (!WebPValidateConfig(&cfg)) return 0;
    WebPMemoryWriter writer;
    WebPMemoryWriterInit(&writer);
    pic.width=width;pic.height=height;pic.use_argb=1;
    pic.writer=WebPMemoryWrite;pic.custom_ptr=&writer;
    int ok=WebPPictureImportRGBA(&pic,src,width*4)&&WebPEncode(&cfg,&pic);
    WebPPictureFree(&pic);
    if (!ok){WebPMemoryWriterClear(&writer);return 0;}
    if (!icc_len&&!exif_len){*out=writer.mem;return writer.size;}
    WebPData buf={writer.mem,writer.size},profile={icc,icc_len},metadata={exif,exif_len},result={0};
    WebPMux *mux=WebPMuxCreate(&buf,0);
    ok=mux&&(!icc_len||WebPMuxSetChunk(mux,"ICCP",&profile,0)==WEBP_MUX_OK)
          &&(!exif_len||WebPMuxSetChunk(mux,"EXIF",&metadata,0)==WEBP_MUX_OK)
          && WebPMuxAssemble(mux,&result)==WEBP_MUX_OK;
    WebPMuxDelete(mux);WebPMemoryWriterClear(&writer);
    if(!ok){WebPDataClear(&result);return 0;}
    *out=(uint8_t*)result.bytes;return result.size;
}
