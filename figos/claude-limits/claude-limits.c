// Claude Usage as an installable app (id "claude-limits": the stock firmware's app in apps/ has "claude-usage"): how much
// of the Claude plan's 5-hour and weekly limits is used, and when each starts over. The phone asks Anthropic with the
// user's sign-in, which stays there (settings.html), or reads a gist that apps/claude-usage/claude-usage.sh fills: FMC
// Companion's http.get (its docs/miniapp-rpc.md), when the app opens and every five minutes while it shows.
// ponytail: nothing is asked in the background, so no value for a face's slot: it would be hours old.
#include <string.h>
#include "figos_app.h"

FIG_APP("claude-limits", "Claude Usage", "D97757", "timelapse");
FIG_ICON("claude-limits.icon");

#define URL_MAX 123                                             // http.get's most
#define RECORD 121
#define RECORDS 31                                              // an answer's most: a head and the body
#define PERIOD 300                                              // s; Anthropic turns away who asks more often
#define HIGH 75                                                 // % used: a warning from here
#define WEEKLY 1

// Times are minutes since 1970 on the watch's own clock (figOS has no zone for apps: `zone` turns UTC into them).
enum { OVER = 0, UNKNOWN = -1 };                                // a reset that was (or nothing is used yet), or can't be told
typedef struct { int used, reset; } win_t;                      // used: %, -1 for a limit the answer doesn't have
typedef struct { int magic, at; win_t w[2]; } usage_t;          // at: when the numbers are from, or UNKNOWN
#define MAGIC 0x314C4C43
static usage_t U;                                               // the last answer (magic 0: none)

enum { WAITING, OK, NO_ADDRESS, ASK, DENIED, EXPIRED, REFUSED, NOT_FOUND, NOT_USAGE, FAILED, SILENT };
static const char *const SAY[][3] = {                           // a screen without numbers (two texts), a line under them
    [WAITING] = { "Asking your phone", "", "Updating" },
    [NO_ADDRESS] = { "Not set up", "Open this app\u2019s Settings in FMC Companion.", "Not set up" },
    [ASK] = { "Allow it", "Answer FMC Companion on your phone.", "Allow on phone" },
    [DENIED] = { "No access", "Turn on its requests in FMC Companion.", "No access" },
    [EXPIRED] = { "Sign-in ended", "Sign in again in its Settings on your phone.", "Sign-in ended" },
    [REFUSED] = { "Can\u2019t read usage", "Sign in again in its Settings on your phone.", "Sign-in refused" },
    [NOT_FOUND] = { "Nothing there", "Check the address in its Settings on your phone.", "Wrong address" },
    [NOT_USAGE] = { "No usage there", "Check its Settings on your phone.", "No usage there" },
    [FAILED] = { "Can\u2019t load", "Trying again in a few minutes.", "Can\u2019t load" },
    [SILENT] = { "No answer", "Open FMC Companion on your phone.", "No phone" },
};
static int status, now = UNKNOWN;                               // now: the watch's clock

enum { S_URL, S_ZONE, S_USAGE };                                // what is asked: the address, the time zone, the numbers
static int stage;
static uint8_t id;
static double nextAsk, wait_s, askedAt, okAt = -1e9;            // askedAt: the first ask without an answer (0: none)
static char url[URL_MAX], body[RECORD * (RECORDS - 1)];
static int url_n, body_n, head_n, code;                         // body_n: up to where records came, head_n: its length by the head
static uint32_t have;                                           // which records came
static int zone[16], zone_n;                                    // minutes east of UTC, then (a UTC minute, the offset from then on) …

static int len(const char *s) { return (int)strlen(s); }
static int put(char *b, int n, const char *s) { memcpy(b + n, s, strlen(s)); return n + len(s); }

