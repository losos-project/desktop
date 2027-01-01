/* What a Flatpak app is let do, one line for each thing it tries: "ok", or
 * the error it gets (flatpak-sandbox.nix). An argument is the name of an
 * abstract socket of the host's to try. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/shm.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <sys/un.h>
#include <termios.h>
#include <unistd.h>

#include <linux/netlink.h>

static void say(const char *what, long result) {
  printf("%s=%s\n", what, result >= 0 ? "ok" : strerror(errno));
}

/* Every pointer is null, so a call that does get through does nothing. */
static void call(const char *what, long number) {
  say(what, syscall(number, -1, 0, 0, 0, 0, 0));
}

static void open_socket(const char *what, int family, int type, int protocol) {
  int fd = socket(family, type | SOCK_CLOEXEC, protocol);
  say(what, fd);
  if (fd >= 0)
    close(fd);
}

/* A socket of its own, then one that something else listens on. */
static void abstract_socket(const char *what, const char *name, int listens) {
  struct sockaddr_un address = {.sun_family = AF_UNIX};
  socklen_t size = offsetof(struct sockaddr_un, sun_path) + 1 + strlen(name);
  int server = socket(AF_UNIX, SOCK_STREAM, 0);
  int client = socket(AF_UNIX, SOCK_STREAM, 0);

  strncpy(address.sun_path + 1, name, sizeof address.sun_path - 2);
  if (listens && (bind(server, (void *)&address, size) || listen(server, 1)))
    say("bind", -1);
  say(what, connect(client, (void *)&address, size));
  close(client);
  close(server);
}

/* As Android's runtime reads the instruction that failed. */
static void own_memory(void) {
  char from = 1, to = 0;
  struct iovec there = {&from, 1}, here = {&to, 1};
  say("own_memory", process_vm_readv(getpid(), &here, 1, &there, 1, 0));
}

static void say_map(const char *what, void *at) {
  say(what, at == MAP_FAILED ? -1 : 0);
}

/* The ways to machine code of its own: memory for both, memory turned into
 * it, and one file mapped twice. A program's own file is none of them. */
static void machine_code(void) {
  enum { SIZE = 4096, BOTH = PROT_READ | PROT_WRITE, RUN = PROT_READ | PROT_EXEC };
  int anonymous = MAP_PRIVATE | MAP_ANONYMOUS;
  int memory = memfd_create("code", 0);
  int shared = shmget(IPC_PRIVATE, SIZE, 0700);
  void *page = mmap(NULL, SIZE, BOTH, anonymous, -1, 0);

  say_map("jit_both", mmap(NULL, SIZE, BOTH | PROT_EXEC, anonymous, -1, 0));
  say("jit_turned", mprotect(page, SIZE, RUN));
  ftruncate(memory, SIZE);
  say_map("jit_file", mmap(NULL, SIZE, RUN, MAP_SHARED, memory, 0));
  say_map("jit_shared", shmat(shared, NULL, SHM_EXEC));
  shmctl(shared, IPC_RMID, NULL);
  say_map("own_program", mmap(NULL, SIZE, RUN, MAP_PRIVATE, open("/proc/self/exe", O_RDONLY), 0));
}

int main(int argc, char **argv) {
  int discipline = 0;

  call("io_uring_setup", SYS_io_uring_setup);
  call("io_uring_enter", SYS_io_uring_enter);
  call("io_uring_register", SYS_io_uring_register);
  call("userfaultfd", SYS_userfaultfd);
  call("bpf", SYS_bpf);
  call("fanotify_init", SYS_fanotify_init);
  call("open_by_handle_at", SYS_open_by_handle_at);
  call("open_tree_attr", 467);
  call("process_vm_writev", SYS_process_vm_writev);
  call("pidfd_getfd", SYS_pidfd_getfd);
  call("ptrace", SYS_ptrace);
  own_memory();
  machine_code();
  say("line_discipline", ioctl(open("/dev/ptmx", O_RDWR | O_NOCTTY), TIOCSETD, &discipline));

  open_socket("tcp", AF_INET, SOCK_STREAM, 0);
  open_socket("tcp_named", AF_INET6, SOCK_STREAM, IPPROTO_TCP);
  open_socket("udp", AF_INET6, SOCK_DGRAM, 0);
  open_socket("sctp", AF_INET, SOCK_STREAM, IPPROTO_SCTP);
  open_socket("sctp_unnamed", AF_INET6, SOCK_SEQPACKET, 0);
  open_socket("udplite", AF_INET, SOCK_DGRAM, 136);
  open_socket("netlink_route", AF_NETLINK, SOCK_RAW, NETLINK_ROUTE);
  open_socket("netlink_uevent", AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT);
  open_socket("netlink_netfilter", AF_NETLINK, SOCK_RAW, NETLINK_NETFILTER);
  open_socket("netlink_sockets", AF_NETLINK, SOCK_RAW, NETLINK_SOCK_DIAG);
  open_socket("vsock", AF_VSOCK, SOCK_STREAM, 0);

  abstract_socket("own_abstract", "losos-probe", 1);
  if (argc > 1)
    abstract_socket("host_abstract", argv[1], 0);
  return 0;
}
