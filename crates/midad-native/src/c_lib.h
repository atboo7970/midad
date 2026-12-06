
/* ---- host bridge: appended to a shared library only ----
   A host process builds the request map and reads the response map through
   these functions, so it never touches the runtime's own structures. Every
   object made between `mx_ffi_begin` and `mx_ffi_end` is given back by the end
   call. `tag` is an MxTag. */
typedef struct MxFfi {
  int tag;
  long i;
  double f;
  const char *p;
  long n;
  const struct MxFfi *inner; /* the payload of an option or an error */
  void *h;                   /* a list or a map */
} MxFfi;

size_t mx_ffi_begin(void) { return MX_MARK(); }

void mx_ffi_end(size_t mark, void *out) {
  if (out) mx_rel_m((MxMap *)out);
  MX_DRAIN(mark);
#ifdef MX_ARENA
  /* The host has read the reply by now, so everything this call made can go. */
  mx_arena_off = 0;
  mx_arena_reset();
#endif
}

const char *mx_ffi_error(void) { return mx_lib_err; }

/* The numbers the interpreter would spend on this request: the steps it may use
   and the wall-clock deadline in milliseconds (0 for none). Every handler call
   starts with them, so a compiled handler is bounded by the same budget an
   interpreted one gets. */
void mx_ffi_budget_set(long steps, long deadline_ms) {
  mx_budget_steps = steps;
  mx_budget_left = steps; /* this thread, from now */
  mx_tick_n = 0;
  mx_budget_deadline = deadline_ms > 0 ? mx_now_ns() + deadline_ms * 1000000L : 0;
}


void *mx_ffi_map_new(void) { return mx_map_new(); }
void *mx_ffi_list_new(void) { return mx_list_new(); }

static MxVal mx_ffi_val(const MxFfi *f) {
  switch (f->tag) {
    case MX_INT: return mx_int(f->i);
    case MX_FLOAT: return mx_float(f->f);
    case MX_BOOL: return mx_bool(f->i);
    case MX_STR: return mx_str(mx_str_new(f->p, f->n));
    case MX_LIST: return mx_list_val((MxList *)f->h);
    case MX_MAP: return mx_map_val((MxMap *)f->h);
    case MX_SOME: return mx_some(mx_ffi_val(f->inner));
    case MX_ERR: return mx_err(mx_ffi_val(f->inner));
    case MX_NULL: return mx_null();
    default: return mx_none();
  }
}

void mx_ffi_map_put(void *m, const char *k, long kl, const MxFfi *v) {
  mx_put((MxMap *)m, mx_str_new(k, kl), mx_ffi_val(v));
}

void mx_ffi_list_push(void *l, const MxFfi *v) { mx_push((MxList *)l, mx_ffi_val(v)); }

/* What a value is, with the payload a host can read in place. A string's bytes
   are valid until `mx_ffi_end`. The payload of an option or an error comes back
   as a value in `scratch`, which the host owns. */
static void mx_ffi_out(MxVal v, MxFfi *o, MxFfi *scratch) {
  memset(o, 0, sizeof *o);
  o->tag = (int)v.tag;
  switch (v.tag) {
    case MX_INT: case MX_BOOL: o->i = v.i; break;
    case MX_FLOAT: o->f = v.f; break;
    case MX_STR: o->p = v.s->p; o->n = v.s->len; break;
    case MX_LIST: o->h = v.l; break;
    case MX_MAP: o->h = v.m; break;
    case MX_SOME: case MX_ERR: {
      MxVal in = v.tag == MX_SOME ? mx_some_payload(v) : mx_err_payload(v);
      if (scratch) {
        mx_ffi_out(in, scratch, NULL); /* one level: a nested payload has no inner */
        o->inner = scratch;
      }
      break;
    }
    default: break;
  }
}

long mx_ffi_map_cap(void *m) { return ((MxMap *)m)->cap; }

/* Slot `i` of a map: 1 and the key and value when it is occupied. */
int mx_ffi_map_slot(void *m, long i, const char **k, long *kl, MxFfi *v, MxFfi *scratch) {
  MxMap *mm = (MxMap *)m;
  if (i < 0 || i >= mm->cap || !mm->state[i]) return 0;
  *k = mm->keys[i]->p;
  *kl = mm->keys[i]->len;
  mx_ffi_out(mm->vals[i], v, scratch);
  return 1;
}

