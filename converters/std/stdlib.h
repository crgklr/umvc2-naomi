#ifndef STDLIB_H
#define STDLIB_H
#include <stddef.h>
void *malloc( size_t size ) ;
void *calloc( size_t n, size_t size ) ;
void *realloc( void *p, size_t size ) ;
void free( void *p ) ;
void exit( int code ) __attribute__( ( noreturn ) ) ;
char *getenv( const char *name ) ;
int atoi( const char *text ) ;
void qsort( void *all, size_t n, size_t size, int ( *compare )( const void*, const void* ) ) ;
static inline int abs( int n ){ return n < 0 ? -n : n ; }
#endif
