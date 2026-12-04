#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <unistd.h>

/* `par` jobs: one per worker thread, with its own partial accumulator. */
typedef struct { long lo, hi, acc; } MxParJobL;
typedef struct { long lo, hi; double acc; } MxParJobD;

/* Safety checks in generated code, off by default. `MX_CHECKS=1` in the
   environment makes the backend emit the checked arithmetic below; the
   benchmark in BENCHMARKS.md measures what they cost. */
#ifndef MX_CHECKS
#define MX_CHECKS 0
#endif

/* How many threads a `par` loop should use: MIDAD_THREADS if it is set to a
   positive number, otherwise the machine's online CPUs, never more than the
   loop has iterations. */
static long mx_threads(long iters) {
  long n = 1;
  const char *e = getenv("MIDAD_THREADS");
  if (e && *e) {
    n = strtol(e, NULL, 10);
    if (n < 1) n = 1;
  } else {
    long c = sysconf(_SC_NPROCESSORS_ONLN);
    n = c > 0 ? c : 1;
  }
  if (n > 256) n = 256;
  if (iters < 1) return 1;
  if (n > iters) n = iters;
  return n;
}

static void mx_trap(const char *what) {
  fprintf(stderr, "midad runtime error: %s\n", what);
  exit(1);
}

#if MX_CHECKS
static long mx_chk_add(long a, long b) {
  long r;
  if (__builtin_add_overflow(a, b, &r)) mx_trap("integer overflow");
  return r;
}
static long mx_chk_sub(long a, long b) {
  long r;
  if (__builtin_sub_overflow(a, b, &r)) mx_trap("integer overflow");
  return r;
}
static long mx_chk_mul(long a, long b) {
  long r;
  if (__builtin_mul_overflow(a, b, &r)) mx_trap("integer overflow");
  return r;
}
/* `/` is real division on every pair of numbers, so an integer pair divides as
   doubles; only a zero denominator is an error, as it was before. */
static double mx_div(long a, long b) {
  if (b == 0) mx_trap("division by zero");
  return (double)a / (double)b;
}
/* `idiv(a, b)` floors: -7 / 2 is -4, not -3. */
static long mx_idiv(long a, long b) {
  if (b == 0) mx_trap("division by zero");
  if (a == (-9223372036854775807L - 1) && b == -1) mx_trap("integer overflow");
  long q = a / b;
  long r = a % b;
  if (r != 0 && ((r < 0) != (b < 0))) q -= 1;
  return q;
}
static long mx_chk_div(long a, long b) {
  if (b == 0) mx_trap("division by zero");
  if (a == (-9223372036854775807L - 1) && b == -1) mx_trap("integer overflow");
  return a / b;
}
static long mx_chk_rem(long a, long b) {
  if (b == 0) mx_trap("division by zero");
  if (a == (-9223372036854775807LL - 1) && b == -1) mx_trap("integer overflow");
  return a % b;
}
#endif

typedef struct MxStr { long len, cap; char *p; int heap; } MxStr;
typedef enum { MX_INT, MX_FLOAT, MX_BOOL, MX_STR, MX_NONE, MX_LIST, MX_MAP, MX_ERR, MX_SOME } MxTag;
typedef struct MxVal MxVal;
typedef struct MxList { long len, cap; MxVal *items; } MxList;
typedef struct MxMap { long len, cap; MxStr **keys; MxVal *vals; unsigned char *state; } MxMap;

/* One value: a tag and exactly one payload. The payload is a union so a value
   is 16 bytes instead of 56, which is what a list of 200 pieces actually costs
   in memory traffic. Only the field the tag names is ever read. */
struct MxVal {
  MxTag tag;
  union {
    long i;
    double f;
    MxStr *s;
    MxList *l;
    MxMap *m;
    MxVal *inner; /* payload of an error value */
  };
};

static MxVal mx_none(void);
static MxList *mx_list_new(void);
static MxMap *mx_map_new(void);

/* Like mx_alloc but without zeroing: only for buffers where every byte is
   written before it is read (a hot allocation path). */
static void *mx_alloc_raw(size_t n) {
  void *p = malloc(n ? n : 1);
  if (!p) { fprintf(stderr, "midad runtime error: out of memory\n"); exit(1); }
  return p;
}

static void *mx_alloc(size_t n) {
  void *p = calloc(1, n ? n : 1);
  if (!p) { fprintf(stderr, "midad runtime error: out of memory\n"); exit(1); }
  return p;
}

static void *mx_realloc(void *p, size_t n) {
  void *q = realloc(p, n ? n : 1);
  if (!q) { fprintf(stderr, "midad runtime error: out of memory\n"); exit(1); }
  return q;
}

