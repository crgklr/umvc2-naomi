/* Aomori's far crowd, which UMVC2 adds and draws anew each frame (stage_wide.c, put_aomori_rows): here three more models, each a work of the
   stage. The cards of a tier that follows the camera keep their place in its picture; each of the 19 rows of the crowd lends its step to
   the cards that belong to it. In the stage's own file, made by app/engine/src/stages/crowd.rs. */
#include "player.h"
#include "scr.h"
#include "arcade_stages.h"

#define ROWS	19

extern void stage_aomori_set( void ) ;

typedef struct CROWD_VTX { Float *v, first ; } CROWD_VTX ;		/* a vertex's v, and what it is in the crowd's first picture */

static const Float follow[3] = { 0.0f, 0.42f, 0.8f } ;
static PLAYER_WORK *row[ROWS] ;
static Sint8 picture[ROWS] ;

static void crowd_main( PLAYER_WORK *ew )
{
	const Uint32 *tbl = ARCADE_STAGE_FILE->extra ;
	Float k = follow[ew->type] ;
	int i, no ;

	ew->disp_flag = 1 ;
	ew->pos.x = k * scr_work.eye[0].x ;
	ew->pos.y = k * scr_work.eye[0].y ;
	ew->pos.z = k * scr_work.eye[0].z ;
	if( ew->type ) return ;
	for( i = 0 ; i < ROWS ; i ++ ){
		Uint32 n = *tbl ++ ;
		CROWD_VTX *p = ( CROWD_VTX * )tbl ;

		tbl += n * 2 ;
		if( !row[i] ) continue ;
		for( no = 4 ; no && row[i]->obj != obj_stg->obj[6 + no] ; no -- ) ;
		if( no == picture[i] ) continue ;
		picture[i] = no ;
		for( ; n ; n --, p ++ ){
			*p->v = p->first - no * ( 51.0f / 256.0f ) ;		/* the pictures are 51 texels apart */
			*( Uint32 * )p->v |= 1 ;				/* the mark of a whole vertex */
		}
	}
}

void arcade_aomori_set( void )
{
	PLAYER_WORK *ew ;
	int i ;

	stage_aomori_set() ;
	for( i = 0 ; i < ROWS ; i ++ ) row[i] = 0 ;
	for( i = 0, ew = Work_chain_top[CHAIN_SET] ; ew && i < ROWS ; ew = ew->work_next ) if( ew->type == 4 && ew->id == 6 ) row[i ++] = ew ;
	for( i = 0 ; i < 3 ; i ++ ){
		if( !( ew = work_get( 0, CHAIN_SET, LIST_END ) ) ) return ;
		ew->jmp_addr = crowd_main ;
		ew->type = i ;
		ew->obj = obj_stg->obj[obj_stg->cnt - 3 + i] ;
		ew->obj_flag = OBJ_POS | OBJ_BRIGHT ;
		ew->disp_flag = 0 ;
	}
}
