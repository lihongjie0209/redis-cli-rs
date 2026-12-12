/* Numeric-only libc observations, not hiredis flags=0/NSS or CLI parity.
 * Reference shape: pinned Redis deps/hiredis/net.c:552-572 (six-byte service,
 * AF_INET then AF_INET6 only on resolver failure). AI_NUMERICHOST is deliberate.
 * No connect, external DNS, assertion invocation, faults or configuration writes.
 */
/* Darwin exposes mkdtemp through its public full namespace, not the strict
 * POSIX selector used by the Linux portability control. No ABI declarations.
 */
#if defined(__APPLE__)
#define _DARWIN_C_SOURCE 1
#else
#define _POSIX_C_SOURCE 200809L
#endif
#include <assert.h>
#include <errno.h>
#include <netdb.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define TEXT_INNER(value) #value
#define TEXT(value) TEXT_INNER(value)

static void hex(const void *bytes, size_t length) {
    const unsigned char *data = bytes;
    putchar('"');
    for (size_t i = 0; i < length; i++) printf("%02x", (unsigned int)data[i]);
    putchar('"');
}
static void string_hex(const char *text) { hex(text, strlen(text)); }

static void resolve_case(const char *host, int port) {
    char service[6];
    int printed = snprintf(service, sizeof(service), "%d", port);
    struct addrinfo hints, *result = NULL;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_INET;
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_flags = AI_NUMERICHOST;
    printf("{\"host_hex\":"); string_hex(host);
    printf(",\"input_port\":%d,\"service_hex\":", port); string_hex(service);
    printf(",\"snprintf_return\":%d,\"buffer_size\":6,\"flags\":[\"AI_NUMERICHOST\"],\"tries\":[", printed);
    for (int attempt = 0; attempt < 2; attempt++) {
        errno = 0;
        int code = getaddrinfo(host, service, &hints, &result);
        int saved_errno = errno;
        if (attempt) putchar(',');
        printf("{\"family\":\"%s\",\"code\":%d,\"errno\":%d,\"gai_error_hex\":",
               hints.ai_family == AF_INET ? "AF_INET" : "AF_INET6", code, saved_errno);
        string_hex(code ? gai_strerror(code) : "");
        printf(",\"addresses\":[");
        int first = 1;
        if (code == 0) {
            for (const struct addrinfo *entry = result; entry; entry = entry->ai_next) {
                if (!first) putchar(',');
                first = 0;
                printf("{\"family\":%d,\"port\":", entry->ai_family);
                if (entry->ai_family == AF_INET && entry->ai_addr && entry->ai_addrlen >= sizeof(struct sockaddr_in)) {
                    printf("%u", (unsigned int)ntohs(((const struct sockaddr_in *)entry->ai_addr)->sin_port));
                } else if (entry->ai_family == AF_INET6 && entry->ai_addr && entry->ai_addrlen >= sizeof(struct sockaddr_in6)) {
                    printf("%u", (unsigned int)ntohs(((const struct sockaddr_in6 *)entry->ai_addr)->sin6_port));
                } else printf("null");
                putchar('}');
            }
            freeaddrinfo(result);
            result = NULL;
        }
        printf("]}");
        if (code == 0) break;
        hints.ai_family = AF_INET6;
    }
    printf("]}");
}

struct fs_case { const char *name; const char *operation; int created; };

