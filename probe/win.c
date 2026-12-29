// Throwaway: what a child can reach, started plainly, as one that lowers its own integrity, and in an AppContainer.
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <userenv.h>
#include <sddl.h>
#include <stdio.h>
#pragma comment(lib, "ws2_32")
#pragma comment(lib, "userenv")
#pragma comment(lib, "advapi32")
#pragma comment(lib, "user32")
static void said(const char *what, int is_let, DWORD error) { if (is_let) printf("  %-34s WENT THROUGH\n", what); else printf("  %-34s refused, %lu\n", what, error); fflush(stdout); }
static void opens(const char *what, const char *path, DWORD access, DWORD how) { HANDLE f = CreateFileA(path, access, 7, 0, how, 0, 0); said(what, f != INVALID_HANDLE_VALUE, GetLastError()); if (f != INVALID_HANDLE_VALUE) CloseHandle(f); }
static void joins(const char *what, const char *to, int port) {
  SOCKET s = socket(AF_INET, SOCK_STREAM, 0); if (s == INVALID_SOCKET) { said(what, 0, WSAGetLastError()); return; }
  u_long on = 1; ioctlsocket(s, FIONBIO, &on); struct sockaddr_in at = {0}; at.sin_family = AF_INET; at.sin_port = htons((u_short)port); inet_pton(AF_INET, to, &at.sin_addr);
  int e = connect(s, (void *)&at, sizeof at) == 0 ? 0 : WSAGetLastError();
  if (e == WSAEWOULDBLOCK) { fd_set w, x; FD_ZERO(&w); FD_ZERO(&x); FD_SET(s, &w); FD_SET(s, &x); struct timeval t = {5, 0}; int n = select(0, 0, &w, &x, &t); e = n == 0 ? WSAETIMEDOUT : 0; if (n > 0) { int l = sizeof e; getsockopt(s, SOL_SOCKET, SO_ERROR, (char *)&e, &l); } }
  said(what, e == 0, e); closesocket(s);
}
static DWORD WINAPI thread(void *it) { (void)it; return 0; }
static void child(int is_low, DWORD parent) {
  if (is_low == 2) printf("  gave up its first token: %d\n", RevertToSelf());
  if (is_low) {
    HANDLE t; PSID sid; ConvertStringSidToSidA("S-1-16-0", &sid); TOKEN_MANDATORY_LABEL l = {{sid, SE_GROUP_INTEGRITY}};
    OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &t); BOOL ok = SetTokenInformation(t, TokenIntegrityLevel, &l, sizeof l); printf("  lowered itself: %d, %lu\n", ok, ok ? 0 : GetLastError());
  }
  char home[MAX_PATH], path[MAX_PATH]; FILE *f; (void)f; strcpy(home, "C:\\Users\\Public"); GetEnvironmentVariableA("PROBE_HOME", home, sizeof home);
  sprintf(path, "%s\\probe-secret", home); opens("read a file of the person's", path, GENERIC_READ, OPEN_EXISTING);
  said("learn that it is there", GetFileAttributesA(path) != INVALID_FILE_ATTRIBUTES, GetLastError());
  opens("read C:\\Windows\\win.ini", "C:\\Windows\\win.ini", GENERIC_READ, OPEN_EXISTING);
  sprintf(path, "%s\\probe-new", home); opens("write a new file", path, GENERIC_WRITE, CREATE_ALWAYS);
  WSADATA d; int e = WSAStartup(0x202, &d); if (e) said("the network's library", 0, e); joins("TCP to this machine", "127.0.0.1", 8765); joins("TCP to the internet", "1.1.1.1", 443);
  STARTUPINFOA s = {sizeof s}; PROCESS_INFORMATION p; char c[] = "C:\\Windows\\System32\\cmd.exe /c exit"; BOOL ok = CreateProcessA(0, c, 0, 0, 0, CREATE_NO_WINDOW, 0, "C:\\", &s, &p); said("start a program", ok, GetLastError());
  HANDLE h = OpenProcess(PROCESS_VM_READ | PROCESS_TERMINATE, 0, parent); said("read or end its starter", h != 0, GetLastError());
  ok = OpenClipboard(0); said("open the clipboard", ok, GetLastError()); if (ok) CloseClipboard();
  puts("  -- what the work needs");
  h = CreateThread(0, 16 << 20, thread, 0, STACK_SIZE_PARAM_IS_A_RESERVATION, 0); said("a thread", h != 0, GetLastError());
  char *much = VirtualAlloc(0, 300 << 20, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE); if (much) memset(much, 1, 300 << 20); said("300 MB", much != 0, GetLastError());
  char b; DWORD n = 0; ok = ReadFile(GetStdHandle(STD_INPUT_HANDLE), &b, 1, &n, 0); said("read its input", ok && n == 1, GetLastError());
}
static void start(const char *name, const char *exe, int is_low, int container, int is_lpac, int is_childless) {
  printf("== %s, from %s\n", name, exe); fflush(stdout);
  SECURITY_ATTRIBUTES sa = {sizeof sa, 0, TRUE}; HANDLE ir, iw, or, ow; CreatePipe(&ir, &iw, &sa, 0); CreatePipe(&or, &ow, &sa, 0); SetHandleInformation(iw, HANDLE_FLAG_INHERIT, 0); SetHandleInformation(or, HANDLE_FLAG_INHERIT, 0);
  STARTUPINFOEXA s = {0}; s.StartupInfo.cb = sizeof s; s.StartupInfo.dwFlags = STARTF_USESTDHANDLES; s.StartupInfo.hStdInput = ir; s.StartupInfo.hStdOutput = ow; s.StartupInfo.hStdError = ow;
  SIZE_T size = 0; InitializeProcThreadAttributeList(0, 4, 0, &size); s.lpAttributeList = malloc(size); InitializeProcThreadAttributeList(s.lpAttributeList, 4, 0, &size);
  HANDLE given[] = {ir, ow}; UpdateProcThreadAttribute(s.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, given, sizeof given, 0, 0);
  SECURITY_CAPABILITIES caps = {0}; DWORD out = PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT, none = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
  if (container == 2) { LARGE_INTEGER a, b, f; QueryPerformanceFrequency(&f); QueryPerformanceCounter(&a); PSID sid; HRESULT r = CreateAppContainerProfile(L"probe.confine", L"probe", L"probe", 0, 0, &sid); QueryPerformanceCounter(&b); printf("  made its profile: %lx in %lld us\n", r, (b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart); }
  if (container) { HRESULT r = DeriveAppContainerSidFromAppContainerName(L"probe.confine", &caps.AppContainerSid); if (r) printf("  no SID: %lx\n", r); UpdateProcThreadAttribute(s.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &caps, sizeof caps, 0, 0); }
  if (is_lpac) UpdateProcThreadAttribute(s.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY, &out, sizeof out, 0, 0);
  if (is_childless) UpdateProcThreadAttribute(s.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &none, sizeof none, 0, 0);
  char line[1024]; sprintf(line, "\"%s\" child %d %lu", exe, is_low, GetCurrentProcessId()); PROCESS_INFORMATION p; LARGE_INTEGER a, b, f; QueryPerformanceCounter(&a);
  BOOL ok = CreateProcessA(exe, line, 0, 0, TRUE, EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW, 0, "C:\\Windows\\System32", &s.StartupInfo, &p); DWORD error = GetLastError(); QueryPerformanceCounter(&b); QueryPerformanceFrequency(&f);
  CloseHandle(ir); CloseHandle(ow); if (!ok) { printf("  it didn't start: %lu\n", error); return; }
  printf("  started in %lld us\n", (b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart); DWORD n; WriteFile(iw, "x", 1, &n, 0);
  char buffer[4096]; while (ReadFile(or, buffer, sizeof buffer, &n, 0) && n) fwrite(buffer, 1, n, stdout);
  WaitForSingleObject(p.hProcess, 60000); GetExitCodeProcess(p.hProcess, &n); printf("  ended with %lx\n", n); fflush(stdout);
}
static HANDLE token(int is_first) {
  HANDLE own, made, given; OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &own);
  if (is_first) { DuplicateTokenEx(own, TOKEN_ALL_ACCESS, 0, SecurityImpersonation, TokenImpersonation, &given); return given; }
  DWORD n = 0; GetTokenInformation(own, TokenGroups, 0, 0, &n); TOKEN_GROUPS *g = malloc(n); GetTokenInformation(own, TokenGroups, g, n, &n);
  SID_AND_ATTRIBUTES *deny = calloc(g->GroupCount + 1, sizeof *deny); DWORD denied = 0, u = 0; GetTokenInformation(own, TokenUser, 0, 0, &u); TOKEN_USER *user = malloc(u); GetTokenInformation(own, TokenUser, user, u, &u);
  for (DWORD i = 0; i < g->GroupCount; i++) if (!(g->Groups[i].Attributes & SE_GROUP_INTEGRITY) && (g->Groups[i].Attributes & SE_GROUP_LOGON_ID) != SE_GROUP_LOGON_ID) deny[denied++].Sid = g->Groups[i].Sid;
  deny[denied++].Sid = user->User.Sid;
  SID_AND_ATTRIBUTES only = {0}; ConvertStringSidToSidA("S-1-0-0", &only.Sid);
  BOOL ok = CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE, denied, deny, 0, 0, 1, &only, &made); printf("  a restricted token: %d, %lu\n", ok, ok ? 0 : GetLastError()); return made;
}
static void start_restricted(const char *exe) {
  printf("== restricted token, from %s\n", exe); fflush(stdout);
  SECURITY_ATTRIBUTES sa = {sizeof sa, 0, TRUE}; HANDLE ir, iw, or, ow; CreatePipe(&ir, &iw, &sa, 0); CreatePipe(&or, &ow, &sa, 0); SetHandleInformation(iw, HANDLE_FLAG_INHERIT, 0); SetHandleInformation(or, HANDLE_FLAG_INHERIT, 0);
  STARTUPINFOA s = {sizeof s}; s.dwFlags = STARTF_USESTDHANDLES; s.hStdInput = ir; s.hStdOutput = ow; s.hStdError = ow; PROCESS_INFORMATION p; char line[1024]; sprintf(line, "\"%s\" child 2 %lu", exe, GetCurrentProcessId());
  BOOL ok = CreateProcessAsUserA(token(0), exe, line, 0, 0, TRUE, CREATE_SUSPENDED | CREATE_NO_WINDOW, 0, "C:\\Windows\\System32", &s, &p); if (!ok) { printf("  it didn't start: %lu\n", GetLastError()); return; }
  ok = SetThreadToken(&p.hThread, token(1)); printf("  its first token: %d, %lu\n", ok, ok ? 0 : GetLastError()); ResumeThread(p.hThread); CloseHandle(ir); CloseHandle(ow); DWORD n; WriteFile(iw, "x", 1, &n, 0);
  char buffer[4096]; while (ReadFile(or, buffer, sizeof buffer, &n, 0) && n) fwrite(buffer, 1, n, stdout);
  WaitForSingleObject(p.hProcess, 60000); GetExitCodeProcess(p.hProcess, &n); printf("  ended with %lx\n", n); fflush(stdout);
}
int main(int count, char **words) {
  if (count > 3 && !strcmp(words[1], "child")) { child(atoi(words[2]), atoi(words[3])); return 0; }
  setvbuf(stdout, 0, _IONBF, 0);
  for (int i = 1; i < count; i++) {
    start_restricted(words[i]);
    start("AppContainer with a profile, no children", words[i], 0, 2, 0, 1); start("the same again", words[i], 0, 1, 0, 1); start("LPAC with a profile, no children", words[i], 0, 1, 1, 1);
    printf("the profile goes: %lx\n", DeleteAppContainerProfile(L"probe.confine")); start("AppContainer, its profile gone", words[i], 0, 1, 0, 1);
  }
  return 0;
}