/* The header and the characters share one allocation: a string costs one
   allocation instead of two, which is most of what the map and split/join rows
   spend their time on. */
static MxStr *mx_str_new(const char *src, long len) {
  MxStr *s = mx_alloc(sizeof(MxStr) + (size_t)len + 1);
  s->len = len;
  s->cap = len;
  s->heap = 1;
  s->p = (char *)(s + 1);
  if (len > 0) memcpy(s->p, src, (size_t)len);
  s->p[len] = 0;
  return s;
}

/* A string that points into another string's buffer instead of owning one.
   Nothing here ever frees a string, so a view stays valid for the life of the
   program; it can never be appended to in place (heap is 0). */
static MxStr *mx_str_view(char *p, long len) {
  MxStr *s = mx_alloc(sizeof(MxStr));
  s->len = len;
  s->cap = len;
  s->heap = 0;
  s->p = p;
  return s;
}

static MxStr *mx_concat(MxStr *a, MxStr *b) {
  long n = a->len + b->len;
  /* spare capacity, so a loop that appends to this string can grow in place */
  long cap = n + n / 2 + 16;
  MxStr *s = mx_alloc(sizeof(MxStr) + (size_t)cap + 1);
  s->len = n;
  s->heap = 1;
  s->cap = cap;
  s->p = (char *)(s + 1);
  if (a->len > 0) memcpy(s->p, a->p, (size_t)a->len);
  if (b->len > 0) memcpy(s->p + a->len, b->p, (size_t)b->len);
  s->p[n] = 0;
  return s;
}

/* Append in place. Only ever called for a string the compiler has proved is
   the sole holder of its buffer (see `sole` in c_backend.rs): another variable
   holding the same pointer would see the change, so the backend falls back to
   mx_concat whenever a second reference exists. */
static MxStr *mx_concat_own(MxStr *a, MxStr *b) {
  /* a literal (or any string we did not allocate) cannot be reallocated, so
     fall back to a fresh string; that is also the first iteration of a loop
     whose variable started as a literal */
  if (!a->heap) return mx_concat(a, b);
  long need = a->len + b->len;
  if (a->cap < need) {
    long cap = a->cap * 2;
    if (cap < need) cap = need;
    if (cap < 32) cap = 32;
    a = mx_realloc(a, sizeof(MxStr) + (size_t)cap + 1);
    a->cap = cap;
    a->p = (char *)(a + 1);
  }
  if (b->len > 0) memcpy(a->p + a->len, b->p, (size_t)b->len);
  a->len = need;
  a->p[need] = 0;
  return a;
}

/* One growable output buffer for a template render. Every literal and hole
   appends into it: a render used to allocate a string per hole (escape) and
   copy the whole accumulated text per append (concat), which is what made
   rendering several times slower than Go. `hint` pre-sizes it from the
   template's static text, so the common case never grows. */
typedef struct MxBuf { long len, cap; char *p; } MxBuf;

static void mx_buf_init(MxBuf *b, long hint) {
  long cap = hint > 0 ? hint + 16 : 64;
  b->len = 0;
  b->cap = cap;
  b->p = mx_alloc_raw((size_t)cap + 1);
  b->p[0] = 0;
}

static void mx_buf_put(MxBuf *b, const char *s, long n) {
  if (n <= 0) return;
  long need = b->len + n;
  if (need > b->cap) {
    long cap = b->cap * 2;
    while (cap < need) cap *= 2;
    b->p = mx_realloc(b->p, (size_t)cap + 1);
    b->cap = cap;
  }
  memcpy(b->p + b->len, s, (size_t)n);
  b->len = need;
  b->p[need] = 0;
}

static void mx_buf_put_str(MxBuf *b, MxStr *s) {
  if (s && s->len > 0) mx_buf_put(b, s->p, s->len);
}

/* Escaped in place, straight into the buffer: no intermediate string, and the
   common case of a piece with nothing to escape is one memcpy. */
static void mx_buf_put_escaped(MxBuf *b, MxStr *s) {
  if (!s) return;
  long start = b->len;
  int clean = 1;
  for (long i = 0; i < s->len; i++) {
    unsigned char c = (unsigned char)s->p[i];
    if (c == '&' || c == '<' || c == '>' || c == '"' || c == '\'') { clean = 0; break; }
  }
  if (clean) { mx_buf_put_str(b, s); return; }
  for (long i = 0; i < s->len; i++) {
    unsigned char c = (unsigned char)s->p[i];
    switch (c) {
      case '&': mx_buf_put(b, "&amp;", 5); break;
      case '<': mx_buf_put(b, "&lt;", 4); break;
      case '>': mx_buf_put(b, "&gt;", 4); break;
      case '"': mx_buf_put(b, "&quot;", 6); break;
      case '\'': mx_buf_put(b, "&#39;", 5); break;
      default: mx_buf_put(b, (const char *)&c, 1);
    }
  }
}

