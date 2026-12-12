#include "dict.h"
#include "sds.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
void _serverAssert(const char *e,const char *f,int l){fprintf(stderr,"%s:%d %s\n",f,l,e);abort();}
static uint64_t hash(const void *k){return dictGenHashFunction(k,sdslen((sds)k));}
static int cmp(dictCmpCache *c,const void *a,const void *b){(void)c;return sdslen((sds)a)==sdslen((sds)b)&&!memcmp(a,b,sdslen((sds)a));}
static void valfree(dict*d,void*v){(void)d;sdsfree(v);}
int main(void){
 dictType type={.hashFunction=hash,.keyCompare=cmp,.valDestructor=valfree};
 for(;;){uint32_t n;if(fread(&n,4,1,stdin)!=1)break;
  sds *keys=calloc(n?n:1,sizeof(*keys));dict *d=dictCreate(&type);
  for(uint32_t i=0;i<n;i++){uint32_t len;if(fread(&len,4,1,stdin)!=1)return 2;char *buf=malloc(len?len:1);if(fread(buf,1,len,stdin)!=len)return 2;keys[i]=sdsnewlen(buf,len);free(buf);dictReplace(d,keys[i],sdsnew("x"));}
  uint32_t count=dictSize(d);fwrite(&count,4,1,stdout);dictIterator it;dictInitIterator(&it,d);dictEntry *de;
  while((de=dictNext(&it))){sds k=dictGetKey(de);uint32_t len=sdslen(k);fwrite(&len,4,1,stdout);fwrite(k,1,len,stdout);}
  dictResetIterator(&it);dictRelease(d);for(uint32_t i=0;i<n;i++)sdsfree(keys[i]);free(keys);
 }return 0;
}
