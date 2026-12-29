/* What UMVC2's converters use of the C library, but for what the app does itself (host.s). There are no files and no settings. */
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern void die( const char *what, const char *name ) ;
extern void say( const char *text ) ;

void *calloc( size_t n, size_t size )
{
	return size && n > ( size_t )-1 / size ? 0 : malloc( n * size ) ;	/* it is zeroed already */
}
void exit( int code ){ die( "it stopped", "a converter" ) ; for( ;; ) ; }
char *getenv( const char *name ){ return 0 ; }
int atoi( const char *text )
{
	int n = 0, minus = *text == '-' ;
	for( text += minus ; *text >= '0' && *text <= '9' ; text ++ ) n = n * 10 + *text - '0' ;
	return minus ? -n : n ;
}
int strcmp( const char *a, const char *b )
{
	for( ; *a && *a == *b ; a ++, b ++ ) ;
	return ( unsigned char )*a - ( unsigned char )*b ;
}
char *strchr( const char *text, int c )
{
	for( ; *text != ( char )c ; text ++ ) if( !*text ) return 0 ;
	return ( char * )text ;
}
/* one after the other goes to its place: what is equal keeps its order */
void qsort( void *all, size_t n, size_t size, int ( *compare )( const void*, const void* ) )
{
	char *a = all, *keep = malloc( size ) ;
	size_t i, j, k, step ;

	for( i = 1 ; i < n ; i ++ ){
		for( j = 0, k = i ; j < k ; ){			/* the first one that is more */
			step = ( j + k ) / 2 ;
			if( compare( a + step * size, a + i * size ) <= 0 ) j = step + 1 ; else k = step ;
		}
		memcpy( keep, a + i * size, size ) ;
		memmove( a + ( j + 1 ) * size, a + j * size, ( i - j ) * size ) ;
		memcpy( a + j * size, keep, size ) ;
	}
	free( keep ) ;
}

/* Only for messages: %d %i %u %x %c %s, with a width or without, and %f as a whole number. */
int vsnprintf( char *out, size_t room, const char *text, va_list list )
{
	size_t n = 0 ;
	#define PUT( c )	do { if( n + 1 < room ) out[n] = ( c ) ; n ++ ; } while( 0 )

	for( ; *text ; text ++ ){
		char digits[12], fill = ' ' ;
		int width = 0, at = 0, minus = 0 ;
		unsigned value, base = 10 ;

		if( *text != '%' || *++text == '%' ){ PUT( *text ) ; continue ; }
		if( *text == '0' ) fill = '0' ;
		for( ; ( *text >= '0' && *text <= '9' ) || strchr( ".-+ #lzhjt", *text ) ; text ++ ){
			if( !*text ) goto end ;
			if( *text >= '0' && *text <= '9' ) width = width * 10 + *text - '0' ;
		}
		switch( *text ){
		case 's': { const char *s = va_arg( list, const char * ) ; if( !s ) s = "nothing" ; for( ; *s ; s ++ ) PUT( *s ) ; } continue ;
		case 'c': PUT( ( char )va_arg( list, int ) ) ; continue ;
		case 'f': case 'g': case 'e': value = ( unsigned )( int )va_arg( list, double ) ; minus = ( int )value < 0 ; width = 0 ; break ;
		case 'x': case 'X': case 'p': base = 16 ; value = va_arg( list, unsigned ) ; break ;
		case 'u': value = va_arg( list, unsigned ) ; break ;
		default: value = va_arg( list, unsigned ) ; minus = ( int )value < 0 ;
		}
		if( minus ){ value = -value ; PUT( '-' ) ; }
		do digits[at ++] = "0123456789abcdef"[value % base] ; while( value /= base ) ;
		for( ; width > at + minus ; width -- ) PUT( fill ) ;
		while( at ) PUT( digits[-- at] ) ;
	}
end:
	if( room ) out[n < room ? n : room - 1] = 0 ;
	return ( int )n ;
}
int snprintf( char *out, size_t room, const char *text, ... )
{
	va_list list ;
	int n ;
	va_start( list, text ) ; n = vsnprintf( out, room, text, list ) ; va_end( list ) ;
	return n ;
}
int vfprintf( FILE *to, const char *text, va_list list )
{
	char line[400] ;
	int n = vsnprintf( line, sizeof( line ), text, list ) ;
	say( line ) ;
	return n ;
}
int fprintf( FILE *to, const char *text, ... )
{
	va_list list ;
	int n ;
	va_start( list, text ) ; n = vfprintf( to, text, list ) ; va_end( list ) ;
	return n ;
}
int fputc( int c, FILE *to ){ return c ; }