long mx_ffi_list_len(void *l) { return ((MxList *)l)->len; }

void mx_ffi_list_at(void *l, long i, MxFfi *v, MxFfi *scratch) {
  MxList *ll = (MxList *)l;
  mx_ffi_out(ll->items[i], v, scratch);
}


/* ---- the response as JSON text ----
   The host asks for a list or a map as JSON in one call, instead of reading it
   back value by value. The text is byte for byte what the host writes for the
   same value: keys in byte order, integers and strings as the interpreter writes
   them. A float is formatted by the host (`fmt` writes the shortest text into a
   buffer of at least 64 bytes and returns its length). Anything the writer does
   not handle exactly (a non-ASCII string or key, a nesting past 64, an option
   inside an option, a duplicate key) makes the call return -1, and the host
   reads the value the slow way. The text lives in a per-thread buffer until the
   next call. */
typedef int (*MxFmtF64)(double, char *);
typedef struct MxJb { char *p; size_t n, cap; int fail; MxFmtF64 fmt; } MxJb;
static __thread char *mx_jb_buf;
static __thread size_t mx_jb_cap;

static void mx_jb_need(MxJb *b, size_t k) {
  if (b->n + k <= b->cap) return;
  size_t nc = b->cap ? b->cap : 4096;
  while (nc < b->n + k) nc *= 2;
  char *np = (char *)realloc(b->p, nc);
  if (!np) { b->fail = 1; return; }
  b->p = np;
  b->cap = nc;
}

static void mx_jb_str(MxJb *b, const char *s, long n) {
  mx_jb_need(b, (size_t)n * 6 + 2);
  if (b->fail) return;
  char *o = b->p + b->n;
  *o++ = '"';
  for (long i = 0; i < n; i++) {
    unsigned char c = (unsigned char)s[i];
    if (c >= 0x80) { b->fail = 1; return; }
    if (c == '"') { *o++ = '\\'; *o++ = '"'; }
    else if (c == '\\') { *o++ = '\\'; *o++ = '\\'; }
    else if (c >= 0x20) *o++ = (char)c;
    else switch (c) {
      case '\b': *o++ = '\\'; *o++ = 'b'; break;
      case '\f': *o++ = '\\'; *o++ = 'f'; break;
      case '\n': *o++ = '\\'; *o++ = 'n'; break;
      case '\r': *o++ = '\\'; *o++ = 'r'; break;
      case '\t': *o++ = '\\'; *o++ = 't'; break;
      default: {
        static const char hx[] = "0123456789abcdef";
        *o++ = '\\'; *o++ = 'u'; *o++ = '0'; *o++ = '0';
        *o++ = hx[c >> 4]; *o++ = hx[c & 15];
      }
    }
  }
  *o++ = '"';
  b->n = (size_t)(o - b->p);
}

static int mx_jb_keycmp(const MxMap *m, long a, long c) {
  const MxStr *x = m->keys[a], *y = m->keys[c];
  long n = x->len < y->len ? x->len : y->len;
  int r = n ? memcmp(x->p, y->p, (size_t)n) : 0;
  if (r) return r;
  return x->len < y->len ? -1 : (x->len > y->len);
}