static MxStr *mx_to_str(MxVal v);

/* A value formatted straight into the buffer: no string per hole. */
static void mx_buf_put_val(MxBuf *b, MxVal v) {
  char tmp[64];
  switch (v.tag) {
    case MX_STR: mx_buf_put_str(b, v.s); return;
    case MX_INT: { int n = snprintf(tmp, sizeof tmp, "%ld", v.i); mx_buf_put(b, tmp, n); return; }
    case MX_FLOAT: { int n = snprintf(tmp, sizeof tmp, "%g", v.f); mx_buf_put(b, tmp, n); return; }
    case MX_BOOL: if (v.i) mx_buf_put(b, "true", 4); else mx_buf_put(b, "false", 5); return;
    default: { MxStr *s = mx_to_str(v); mx_buf_put_str(b, s); return; }
  }
}

static void mx_buf_put_val_escaped(MxBuf *b, MxVal v) {
  if (v.tag == MX_STR) { mx_buf_put_escaped(b, v.s); return; }
  mx_buf_put_val(b, v);
}

/* The string a render returns. The buffer's characters are handed to the new
   string rather than copied, so a render costs one allocation for the string
   and none for the pieces that went into it. */
static MxStr *mx_buf_finish(MxBuf *b) {
  MxStr *s = mx_alloc(sizeof(MxStr) + (size_t)b->len + 1);
  s->len = b->len;
  s->cap = b->len;
  s->heap = 1;
  s->p = (char *)(s + 1);
  if (b->len > 0) memcpy(s->p, b->p, (size_t)b->len);
  s->p[b->len] = 0;
  free(b->p);
  b->p = NULL;
  b->len = b->cap = 0;
  return s;
}

/* Escape a string for HTML text and attribute positions: the same table as
   midad_core::html::escape and midad_rt_html_escape, so an interpolated value
   renders identically on every path. */
static MxStr *mx_html_escape(MxStr *s) {
  long n = 0;
  for (long i = 0; i < s->len; i++) {
    unsigned char c = (unsigned char)s->p[i];
    n += (c == '&') ? 5 : (c == '<' || c == '>') ? 4 : (c == '"') ? 6 : (c == '\'') ? 5 : 1;
  }
  char *buf = mx_alloc((size_t)n + 1);
  long k = 0;
  for (long i = 0; i < s->len; i++) {
    unsigned char c = (unsigned char)s->p[i];
    switch (c) {
      case '&': memcpy(buf + k, "&amp;", 5); k += 5; break;
      case '<': memcpy(buf + k, "&lt;", 4); k += 4; break;
      case '>': memcpy(buf + k, "&gt;", 4); k += 4; break;
      case '"': memcpy(buf + k, "&quot;", 6); k += 6; break;
      case '\'': memcpy(buf + k, "&#39;", 5); k += 5; break;
      default: buf[k++] = (char)c;
    }
  }
  MxStr *out = mx_str_new(buf, k);
  return out;
}

static MxStr *mx_of_bool(long v) {
  return v ? mx_str_new("true", 4) : mx_str_new("false", 5);
}

static MxStr *mx_of_long(long v) {
  char buf[32];
  int n = snprintf(buf, sizeof buf, "%ld", v);
  return mx_str_new(buf, n);
}

static MxStr *mx_of_double(double v) {
  char buf[400];
  int n = mx_fmt_f64_into(v, buf);
  return mx_str_new(buf, n);
}

/* Byte order, shorter first on a shared prefix: what the interpreter does. */
static int mx_strcmp(MxStr *a, MxStr *b) {
  long n = a->len < b->len ? a->len : b->len;
  int c = memcmp(a->p, b->p, (size_t)n);
  if (c != 0) return c < 0 ? -1 : 1;
  return a->len < b->len ? -1 : (a->len > b->len ? 1 : 0);
}

static int mx_streq(MxStr *a, MxStr *b) {
  return a->len == b->len && memcmp(a->p, b->p, (size_t)a->len) == 0;
}

static int mx_try_parse_long(MxStr *s, long *out);
static long mx_parse_long(MxStr *s);
static double mx_parse_double(MxStr *s);
static long mx_double_to_long(double d);

static MxVal mx_some(MxVal payload) {
  MxVal v;
  memset(&v, 0, sizeof v);
  v.tag = MX_SOME;
  v.inner = mx_alloc(sizeof(MxVal));
  *v.inner = payload;
  return v;
}

