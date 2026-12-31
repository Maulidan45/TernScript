/* Verify exact MongoDB C driver layout at compile time with official headers. */
#include <stddef.h>
#include <stdio.h>
#include <mongoc/mongoc.h>
#define VERIFY(a,b) _Static_assert((a)==(b), #a " ABI mismatch")
int main(void) {
  VERIFY(sizeof(void *), 8);
  VERIFY(sizeof(mongoc_ssl_opt_t), 104);
  VERIFY(offsetof(mongoc_ssl_opt_t, ca_file),16);
  VERIFY(offsetof(mongoc_ssl_opt_t, weak_cert_validation),40);
  VERIFY(offsetof(mongoc_ssl_opt_t, allow_invalid_hostname),41);
  _Static_assert(sizeof(bson_iter_t)<=128,"iterator storage");
  _Static_assert(_Alignof(bson_iter_t)<=128,"iterator alignment");
  VERIFY(sizeof(bson_t),128);
  _Static_assert(_Alignof(bson_t)<=128,"BSON alignment");
  _Static_assert(sizeof(bson_error_t)<=512,"error storage");
  _Static_assert(_Alignof(bson_error_t)<=8,"error alignment");
  puts("PASS native Windows MongoDB driver ABI");
  return 0;
}