static void mx_jb_val(MxJb *b, MxVal v, int depth) {
  if (b->fail) return;
  if (depth > 64) { b->fail = 1; return; }
  switch (v.tag) {
    case MX_INT: {
      mx_jb_need(b, 24);
      if (b->fail) return;
      char t[24];
      int k = 0;
      unsigned long u = v.i < 0 ? 0UL - (unsigned long)v.i : (unsigned long)v.i;
      do { t[k++] = (char)('0' + u % 10); u /= 10; } while (u);
      if (v.i < 0) b->p[b->n++] = '-';
      while (k) b->p[b->n++] = t[--k];
      return;
    }
    case MX_FLOAT: {
      mx_jb_need(b, 64);
      if (b->fail) return;
      {
        static __thread double lf; static __thread char lt[64]; static __thread int ll = -1;
        if (ll >= 0 && memcmp(&lf, &v.f, sizeof lf) == 0) { memcpy(b->p + b->n, lt, (size_t)ll); b->n += (size_t)ll; return; }
        int k = b->fmt(v.f, b->p + b->n);
        if (k > 0 && k < 64) { memcpy(lt, b->p + b->n, (size_t)k); lf = v.f; ll = k; }
        b->n += (size_t)k;
      }
      return;
    }
    case MX_BOOL:
      mx_jb_need(b, 5);
      if (b->fail) return;
      if (v.i) { memcpy(b->p + b->n, "true", 4); b->n += 4; }
      else { memcpy(b->p + b->n, "false", 5); b->n += 5; }
      return;
    case MX_STR: mx_jb_str(b, v.s->p, v.s->len); return;
    case MX_NONE: case MX_NULL: mx_jb_need(b, 4); if (!b->fail) { memcpy(b->p + b->n, "null", 4); b->n += 4; } return;
    case MX_LIST: {
      MxList *l = v.l;
      mx_jb_need(b, 2);
      if (b->fail) return;
      b->p[b->n++] = '[';
      for (long i = 0; i < l->len; i++) {
        if (i) { mx_jb_need(b, 1); if (b->fail) return; b->p[b->n++] = ','; }
        mx_jb_val(b, l->items[i], depth + 1);
        if (b->fail) return;
      }
      mx_jb_need(b, 1);
      if (!b->fail) b->p[b->n++] = ']';
      return;
    }
    case MX_MAP: {
      MxMap *m = v.m;
      long idx_small[16], *idx = idx_small, cnt = 0;
      if (m->len > 16) {
        idx = (long *)malloc((size_t)m->len * sizeof(long));
        if (!idx) { b->fail = 1; return; }
      }
      for (long i = 0; i < m->cap; i++) {
        if (!m->state[i]) continue;
        long j = cnt++;
        while (j > 0 && mx_jb_keycmp(m, idx[j - 1], i) > 0) { idx[j] = idx[j - 1]; j--; }
        idx[j] = i;
      }
      mx_jb_need(b, 2);
      if (b->fail) goto done;
      b->p[b->n++] = '{';
      for (long j = 0; j < cnt; j++) {
        if (j) { mx_jb_need(b, 1); if (b->fail) goto done; b->p[b->n++] = ','; }
        mx_jb_str(b, m->keys[idx[j]]->p, m->keys[idx[j]]->len);
        if (b->fail) goto done;
        mx_jb_need(b, 1);
        if (b->fail) goto done;
        b->p[b->n++] = ':';
        mx_jb_val(b, m->vals[idx[j]], depth + 1);
        if (b->fail) goto done;
      }
      mx_jb_need(b, 1);
      if (!b->fail) b->p[b->n++] = '}';
    done:
      if (idx != idx_small) mx_free(idx);
      return;
    }
    case MX_SOME: case MX_ERR: {
      MxVal in = v.tag == MX_SOME ? mx_some_payload(v) : mx_err_payload(v);
      if (in.tag == MX_SOME || in.tag == MX_ERR) { b->fail = 1; return; }
      mx_jb_val(b, in, depth + 1);
      return;
    }
    default: b->fail = 1; return;
  }
}

/* `h` is a list (tag MX_LIST) or a map (tag MX_MAP). */
long mx_ffi_json(int tag, void *h, MxFmtF64 fmt, const char **out) {
  MxJb b;
  b.p = mx_jb_buf; b.n = 0; b.cap = mx_jb_cap; b.fail = 0; b.fmt = fmt;
  MxVal v;
  memset(&v, 0, sizeof v);
  if (tag == MX_LIST) v = mx_list_val((MxList *)h);
  else if (tag == MX_MAP) v = mx_map_val((MxMap *)h);
  else return -1;
  mx_jb_val(&b, v, 1);
  mx_jb_buf = b.p; mx_jb_cap = b.cap;
  if (b.fail) return -1;
  *out = b.p;
  return (long)b.n;
}

/* ---- the request path ----
   A server calls a handler once per request, so the request map is not built
   from scratch each time. The five maps a request is made of (the request and
   its params, query, headers and ctx) are made once per thread and cleared and
   refilled for each call. The strings they hold are copies in a per-thread bump
   buffer that is reused too: nothing in the request path calls `malloc` after the
   first request. Keys the request always has are static strings. The bytes of a
   string are valid until `mx_ffi_req_end`, and the response must be read before
   it. */