/* Strict numeric parsing: the whole string must be a number, with surrounding
   spaces allowed, exactly like the interpreter's trim + parse. A partial match
   ("7x") is not a number, and out-of-range is not a number either.
   Both parsers respect MxStr.len: a piece of a split document is not
   NUL-terminated (the character after it is the separator), so parsing it with
   strtol read past the piece and refused a perfectly good number. */
static int mx_is_space(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r'; }

static int mx_try_parse_long(MxStr *s, long *out) {
  const char *p = s->p, *end = s->p + s->len;
  const char *digits;
  int neg = 0;
  long v = 0;
  while (p < end && mx_is_space(*p)) p++;
  if (p < end && (*p == '+' || *p == '-')) {
    neg = (*p == '-');
    p++;
  }
  digits = p;
  while (p < end && *p >= '0' && *p <= '9') {
    int d = *p - '0';
    if (v > (LONG_MAX - d) / 10) return 0;
    v = v * 10 + d;
    p++;
  }
  if (p == digits) return 0;
  while (p < end && mx_is_space(*p)) p++;
  if (p != end) return 0;
  *out = neg ? -v : v;
  return 1;
}

static int mx_try_parse_double(MxStr *s, double *out) {
  char buf[64];
  char *end = NULL;
  double v;
  if (s->len <= 0 || s->len >= (long)sizeof(buf)) return 0;
  memcpy(buf, s->p, (size_t)s->len);
  buf[s->len] = '\0';
  errno = 0;
  v = strtod(buf, &end);
  if (end == buf) return 0;
  while (*end && mx_is_space(*end)) end++;
  if (*end != '\0') return 0;
  if (errno == ERANGE) return 0;
  *out = v;
  return 1;
}

static long mx_parse_long(MxStr *s) {
  long v;
  if (!mx_try_parse_long(s, &v)) mx_trap("`int`: not an integer");
  return v;
}

static double mx_parse_double(MxStr *s) {
  double v;
  if (!mx_try_parse_double(s, &v)) mx_trap("`float`: not a number");
  return v;
}

/* A float too large for i64 used to saturate silently. Refuse it instead, so a
   bad number cannot become a plausible-looking id or amount. */
static long mx_double_to_long(double d) {
  if (!(d == d) || d - d != 0) mx_trap("`int`: cannot convert to int");
  if (d >= 9223372036854775808.0 || d < -9223372036854775808.0)
    mx_trap("`int`: out of range");
  return (long)d;
}

static MxVal mx_some_of(MxVal v) { return mx_some(v); }

static MxVal mx_parse_long_opt(MxStr *s) {
  long v;
  MxVal out;
  if (!mx_try_parse_long(s, &v)) return mx_none();
  memset(&out, 0, sizeof out);
  out.tag = MX_INT;
  out.i = v;
  return mx_some(out);
}

static MxVal mx_parse_double_opt(MxStr *s) {
  double v;
  MxVal out;
  if (!mx_try_parse_double(s, &v)) return mx_none();
  memset(&out, 0, sizeof out);
  out.tag = MX_FLOAT;
  out.f = v;
  return mx_some(out);
}

static long mx_parse_long_or(MxStr *s, long fallback) {
  long v;
  return mx_try_parse_long(s, &v) ? v : fallback;
}

static double mx_parse_double_or(MxStr *s, double fallback) {
  double v;
  return mx_try_parse_double(s, &v) ? v : fallback;
}

static MxVal mx_some_payload(MxVal v) {
  return v.tag == MX_SOME && v.inner ? *v.inner : v;
}

static MxVal mx_err(MxVal payload) {
  MxVal v;
  memset(&v, 0, sizeof v);
  v.tag = MX_ERR;
  v.inner = mx_alloc(sizeof(MxVal));
  *v.inner = payload;
  return v;
}

static MxVal mx_err_payload(MxVal v) {
  return v.tag == MX_ERR && v.inner ? *v.inner : mx_none();
}

static MxVal mx_none(void) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_NONE; return v; }
static MxVal mx_int(long i) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_INT; v.i = i; return v; }
static MxVal mx_float(double f) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_FLOAT; v.f = f; return v; }
static MxVal mx_bool(long b) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_BOOL; v.i = b; return v; }
static MxVal mx_str(MxStr *s) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_STR; v.s = s; return v; }

/* read_file(path): Some(contents), or None when the file cannot be read. The
   permission check happens before the call is emitted, not here. */
