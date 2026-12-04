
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
}

const char *mx_ffi_error(void) { return mx_lib_err; }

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
      MxBytes *b = (MxBytes *)mx_alloc_raw(sizeof(MxBytes) + cap);
      b->next = NULL;
      b->cap = cap;
      mx_bb_cur->next = b;
    }
    mx_bb_cur = mx_bb_cur->next;
    mx_bb_n = 0;
  }
  if (!mx_bb_cur) {
    size_t cap = n + 1 > 8192 ? n + 1 : 8192;
    mx_bb_head = (MxBytes *)mx_alloc_raw(sizeof(MxBytes) + cap);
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
      mx_sc_head = (MxStrChunk *)mx_alloc_raw(sizeof(MxStrChunk));
      mx_sc_head->next = NULL;
      mx_sc_cur = mx_sc_head;
    } else {
      if (!mx_sc_cur->next) {
        mx_sc_cur->next = (MxStrChunk *)mx_alloc_raw(sizeof(MxStrChunk));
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
  mx_put(r, &mx_k_ctx, mx_map_val(mx_kit.ctx));
  return r;
}

/* which: 0 params, 1 query, 2 headers */
void mx_ffi_req_str(int which, const char *k, long kl, const char *v, long vl) {
  MxMap *m = which == 0 ? mx_kit.params : which == 1 ? mx_kit.query : mx_kit.headers;
  mx_put(m, mx_borrow(k, kl), mx_str(mx_borrow(v, vl)));
}

void mx_ffi_req_body(const MxFfi *v) { mx_put(mx_kit.req, &mx_k_body, mx_ffi_val(v)); }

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
}