// ----- what the server answers. Every byte is untrusted -----
//   Anthropic's own (nobody has promised it stays like this), and the script's, with the time it was seen:
//   {"five_hour":{"utilization":42.0,"resets_at":"2025-12-22T13:40:00.123456+00:00"},"seven_day":{...},...}
//   {"at":1766400000,"five_hour":{"used_percentage":42.5,"resets_at":1766410800},"seven_day":{...}}
static int days_of(int y, int m, int d)                         // since 1970-01-01 (H. Hinnant's days_from_civil)
{
    y -= m <= 2;
    int era = y / 400, yoe = y - era * 400, doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    return era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
}
static const char *skip(const char *s, const char *e) { while (s < e && (*s == ' ' || (*s >= '\t' && *s <= '\r'))) s++; return s; }
/// What follows "key": before e, or NULL.
static const char *after(const char *s, const char *e, const char *key)
{
    int k = len(key);
    for (; e - s >= k + 2; s++) {
        if (*s != '"' || s[k + 1] != '"' || memcmp(s + 1, key, (size_t)k)) continue;
        s = skip(s + k + 2, e);
        return s < e && *s == ':' ? skip(s + 1, e) : NULL;
    }
    return NULL;
}
/// The whole number at s, rounded down; -1 for anything else, one cut off by the end too.
static int64_t number(const char *s, const char *e)
{
    int64_t v = 0;
    const char *p = s;
    if (!s) return -1;
    for (; p < e && *p >= '0' && *p <= '9'; p++) if ((v = v * 10 + *p - '0') > 9999999999) return -1;
    return p == s || p == e ? -1 : v;
}
static int two(const char *s) { return s[0] < '0' || s[0] > '9' || s[1] < '0' || s[1] > '9' ? -1 : (s[0] - '0') * 10 + s[1] - '0'; }
/// The UTC minute of 2025-12-22T13:40:00.123456+00:00 (n bytes), to the nearest: the server's seconds wobble. Or -1.
static int iso(const char *s, int n)
{
    int off = 0, z = n - 1;
    if (n < 20) return -1;
    if (s[z] != 'Z') {
        z = n - 6;
        if (z < 19 || (s[z] != '+' && s[z] != '-') || s[z + 3] != ':' || two(s + z + 1) < 0 || two(s + z + 4) < 0) return -1;
        off = (two(s + z + 1) * 60 + two(s + z + 4)) * (s[z] == '-' ? -1 : 1);
    }
    int c = two(s), y = two(s + 2), m = two(s + 5), d = two(s + 8), h = two(s + 11), mi = two(s + 14), sec = two(s + 17);
    if (c < 20 || c > 21 || y < 0 || m < 1 || m > 12 || d < 1 || d > 31 || h < 0 || h > 23 || mi < 0 || mi > 59 || sec < 0) return -1;
    return days_of(c * 100 + y, m, d) * 1440 + h * 60 + mi + (sec >= 30) - off;
}
static int local(int utc)                                       // a UTC minute on the watch's clock
{
    int off = zone[0];
    if (!zone_n || utc < 0) return UNKNOWN;
    for (int i = 1; i + 1 < zone_n; i += 2) if (utc >= zone[i]) off = zone[i + 1];
    return utc + off;
}
/// The limit `key`; 0 when it can't be read.
static int window(const char *s, const char *e, const char *key, win_t *w)
{
    *w = (win_t){ -1, OVER };
    s = after(s, e, key);
    if (!s || s == e || *s != '{' || !(e = memchr(s, '}', (size_t)(e - s)))) return 0;
    e++;
    int64_t used = number(after(s, e, "used_percentage"), e);
    if (used < 0) used = number(after(s, e, "utilization"), e);
    const char *r = after(s, e, "resets_at"), *q;
    if (used < 0 || !r || r == e) return 0;
    int64_t t = -1;
    if (*r == '"') { if ((q = memchr(r + 1, '"', (size_t)(e - r - 1)))) t = iso(r + 1, (int)(q - r - 1)); }
    else if (e - r > 4 && !memcmp(r, "null", 4)) t = OVER;
    else if ((t = number(r, e)) > 0) t = (t + 30) / 60;
    if (t < 0) return 0;
    *w = (win_t){ used > 100 ? 100 : (int)used, t ? local((int)t) : OVER };
    return 1;
}
static int parse(const char *s, int n, usage_t *u)
{
    const char *e = s + n, *at = after(s, e, "at");
    int64_t t = number(at, e);
    *u = (usage_t){ .magic = MAGIC, .at = !at ? now : t < 0 ? UNKNOWN : local((int)(t / 60)) };
    if (!(window(s, e, "five_hour", &u->w[0]) | window(s, e, "seven_day", &u->w[WEEKLY]))) return 0;
    // fresh numbers whose session ends hours ago, or in more than five: the phone's zone isn't the one it told us
    int left = u->w[0].reset - now;
    if (!at && now >= 0 && u->w[0].reset > 0 && (left < -5 || left > 305))
        for (int i = 0; i < 2; i++) if (u->w[i].reset > 0) u->w[i].reset = UNKNOWN;
    return 1;
}
/// "180", or "60 29579100 120 29881500 60" (settings.html, `zone`).
static void read_zone(const char *s, int n)
{
    zone_n = 0;
    for (int i = 0; i < n && zone_n < (int)(sizeof zone / sizeof zone[0]); i++) {
        int neg = s[i] == '-', v = 0, i0 = i += neg;
        for (; i < n && s[i] >= '0' && s[i] <= '9' && v < 100000000; i++) v = v * 10 + s[i] - '0';
        int offset = zone_n == 0 || zone_n % 2 == 0;
        if (i == i0 || (i < n && s[i] != ' ') || (offset && v > 14 * 60)) { zone_n = 0; return; }
        zone[zone_n++] = neg ? -v : v;
    }
}