static MxVal mx_read_file(MxStr *p) {
  FILE *f = fopen(p->p, "rb");
  if (!f) return mx_none();
  if (fseek(f, 0, SEEK_END) != 0) { fclose(f); return mx_none(); }
  long n = ftell(f);
  if (n < 0) { fclose(f); return mx_none(); }
  rewind(f);
  char *buf = (char *)mx_alloc_raw((size_t)n + 1);
  size_t got = fread(buf, 1, (size_t)n, f);
  fclose(f);
  buf[got] = '\0';
  MxStr *out = mx_str_new(buf, (long)got);
  return mx_some(mx_str(out));
}

static MxVal mx_list_val(MxList *l) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_LIST; v.l = l; return v; }
static MxVal mx_map_val(MxMap *m) { MxVal v; memset(&v, 0, sizeof v); v.tag = MX_MAP; v.m = m; return v; }

static MxList *mx_as_list(MxVal v) {
  return v.tag == MX_LIST ? v.l : mx_list_new();
}

static MxMap *mx_as_map(MxVal v) {
  return v.tag == MX_MAP ? v.m : mx_map_new();
}

static long mx_as_long(MxVal v) {
  if (v.tag == MX_SOME) v = mx_some_payload(v);
  switch (v.tag) {
    case MX_INT: case MX_BOOL: return v.i;
    case MX_FLOAT: return mx_double_to_long(v.f);
    case MX_STR: return mx_parse_long(v.s);
    default: return 0;
  }
}

static double mx_as_double(MxVal v) {
  if (v.tag == MX_SOME) v = mx_some_payload(v);
  switch (v.tag) {
    case MX_INT: case MX_BOOL: return (double)v.i;
    case MX_FLOAT: return v.f;
    case MX_STR: return mx_parse_double(v.s);
    default: return 0;
  }
}

static MxStr *mx_to_str(MxVal v) {
  switch (v.tag) {
    case MX_SOME: return mx_to_str(mx_some_payload(v));
    case MX_STR: return v.s;
    case MX_FLOAT: return mx_of_double(v.f);
    case MX_BOOL: return mx_of_bool(v.i);
    case MX_INT: return mx_of_long(v.i);
    case MX_NONE: return mx_str_new("None", 4);
    default: return mx_str_new("[value]", 7);
  }
}

static MxList *mx_list_new(void) {
  MxList *l = mx_alloc(sizeof(MxList));
  l->cap = 4;
  l->items = mx_alloc(sizeof(MxVal) * 4);
  return l;
}

static MxList *mx_list_lit(long n, MxVal *items) {
  MxList *l = mx_alloc(sizeof(MxList));
  l->len = n;
  l->cap = n > 4 ? n : 4;
  l->items = mx_alloc(sizeof(MxVal) * (size_t)l->cap);
  if (n > 0) memcpy(l->items, items, sizeof(MxVal) * (size_t)n);
  return l;
}

static MxList *mx_push(MxList *l, MxVal v) {
  if (l->len == l->cap) {
    l->cap *= 2;
    l->items = mx_realloc(l->items, sizeof(MxVal) * (size_t)l->cap);
  }
  l->items[l->len++] = v;
  return l;
}

/* A command's `args`: the words after the command name, one string each. */
static MxList *mx_args_from(int argc, char **argv, int from) {
  MxList *l = mx_list_new();
  for (int i = from; i < argc; i++) mx_push(l, mx_str(mx_str_new(argv[i], (long)strlen(argv[i]))));
  return l;
}


static MxVal mx_at(MxList *l, long i) {
  if (i < 0 || i >= l->len) return mx_none();
  return l->items[i];
}

static MxMap *mx_map_new(void) {
  MxMap *m = mx_alloc(sizeof(MxMap));
  m->cap = 32;
  m->keys = mx_alloc(sizeof(MxStr *) * 32);
  m->vals = mx_alloc(sizeof(MxVal) * 32);
  m->state = mx_alloc(32);
  return m;
}

static unsigned long mx_hash(const char *s, long len) {
  unsigned long h = 1469598103934665603UL;
  for (long i = 0; i < len; i++) {
    h ^= (unsigned char)s[i];
    h *= 1099511628211UL;
  }
  return h;
}

static void mx_map_grow(MxMap *m) {
  long old_cap = m->cap;
  MxStr **old_keys = m->keys;
  MxVal *old_vals = m->vals;
  unsigned char *old_state = m->state;
  m->cap = old_cap * 4;
  m->keys = mx_alloc(sizeof(MxStr *) * (size_t)m->cap);
  m->vals = mx_alloc(sizeof(MxVal) * (size_t)m->cap);
  m->state = mx_alloc((size_t)m->cap);
  m->len = 0;
  for (long i = 0; i < old_cap; i++) {
    if (!old_state[i]) continue;
    unsigned long mask = (unsigned long)m->cap - 1;
    unsigned long j = mx_hash(old_keys[i]->p, old_keys[i]->len) & mask;
    while (m->state[j]) j = (j + 1) & mask;
    m->state[j] = 1;
    m->keys[j] = old_keys[i];
    m->vals[j] = old_vals[i];
    m->len++;
  }
  free(old_keys);
  free(old_vals);
  free(old_state);
}

