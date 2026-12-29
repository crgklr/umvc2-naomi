/* What a converter gets and what it gives: parts with names. They are the app's own functions (std/host.s, app/engine/src/machine.rs). */
#ifndef PARTS_H
#define PARTS_H
#include <stddef.h>
#include <stdint.h>

const uint8_t *part_get( const char *name, size_t *size ) ;	/* 0 if it is not there */
void part_put( const char *name, const void *data, size_t size ) ;
void die( const char *what, const char *name ) __attribute__( ( noreturn ) ) ;

#endif
