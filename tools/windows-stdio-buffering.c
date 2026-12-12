/* Standalone standard MinGW CRT oracle; no Redis code or product forwarding. */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(int argc, char **argv) {
    const char bytes[] = "notice\npayload\n";
    DWORD count = 0;
    char token;
    if (argc != 2) return 2;
    if (fwrite(bytes, 1, sizeof(bytes)-1, stdout) != sizeof(bytes)-1) return 3;
    /* stderr gate proves fwrite returned; do not fflush stdout or use CRT
     * input routines that might flush tied streams. */
    fputs("FWRITE_RETURNED\n", stderr);
    fflush(stderr);
    if (!ReadFile(GetStdHandle(STD_INPUT_HANDLE), &token, 1, &count, NULL) || count != 1) return 4;
    if (strcmp(argv[1], "exitprocess") == 0) ExitProcess(0);
    if (strcmp(argv[1], "normal") == 0) return 0;
    return 5;
}