static MxMap *mx_put(MxMap *m, MxStr *k, MxVal v) {
  if ((m->len + 1) * 4 >= m->cap * 3) mx_map_grow(m);
  unsigned long mask = (unsigned long)m->cap - 1;
  unsigned long i = mx_hash(k->p, k->len) & mask;
  while (m->state[i]) {
    if (mx_streq(m->keys[i], k)) { m->vals[i] = v; return m; }
    i = (i + 1) & mask;
  }
  m->state[i] = 1;
  m->keys[i] = k;
  m->vals[i] = v;
  m->len++;
  return m;
}

static MxVal mx_get(MxMap *m, MxStr *k) {
  if (!m || m->cap == 0) return mx_none();
  unsigned long mask = (unsigned long)m->cap - 1;
  unsigned long i = mx_hash(k->p, k->len) & mask;
  while (m->state[i]) {
    if (mx_streq(m->keys[i], k)) return m->vals[i];
    i = (i + 1) & mask;
  }
  return mx_none();
}

static MxMap *mx_map_lit(long n, MxStr **keys, MxVal *vals) {
  MxMap *m = mx_map_new();
  for (long i = 0; i < n; i++) mx_put(m, keys[i], vals[i]);
  return m;
}

static long mx_has(MxMap *m, MxStr *k) {
  if (!m || m->cap == 0) return 0;
  unsigned long mask = (unsigned long)m->cap - 1;
  unsigned long i = mx_hash(k->p, k->len) & mask;
  while (m->state[i]) {
    if (mx_streq(m->keys[i], k)) return 1;
    i = (i + 1) & mask;
  }
  return 0;
}

/* Byte order, shorter first on a common prefix: the same comparison as the
   interpreter's BTreeMap keys and the Rust runtime's block_bytes(a).cmp(b).
   Without this the C backend returned keys in hash order, so the same program
   printed different key order here and in the other two paths. */
static int mx_key_cmp(const void *a, const void *b) {
  MxStr *x = ((const MxVal *)a)->s;
  MxStr *y = ((const MxVal *)b)->s;
  long n = x->len < y->len ? x->len : y->len;
  int c = n > 0 ? memcmp(x->p, y->p, (size_t)n) : 0;
  if (c != 0) return c;
  if (x->len == y->len) return 0;
  return x->len < y->len ? -1 : 1;
}

static MxList *mx_keys(MxMap *m) {
  MxList *l = mx_list_new();
  for (long i = 0; i < m->cap; i++) {
    if (m->state[i]) mx_push(l, mx_str(m->keys[i]));
  }
  if (l->len > 1) qsort(l->items, (size_t)l->len, sizeof(MxVal), mx_key_cmp);
  return l;
}

/* One string per Unicode character, like the interpreter's `chars`. The text is
   UTF-8, so a character is a lead byte plus its continuation bytes. */
static MxList *mx_chars(MxStr *s) {
  MxList *l = mx_list_new();
  long i = 0;
  while (i < s->len) {
    long n = 1;
    while (i + n < s->len && ((unsigned char)s->p[i + n] & 0xC0) == 0x80) n++;
    mx_push(l, mx_str(mx_str_new(s->p + i, n)));
    i += n;
  }
  return l;
}