int main(void) {
    const char raw_directory[] = { 'd','i','r','-',(char)0xff,0 };
    const char raw_file[] = { 'f','i','l','e','-',(char)0xff,0 };
    struct fs_case cases[] = {
        { "ascii-dir", "mkdir", 0 }, { "ascii-file", "fopen", 0 },
        { raw_directory, "mkdir", 0 }, { raw_file, "fopen", 0 }
    };
    char temporary[] = "/tmp/rcli-macos-libc-oracle-XXXXXX";
    errno = 0;
    char *root = mkdtemp(temporary);
    int root_errno = errno;
    int healthy = root != NULL;
    printf("{\"schema_version\":1,\"scope\":\"Numeric libc and owned filesystem observations only; not hiredis flags=0/NSS, full resolver, Rust, or CLI compatibility.\",");
    printf("\"timeout\":{\"errno\":%d,\"strerror_hex\":", ETIMEDOUT);
    string_hex(strerror(ETIMEDOUT));
    printf("},\"public_headers\":{\"stdout_expansion_hex\":"); string_hex(TEXT(stdout));
    printf(",\"stderr_expansion_hex\":"); string_hex(TEXT(stderr));
    printf(",\"assert_expansion_hex\":"); string_hex(TEXT(assert(1)));
    printf(",\"assert_invoked\":false},\"resolver\":[");
    const char *hosts[] = { "127.0.0.1", "::1" };
    const int ports[] = { 85537, 200017, -1 };
    int first = 1;
    for (size_t h = 0; h < sizeof(hosts) / sizeof(hosts[0]); h++) {
        for (size_t p = 0; p < sizeof(ports) / sizeof(ports[0]); p++) {
            if (!first) putchar(',');
            first = 0;
            resolve_case(hosts[h], ports[p]);
        }
    }
    printf("],\"fixture\":{\"created\":%s,\"errno\":%d},\"filesystem\":[", root ? "true" : "false", root_errno);
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
        if (i) putchar(',');
        printf("{\"operation\":\"%s\",\"leaf_hex\":", cases[i].operation); string_hex(cases[i].name);
        if (root) {
            char path[sizeof(temporary) + 32];
            int length = snprintf(path, sizeof(path), "%s/%s", root, cases[i].name);
            if (length < 0 || (size_t)length >= sizeof(path)) return 2;
            errno = 0;
            int code;
            int saved_errno;
            if (!strcmp(cases[i].operation, "mkdir")) {
                code = mkdir(path, 0700);
                saved_errno = errno;
                cases[i].created = code == 0;
                printf(",\"return\":%d,\"errno\":%d,\"error_hex\":", code, saved_errno);
                string_hex(code ? strerror(saved_errno) : "");
                printf(",\"fclose_return\":null");
            } else {
                FILE *file = fopen(path, "wb");
                saved_errno = errno;
                cases[i].created = file != NULL;
                printf(",\"return\":%d,\"errno\":%d,\"error_hex\":", file ? 0 : -1, saved_errno);
                string_hex(file ? "" : strerror(saved_errno));
                int closed = file ? fclose(file) : 0;
                printf(",\"fclose_return\":");
                if (file) printf("%d", closed); else printf("null");
            }
        } else printf(",\"return\":null,\"errno\":null,\"error_hex\":\"\",\"fclose_return\":null");
        putchar('}');
    }
    printf("],\"cleanup\":[");
    first = 1;
    for (size_t i = 0; root && i < sizeof(cases) / sizeof(cases[0]); i++) {
        if (!cases[i].created) continue;
        char path[sizeof(temporary) + 32];
        int length = snprintf(path, sizeof(path), "%s/%s", root, cases[i].name);
        if (length < 0 || (size_t)length >= sizeof(path)) return 2;
        errno = 0;
        int code = !strcmp(cases[i].operation, "mkdir") ? rmdir(path) : unlink(path);
        int saved_errno = errno;
        if (code) healthy = 0;
        if (!first) putchar(',');
        first = 0;
        printf("{\"leaf_hex\":"); string_hex(cases[i].name);
        printf(",\"return\":%d,\"errno\":%d}", code, saved_errno);
    }
    if (root) {
        errno = 0;
        int code = rmdir(root);
        int saved_errno = errno;
        if (code) healthy = 0;
        if (!first) putchar(',');
        printf("{\"logical_root\":\"owned-temporary\",\"return\":%d,\"errno\":%d}", code, saved_errno);
    }
    if (fflush(stderr) != 0) healthy = 0; /* Observe public stderr interface; no payload. */
    printf("],\"healthy\":%s}\n", healthy ? "true" : "false");
    if (fflush(stdout) != 0) return 1;
    return healthy ? 0 : 1;
}
