// What claude-limits.c does with the phone's answers, on the computer: make test APP=claude-limits. A fake phone and clock.
#define FIG_APP_NATIVE
#include "claude-limits.c"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

static double T = 100;                                          // fig_now
static int date = 20251222, secs = (13 * 60 + 40) * 60;         // 13:40 in a zone at +3: 10:40 UTC
static uint8_t sent[128];
static int sent_n, asks;
static usage_t kept;
double fig_now(void) { return T; }
int fig_date(void) { return date; }
int fig_clock(void) { return secs; }
int fig_phone_send(const void *m, int n) { memcpy(sent, m, (size_t)n); sent_n = n; asks++; return FIG_OK; }
int fig_phone_recv(void *m, int cap) { (void)m; (void)cap; return 0; }
int fig_store_get(const char *k, int kn, void *b, int cap) { (void)k; (void)kn; (void)b; (void)cap; return FIG_ERR_NOT_FOUND; }
int fig_store_put(const char *k, int kn, const void *v, int n) { (void)k; (void)kn; memcpy(&kept, v, (size_t)n); return FIG_OK; }
void fig_edge_button(const char *l, int n, int i) { (void)l; (void)n; (void)i; }
void fig_sfx(int k) { (void)k; }
void fig_fill_circle(float x, float y, float r, int c, float a) { (void)x; (void)y; (void)r; (void)c; (void)a; }
void fig_arc(float x, float y, float r, float w, float d, float e, int c, float a) { (void)x; (void)y; (void)r; (void)w; (void)d; (void)e; (void)c; (void)a; }
void fig_icon(int i, float x, float y, float s, int c, float a) { (void)i; (void)x; (void)y; (void)s; (void)c; (void)a; }
float fig_text(int t, const char *s, int n, float x, float y, int l, int c, float a) { (void)t; (void)s; (void)n; (void)x; (void)y; (void)l; (void)c; (void)a; return 0; }
float fig_text_box(int t, const char *s, int n, float x, float y, float w, int m, int l, int c, float a) { (void)t; (void)s; (void)n; (void)x; (void)y; (void)w; (void)m; (void)l; (void)c; (void)a; return 0; }

/// The phone's answer to what was asked last, its records last to first (any order will do).
static void reply(int st, const void *head, int hn, const char *b, int n)
{
    int total = st || !hn ? 0 : 1 + (n + RECORD - 1) / RECORD;
    uint8_t to = sent[3];
    for (int i = total ? total - 1 : 0; i >= 0; i--) {
        uint8_t m[128] = { 'R', '1', 'A', to, (uint8_t)st, (uint8_t)i, (uint8_t)total };
        int at = (i - 1) * RECORD, k = !total ? 0 : !i ? hn : n - at > RECORD ? RECORD : n - at;
        if (k) memcpy(m + 7, i ? (const void *)(b + at) : head, (size_t)k);
        take(m, 7 + k);
    }
}
static void stored(const char *v) { int n = len(v); uint8_t h[] = { (uint8_t)n, (uint8_t)(n >> 8) }; reply(0, h, n ? 2 : 0, v, n); }
static void web(int c, const char *b, int n) { uint8_t h[] = { (uint8_t)c, (uint8_t)(c >> 8), (uint8_t)n, (uint8_t)(n >> 8) }; reply(0, h, 4, b, n); }
static int asked(int method, const char *arg) { return sent[4] == method && sent_n == 5 + len(arg) && !memcmp(sent + 5, arg, strlen(arg)); }
static const char URL[] = "https://api.anthropic.com/api/oauth/usage?skip_spend=1";
static void to_web(const char *tz)                              // opened, or a tap: the address, the zone, then the numbers
{
    again();
    assert(asked(0x60, "usage.url")); stored(URL);
    assert(asked(0x60, "tz")); stored(tz);
    assert(asked(0x40, URL));
}
static int is(const win_t *w, int used, const char *text) { char b[40]; int n, u = shown(w, b, &n); return u == used && n == len(text) && !memcmp(b, text, (size_t)n); }

static const char API[] = "{\"five_hour\":{\"utilization\":42.0,\"resets_at\":\"2025-12-22T13:39:59.943648+00:00\"},\"seven_day\":"
    "{\"utilization\":18.0,\"resets_at\":\"2025-12-25T22:00:00.1+00:00\"},\"seven_day_opus\":null,\"limits\":[{\"group\":\"session\",\"percent\":42}]}";
static const char GIST[] = "{\"at\":1766400000,\"five_hour\":{\"used_percentage\":42.9,\"resets_at\":1766410800},"
    "\"seven_day\" : { \"resets_at\":1766700000, \"used_percentage\":250 }}";

