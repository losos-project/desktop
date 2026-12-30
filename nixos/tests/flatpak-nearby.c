/* Asks the local network over mDNS which LosOS boxes there are, as the LosOS
 * app does: one question from a port of its own. Says how many answers came,
 * and whether one has the address the only argument is. */
#include <arpa/inet.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

static const unsigned char QUESTION[] = "\0\0\0\0\0\1\0\0\0\0\0\0\6_losos\4_tcp\5local\0\0\14\200\1";

static int has(const unsigned char *in, size_t size, const void *what, size_t length)
{
    for (size_t at = 0; at + length <= size; at++)
        if (memcmp(in + at, what, length) == 0)
            return 1;
    return 0;
}

int main(int argc, char **argv)
{
    unsigned char packet[9000];
    struct in_addr address;
    struct timeval patience = { .tv_sec = 5 };
    struct sockaddr_in group = { .sin_family = AF_INET, .sin_port = htons(5353) };
    int asks = socket(AF_INET, SOCK_DGRAM, 0), answers = 0, found = 0;

    if (argc != 2 || inet_pton(AF_INET, argv[1], &address) != 1 || asks < 0)
        return fprintf(stderr, "usage: nearby ADDRESS\n"), 2;
    inet_pton(AF_INET, "224.0.0.251", &group.sin_addr);
    setsockopt(asks, SOL_SOCKET, SO_RCVTIMEO, &patience, sizeof patience);
    if (sendto(asks, QUESTION, sizeof QUESTION - 1, 0, (struct sockaddr *)&group, sizeof group) < 0)
        perror("asking");
    for (;;) {
        ssize_t size = recv(asks, packet, sizeof packet, 0);
        if (size < 0)
            break;
        answers++;
        found |= has(packet, (size_t)size, &address, sizeof address);
    }
    printf("answers=%d\nfound=%d\n", answers, found);
    return 0;
}