static MxList *mx_split(MxStr *s, MxStr *sep) {
  if (sep->len == 0) {
    MxList *l = mx_list_new();
    for (long i = 0; i < s->len; i++) mx_push(l, mx_str(mx_str_new(s->p + i, 1)));
    return l;
  }
  char *start = s->p;
  char *end = s->p + s->len;
  /* Count the pieces first, so the piece headers and the item array are one
     allocation each instead of one per piece. A one-character separator (by far
     the common case) is found with memchr, which is vectorised, instead of a
     memcmp call per character. */
  long n = 1;
  if (sep->len == 1) {
    char c = sep->p[0];
    for (char *p = start; (p = memchr(p, c, (size_t)(end - p))) != NULL; p++) n++;
  } else {
    for (char *p = start; p + sep->len <= end;) {
      if (memcmp(p, sep->p, (size_t)sep->len) == 0) { n++; p += sep->len; } else p++;
    }
  }
  MxList *l = mx_alloc(sizeof(MxList));
  l->cap = n;
  void *one = mx_alloc_raw(sizeof(MxStr) * (size_t)n + sizeof(MxVal) * (size_t)n);
  MxStr *block = (MxStr *)one;
  l->items = (MxVal *)(block + n);
  long at = 0;
  char one_char = sep->len == 1 ? sep->p[0] : 0;
  while (1) {
    char *hit = NULL;
    if (sep->len == 1) {
      hit = memchr(start, one_char, (size_t)(end - start));
    } else {
      for (char *p = start; p + sep->len <= end; p++) {
        if (memcmp(p, sep->p, (size_t)sep->len) == 0) { hit = p; break; }
      }
    }
    /* a view into the source, not a copy: splitting is O(n) scanning only */
    MxStr *piece = &block[at];
    piece->len = (long)((hit ? hit : end) - start);
    piece->cap = piece->len;
    piece->heap = 0;
    piece->p = start;
    l->items[at] = mx_str(piece);
    at++;
    if (!hit) break;
    start = hit + sep->len;
  }
  l->len = at;
  return l;
}

static MxStr *mx_join(MxList *l, MxStr *sep) {
  long total = 0;
  for (long i = 0; i < l->len; i++) {
    total += mx_to_str(l->items[i])->len;
    if (i + 1 < l->len) total += sep->len;
  }
  MxStr *out = mx_alloc_raw(sizeof(MxStr) + (size_t)total + 1);
  char *buf = (char *)(out + 1);
  long at = 0;
  for (long i = 0; i < l->len; i++) {
    MxStr *piece = mx_to_str(l->items[i]);
    memcpy(buf + at, piece->p, (size_t)piece->len);
    at += piece->len;
    if (i + 1 < l->len) {
      memcpy(buf + at, sep->p, (size_t)sep->len);
      at += sep->len;
    }
  }
  buf[total] = 0;
  out->len = total;
  out->cap = total;
  out->heap = 1;
  out->p = buf;
  return out;
}

static MxStr *mx_unwrap_str(MxVal v, MxStr *fallback) {
  if (v.tag == MX_NONE || v.tag == MX_ERR) return fallback;
  return mx_to_str(v.tag == MX_SOME ? mx_some_payload(v) : v);
}

static long mx_unwrap_long(MxVal v, long fallback) {
  if (v.tag == MX_NONE || v.tag == MX_ERR) return fallback;
  return mx_as_long(v.tag == MX_SOME ? mx_some_payload(v) : v);
}

static double mx_unwrap_double(MxVal v, double fallback) {
  if (v.tag == MX_NONE || v.tag == MX_ERR) return fallback;
  return mx_as_double(v.tag == MX_SOME ? mx_some_payload(v) : v);
}

static long mx_len_val(MxVal v) {
  switch (v.tag) {
    case MX_STR: return v.s->len;
    case MX_LIST: return v.l->len;
    case MX_MAP: return v.m->len;
    default: return 0;
  }
}

/* Minimal JSON object lookup: finds "key" and returns its value as a string
   (string contents without quotes, or the number text). Returns None when the
   key is absent or the document is not an object we can scan. */
/* JSON path lookup: "a.b.0.c" walks objects by key and arrays by index.
   Objects and arrays come back as their raw text, strings as their contents,
   numbers and literals as written - the same answers the interpreter gives. */
