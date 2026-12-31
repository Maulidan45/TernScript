// Windows-only UTF-8 output bridge. Never change the shared console code page.
// The compiler passes NUL-terminated UTF-8 strings (not a format argument).
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void tern_output_error(void) {
    fputs("TERN-R0505: output failed\n", stderr);
    exit(74);
}

void tern_win_print_cstr(const char *s) {
    if (!s) tern_output_error();
    size_t len = strlen(s);
    if (!len) return;
    HANDLE h = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode;
    if (h == NULL || h == INVALID_HANDLE_VALUE) tern_output_error();
    if (!GetConsoleMode(h, &mode)) {
        // File or pipe: byte-preserving UTF-8 on the CRT stream; normal CRT
        // newline handling remains unchanged.
        if (fwrite(s, 1, len, stdout) != len) tern_output_error();
        return;
    }
    // Flush numeric printf/putchar output before direct Unicode console output.
    if (fflush(stdout) != 0) tern_output_error();
    WCHAR wide[4096];
    while (len) {
        size_t n = len > 4096 ? 4096 : len;
        // Do not divide a UTF-8 sequence at a chunk boundary.
        if (n < len) {
            while (n && (((unsigned char)s[n] & 0xC0u) == 0x80u)) --n;
            if (!n) tern_output_error();
        }
        int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, s,
                                         (int)n, wide, 4096);
        if (count <= 0) tern_output_error();
        DWORD offset = 0;
        while (offset < (DWORD)count) {
            DWORD written = 0;
            if (!WriteConsoleW(h, wide + offset, (DWORD)count - offset, &written, NULL)
                    || !written || written > (DWORD)count - offset)
                tern_output_error();
            offset += written;
        }
        s += n;
        len -= n;
    }
}
