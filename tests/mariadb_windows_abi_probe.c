/* Compile against the official pinned Connector/C 3.4.10 Windows headers. */
#include <stddef.h>
#include <stdio.h>
#include <mysql.h>
#define CHECK_EQ(actual, expected) _Static_assert((actual) == (expected), #actual " unexpected ABI")
int main(void) {
  CHECK_EQ(sizeof(void *), 8);
  CHECK_EQ(sizeof(unsigned long), 4);
  CHECK_EQ(sizeof(my_socket), 8);
  CHECK_EQ(sizeof(MYSQL_BIND), 104);
  CHECK_EQ(_Alignof(MYSQL_BIND), 8);
  CHECK_EQ(offsetof(MYSQL_BIND, length), 0);
  CHECK_EQ(offsetof(MYSQL_BIND, is_null), 8);
  CHECK_EQ(offsetof(MYSQL_BIND, buffer), 16);
  CHECK_EQ(offsetof(MYSQL_BIND, error), 24);
  CHECK_EQ(offsetof(MYSQL_BIND, buffer_length), 64);
  CHECK_EQ(offsetof(MYSQL_BIND, buffer_type), 84);
  CHECK_EQ(offsetof(MYSQL_BIND, is_unsigned), 89);
  CHECK_EQ(sizeof(MYSQL_FIELD), 120);
  CHECK_EQ(offsetof(MYSQL_FIELD, type), 104);
  CHECK_EQ(offsetof(MYSQL_FIELD, flags), 92);
  CHECK_EQ(MYSQL_TYPE_LONGLONG, 8);
  CHECK_EQ(UNSIGNED_FLAG, 32);
  CHECK_EQ(MYSQL_OPT_CONNECT_TIMEOUT, 0);
  CHECK_EQ(MYSQL_OPT_READ_TIMEOUT, 11);
  CHECK_EQ(MYSQL_OPT_WRITE_TIMEOUT, 12);
  CHECK_EQ(MYSQL_OPT_PROTOCOL, 9);
  CHECK_EQ(MYSQL_OPT_RECONNECT, 20);
  CHECK_EQ(MYSQL_OPT_SSL_VERIFY_SERVER_CERT, 21);
  CHECK_EQ(MYSQL_OPT_SSL_ENFORCE, 38);
  CHECK_EQ(MYSQL_OPT_SSL_CA, 27);
  CHECK_EQ(MYSQL_OPT_LOCAL_INFILE, 8);
  CHECK_EQ(MYSQL_OPT_MAX_ALLOWED_PACKET, 39);
  CHECK_EQ(MYSQL_OPT_TLS_VERSION, 41);
  CHECK_EQ(MARIADB_OPT_TLS_PEER_FP, 7006);
  CHECK_EQ(MYSQL_OPT_NONBLOCK, 6000);
  CHECK_EQ(MARIADB_OPT_RESTRICTED_AUTH,7026);
  CHECK_EQ(MYSQL_PLUGIN_DIR,22);
  CHECK_EQ(MYSQL_DEFAULT_AUTH,23);
  CHECK_EQ(MYSQL_ENABLE_CLEARTEXT_PLUGIN,36);
  CHECK_EQ(MARIADB_TLS_VERIFY_STATUS, 37);
  CHECK_EQ(MYSQL_WAIT_READ, 1);
  CHECK_EQ(MYSQL_WAIT_WRITE, 2);
  CHECK_EQ(MYSQL_WAIT_EXCEPT, 4);
  CHECK_EQ(MYSQL_WAIT_TIMEOUT, 8);
  CHECK_EQ(MYSQL_NO_DATA, 100);
  puts("PASS native Windows Connector/C LLP64 ABI");
  return 0;
}
