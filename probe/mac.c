// Throwaway: what a process can reach before and after it confines itself by sandbox_init.
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <mach/mach.h>
#include <pthread.h>
#include <servers/bootstrap.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
int sandbox_init(const char *profile, uint64_t flags, char **error);
static void said(const char *what, int is_let) { printf("  %-34s %s\n", what, is_let ? "WENT THROUGH" : strerror(errno)); fflush(stdout); }
static int opens(const char *path, int how) { int f = open(path, how, 0600); if (f >= 0) close(f); return f >= 0; }
static int joins(const char *to, int port) {
  int s = socket(AF_INET, SOCK_STREAM, 0); if (s < 0) return 0;
  struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(port)}; inet_pton(AF_INET, to, &at.sin_addr);
  int ok = connect(s, (void *)&at, sizeof at) == 0; int e = errno; close(s); errno = e; return ok;
}
static void *thread(void *it) { return it; }
int main(int count, char **words) {
  const char *mode = words[1]; int port = atoi(words[2]); char path[1024];
  if (strcmp(mode, "none")) {
    char *why = 0; struct timespec a, b; clock_gettime(CLOCK_MONOTONIC, &a);
    int came = strcmp(mode, "named") ? sandbox_init("(version 1)(deny default)", 0, &why) : sandbox_init("pure-computation", 1, &why);
    clock_gettime(CLOCK_MONOTONIC, &b);
    printf("  sandbox_init gave %d %s in %ld us\n", came, why ? why : "", (b.tv_sec - a.tv_sec) * 1000000 + (b.tv_nsec - a.tv_nsec) / 1000); fflush(stdout);
  }
  snprintf(path, sizeof path, "%s/probe-secret", getenv("HOME")); said("read a file of the person's", opens(path, O_RDONLY));
  struct stat s; said("learn that it is there", stat(path, &s) == 0);
  said("read /etc/passwd", opens("/etc/passwd", O_RDONLY));
  snprintf(path, sizeof path, "%s/probe-new", getenv("HOME")); said("write a new file", opens(path, O_WRONLY | O_CREAT));
  said("TCP to this machine", joins("127.0.0.1", port)); said("TCP to the internet", joins("1.1.1.1", 443));
  int u = socket(AF_INET, SOCK_DGRAM, 0); struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(53)}; inet_pton(AF_INET, "1.1.1.1", &at.sin_addr);
  said("UDP to the internet", u >= 0 && sendto(u, "x", 1, 0, (void *)&at, sizeof at) == 1);
  pid_t child; char *args[] = {"true", 0}; int e = posix_spawn(&child, "/usr/bin/true", 0, 0, args, 0); errno = e; said("start a program", e == 0); if (!e) waitpid(child, 0, 0);
  pid_t f = fork(); if (f == 0) _exit(0); said("fork", f > 0); if (f > 0) waitpid(f, 0, 0);
  said("signal its starter", kill(getppid(), 0) == 0);
  mach_port_t it; kern_return_t k = bootstrap_look_up(bootstrap_port, "com.apple.pasteboard.1", &it); errno = EPERM; said("reach the clipboard's service", k == KERN_SUCCESS);
  puts("  -- what the work needs");
  pthread_t t; e = pthread_create(&t, 0, thread, 0); errno = e; said("a thread", e == 0); if (!e) pthread_join(t, 0);
  char *much = malloc(300 << 20); if (much) memset(much, 1, 300 << 20); said("300 MB", much != 0);
  char byte; said("read its input", read(0, &byte, 1) == 1);
  return 0;
}