// ----- the phone -----
static void set(int st)
{
    status = st;
    fig_edge_button("Ask again", !U.magic && st != WAITING ? 9 : 0, 0);
}
static void ask(void)
{
    static const char KEY[][10] = { "usage.url", "tz" };
    uint8_t m[FIG_PHONE_MSG] = { 'R', '1', 'Q', ++id ? id : ++id, stage == S_USAGE ? 0x40 : 0x60 };   // http.get, storage.get
    const char *arg = stage == S_USAGE ? url : KEY[stage];
    int n = stage == S_USAGE ? url_n : len(arg);
    double t = fig_now();
    memcpy(m + 5, arg, (size_t)n);
    int r = fig_phone_send(m, 5 + n);
    if (r == FIG_ERR_BUSY) { nextAsk = t + 0.5; return; }
    have = 0; body_n = 0; head_n = -1; code = 0;
    if (!askedAt) askedAt = t;
    nextAsk = t + wait_s;                                       // no answer by then: again, half as often each time
    wait_s = wait_s >= PERIOD / 2 ? PERIOD : wait_s * 2;
    if (r != FIG_OK && status != SILENT) set(SILENT);
}
/// The next thing to ask, now. The phone takes up to 8 s for a web request: asked again before that, it would do two.
static void go(int st) { stage = st; wait_s = st == S_USAGE ? 10 : 3; askedAt = 0; ask(); }
static void ended(int st, double again)
{
    if (st == OK) okAt = fig_now();
    else stage = S_URL;                                         // the address again first: the page may have written another
    askedAt = 0; wait_s = stage == S_USAGE ? 10 : 3;
    nextAsk = fig_now() + again;
    set(st);
}
static void whole(void)                                         // an answer, all of it
{
    int ok = head_n >= 0 && head_n == body_n;
    if (stage == S_URL) {
        ok = ok && body_n <= URL_MAX && body_n > 8 && !memcmp(body, "https://", 8);
        for (int i = 0; ok && i < body_n; i++) ok = body[i] > ' ' && body[i] <= '~';
        if (!ok) { ended(NO_ADDRESS, 10); return; }
        memcpy(url, body, (size_t)(url_n = body_n));
        go(S_ZONE);
    } else if (stage == S_ZONE) {
        read_zone(body, ok ? body_n : 0);
        go(S_USAGE);
    } else if (code == 200) {
        usage_t u;
        if (!ok || !parse(body, body_n, &u)) { ended(NOT_USAGE, 60); return; }
        U = u;
        fig_store_put(FIG_S("usage"), &U, sizeof U);
        ended(OK, PERIOD);
    } else if (code == 404) ended(NOT_FOUND, 60);
    else ended(code == 401 ? EXPIRED : code == 403 ? REFUSED : FAILED, PERIOD);
}
static void take(const uint8_t *m, int n)                       // "R1A" id status index total record, or "R1C"
{
    if (n == 3 && m[2] == 'C') { go(S_URL); return; }           // saved on the settings page
    if (n < 7 || m[3] != id || !askedAt) return;
    int st = m[4], i = m[5], total = m[6], k = n - 7;
    if (st && stage != S_ZONE) {                                // (without a zone only the reset times are missing)
        if (st == 4) ended(ASK, 10);
        else if (st == 2) ended(DENIED, 10);
        else ended(st == 5 ? NOT_USAGE : FAILED, 60);
        return;
    }
    if (st || !total) { whole(); return; }                      // nothing kept under this key
    if (i >= total || total > RECORDS || k > RECORD) return;
    if (i == 0) {
        int web = stage == S_USAGE;
        if (k < (web ? 4 : 2)) return;
        code = web ? m[7] | m[8] << 8 : 0;
        head_n = web ? m[9] | m[10] << 8 : m[7] | m[8] << 8;
    } else {
        int at = (i - 1) * RECORD;
        memcpy(body + at, m + 7, (size_t)k);
        if (at + k > body_n) body_n = at + k;
    }
    have |= 1u << i;
    if (have == (total == 32 ? ~0u : (1u << total) - 1)) whole();
}

