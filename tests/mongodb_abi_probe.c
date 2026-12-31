#include <stdio.h>
#include <stddef.h>
#include <mongoc/mongoc.h>
#define L(T) printf("sizeof(%s)=%zu align=%zu\n",#T,sizeof(T),_Alignof(T))
#define O(T,F) printf("offsetof(%s,%s)=%zu\n",#T,#F,offsetof(T,F))
int main(void){
 L(bson_t);L(bson_iter_t);L(bson_error_t);L(mongoc_ssl_opt_t);
 O(mongoc_ssl_opt_t,ca_file);O(mongoc_ssl_opt_t,weak_cert_validation);O(mongoc_ssl_opt_t,allow_invalid_hostname);
 printf("BSON_TYPE_INT32=%d BSON_TYPE_INT64=%d\n",BSON_TYPE_INT32,BSON_TYPE_INT64);
 return 0;
}
