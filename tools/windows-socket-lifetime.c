/* Test-only standard Winsock lifetime oracle. No Redis/hiredis code.
 * Two fixed, complete pipe-fixture responses; no parser or CLI delegation. */
#include <winsock2.h>
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static void record(const char *api, int result) {
    printf("{\"api\":\"%s\",\"result\":%d,\"wsa_error\":%d}\n",
           api, result, result == SOCKET_ERROR ? WSAGetLastError() : 0);
    fflush(stdout);
}
int main(int argc, char **argv) {
    WSADATA data;
    struct sockaddr_in address;
    SOCKET sock;
    const char marker[] = "0123456789abcdefghij";
    const char request[] = "*1\r\n$4\r\nPING\r\n\r\n*2\r\n$4\r\nECHO\r\n$20\r\n0123456789abcdefghij\r\n";
    const char *expected;
    char response[128];
    int rc, offset = 0, length;
    if (argc != 4) return 2;
    (void)marker;
    rc = WSAStartup(MAKEWORD(2,2), &data); record("WSAStartup", rc);
    if (rc) return 3;
    sock = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    record("socket", sock == INVALID_SOCKET ? SOCKET_ERROR : 0);
    if (sock == INVALID_SOCKET) return 4;
    memset(&address, 0, sizeof(address));
    address.sin_family = AF_INET;
    address.sin_port = htons((unsigned short)atoi(argv[1]));
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    rc = connect(sock, (const struct sockaddr *)&address, sizeof(address)); record("connect", rc);
    if (rc) return 5;
    length = (int)sizeof(request)-1;
    while (offset < length) {
        rc = send(sock, request+offset, length-offset, 0); record("send", rc);
        if (rc <= 0) return 6;
        offset += rc;
    }
    expected = strcmp(argv[2], "buffered-eof") == 0 ? "-ERR owned\r\n+OK\r\n" : "+PONG\r\n$20\r\n0123456789abcdefghij\r\n";
    length = (int)strlen(expected); offset = 0;
    while (offset < length) {
        rc = recv(sock, response+offset, length-offset, 0); record("recv", rc);
        if (rc <= 0) return 7;
        offset += rc;
    }
    if (memcmp(response, expected, length)) return 8;
    printf("{\"complete_expected_response\":true,\"length\":%d}\n", length); fflush(stdout);
    if (strcmp(argv[2], "buffered-eof") == 0) {
        rc = recv(sock, response, 1, 0); record("recv_eof", rc);
        if (rc != 0) return 9;
    }
    if (strcmp(argv[3], "shutdown-close") == 0) {
        rc = shutdown(sock, SD_SEND); record("shutdown_SD_SEND", rc);
        if (rc) return 10;
    }
    if (strcmp(argv[3], "exit") != 0) {
        rc = closesocket(sock); record("closesocket", rc);
        if (rc) return 11;
    }
    puts("{\"finish\":\"ExitProcess\"}"); fflush(stdout);
    ExitProcess(0);
}