static void clock_read(void)
{
    int d = fig_date(), s = fig_clock();
    now = d && s >= 0 ? days_of(d / 10000, d / 100 % 100, d % 100) * 1440 + s / 60 : UNKNOWN;
}

FIG_EXPORT(enter) void enter(void)
{
    if (!U.magic && (fig_store_get(FIG_S("usage"), &U, sizeof U) != sizeof U || U.magic != MAGIC)) U.magic = 0;
    clock_read();
    if (status == OK && fig_now() < okAt + 60) { set(OK); return; }   // just asked
    set(WAITING);
    go(S_URL);
}

FIG_EXPORT(step) void step(float dt)
{
    uint8_t m[FIG_PHONE_MSG];
    (void)dt;
    clock_read();
    for (int k = 0, n; k < 4 && (n = fig_phone_recv(m, sizeof m)) > 0; k++) take(m, n);
    double t = fig_now();
    if (t >= nextAsk) ask();
    if (askedAt && t - askedAt > 10 && status != SILENT) set(SILENT);
}

// ----- the screen: a ring for each limit, their numbers inside -----
static int put_n(char *b, int n, int v, const char *unit) { return put(b, n + fig_itoa(v, b + n), unit); }
/// The limit as it is now: its percent (-1: not known), and in b when it starts over.
static int shown(const win_t *w, char *b, int *n)
{
    int m = w->reset - now;
    *n = 0;
    if (w->used < 0) { *n = put(b, 0, "No data"); return -1; }
    if (w->reset != UNKNOWN && (now >= 0 || !w->reset) && m <= 0) { *n = put(b, 0, "Has reset"); return 0; }
    if (w->reset == UNKNOWN || now < 0) return w->used;
    *n = put(b, 0, "Resets in ");
    if (m >= 1440) *n = put_n(b, put_n(b, *n, m / 1440, "d "), m / 60 % 24, "h");
    else if (m >= 60) *n = put_n(b, put_n(b, *n, m / 60, "h "), m % 60, "m");
    else *n = put_n(b, *n, m, "m");
    return w->used;
}
static int age(char *b)                                         // how old the numbers are
{
    int m = now - U.at;
    if (now < 0 || U.at == UNKNOWN) return 0;
    if (m < 1) return put(b, 0, "Updated just now");            // (the computer's clock may be ahead)
    int n = put(b, 0, "Updated ");
    return m < 60 ? put_n(b, n, m, "m ago") : m < 1440 ? put_n(b, n, m / 60, "h ago") : put_n(b, n, m / 1440, "d ago");
}
static void limit(const char *name, const win_t *w, float r, float y, int color)
{
    char b[40];
    int n, used = shown(w, b, &n);
    if (used >= HIGH) color = FIG_C_WARNING;
    fig_arc(233, 233, r, 16, 0, 360, FIG_C_TRACK, 1);
    if (used > 0) fig_arc(233, 233, r, 16, -90, -90 + 3.6f * (float)used, color, 1);
    fig_text(FIG_T_TITLE_SMALL, name, len(name), 233, y, FIG_ALIGN_MIDDLE, color, 1);
    fig_text(FIG_T_BODY_MEDIUM, b, n, 233, y + 92, FIG_ALIGN_MIDDLE, FIG_C_ON_SURFACE_VARIANT, 1);
    n = used < 0 ? put(b, 0, "--") : put_n(b, 0, used, "%");
    fig_text(FIG_T_NUMERAL_SMALL, b, n, 233, y + 46, FIG_ALIGN_MIDDLE, FIG_C_ON_SURFACE, 1);
}

