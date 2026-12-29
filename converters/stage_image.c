/* Runs UMVC2's own stage files on this computer.

   UMVC2 changes the models of an added stage as it draws them, every frame, through nl_stage.h: groups moved, hidden or replaced, others
   drawn in addition. None of that depends on the camera or the time, so here each model goes once through the same files
   (ports/port/game/stage_fill_*.c and stage_wide.c, compiled as they are), and nl_stage.h's calls write down what would be drawn. The
   result is read by app/engine/src/stages/drawn.rs, and becomes a model file that Sega's library draws by itself. What does depend on them is
   left for the arcade's own code (board/arcade_stages.c): Aomori's crowd, whose cards are written down here in a list of their own.

   In: models, the file of the Capcom vs. SNK 2 ROM. Out: drawn, all in 32-bit words: for each model its number, its 6 header words, the number
   of its groups; for each group whether it was added (drawn from both sides), its 80 bytes of header, the number of its primitives; for each
   primitive its header word, its number of vertices, and the vertices as 32-byte records. After the last model 0xffffffff, then the number of
   the crowd's cards; for each its row and its 4 vertices. */
#include <math.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "nl_stage.h"
#include "parts.h"
#include "stage_mods.h"

#define BASE	0x0CEA0000u	/* where the file's pointers want it. Nothing else is there, see app/engine/src/machine.rs */
#define SIZE	0x100000u

extern void host_stage_obj( int stage, int list, void *obj, float *pos, float *scale, int flag ) ;
extern void host_stage_side( int stage, int list, void *obj ) ;
extern void host_stage_frame( int stage, float ex, float ey, float ez, float left, float right, float *x1, float *x2, int drawn ) ;

static const uint32_t *file = ( const uint32_t * )( uintptr_t )BASE ;
static int kind ;

/* what stage_wide.c asks of the PC program */
float nl_back_z ;
void nlStageBackdrop( float z ){ ( void )z ; }
void nlObjPutSideReset( void ){}
void nlObjPutSide( int *obj, int side, float minw, float inset, int mode, float zf, int grp )
{
	( void )obj ; ( void )side ; ( void )minw ; ( void )inset ; ( void )mode ; ( void )zf ; ( void )grp ;
	fprintf( stderr, "nlObjPutSide in an added stage\n" ) ; exit( 1 ) ;
}
unsigned host_frame( void ){ return 0 ; }
void host_log( const char *fmt, ... ){ va_list a ; va_start( a, fmt ) ; vfprintf( stderr, fmt, a ) ; va_end( a ) ; fputc( '\n', stderr ) ; }
int host_stage_kind( void ){ return kind ; }
void *host_stage_models( void ){ return ( void * )file ; }
int host_stage_model_count( void ){ return file[1] ; }

/*---- what is drawn ----*/
typedef struct { uint8_t v[32] ; } VTX ;
typedef struct { uint32_t head, n ; VTX *v ; } PRIM ;
typedef struct { uint32_t added ; uint8_t head[80] ; int n ; PRIM *p ; } GRP ;
static GRP grp[4096] ;
static int ngrp ;
static struct { int *obj ; int grp ; NL_VTXFN fn ; void *user ; } rep[64] ;
static int nrep ;

static uint32_t word( const uint8_t *p ){ uint32_t w ; memcpy( &w, p, 4 ) ; return w ; }
static void *more( void *p, size_t n ){ if( !( p = realloc( p, n ) ) ) exit( 1 ) ; return p ; }

static GRP *grp_new( const uint8_t *head, int added )
{
	GRP *g = &grp[ngrp ++] ;
	if( ngrp > 4096 ) exit( 1 ) ;
	memset( g, 0, sizeof *g ) ;
	memcpy( g->head, head, 80 ) ;
	g->added = added ;
	return g ;
}
static VTX *prim_new( GRP *g, uint32_t head, uint32_t n )
{
	g->p = more( g->p, ( g->n + 1 ) * sizeof *g->p ) ;
	g->p[g->n] = ( PRIM ){ head, n, more( 0, n * sizeof( VTX ) ) } ;
	return g->p[g->n ++].v ;
}