typedef struct MxBytes { struct MxBytes *next; size_t cap; char p[]; } MxBytes;
typedef struct MxStrChunk { struct MxStrChunk *next; MxStr s[64]; } MxStrChunk;
static __thread MxBytes *mx_bb_head, *mx_bb_cur;
static __thread size_t mx_bb_n;
static __thread MxStrChunk *mx_sc_head, *mx_sc_cur;
static __thread size_t mx_sc_n;

static char *mx_bb_take(size_t n) {
  if (!mx_bb_cur) { mx_bb_cur = mx_bb_head; mx_bb_n = 0; }
  while (mx_bb_cur && mx_bb_cur->cap - mx_bb_n < n) {
    if (!mx_bb_cur->next) {
      size_t cap = n + 1 > 8192 ? n + 1 : 8192;
      MxBytes *b = (MxBytes *)mx_alloc_sys(sizeof(MxBytes) + cap);
      b->next = NULL;
      b->cap = cap;
      mx_bb_cur->next = b;
    }
    mx_bb_cur = mx_bb_cur->next;
    mx_bb_n = 0;
  }
  if (!mx_bb_cur) {
    size_t cap = n + 1 > 8192 ? n + 1 : 8192;
    mx_bb_head = (MxBytes *)mx_alloc_sys(sizeof(MxBytes) + cap);
    mx_bb_head->next = NULL;
    mx_bb_head->cap = cap;
    mx_bb_cur = mx_bb_head;
    mx_bb_n = 0;
  }
  char *r = mx_bb_cur->p + mx_bb_n;
  mx_bb_n += n;
  return r;
}

/* A string the request holds: a copy with a terminating NUL (a handler may hand
   it to `read_file`), in an immortal MxStr, so no count is ever touched. */
static MxStr *mx_borrow(const char *p, long n) {
  if (!mx_sc_cur) { mx_sc_cur = mx_sc_head; mx_sc_n = 0; }
  if (!mx_sc_cur || mx_sc_n == 64) {
    if (!mx_sc_cur) {
      mx_sc_head = (MxStrChunk *)mx_alloc_sys(sizeof(MxStrChunk));
      mx_sc_head->next = NULL;
      mx_sc_cur = mx_sc_head;
    } else {
      if (!mx_sc_cur->next) {
        mx_sc_cur->next = (MxStrChunk *)mx_alloc_sys(sizeof(MxStrChunk));
        mx_sc_cur->next->next = NULL;
      }
      mx_sc_cur = mx_sc_cur->next;
    }
    mx_sc_n = 0;
  }
  MxStr *s = &mx_sc_cur->s[mx_sc_n++];
  char *b = mx_bb_take((size_t)n + 1);
  if (n > 0) memcpy(b, p, (size_t)n);
  b[n] = '\0';
  s->len = n;
  s->cap = n;
  s->p = b;
  s->heap = 0;
  s->rc = MX_IMMORTAL;
  s->blk = NULL;
  return s;
}

static MxStr mx_k_method = {6, 6, (char *)"method", 0, MX_IMMORTAL, 0};
static MxStr mx_k_path = {4, 4, (char *)"path", 0, MX_IMMORTAL, 0};
static MxStr mx_k_params = {6, 6, (char *)"params", 0, MX_IMMORTAL, 0};
static MxStr mx_k_query = {5, 5, (char *)"query", 0, MX_IMMORTAL, 0};
static MxStr mx_k_headers = {7, 7, (char *)"headers", 0, MX_IMMORTAL, 0};
static MxStr mx_k_body = {4, 4, (char *)"body", 0, MX_IMMORTAL, 0};
static MxStr mx_k_body_len = {8, 8, (char *)"body_len", 0, MX_IMMORTAL, 0};
static MxStr mx_k_ctx = {3, 3, (char *)"ctx", 0, MX_IMMORTAL, 0};

typedef struct { MxMap *req, *params, *query, *headers, *ctx; } MxKit;
static __thread MxKit mx_kit;