FIG_EXPORT(draw) void draw(void)
{
    if (!U.magic) {
        const char *const *s = SAY[status == OK ? WAITING : status];
        int icon = status == WAITING ? FIG_I_TIMELAPSE : status == SILENT || status == FAILED ? FIG_I_REFRESH
                 : status == NO_ADDRESS || status == NOT_FOUND || status == NOT_USAGE ? FIG_I_SETTINGS : FIG_I_LOCK;
        fig_fill_circle(233, 136, 36, FIG_C_PRIMARY_CONTAINER, 1);
        fig_icon(icon, 233, 136, 40, FIG_C_ON_PRIMARY_CONTAINER, 1);
        fig_text(FIG_T_TITLE_MEDIUM, s[0], len(s[0]), 233, 212, FIG_ALIGN_MIDDLE, FIG_C_ON_SURFACE, 1);
        fig_text_box(FIG_T_BODY_MEDIUM, s[1], len(s[1]), 63, 238, 340, 3, FIG_ALIGN_CENTER, FIG_C_ON_SURFACE_VARIANT, 1);
        return;
    }
    limit("Session", &U.w[0], 219, 78, FIG_C_SEED);
    limit("Week", &U.w[WEEKLY], 197, 216, FIG_C_PRIMARY);
    char b[40];
    int fix = status != OK && status != WAITING, n = fix || status == WAITING ? put(b, 0, SAY[status][2]) : age(b);
    if (status == OK && now >= 0 && (U.w[0].reset == UNKNOWN || U.w[WEEKLY].reset == UNKNOWN)) { fix = 1; n = put(b, 0, "Check time zone"); }
    fig_text(FIG_T_BODY_SMALL, b, n, 233, 354, FIG_ALIGN_MIDDLE, fix ? FIG_C_WARNING : FIG_C_ON_SURFACE_VARIANT, 1);
}

static void again(void)
{
    if (status == WAITING) return;
    set(WAITING);
    go(S_URL);
}
FIG_EXPORT(edge_tap) void edge_tap(void) { again(); }
FIG_EXPORT(tap) void tap(float x, float y)
{
    (void)x; (void)y;
    if (!U.magic || status == WAITING) return;                  // (the button is for a screen without numbers)
    fig_sfx(FIG_SFX_CLICK);
    again();
}
