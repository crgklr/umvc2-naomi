/* UMVC2 lists its state for rollback here. The cabinet has no rollback. */
#ifndef NAOMI_STATE_H
#define NAOMI_STATE_H
#include <stddef.h>
typedef void (*STATE_ADD)(void *p, size_t n, const char *name);
#endif