static void through( VTX *v, const float m[16] )
{
	float a[6], b[6] ;
	int k ;
	memcpy( a, v->v, 24 ) ;
	for( k = 0 ; k < 3 ; k ++ ){
		b[k] = a[0] * m[k] + a[1] * m[4 + k] + a[2] * m[8 + k] + m[12 + k] ;
		b[3 + k] = a[3] * m[k] + a[4] * m[4 + k] + a[5] * m[8 + k] ;
	}
	memcpy( v->v, b, 12 ) ;
	memcpy( v->v + 12, b + 3, 12 ) ;
}

/* a group of a model with its references written out, through fn and then m */
static void group_draw( const uint8_t *p, int added, const float *m, NL_VTXFN fn, void *user )
{
	const uint8_t *q = p + 80, *end = q + word( p + 76 ) ;
	GRP *g = grp_new( p, added ) ;
	int colour = ( int8_t )p[36] == -3, lit = ( int8_t )p[36] >= 0, i = 0 ;

	while( q < end && ( int32_t )word( q ) > 0 ){
		uint32_t head = word( q ), n = word( q + 4 ) * ( head & 8 ? 3 : 1 ) ;
		VTX *v = prim_new( g, head, n ) ;
		q += 8 ;
		for( ; n -- ; v ++ ){
			const uint8_t *r = q ;
			if( word( q ) & 1 ) q += 32 ;
			else { r = q + 8 + ( int32_t )word( q + 4 ) ; q += 8 ; }
			memcpy( v->v, r, 32 ) ;
			if( fn ){
				float pos[3], uv[2] ; uint32_t argb ;
				memcpy( pos, r, 12 ) ; memcpy( uv, r + 24, 8 ) ; memcpy( &argb, r + 16, 4 ) ;
				fn( i ++, pos, uv, &argb, user ) ;
				memcpy( v->v, pos, 12 ) ; memcpy( v->v + 24, uv, 8 ) ;
				if( colour ) memcpy( v->v + 16, &argb, 4 ) ;
			}
			if( m ){
				uint8_t keep[12] ;
				memcpy( keep, v->v + 12, 12 ) ;
				through( v, m ) ;
				if( !lit ) memcpy( v->v + 12, keep, 12 ) ;	/* no normal there */
			}
		}
	}
}
static const uint8_t *group_at( const int *obj, int no )
{
	const uint8_t *p = ( const uint8_t * )obj + 24 ;
	for( ; word( p ) && no ; no -- ) p += 80 + word( p + 76 ) ;
	return word( p ) ? p : 0 ;
}

void nlObjReplaceGroup( int *obj, int no, NL_VTXFN fn, void *user )
{
	int i ;
	for( i = 0 ; i < nrep && ( rep[i].obj != obj || rep[i].grp != no ) ; i ++ ) ;
	if( i == 64 ) exit( 1 ) ;
	if( i == nrep ) nrep ++ ;
	rep[i].obj = obj ; rep[i].grp = no ; rep[i].fn = fn ; rep[i].user = user ;
}
void nlObjHideGroup( int *obj, int no ){ nlObjReplaceGroup( obj, no, 0, 0 ) ; }
void nlObjPutGroupFn( int *obj, int no, const float m[16], NL_VTXFN fn, void *user )
{
	const uint8_t *p = group_at( obj, no ) ;
	if( p ) group_draw( p, 1, m, fn, user ) ;
}
void nlObjPutGroup( int *obj, int no, const float m[16] ){ nlObjPutGroupFn( obj, no, m, 0, 0 ) ; }

/* Aomori's crowd is written down by itself: 4 vertices for each card */
static struct { NL_PV v[4] ; int row ; } cards[512] ;
static int ncards, row = -1 ;

