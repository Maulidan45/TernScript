#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <mongoc/mongoc.h>
static mongoc_client_t *client(const char *port,const char *ca,const char *db,const char *user,const char *password){
 char uri[256];
 int n=snprintf(uri,sizeof uri,"mongodb://127.0.0.1:%s/?tls=true&directConnection=true&retryReads=false&retryWrites=false&serverSelectionTimeoutMS=1500&connectTimeoutMS=1500&socketTimeoutMS=1500",port);
 assert(n>0 && n<(int)sizeof uri);
 mongoc_uri_t *u=mongoc_uri_new(uri);assert(u);
 if(user){assert(mongoc_uri_set_username(u,user));assert(mongoc_uri_set_password(u,password));assert(mongoc_uri_set_auth_source(u,db));}
 mongoc_client_t *c=mongoc_client_new_from_uri(u);assert(c);
 mongoc_uri_destroy(u);
 mongoc_ssl_opt_t opt=*mongoc_ssl_opt_get_default();opt.ca_file=ca;
 mongoc_client_set_ssl_opts(c,&opt);
 return c;
}
static void command(mongoc_client_t *c,const char *db,bson_t *b){
 bson_error_t e; bson_t reply;
 if(!mongoc_client_command_simple(c,db,b,NULL,&reply,&e)){
  fprintf(stderr,"command failed code %u domain %u\n",e.code,e.domain);exit(2);
 }
 bson_destroy(&reply);bson_destroy(b);
}
static void create(mongoc_client_t *c,const char *db,const char *u,const char *p,const char *role){
 command(c,db,BCON_NEW("createUser",BCON_UTF8(u),"pwd",BCON_UTF8(p),"roles","[",BCON_UTF8(role),"]"));
}
static int readval(mongoc_client_t *c,int64_t expected){
 mongoc_collection_t *coll=mongoc_client_get_collection(c,"ledger","scores");
 bson_t *filter=BCON_NEW("_id",BCON_UTF8("probe"));
 bson_t *opts=BCON_NEW("limit",BCON_INT64(2),"maxTimeMS",BCON_INT32(1000));
 mongoc_cursor_t *cur=mongoc_collection_find_with_opts(coll,filter,opts,NULL);
 const bson_t *doc; bson_iter_t iter; bson_error_t err;
 bool first=mongoc_cursor_next(cur,&doc);
 bool good=first && bson_iter_init_find(&iter,doc,"value") && BSON_ITER_HOLDS_INT64(&iter) && bson_iter_int64(&iter)==expected && !mongoc_cursor_next(cur,&doc) && !mongoc_cursor_error(cur,&err);
 mongoc_cursor_destroy(cur);bson_destroy(filter);bson_destroy(opts);mongoc_collection_destroy(coll);
 return good;
}
static int insert(mongoc_client_t *c,const char *id,int64_t value){
 mongoc_collection_t *coll=mongoc_client_get_collection(c,"ledger","scores");
 bson_t *doc=BCON_NEW("_id",BCON_UTF8(id),"value",BCON_INT64(value));bson_error_t e;
 bool ok=mongoc_collection_insert_one(coll,doc,NULL,NULL,&e);
 bson_destroy(doc);mongoc_collection_destroy(coll);
 return ok;
}
int main(int argc,char **argv){
 assert(argc==4);const char *port=argv[1],*ca=argv[2],*wrong=argv[3];
 mongoc_init();
 printf("driver=%s\n",mongoc_get_version());
 assert(strcmp(mongoc_get_version(),"1.30.4")==0);
 mongoc_client_t *c=client(port,ca,NULL,NULL,NULL);
 create(c,"admin","tern_smoke_admin","synthetic-mongo-1","root");
 mongoc_client_destroy(c);
 c=client(port,ca,"admin","tern_smoke_admin","synthetic-mongo-1");
 create(c,"ledger","tern_smoke_reader","synthetic-mongo-2","read");
 create(c,"ledger","tern_smoke_writer","synthetic-mongo-3","readWrite");
 mongoc_client_destroy(c);
 c=client(port,ca,"ledger","tern_smoke_writer","synthetic-mongo-3");
 assert(insert(c,"probe",INT64_C(-9223372036854775807)-1));assert(readval(c,INT64_MIN));
 mongoc_client_destroy(c);
 c=client(port,ca,"ledger","tern_smoke_reader","synthetic-mongo-2");
 assert(readval(c,INT64_MIN));assert(!insert(c,"forbidden",2));mongoc_client_destroy(c);
 c=client(port,ca,"ledger","tern_smoke_reader","synthetic-mongo-wrong");assert(!readval(c,INT64_MIN));mongoc_client_destroy(c);
 c=client(port,wrong,"ledger","tern_smoke_reader","synthetic-mongo-2");assert(!readval(c,INT64_MIN));mongoc_client_destroy(c);
 c=client(port,ca,NULL,NULL,NULL);assert(!readval(c,INT64_MIN));mongoc_client_destroy(c);
 mongoc_cleanup();
 puts("PASS MongoDB real TLS + SCRAM auth, BSON int64, writer/reader roles, wrong CA/password/no auth denied");
 return 0;
}
