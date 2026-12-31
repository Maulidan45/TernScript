#ifndef TERN_TEST_WINDOWS_H
#define TERN_TEST_WINDOWS_H
#include <stddef.h>
#include <stdint.h>
typedef void *HANDLE;
typedef uint32_t DWORD;
typedef uint16_t WCHAR;
#define NULL_HANDLE ((void*)0)
#define INVALID_HANDLE_VALUE ((void*)(intptr_t)-1)
#define STD_OUTPUT_HANDLE ((DWORD)-11)
#define CP_UTF8 65001
#define MB_ERR_INVALID_CHARS 8
HANDLE GetStdHandle(DWORD code);
int GetConsoleMode(HANDLE h,DWORD *mode);
int MultiByteToWideChar(unsigned cp,DWORD flags,const char *src,int len,WCHAR *dest,int cap);
int WriteConsoleW(HANDLE h,const WCHAR *src,DWORD len,DWORD *written,void *reserved);
#endif