/* nl_obj.c's, which says why each word changes */
void nlObjPutMesh( int *obj, int no, const NL_PV *v, int nv, const uint16_t *tri, int ntri, int uvmode, const float m[16] )
{
	const uint8_t *p = group_at( obj, no ) ;
	int count = tri ? ntri * 3 : nv, i, k, colour ;
	float n[3] = { 0, 0, 0 } ;
	uint32_t w[3] ;
	GRP *g ; VTX *o ;

	if( !p || nv < 3 || nv > NL_MESH_VTX || ( tri && ( ntri < 1 || ntri > NL_MESH_TRI ) ) ){ fprintf( stderr, "a mesh out of bounds\n" ) ; exit( 1 ) ; }
	if( row >= 0 ){
		for( i = 0 ; i < nv ; i += 4 ){ memcpy( cards[ncards].v, v + i, sizeof cards[0].v ) ; cards[ncards ++].row = row ; }
		return ;
	}
	g = grp_new( p, 1 ) ;
	memcpy( w, g->head, 12 ) ;
	if( uvmode >= 0 && ( uvmode & NL_MESH_ALPHA ) ){
		w[0] = ( w[0] & ~( 7u << 24 ) ) | ( 2u << 24 ) ;
		w[1] = ( w[1] & ~( 7u << 29 ) ) | ( 6u << 29 ) | ( 1u << 26 ) ;
		w[2] = ( w[2] & 0x03ffffffu ) | ( 4u << 29 ) | ( 5u << 26 ) | ( 1u << 20 ) | ( 1u << 19 ) | ( 3u << 6 ) ;
		uvmode |= NL_MESH_VTXCOL ;
	}
	if( uvmode >= 0 ) w[2] = ( w[2] & ~( 15u << 15 ) ) | ( ( uint32_t )uvmode & 15 ) << 15 ;
	if( uvmode >= 0 && ( uvmode & NL_MESH_VTXCOL ) ) g->head[36] = ( uint8_t )-3 ;
	memcpy( g->head, w, 12 ) ;
	colour = ( int8_t )g->head[36] == -3 ;
	if( ( int8_t )g->head[36] >= 0 && uvmode >= 0 && ( uvmode & NL_MESH_PLANAR ) ){
		const NL_PV *a = &v[tri ? tri[0] : 0], *b = &v[tri ? tri[1] : 1], *c = &v[tri ? tri[2] : 2] ;
		float s[3] = { b->x - a->x, b->y - a->y, b->z - a->z }, t[3] = { c->x - a->x, c->y - a->y, c->z - a->z }, len ;
		n[0] = s[1] * t[2] - s[2] * t[1] ; n[1] = s[2] * t[0] - s[0] * t[2] ; n[2] = s[0] * t[1] - s[1] * t[0] ;
		len = sqrtf( n[0] * n[0] + n[1] * n[1] + n[2] * n[2] ) ;
		if( len > 0.0f ) for( k = 0 ; k < 3 ; k ++ ) n[k] /= len ;
	}
	o = prim_new( g, tri ? 0x69 : 0x71, count ) ;	/* bit 4 is the strip's, in Sega's clipping: UMVC2's own 7A is a strip there */
	for( i = 0 ; i < count ; i ++, o ++ ){
		const NL_PV *a = &v[tri ? tri[i] : i] ;
		memcpy( o->v, a, 12 ) ;
		memcpy( o->v + 12, n, 12 ) ;			/* no normal: by the ambience alone */
		if( colour ){ memset( o->v + 12, 0, 12 ) ; memcpy( o->v + 16, &a->argb, 4 ) ; }
		memcpy( o->v + 24, &a->u, 8 ) ;
		if( m ) through( o, m ) ;
	}
}
void nlObjPutStrip( int *obj, int no, const float ( *v )[5], const uint32_t *argb, int n )
{
	NL_PV pv[NL_MESH_VTX] ;
	int i ;
	for( i = 0 ; i < n ; i ++ ) pv[i] = ( NL_PV ){ v[i][0], v[i][1], v[i][2], v[i][3], v[i][4], argb[i] } ;
	nlObjPutMesh( obj, no, pv, n, 0, 0, NL_UV_GROUP, 0 ) ;
}

