/* Print a double the way the interpreter does (Rust's `{}`): the shortest text
   that reads back as the same number, never an exponent, a whole number with
   no decimal point. `%.17g` is not that: it prints 0.1 + 0.2 and 1/3 with
   digits the interpreter does not show. `buf` needs 400 bytes. */
static int mx_fmt_f64_into(double v, char *buf) {
  char e[48];
  int p, n = 0, k;
  if (v != v) { memcpy(buf, "NaN", 3); return 3; }
  if (v - v != 0) {
    if (v < 0) { memcpy(buf, "-inf", 4); return 4; }
    memcpy(buf, "inf", 3); return 3;
  }
  if (v == 0) {
    if (signbit(v)) { memcpy(buf, "-0", 2); return 2; }
    buf[0] = '0'; return 1;
  }
  for (p = 0; p < 17; p++) {
    snprintf(e, sizeof e, "%.*e", p, v);
    if (strtod(e, NULL) == v) break;
  }
  {
    char digits[24];
    int nd = 0, neg = 0, exp10 = 0, i = 0, point;
    if (e[i] == '-') { neg = 1; i++; }
    for (; e[i] && e[i] != 'e'; i++) {
      if (e[i] >= '0' && e[i] <= '9') digits[nd++] = e[i];
    }
    if (e[i] == 'e') exp10 = atoi(e + i + 1);
    while (nd > 1 && digits[nd - 1] == '0') nd--;
    point = exp10 + 1;
    if (neg) buf[n++] = '-';
    if (point <= 0) {
      buf[n++] = '0'; buf[n++] = '.';
      for (k = 0; k < -point; k++) buf[n++] = '0';
      memcpy(buf + n, digits, (size_t)nd); n += nd;
    } else if (point >= nd) {
      memcpy(buf + n, digits, (size_t)nd); n += nd;
      for (k = 0; k < point - nd; k++) buf[n++] = '0';
    } else {
      memcpy(buf + n, digits, (size_t)point); n += point;
      buf[n++] = '.';
      memcpy(buf + n, digits + point, (size_t)(nd - point)); n += nd - point;
    }
  }
  buf[n] = 0;
  return n;
}

static const char *mx_fmt_f64(double v) {
  static char buf[400];
  mx_fmt_f64_into(v, buf);
  return buf;
}
