// Minimal CLI wrapper around FreeArc unarc.dll: extracts archives with live progress on stdout.
// Env: OUTDIR=<windows path>, ARCHIVES=<windows path>|<windows path>|...
typedef int (__stdcall *cb_t)(char *what, int int1, int int2, char *str);
typedef int (__cdecl *fae_t)(cb_t cb, ...);
__declspec(dllimport) void *__stdcall GetStdHandle(unsigned long);
__declspec(dllimport) int __stdcall WriteFile(void *, const void *, unsigned long, unsigned long *, void *);
__declspec(dllimport) void *__stdcall LoadLibraryA(const char *);
__declspec(dllimport) void *__stdcall GetProcAddress(void *, const char *);
__declspec(dllimport) void __stdcall ExitProcess(unsigned);
__declspec(dllimport) unsigned long __stdcall GetTickCount(void);
__declspec(dllimport) unsigned long __stdcall GetEnvironmentVariableA(const char *, char *, unsigned long);
__declspec(dllimport) unsigned long __stdcall GetLastError(void);
__declspec(dllimport) int __cdecl wsprintfA(char *, const char *, ...);

static char line[2048], outdir[1024], dparam[1100], archives[4096];
static unsigned long last;
static int total_mb, read_mb, write_mb;

static void say(const char *s) {
    unsigned long n = 0, len = 0;
    while (s[len]) len++;
    WriteFile(GetStdHandle((unsigned long)-11), s, len, &n, 0);
}

static int __stdcall cb(char *what, int int1, int int2, char *str) {
    const char *w = what ? what : "?";
    if (w[0] == 't' && w[1] == 'o') total_mb = int1;          // "total"
    else if (w[0] == 'r' && w[1] == 'e') read_mb = int1;      // "read"
    else if (w[0] == 'w' && w[1] == 'r') write_mb = int1;     // "write"
    else if (w[0] == 'f' && w[1] == 'i') {                    // "filename"
        if (GetTickCount() - last < 1000) return 0;
    } else {                                                   // error, overwrite?, anything unexpected
        wsprintfA(line, "  [unarc] %s int1=%d int2=%d str=%s\r\n", w, int1, int2, str ? str : "");
        say(line);
        return (w[0] == 'o') ? 'y' : 0;                        // overwrite? -> yes
    }
    if (GetTickCount() - last >= 1000) {
        last = GetTickCount();
        wsprintfA(line, "  citit %d / %d MB | scris %d MB | %s\r\n", read_mb, total_mb, write_mb,
                  (w[0] == 'f' && str) ? str : "");
        say(line);
    }
    return 0;
}

void start(void) {
    void *dll = LoadLibraryA("unarc.dll");
    if (!dll) { wsprintfA(line, "EROARE: nu pot incarca unarc.dll (GetLastError=%lu)\r\n", GetLastError()); say(line); ExitProcess(2); }
    fae_t fae = (fae_t)GetProcAddress(dll, "FreeArcExtract");
    if (!fae) { say("EROARE: unarc.dll nu exporta FreeArcExtract\r\n"); ExitProcess(2); }
    if (!GetEnvironmentVariableA("OUTDIR", outdir, sizeof outdir) ||
        !GetEnvironmentVariableA("ARCHIVES", archives, sizeof archives)) { say("EROARE: lipsesc OUTDIR / ARCHIVES\r\n"); ExitProcess(2); }
    wsprintfA(dparam, "-dp%s", outdir);
    char *a = archives;
    while (*a) {
        char *e = a;
        while (*e && *e != '|') e++;
        int more = *e == '|';
        *e = 0;
        total_mb = read_mb = write_mb = 0;
        wsprintfA(line, "== Dezarhivez %s -> %s\r\n", a, outdir); say(line);
        int rc = fae(cb, "x", "-o+", "-cfgarc.ini", dparam, a, (char *)0);
        wsprintfA(line, "== %s: cod %d (%s)\r\n", a, rc, rc == 0 ? "OK" : "ESUAT"); say(line);
        if (rc != 0) ExitProcess(1);
        a = more ? e + 1 : e;
    }
    say("== Toate arhivele dezarhivate.\r\n");
    ExitProcess(0);
}