static uint8_t *out ;
static size_t out_size, out_room ;
static void put( const void *data, size_t n )
{
	if( out_size + n > out_room ) out = more( out, out_room = 2 * ( out_size + n ) ) ;
	memcpy( out + out_size, data, n ) ;
	out_size += n ;
}
static void put_word( uint32_t w ){ put( &w, 4 ) ; }

void stage_image( int stage, int look )
{
	static const float at[3] = { 0, 0, 0 }, one[3] = { 1, 1, 1 } ;
	static float p1[3], p2[3] ;
	const uint8_t *models ;
	size_t size ;
	unsigned k ; int i, j ;

	if( !( models = part_get( "models", &size ) ) || size > SIZE ) die( "a file is missing", "models" ) ;
	memcpy( ( void * )file, models, size ) ;
	kind = stage ;
	if( kind == STAGE_KIND_KINDERDIJK ) kinderdijk_prepare( file ) ;
	if( kind == STAGE_KIND_NAIROBI ) nairobi_prepare( file ) ;
	host_stage_london_look( look ) ;
	for( k = 0 ; k < file[1] ; k ++ ){
		int *obj = ( int * )( uintptr_t )file[4 + k], list = k ? 5 : -1, no ;
		const uint8_t *p ;
		ngrp = nrep = 0 ;
		host_stage_frame( 11, 0, 0, 0, 0, 0, p1, p2, 0 ) ;
		if( kind == STAGE_KIND_AOMORI && k >= 6 && k <= 10 ){
			/* the crowd: only the cards, in their place in the stage, seen from two eyes. Drawn by the arcade's code */
			if( k == 6 ) for( i = 0 ; i < 2 ; i ++ ){
				host_stage_frame( 11, i * 100, i * 100, i * 100, 0, 0, p1, p2, 0 ) ;
				for( row = 0 ; row < 19 ; row ++ ){ host_stage_obj( 11, 5, obj, ( float * )at, ( float * )one, 0 ) ; host_stage_side( 11, 5, obj ) ; }
				row = -1 ;
			}
			nrep = 0 ;
		} else host_stage_obj( 11, list, obj, ( float * )at, ( float * )one, 0 ) ;
		if( obj[0] == 0 || obj[0] == 1 ) for( no = 0 ; ( p = group_at( obj, no ) ) ; no ++ ){
			for( i = 0 ; i < nrep && ( rep[i].obj != obj || rep[i].grp != no ) ; i ++ ) ;
			/* the star field: UMVC2 moves it away along each view ray, for a PC's 16-bit depth */
			if( i == nrep || ( kind == STAGE_KIND_AOMORI && !k && no == 5 ) ) group_draw( p, 0, 0, 0, 0 ) ;
			else if( rep[i].fn ) group_draw( p, 0, 0, rep[i].fn, rep[i].user ) ;
		}
		if( !( kind == STAGE_KIND_AOMORI && k >= 6 && k <= 10 ) ) host_stage_side( 11, list, obj ) ;
		put_word( k ) ; put( obj, 24 ) ; put_word( ngrp ) ;
		for( i = 0 ; i < ngrp ; i ++ ){
			GRP *g = &grp[i] ;
			put_word( g->added ) ; put( g->head, 80 ) ; put_word( g->n ) ;
			for( j = 0 ; j < g->n ; j ++ ){ put_word( g->p[j].head ) ; put_word( g->p[j].n ) ; put( g->p[j].v, 32 * ( size_t )g->p[j].n ) ; free( g->p[j].v ) ; }
			free( g->p ) ;
		}
	}
	put_word( 0xffffffffu ) ; put_word( ncards ) ;
	for( i = 0 ; i < ncards ; i ++ ){ put_word( cards[i].row ) ; put( cards[i].v, sizeof cards[i].v ) ; }
	part_put( "drawn", out, out_size ) ;
}
