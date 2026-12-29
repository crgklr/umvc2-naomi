/* The fighters past the original 59, on the cabinet. UMVC2's game code asks its PC host about them (fighter_mods.h); this answers from
   the ROM. Their data files keep the Dreamcast layout UMVC2's converter writes: the fight's data is in them, unpacked. */
#include "player.h"
#include "fighter_mods.h"
#include "fighter_art.h"
#include "fighter_audio.h"
#include "training_boxes.h"
#include "yun_audio.h"
#include "maki_audio.h"
#include "vega_audio.h"

/* what a profile names and only the PC uses: the converter, the portraits' workers. Their sounds are in arcade_sound.c */
#define kyosuke_pack_build		0
#define yun_pack_build			0
#define maki_pack_build			0
#define vega_pack_build			0
#define vega_frame_layers		0
#define fighter_cvs2_pictures	( *( const FighterPictures * )0 )
#include "kyosuke_profile.h"
#define layout	yun_layout		/* each profile's private name */
#include "yun_profile.h"
#undef layout
#define layout	maki_layout
#include "maki_profile.h"
#undef layout
#define layout	vega_layout
#include "vega_profile.h"
#undef layout

extern void col_set( void *col, int no, int cnt );
extern Uint8 * const pl_data_adrs_tbl[] ;
extern Uint8 * const spr_set_buff_tbl[] ;
#define PART( p, n )	( ( void * )&( ( Uint8 * )( p ) )[( ( Sint32 * )( p ) )[n]] )

const FighterDef *host_fighter_def( int id )
{
	switch( id ){
	case PL_KYOSUKE : return &kyosuke_fighter ;
	case PL_YUN : return &yun_fighter ;
	case PL_MAKI : return &maki_fighter ;
	case PL_VEGA : return &vega_fighter ;
	}
	return 0 ;
}
int host_fighter_work( int work ){ return fighter_extra( pl_work[work].load_type ) ; }

/* A fighter's file in stream_tbl. The game's tables end at 59. The numbers of the player data are those of
   app/engine/src/fighters.rs, the pictures' too. */
extern int arcade_picture_file( const Uint16 *tbl, int id ) ;
int arcade_file( const Uint16 *tbl, int id )
{
	if( !fighter_extra( id ) ) return tbl[id] ;
	if( tbl == pl_file_tbl ) return 0x100 + ( id - FIGHTER_FIRST ) / 2 ;
	return arcade_picture_file( tbl, id ) ;
}

/* whose loaded file a pointer is in */
const FighterDef *host_fighter_source( const void *p )
{
	int i ;

	for( i = 0 ; i < FIGHTER_WORKS ; i ++ ){
		const Uint8 *top = ( const Uint8 * )pl_work[i].pl_data_adrs ;
		if( fighter_extra( pl_work[i].load_type ) && ( const Uint8 * )p >= top && ( const Uint8 * )p < top + FIGHTER_IMAGE_MAX )
			return host_fighter_def( pl_work[i].load_type ) ;
	}
	return 0 ;
}
int host_fighter_owns( const void *p ){ return host_fighter_source( p ) != 0 ; }

/* a player work from the file in buffer no: the disc's half of UMVC2's pl_data_load */
void arcade_fighter_set( PLAYER_WORK *pl_w, int no, int col_no )
{
	Uint8 *adrs = pl_data_adrs_tbl[no] ;

	pl_w->pl_data_adrs = ( Sint32 * )adrs ;
	pl_w->cell_adrs = PART( adrs, 0 ) ;
	pl_w->spr_adrs = PART( adrs, 1 ) ;
	pl_w->col_adrs = PART( adrs, 2 ) ;
	pl_w->catch_pos_tbl = PART( adrs, 3 ) ;
	pl_w->ef_pos_tbl = PART( adrs, 4 ) ;
	pl_w->spr_set_buff = spr_set_buff_tbl[no] ;
	pl_w->col_flag = 1 ;
	pl_w->col_no = col_no ;
	pl_w->col_cnt = host_fighter_def( pl_w->load_type )->lines ;
	pl_w->char_ofs = 0x100 ;
	col_set( ( Uint16 * )pl_w->col_adrs + pl_w->load_color * 0x80, pl_w->col_no, 8 ) ;
	pl_w->char_adrs = PART( adrs, 5 ) ;
	pl_w->frame_box_tbl = PART( adrs, 6 ) ;
	pl_w->hit_box_tbl = PART( adrs, 7 ) ;
	pl_w->hit_data_tbl = PART( adrs, 8 ) ;
	pl_w->cpu_adrs[0] = PART( adrs, 9 ) ;
	pl_w->cpu_adrs[1] = PART( adrs, 10 ) ;
	pl_w->cpu_adrs[2] = PART( adrs, 11 ) ;
	pl_w->cpu_answer_adrs = PART( adrs, 12 ) ;
	pl_w->cpu_ex_adrs = PART( adrs, 13 ) ;
}

/* training's picture of the hit boxes */
void training_boxes_check( const PLAYER_WORK *work, int no, int kind ){ ( void )work ; ( void )no ; ( void )kind ; }
void training_boxes_throw( const PLAYER_WORK *work, int no ){ ( void )work ; ( void )no ; }
void training_boxes_throw_box( const PLAYER_WORK *work, const HIT_BOX *box ){ ( void )work ; ( void )box ; }