static const char *mx_json_ws(const char *p, const char *end) {
  while (p < end && (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r')) p++;
  return p;
}

/* One past the end of the value that starts at p. */
static const char *mx_json_skip_value(const char *p, const char *end) {
  p = mx_json_ws(p, end);
  if (p >= end) return p;
  if (*p == '"') {
    p++;
    while (p < end && *p != '"') {
      if (*p == '\\' && p + 1 < end) p++;
      p++;
    }
    return p < end ? p + 1 : end;
  }
  if (*p == '{' || *p == '[') {
    int depth = 0;
    while (p < end) {
      if (*p == '"') {
        p++;
        while (p < end && *p != '"') {
          if (*p == '\\' && p + 1 < end) p++;
          p++;
        }
        if (p < end) p++;
        continue;
      }
      if (*p == '{' || *p == '[') depth++;
      else if (*p == '}' || *p == ']') {
        depth--;
        if (depth == 0) return p + 1;
      }
      p++;
    }
    return end;
  }
  while (p < end && *p != ',' && *p != '}' && *p != ']' && *p != ' ' && *p != '\n' && *p != '\r' &&
         *p != '\t')
    p++;
  return p;
}

static MxVal mx_json_get(MxStr *doc, MxStr *key) {
  const char *p = mx_json_ws(doc->p, doc->p + doc->len);
  const char *end = doc->p + doc->len;
  const char *kp = key->p;
  long klen = key->len;
  if (klen == 0) return mx_none();
  while (klen > 0) {
    long seglen = 0;
    while (seglen < klen && kp[seglen] != '.') seglen++;
    if (seglen == 0 || p >= end) return mx_none();
    if (*p == '{') {
      int found = 0;
      p = mx_json_ws(p + 1, end);
      while (p < end && *p != '}') {
        if (*p != '"') return mx_none();
        const char *ks = ++p;
        while (p < end && *p != '"') {
          if (*p == '\\' && p + 1 < end) p++;
          p++;
        }
        const char *ke = p;
        if (p < end) p++;
        p = mx_json_ws(p, end);
        if (p >= end || *p != ':') return mx_none();
        p = mx_json_ws(p + 1, end);
        if ((ke - ks) == seglen && memcmp(ks, kp, (size_t)seglen) == 0) {
          found = 1;
          break;
        }
        p = mx_json_ws(mx_json_skip_value(p, end), end);
        if (p < end && *p == ',') p = mx_json_ws(p + 1, end);
        else break;
      }
      if (!found) return mx_none();
    } else if (*p == '[') {
      long want = 0;
      for (long i = 0; i < seglen; i++) {
        if (kp[i] < '0' || kp[i] > '9') return mx_none();
        want = want * 10 + (kp[i] - '0');
      }
      int found = 0;
      long idx = 0;
      p = mx_json_ws(p + 1, end);
      while (p < end && *p != ']') {
        if (idx == want) {
          found = 1;
          break;
        }
        p = mx_json_ws(mx_json_skip_value(p, end), end);
        if (p < end && *p == ',') p = mx_json_ws(p + 1, end);
        else break;
        idx++;
      }
      if (!found) return mx_none();
    } else {
      return mx_none();
    }
    kp += seglen;
    klen -= seglen;
    if (klen > 0) {
      if (*kp != '.') return mx_none();
      kp++;
      klen--;
    }
  }
  p = mx_json_ws(p, end);
  if (p >= end) return mx_none();
  if (*p == '"') {
    const char *vs = ++p;
    while (p < end && *p != '"') {
      if (*p == '\\' && p + 1 < end) p++;
      p++;
    }
    return mx_some(mx_str(mx_str_new(vs, (long)(p - vs))));
  }
  const char *ve = mx_json_skip_value(p, end);
  while (ve > p && (ve[-1] == ' ' || ve[-1] == '\n' || ve[-1] == '\r' || ve[-1] == '\t')) ve--;
  return mx_some(mx_str(mx_str_new(p, (long)(ve - p))));
}

static MxStr *mx_type_of(MxVal v) {
  const char *name = "null";
  switch (v.tag) {
    case MX_INT: name = "int"; break;
    case MX_FLOAT: name = "float"; break;
    case MX_BOOL: name = "boolean"; break;
    case MX_STR: name = "string"; break;
    case MX_LIST: name = "list"; break;
    case MX_MAP: name = "map"; break;
    case MX_SOME: name = "option"; break;
    case MX_ERR: name = "result"; break;
    case MX_NONE: name = "null"; break;
  }
  return mx_str_new(name, (long)strlen(name));
}

static void mx_print_str(MxStr *s) {
  printf("%.*s", (int)s->len, s->p);
}

static void mx_print_val(MxVal v) {
  switch (v.tag) {
    case MX_INT: printf("%ld", v.i); break;
    case MX_BOOL: mx_print_str(mx_of_bool(v.i)); break;
    case MX_FLOAT: printf("%s", mx_fmt_f64(v.f)); break;
    case MX_STR: mx_print_str(v.s); break;
    case MX_NONE: printf("None"); break;
    case MX_SOME:
      printf("Some(");
      mx_print_val(mx_some_payload(v));
      printf(")");
      break;
    case MX_ERR:
      printf("Err(");
      mx_print_val(mx_err_payload(v));
      printf(")");
      break;
    case MX_LIST:
      printf("[");
      for (long i = 0; i < v.l->len; i++) {
        if (i) printf(", ");
        mx_print_val(v.l->items[i]);
      }
      printf("]");
      break;
    case MX_MAP: {
      printf("{");
      int first = 1;
      for (long i = 0; i < v.m->cap; i++) {
        if (!v.m->state[i]) continue;
        if (!first) printf(", ");
        first = 0;
        printf("\"%s\": ", v.m->keys[i]->p);
        mx_print_val(v.m->vals[i]);
      }
      printf("}");
      break;
    }
  }
}