int main(void)
{
    char b[40];
    enter();
    status = OK;

    // Anthropic's answer, in a zone at +3
    to_web("180"); web(200, API, len(API));
    assert(status == OK && kept.magic == MAGIC && is(&U.w[0], 42, "Resets in 3h 0m") && is(&U.w[WEEKLY], 18, "Resets in 3d 11h"));
    assert(age(b) == 16 && !memcmp(b, "Updated just now", 16));
    secs += 3 * 3600 - 60; clock_read();
    assert(is(&U.w[0], 42, "Resets in 1m") && age(b) == 14 && !memcmp(b, "Updated 2h ago", 14));
    secs += 60; clock_read();
    assert(is(&U.w[0], 0, "Has reset"));
    secs -= 3 * 3600; clock_read();

    // asked again after a while, without the address; opened again at once: not asked
    int n = asks;
    enter(); T += PERIOD - 1; step(0); assert(asks == n);
    T += 1; step(0); assert(asks == n + 1 && asked(0x40, URL));
    web(200, API, len(API));

    // the gist's, over 100 %, and a zone that changes on the way: +2 until 11:40 UTC, then +3
    to_web("120 29440060 180"); web(200, GIST, len(GIST));
    assert(U.w[0].used == 42 && U.w[0].reset == 1766410800 / 60 + 180 && U.w[WEEKLY].used == 100 && U.at == 1766400000 / 60 + 120);

    // no zone, a broken one, or one that can't be right (a flight): the percents alone
    static const char *const BAD[] = { "", "x", "180x", "180 5 -", "9999", "-480", "600" };
    for (int i = 0; i < 7; i++) {
        to_web(BAD[i]); web(200, API, len(API));
        assert(status == OK && is(&U.w[0], 42, "") && is(&U.w[WEEKLY], 18, "") && U.at == now);
    }
    to_web("180"); web(200, API, len(API));

    // every other end keeps the numbers, and reads the address again before the next try
    static const struct { int code, status; double wait; } ENDS[] = {
        { 401, EXPIRED, PERIOD }, { 403, REFUSED, PERIOD }, { 429, FAILED, PERIOD }, { 404, NOT_FOUND, 60 }, { 200, NOT_USAGE, 60 } };
    usage_t old = U;
    for (int i = 0; i < 5; i++) {
        to_web("180"); web(ENDS[i].code, "<html>", 6);
        assert(status == ENDS[i].status && !memcmp(&U, &old, sizeof U));
        n = asks; T += ENDS[i].wait - 1; step(0); assert(asks == n);
        T += 1; step(0); assert(asks == n + 1 && asked(0x60, "usage.url"));
    }
    to_web("180"); reply(4, NULL, 0, NULL, 0); assert(status == ASK);
    to_web("180"); reply(2, NULL, 0, NULL, 0); assert(status == DENIED);
    to_web("180"); T += 11; step(0); assert(status == SILENT);

    // addresses it doesn't take; then the settings change: asked at once
    static const char *const URLS[] = { "", "http://x.example", "https://a b", "https://" };
    for (int i = 0; i < 4; i++) { again(); stored(URLS[i]); assert(status == NO_ADDRESS); }
    take((const uint8_t *)"R1C", 3); assert(asked(0x60, "usage.url"));

    // records that lie: past the end, too many, too short, another request's
    to_web("180");
    n = asks;
    for (int i = 0; i < 256; i++) for (int k = 0; k < 4; k++) {
        uint8_t m[128] = { 'R', '1', 'A', sent[3], 0, (uint8_t)i, (uint8_t)(i + k) };
        if (status == WAITING) take(m, k == 3 ? 128 : 7 + k);
    }
    take((const uint8_t *)"R1A\0\0\0\1abcd", 11);
    assert(!memcmp(&U, &old, sizeof U));

    // a body cut anywhere gives nothing, or the windows that came whole
    for (int cut = 0; cut < len(API); cut++) {
        usage_t u;
        char *part = malloc((size_t)cut + 1);                   // (its own block: a read past it is the sanitizer's)
        memcpy(part, API, (size_t)cut);
        if (parse(part, cut, &u)) assert(!memcmp(&u.w[0], &old.w[0], sizeof u.w[0]));
        free(part);
    }
    static const struct { const char *t; int utc; } ISO[] = { { "2025-12-22T10:40:29Z", 29440000 }, { "2025-12-22T13:40:00+03:00", 29440000 },
        { "2025-12-22T05:40:00-05:00", 29440000 }, { "2024-02-29T00:00:00Z", 28486080 }, { "2025-12-22T10:40:00", -1 }, { "2025-13-22T10:40:00Z", -1 },
        { "1969-12-22T10:40:00Z", -1 }, { "Z", -1 }, { "+00:00", -1 }, { "", -1 } };
    for (int i = 0; i < 10; i++) assert(iso(ISO[i].t, len(ISO[i].t)) == ISO[i].utc);
    usage_t u;
    static const char *const NOT[] = { "", "{}", "{\"at\":1}", "{\"five_hour\":null}", "{\"five_hour\":{\"utilization\":-4,\"resets_at\":1}}" };
    for (int i = 0; i < 5; i++) assert(!parse(NOT[i], len(NOT[i]), &u));
    assert(parse("{\"five_hour\":{\"utilization\":0.0,\"resets_at\":null},\"seven_day\":null}", 65, &u) && is(&u.w[0], 0, "Has reset") && is(&u.w[WEEKLY], -1, "No data"));
    draw();
    puts("claude-limits: ok");
    return 0;
}
