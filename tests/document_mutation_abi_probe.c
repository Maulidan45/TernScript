#include <stdio.h>
#include <curl/curl.h>
#include <mongoc/mongoc.h>
int main(void){
 printf("CURLOPT_CUSTOMREQUEST=%ld\n",(long)CURLOPT_CUSTOMREQUEST);
 printf("BSON_TYPE_BOOL=%d BSON_TYPE_INT32=%d BSON_TYPE_INT64=%d\n",BSON_TYPE_BOOL,BSON_TYPE_INT32,BSON_TYPE_INT64);
 /* Compile-time type verification against exact official C headers. */
 bool (*update)(mongoc_collection_t*,const bson_t*,const bson_t*,const bson_t*,bson_t*,bson_error_t*)=mongoc_collection_update_one;
 bool (*del)(mongoc_collection_t*,const bson_t*,const bson_t*,bson_t*,bson_error_t*)=mongoc_collection_delete_one;
 bool (*append_doc)(bson_t*,const char*,int,const bson_t*)=bson_append_document;
 bool (*append_arr)(bson_t*,const char*,int,const bson_t*)=bson_append_array;
 bool (*append_bool)(bson_t*,const char*,int,bool)=bson_append_bool;
 bool (*iter_bool)(const bson_iter_t*)=bson_iter_bool;
 int32_t (*iter_int32)(const bson_iter_t*)=bson_iter_int32;
 (void)update;(void)del;(void)append_doc;(void)append_arr;(void)append_bool;(void)iter_bool;(void)iter_int32;
 return 0;
}
