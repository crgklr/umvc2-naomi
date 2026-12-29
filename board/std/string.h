/* The few names of the C library that the code for the board mentions. The game has the functions themselves. */
#pragma once
#include <stddef.h>
void *memcpy( void *, const void *, size_t ) ;
void *memset( void *, int, size_t ) ;
int memcmp( const void *, const void *, size_t ) ;
