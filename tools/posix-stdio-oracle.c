/* Native POSIX stdio layer only, not an upstream redis-cli implementation. */
#include <stdio.h>
#include <unistd.h>

int main(void) {
    const char bytes[] = "notice\npayload\n";
    char token;
    if (fwrite(bytes, 1, sizeof(bytes) - 1, stdout) != sizeof(bytes) - 1)
        return 2;
    /* Prove fwrite returned without flushing stdout or using FILE input. */
    if (fputs("READY\n", stderr) == EOF || fflush(stderr) != 0)
        return 3;
    if (read(STDIN_FILENO, &token, 1) != 1)
        return 4;
    return 0; /* Normal C termination flushes stdout. */
}
