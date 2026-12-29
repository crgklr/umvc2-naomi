#ifndef STDIO_H
#define STDIO_H
#include <stdarg.h>
#include <stddef.h>
typedef struct FILE FILE ;
#define stderr	( ( FILE * )0 )
int snprintf( char *out, size_t room, const char *text, ... ) ;
int vsnprintf( char *out, size_t room, const char *text, va_list list ) ;
int fprintf( FILE *to, const char *text, ... ) ;		/* where to does not matter: the app gets it */
int vfprintf( FILE *to, const char *text, va_list list ) ;
int fputc( int c, FILE *to ) ;
#endif