static void mx_map_clear(MxMap *m) {
  for (long i = 0; i < m->cap; i++) {
    if (!m->state[i]) continue;
    mx_rel_s(m->keys[i]);
    mx_rel_v(m->vals[i]);
  }
  memset(m->state, 0, (size_t)m->cap);
  m->len = 0;
}

/* Start a request: the request map, with method and path, empty params, query,
   headers and ctx, and a body of none. */
void *mx_ffi_req_begin(const char *m, long ml, const char *p, long pl) {
  mx_bb_cur = NULL;
  mx_sc_cur = NULL;
  /* The request maps are kept from one call to the next, so they are never the
     arena's; the handler's own objects are, and `mx_ffi_call_*` turns that on
     when it enters the handler. */
  mx_arena_off = 1;
  if (!mx_kit.req) {
    mx_kit.req = mx_rm(mx_map_new());
    mx_kit.params = mx_rm(mx_map_new());
    mx_kit.query = mx_rm(mx_map_new());
    mx_kit.headers = mx_rm(mx_map_new());
    mx_kit.ctx = mx_rm(mx_map_new());
  } else {
    mx_map_clear(mx_kit.req);
    mx_map_clear(mx_kit.params);
    mx_map_clear(mx_kit.query);
    mx_map_clear(mx_kit.headers);
    mx_map_clear(mx_kit.ctx);
  }
  MxMap *r = mx_kit.req;
  mx_put(r, &mx_k_method, mx_str(mx_borrow(m, ml)));
  mx_put(r, &mx_k_path, mx_str(mx_borrow(p, pl)));
  mx_put(r, &mx_k_params, mx_map_val(mx_kit.params));
  mx_put(r, &mx_k_query, mx_map_val(mx_kit.query));
  mx_put(r, &mx_k_headers, mx_map_val(mx_kit.headers));
  mx_put(r, &mx_k_body, mx_none());
  mx_put(r, &mx_k_body_len, mx_int(0));
  mx_put(r, &mx_k_ctx, mx_map_val(mx_kit.ctx));
  return r;
}

/* which: 0 params, 1 query, 2 headers */
void mx_ffi_req_str(int which, const char *k, long kl, const char *v, long vl) {
  MxMap *m = which == 0 ? mx_kit.params : which == 1 ? mx_kit.query : mx_kit.headers;
  mx_put(m, mx_borrow(k, kl), mx_str(mx_borrow(v, vl)));
}

void mx_ffi_req_body(const MxFfi *v) { mx_put(mx_kit.req, &mx_k_body, mx_ffi_val(v)); }

/* The request body from its JSON text, parsed once in the runtime. Returns 0
   when it took, or -1 for text this does not accept, and the host then builds
   the body value by value. */
/* Set by the generated module: 1 when the program can read the body, 0 when no
   code path in it mentions one. A handler that cannot see the body must not pay
   for parsing it, and a body of a few hundred kilobytes is not free. */
extern int mx_wants_body;

int mx_ffi_req_body_json(const char *p, long n) {
  /* The size is always there, and it costs nothing: a handler that only needs
     to measure or forward a body reads this and never parses. */
  mx_put(mx_kit.req, &mx_k_body_len, mx_int(n));
  if (!mx_wants_body) return 0;
  int ok = 0;
  MxVal v = mx_json_parse(p, n, &ok);
  if (!ok) return -1;
  mx_put(mx_kit.req, &mx_k_body, v);
  /* the value's first reference belongs to the pool, given back at
     `mx_ffi_req_end`, so nothing is released here */
  return 0;
}

/* Finish a request: give back the response, drop what the request held and
   everything the call made. */
void mx_ffi_req_end(size_t mark, void *out) {
  if (out) mx_rel_m((MxMap *)out);
  mx_map_clear(mx_kit.req);
  mx_map_clear(mx_kit.params);
  mx_map_clear(mx_kit.query);
  mx_map_clear(mx_kit.headers);
  mx_map_clear(mx_kit.ctx);
  MX_DRAIN(mark);
#ifdef MX_ARENA
  /* Every one of the call's objects is unreachable by now, so the arena goes
     back in one step and the next call starts at the first block. */
  mx_arena_off = 0;
  mx_arena_reset();
#endif
}
