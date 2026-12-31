#include "windows.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <iconv.h>
void tern_win_print_cstr(const char *s);
HANDLE GetStdHandle(DWORD code) { assert(code==STD_OUTPUT_HANDLE);return (void*)1; }
int GetConsoleMode(HANDLE h,DWORD *mode) { assert(h==(void*)1);*mode=1;return getenv("REDIRECT")==NULL; }
int MultiByteToWideChar(unsigned cp,DWORD flags,const char *src,int len,WCHAR *dest,int cap) {
    assert(cp==CP_UTF8 && flags==MB_ERR_INVALID_CHARS && len<=4096);
    iconv_t cd=iconv_open("UTF-16LE","UTF-8");
    assert(cd!=(iconv_t)-1);
    size_t input=(size_t)len,output=2*(size_t)cap;
    char *in=(char*)src,*out=(char*)dest;
    size_t r=iconv(cd,&in,&input,&out,&output);iconv_close(cd);
    return r==(size_t)-1||input ? 0 : (int)((2*(size_t)cap-output)/2);
}
int WriteConsoleW(HANDLE h,const WCHAR *src,DWORD len,DWORD *written,void *reserved) {
    assert(h==(void*)1 && !reserved && len<=4096);
    if(getenv("FAIL")) return 0;
    if(getenv("PARTIAL") && len>1024) {
        len=1024;
        if(src[len-1]>=0xd800 && src[len-1]<=0xdbff) --len;
    }
    iconv_t cd=iconv_open("UTF-8","UTF-16LE");
    assert(cd!=(iconv_t)-1);char buf[16384],*in=(char*)src,*out=buf;
    size_t input=2*(size_t)len,output=sizeof(buf);
    size_t r=iconv(cd,&in,&input,&out,&output);iconv_close(cd);
    assert(r!=(size_t)-1 && input==0);
    size_t n=sizeof(buf)-output;assert(fwrite(buf,1,n,stdout)==n);
    *written=len;return 1;
}
int main(int argc,char **argv) {
    assert(argc==2);
    printf("before:42\n");
    tern_win_print_cstr(argv[1]);
    printf("\nafter:7\n");
    return 0;
}
